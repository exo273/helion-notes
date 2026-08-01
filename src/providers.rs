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
            Self::Codex => "Codex usa su sesión local. El historial de Niva se borra al cerrar.",
            Self::Kiro => {
                "Kiro Crew usa su sesión y sus permisos locales. Puede consumir créditos y usar sus propias herramientas."
            }
            Self::Hermes => {
                "Conecta el servidor API de Hermes. Su agente puede utilizar las herramientas que tenga configuradas."
            }
            Self::DeepSeek => {
                "Usa la API de DeepSeek. Puede generar cargos. La clave se borra al cambiar de agente o cerrar."
            }
            Self::Custom => {
                "API compatible con Chat Completions. Usa HTTPS o un servidor local. La clave solo se mantiene en esta ventana."
            }
            _ => {
                "Copia el mensaje y pégalo en la aplicación con Ctrl+V. La respuesta aparecerá allí."
            }
        }
    }
}
pub fn endpoint(base: &str) -> Res<String> {
    let base = base.trim().trim_end_matches('/');
    let uri =
        glib::Uri::parse(base, glib::UriFlags::NONE).map_err(|_| "Revisa la URL del servidor.")?;
    let host = uri.host().ok_or("Falta el servidor.")?;
    let local = matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1");
    if host.is_empty()
        || uri.userinfo().is_some()
        || uri.fragment().is_some()
        || uri.query().is_some()
        || base.contains(['\\', ' ', '\n', '\r'])
        || !(uri.scheme() == "https" || local && uri.scheme() == "http")
    {
        return Err("Usa HTTPS o HTTP local, sin credenciales ni parámetros en la URL.".into());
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
                return Err("Introduce la clave de API de DeepSeek.".into());
            }
        }
        if key.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err("Revisa la clave de API.".into());
        }
        if model.trim().is_empty() {
            return Err("Escribe el nombre del modelo.".into());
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
            let req = soup::Message::new("POST", &self.url).map_err(|_| "URL no válida.")?;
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
                .map_err(|_| "No se pudo conectar. Revisa el servidor y su certificado.")?;
            match req.status_code() {
                200..=299 => (),
                401 | 403 => {
                    return Err("El servidor rechazó la clave o el acceso al modelo.".into());
                }
                402 | 429 => return Err("Revisa el saldo y los límites de la API.".into()),
                n => {
                    return Err(format!(
                        "HTTP {n}. Revisa la URL, el modelo y el soporte de herramientas."
                    ));
                }
            }
            let res: Value =
                serde_json::from_slice(&data).map_err(|_| "Respuesta JSON inválida.")?;
            let msg = &res["choices"][0]["message"];
            let Some(calls) = msg["tool_calls"].as_array().filter(|v| !v.is_empty()) else {
                return msg["content"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .ok_or("El servidor no devolvió texto.".into());
            };
            let (path, id) = scope
                .as_ref()
                .ok_or("Las herramientas están desactivadas en este modo.")?;
            if calls.len() > 6 {
                return Err("Demasiadas consultas en un turno.".into());
            }
            let messages = body["messages"].as_array_mut().unwrap();
            messages.push(msg.clone());
            for call in calls {
                let f = &call["function"];
                let args = serde_json::from_str(f["arguments"].as_str().unwrap_or("{}"))
                    .map_err(|_| "Parámetros de herramienta inválidos.")?;
                let lib = Library::load(path).map_err(|_| "No se pudo consultar el espacio.")?;
                let result = mcp::call(&lib, f["name"].as_str().unwrap_or(""), &args, Some(*id))?;
                messages.push(
                    json!({"role":"tool","tool_call_id":call["id"],"content":result.to_string()}),
                )
            }
        }
        Err("Se alcanzó el límite de consultas de este turno.".into())
    }
}
