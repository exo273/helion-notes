use super::*;
use providers::{Api, Provider};
use soup::prelude::SessionExt;
#[derive(Clone)]
enum Job {
    Cli(gio::Subprocess),
    Api(soup::Session),
}
impl Job {
    fn cancel(self) {
        match self {
            Job::Cli(p) => p.force_exit(),
            Job::Api(s) => s.abort(),
        }
    }
}
fn profile(provider: Provider) -> PathBuf {
    glib::user_config_dir()
        .join("niva-docs")
        .join(format!("{}.json", provider.name()))
}
fn load_api(provider: Provider) -> (String, String) {
    let (url, model) = provider.defaults();
    let default = (url.to_string(), model.to_string());
    if !matches!(provider, Provider::Custom | Provider::Hermes) {
        return default;
    }
    std::fs::read(profile(provider))
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or(default)
}
fn save_api(provider: Provider, url: &str, model: &str) -> Result<(), String> {
    providers::endpoint(url)?;
    if model.trim().is_empty() {
        return Err("Falta el modelo.".into());
    }
    let path = profile(provider);
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    gio::File::for_path(path)
        .replace_contents(
            &serde_json::to_vec(&(url, model)).unwrap(),
            None,
            false,
            gio::FileCreateFlags::PRIVATE,
            gio::Cancellable::NONE,
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

use gio::SubprocessFlags as Flags;

fn codex() -> Option<PathBuf> {
    glib::find_program_in_path("codex").or_else(|| {
        let path = PathBuf::from("/usr/lib/chatgpt/resources/codex");
        path.is_file().then_some(path)
    })
}
