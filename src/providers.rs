use super::*;
use serde_json::{Value, json};
use soup::prelude::*;
type Res<T> = Result<T, String>;
pub const NAMES: [&str; 8] = [
    "Codex",
    "Claude Desktop",
    "Hermes",
    "Antigravity",
    "Kiro Crew",
    "Cursor",
    "DeepSeek",
    "Personalizado",
];
pub const DEEP: &str = "https://api.deepseek.com";
pub const HERMES: &str = "http://127.0.0.1:8642/v1";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Provider {
    Codex,
    Claude,
    Hermes,
    Antigravity,
    Kiro,
    Cursor,
    DeepSeek,
    Custom,
}
impl Provider {
    pub fn get(i: u32) -> Self {
        [
            Self::Codex,
            Self::Claude,
            Self::Hermes,
            Self::Antigravity,
            Self::Kiro,
            Self::Cursor,
            Self::DeepSeek,
            Self::Custom,
        ]
        .get(i as usize)
        .copied()
        .unwrap_or(Self::Codex)
    }
    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }
    pub fn desktop(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("com.anthropic.Claude.desktop"),
            Self::Cursor => Some("cursor.desktop"),
            Self::Antigravity => Some("antigravity-app.desktop"),
            _ => None,
        }
    }
    pub fn api(self) -> bool {
        matches!(self, Self::Hermes | Self::DeepSeek | Self::Custom)
    }
    pub fn defaults(self) -> (&'static str, &'static str) {
        match self {
            Self::Hermes => (HERMES, "hermes-agent"),
            Self::DeepSeek => (DEEP, "deepseek-flash"),
            _ => ("", ""),
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Codex => {
                tr("Codex usa su sesión local. El historial de Meridian se borra al cerrar.")
            }
            Self::Kiro => tr(
                "Kiro Crew usa su sesión y sus permisos locales. Puede consumir créditos y usar sus propias herramientas.",
            ),
            Self::Hermes => tr(
                "Conecta el servidor API de Hermes. Su agente puede utilizar las herramientas que tenga configuradas.",
            ),
            Self::DeepSeek => tr(
                "Usa la API de DeepSeek. Puede generar cargos. La clave se borra al cambiar de agente o cerrar.",
            ),
            Self::Custom => tr(
                "API compatible con Chat Completions. Usa HTTPS o un servidor local. La clave solo se mantiene en esta ventana.",
            ),
            _ => tr(
                "Copia el mensaje y pégalo en la aplicación con Ctrl+V. La respuesta aparecerá allí.",
            ),
        }
    }
}
pub fn endpoint(base: &str) -> Res<String> {
    let base = base.trim().trim_end_matches('/');
    let uri = glib::Uri::parse(base, glib::UriFlags::NONE)
        .map_err(|_| tr("Revisa la URL del servidor."))?;
    let host = uri.host().ok_or(tr("Falta el servidor."))?;
    let local = matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1");
    if host.is_empty()
        || uri.userinfo().is_some()
        || uri.fragment().is_some()
        || uri.query().is_some()
        || base.contains(['\\', ' ', '\n', '\r'])
        || !(uri.scheme() == "https" || local && uri.scheme() == "http")
    {
        return Err(tr("Usa HTTPS o HTTP local, sin credenciales ni parámetros en la URL.").into());
    }
    Ok(if base.ends_with("/chat/completions") {
        base.into()
    } else {
        format!("{base}/chat/completions")
    })
}
pub struct Api {
    url: String,
    key: String,
    model: String,
}
impl Api {
    pub fn new(p: Provider, url: &str, key: &str, model: &str) -> Res<Self> {
        let url = endpoint(if p == Provider::DeepSeek { DEEP } else { url })?;
        let mut key = key.trim().to_owned();
        if p == Provider::DeepSeek && key.is_empty() {
            key = std::env::var("DEEPSEEK_API_KEY").unwrap_or_default();
            if key.is_empty() {
                return Err(tr("Introduce la clave de API de DeepSeek.").into());
            }
        }
        if key.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(tr("Revisa la clave de API.").into());
        }
        if model.trim().is_empty() {
            return Err(tr("Escribe el nombre del modelo.").into());
        }
        Ok(Self {
            url,
            key,
            model: model.trim().into(),
        })
    }
    pub async fn chat(
        self,
        session: &soup::Session,
        prompt: String,
        scope: Option<(PathBuf, usize)>,
    ) -> Res<String> {
        let mut body = json!({"model":self.model,"messages":[{"role":"user","content":prompt}],"stream":false});
        if scope.is_some() {
            let defs = mcp::definitions();
            body["tools"] = Value::Array(
                defs["tools"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| json!({"type":"function","function":{"name":t["name"],"description":t["description"],"parameters":t["inputSchema"]}}))
                    .collect(),
            );
        }
        for _ in 0..5 {
            let req = soup::Message::new("POST", &self.url).map_err(|_| tr("URL no válida."))?;
            req.set_flags(soup::MessageFlags::NO_REDIRECT);
            if !self.key.is_empty() {
                req.request_headers()
                    .unwrap()
                    .replace("Authorization", &format!("Bearer {}", self.key));
            }
            let bytes = glib::Bytes::from_owned(serde_json::to_vec(&body).unwrap());
            req.set_request_body_from_bytes(Some("application/json"), Some(&bytes));
            let data = session
                .send_and_read_future(&req, glib::Priority::DEFAULT)
                .await
                .map_err(|_| tr("No se pudo conectar. Revisa el servidor y su certificado."))?;
            match req.status_code() {
                200..=299 => (),
                401 | 403 => {
                    return Err(tr("El servidor rechazó la clave o el acceso al modelo.").into());
                }
                402 | 429 => return Err(tr("Revisa el saldo y los límites de la API.").into()),
                n => {
                    return Err(format!(
                        "HTTP {n}. Revisa la URL, el modelo y el soporte de herramientas."
                    ));
                }
            }
            let res: Value =
                serde_json::from_slice(&data).map_err(|_| tr("Respuesta JSON inválida."))?;
            let msg = &res["choices"][0]["message"];
            let Some(calls) = msg["tool_calls"].as_array().filter(|v| !v.is_empty()) else {
                return msg["content"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .ok_or(tr("El servidor no devolvió texto.").into());
            };
            let (path, id) = scope
                .as_ref()
                .ok_or(tr("Las herramientas están desactivadas en este modo."))?;
            if calls.len() > 6 {
                return Err(tr("Demasiadas consultas en un turno.").into());
            }
            let messages = body["messages"].as_array_mut().unwrap();
            messages.push(msg.clone());
            for call in calls {
                let f = &call["function"];
                let args = serde_json::from_str(f["arguments"].as_str().unwrap_or("{}"))
                    .map_err(|_| tr("Parámetros de herramienta inválidos."))?;
                let lib =
                    Library::load(path).map_err(|_| tr("No se pudo consultar el espacio."))?;
                let result = mcp::call(&lib, f["name"].as_str().unwrap_or(""), &args, Some(*id))?;
                messages.push(
                    json!({"role":"tool","tool_call_id":call["id"],"content":result.to_string()}),
                )
            }
        }
        Err(tr("Se alcanzó el límite de consultas de este turno.").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, Read, Write};
    #[test]
    fn endpoints() {
        assert!(endpoint("http://example.org").is_err());
        assert!(endpoint("https://user:password@example.org").is_err());
        assert!(endpoint("https://example.org/v1?key=abc").is_err());
        assert_eq!(
            endpoint(HERMES).unwrap(),
            "http://127.0.0.1:8642/v1/chat/completions"
        );
        assert_eq!(
            endpoint("https://example.org/v1/chat/completions/").unwrap(),
            "https://example.org/v1/chat/completions"
        );
        assert_eq!(
            Api::new(
                Provider::DeepSeek,
                "https://example.org",
                "dummy",
                "deepseek-flash"
            )
            .unwrap()
            .url,
            "https://api.deepseek.com/chat/completions"
        );
    }
    #[test]
    fn clients() {
        for (i, name) in NAMES.iter().enumerate() {
            let provider = Provider::get(i as u32);
            assert_eq!(provider.name(), *name);
        }
    }
    #[test]
    fn api_tools() {
        let path =
            std::env::temp_dir().join(format!("meridian-api-{}.json", glib::uuid_string_random()));
        let mut l = Library::parse(include_bytes!("../engines/samples.json")).unwrap();
        l.shared = vec![0, 1];
        l.spaces.push("Privado".into());
        l.pages.push(Page {
            space: 1,
            title: "Fuera de alcance".into(),
            ..Default::default()
        });
        l.save(&path).unwrap();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", server.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            for i in 0..3 {
                let (mut conn, _) = server.accept().unwrap();
                let mut reader = std::io::BufReader::new(&conn);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(line.starts_with("POST /v1/chat/completions "));
                let mut size = 0;
                loop {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length: ") {
                        size = n.trim().parse().unwrap()
                    }
                }
                let mut data = vec![0; size];
                reader.read_exact(&mut data).unwrap();
                let body: Value = serde_json::from_slice(&data).unwrap();
                assert!(!body.to_string().contains("Fuera de alcance"));
                let msg = if i == 2 {
                    assert!(body.to_string().contains("Bocetos"));
                    json!({"role":"assistant","content":"Listo"})
                } else {
                    if i == 1 {
                        assert!(body.to_string().contains("Estudio de color"))
                    }
                    let (name, args) = if i == 0 {
                        ("meridian_search", "{}")
                    } else {
                        ("meridian_read", r#"{"id":0}"#)
                    };
                    json!({"role":"assistant","content":null,"tool_calls":[{"id":i.to_string(),"type":"function","function":{"name":name,"arguments":args}}]})
                };
                let out = json!({"choices":[{"message":msg}]}).to_string();
                write!(conn,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",out.len(),out).unwrap()
            }
        });
        let api = Api::new(Provider::Custom, &url, "", "test").unwrap();
        let ctx = glib::MainContext::new();
        ctx.with_thread_default(|| {
            ctx.block_on(async {
                let session = soup::Session::new();
                session.set_timeout(5);
                assert_eq!(
                    api.chat(&session, "texto".into(), Some((path.clone(), 0)))
                        .await
                        .unwrap(),
                    "Listo"
                )
            })
        })
        .unwrap();
        handle.join().unwrap();
        std::fs::remove_file(path).unwrap();
    }
}
