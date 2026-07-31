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
}
