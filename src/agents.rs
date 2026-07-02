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
fn command(provider: Provider, space: Option<usize>) -> Result<gio::Subprocess, String> {
    let launcher =
        gio::SubprocessLauncher::new(Flags::STDIN_PIPE | Flags::STDOUT_PIPE | Flags::STDERR_PIPE);
    let dir = glib::user_cache_dir().join("niva-docs/chat");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    launcher.set_cwd(dir);
    if provider == Provider::Kiro {
        let exe = glib::find_program_in_path("kirocrew")
            .unwrap_or_else(|| glib::home_dir().join(".local/bin/kirocrew"));
        if !exe.is_file() {
            return Err("No se encontró Kiro Crew.".into());
        }
        return launcher
            .spawn(&[
                exe.as_os_str(),
                "chat".as_ref(),
                "-m".as_ref(),
                "-".as_ref(),
            ])
            .map_err(|e| e.to_string());
    }
    let bin = codex().ok_or("Instala Codex CLI para usar el chat integrado.")?;
    let mut args = vec![bin.to_string_lossy().to_string()];
    args.extend(
        [
            "exec",
            "--ephemeral",
            "--ignore-user-config",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--disable",
            "shell_tool",
            "--disable",
            "unified_exec",
            "--no-subagents",
            "--web-search",
            "disabled",
        ]
        .map(String::from),
    );
    if let Some(id) = space {
        let path = std::env::current_exe().map_err(|e| e.to_string())?;
        args.extend([
            "-c".into(),
            format!(
                "mcp_servers.niva.env={{XDG_DATA_HOME={},NIVA_EJEMPLOS=\"{}\"}}",
                serde_json::json!(glib::user_data_dir()),
                u8::from(examples())
            ),
            "-c".into(),
            format!("mcp_servers.niva.command={}", serde_json::json!(path)),
            "-c".into(),
            format!("mcp_servers.niva.args=[\"--mcp\",\"{id}\"]"),
        ]);
    }
    args.push("-".into());
    launcher
        .spawn(&args.iter().map(|s| s.as_ref()).collect::<Vec<_>>())
        .map_err(|e| e.to_string())
}
fn append(view: &TextView, who: &str, msg: &str) {
    let b = view.buffer();
    b.insert(&mut b.end_iter(), &format!("{who}\n{msg}\n\n"));
    view.scroll_to_iter(&mut b.end_iter(), 0., false, 0., 1.);
}
fn note(text: &str) -> Label {
    let l = label(text, "subdued");
    l.set_wrap(true);
    l.set_max_width_chars(66);
    l
}
