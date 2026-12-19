use super::*;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
pub fn content(p: &Page) -> String {
    let mut text = String::new();
    let mut blocks = p.blocks.iter().peekable();
    for (i, c) in p.text.chars().enumerate() {
        if let Some((_, b)) = blocks.next_if(|(j, _)| *j == i as i32) {
            match b {
                blocks::Block::Media(m) if matches!(m.kind.as_str(), "Imagen" | "Pizarrón") => {
                    text.push_str(&format!("[{}]", m.kind))
                }
                blocks::Block::Link(..) => text.push_str("[Subpágina]"),
                _ => text.push_str(&b.plain()),
            }
        } else {
            text.push(c)
        }
    }
    text
}
pub fn call(l: &Library, name: &str, args: &Value, scope: Option<usize>) -> Result<Value, String> {
    let allowed =
        |p: &Page| !p.trash && l.shared.contains(&p.space) && scope.is_none_or(|n| p.space == n);
    match name {
        "helion_search" | "meridian_search" => {
            let q = args["query"].as_str().unwrap_or("").to_lowercase();
            let skip = args["offset"].as_u64().unwrap_or(0) as usize;
            Ok(Value::Array(
                l.pages
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| allowed(p) && (q.is_empty() || p.name().to_lowercase().contains(&q) || content(p).to_lowercase().contains(&q)))
                    .skip(skip)
                    .take(50)
                    .map(|(i, p)| json!({"id":i,"title":p.name(),"space":l.spaces[p.space],"folder":p.folder}))
                    .collect(),
            ))
        }
        "helion_read" | "meridian_read" => {
            let p = args["id"]
                .as_u64()
                .and_then(|i| l.pages.get(i as usize))
                .filter(|p| allowed(p))
                .ok_or("Página no compartida o inexistente")?;
            let text = content(p);
            let at = args["offset"].as_u64().unwrap_or(0) as usize;
            Ok(
                json!({"title":p.name(),"text":text.chars().skip(at).take(16000).collect::<String>(),"length":text.chars().count()}),
            )
        }
        _ => Err("Herramienta desconocida".into()),
    }
}
pub fn definitions() -> Value {
    json!({"tools":[
 {"name":"helion_search","description":"Lista y busca páginas de Helion compartidas. Hasta 50 por consulta. offset cuenta resultados.","inputSchema":{"type":"object","properties":{"query":{"type":"string"},"offset":{"type":"integer","minimum":0}}},"annotations":{"readOnlyHint":true}},
 {"name":"helion_read","description":"Lee hasta 16000 caracteres de una página compartida. offset cuenta caracteres.","inputSchema":{"type":"object","properties":{"id":{"type":"integer","minimum":0},"offset":{"type":"integer","minimum":0}},"required":["id"]},"annotations":{"readOnlyHint":true}}]})
}
fn reply(req: &Value, path: &std::path::Path, scope: Option<usize>) -> Option<Value> {
    let id = req.get("id")?;
    let params = &req["params"];
    let result = match req["method"].as_str()? {
        "initialize" => {
            let v = params["protocolVersion"]
                .as_str()
                .filter(|v| {
                    matches!(
                        *v,
                        "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25"
                    )
                })
                .unwrap_or("2025-06-18");
            json!({"protocolVersion":v,"capabilities":{"tools":{}},"serverInfo":{"name":"helion-notes","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => definitions(),
        "tools/call" => {
            let res = Library::load(path)
                .map_err(|_| "Biblioteca no disponible".to_string())
                .and_then(|l| {
                    call(
                        &l,
                        params["name"].as_str().unwrap_or(""),
                        &params["arguments"],
                        scope,
                    )
                });
            let err = res.is_err();
            let text = res.map(|x| x.to_string()).unwrap_or_else(|e| e);
            json!({"content":[{"type":"text","text":text}],"isError":err})
        }
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
            );
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn serve() {
    let path = library_path(glib::user_data_dir(), examples());
    let scope = std::env::args()
        .nth(2)
        .map(|s| s.parse().unwrap_or(usize::MAX));
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let response = match serde_json::from_str(&line) {
            Ok(v) => reply(&v, &path, scope),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        };
        if let Some(v) = response
            && writeln!(out, "{v}").and_then(|_| out.flush()).is_err()
        {
            break;
        }
    }
}
#[test]
fn permissions() {
    let mut l = Library::parse(include_bytes!("../engines/samples.json")).unwrap();
    let a = json!({"id":0});
    assert!(call(&l, "helion_read", &a, None).is_err());
    l.shared.push(0);
    assert!(call(&l, "helion_read", &a, Some(1)).is_err());
    assert!(
        call(&l, "helion_read", &a, Some(0)).unwrap()["text"]
            .as_str()
            .unwrap()
            .contains("Bocetos")
    );
    l.pages[0].trash = true;
    assert!(call(&l, "helion_read", &a, None).is_err());
    assert!(call(&l, "helion_delete", &a, None).is_err());
}

#[test]
fn negotiate_version() {
    for (requested, expected) in [("2025-11-25", "2025-11-25"), ("unknown", "2025-06-18")] {
        let req = json!({"id":1,"method":"initialize","params":{"protocolVersion":requested}});
        let response = reply(&req, std::path::Path::new(""), None).unwrap();
        assert_eq!(response["result"]["protocolVersion"], expected);
        assert_eq!(
            response["result"]["serverInfo"]["version"],
            env!("CARGO_PKG_VERSION")
        );
    }
}
