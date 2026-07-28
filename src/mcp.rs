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
        "niva_search" => {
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
        "niva_read" => {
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
 {"name":"niva_search","description":"Lista y busca páginas de Niva compartidas. Hasta 50 por consulta. offset cuenta resultados.","inputSchema":{"type":"object","properties":{"query":{"type":"string"},"offset":{"type":"integer","minimum":0}}},"annotations":{"readOnlyHint":true}},
 {"name":"niva_read","description":"Lee hasta 16000 caracteres de una página compartida. offset cuenta caracteres.","inputSchema":{"type":"object","properties":{"id":{"type":"integer","minimum":0},"offset":{"type":"integer","minimum":0}},"required":["id"]},"annotations":{"readOnlyHint":true}}]})
}
