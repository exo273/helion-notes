use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub blocks: Vec<(i32, crate::blocks::Block)>,
    pub parent: Option<usize>,
    pub card: bool,
    pub colors: [Option<String>; 4],
    pub pinned_cover: bool,
    pub space: usize,
    pub theme: usize,
    pub font: usize,
    pub wide: bool,
    pub landscape: usize,
    pub modified: i64,
    #[serde(default)]
    pub image: Option<PathBuf>,
    pub title: String,
    pub text: String,
    pub styles: Vec<(String, i32, i32)>,
    pub folder: String,
    pub favorite: bool,
    pub trash: bool,
    pub cover: bool,
}
impl Page {
    pub fn name(&self) -> &str {
        if self.title.trim().is_empty() {
            "Sin título"
        } else {
            self.title.trim()
        }
    }
    pub fn welcome() -> Self {
        let text = "Este es tu espacio para escribir, ordenar ideas y darles forma. Todo lo que crees aquí se guarda en tu equipo.

Una página en blanco
Pulsa Ctrl + N para empezar. Escribe el título y pulsa Intro para pasar al texto. Puedes organizar tus páginas en carpetas desde el panel derecho.

Prueba el editor
☐  Selecciona estas palabras y elige un color.
☐  Pulsa la casilla para marcar esta tarea.
☐  Oculta los paneles laterales para escribir sin distracciones.

Las buenas ideas suelen empezar con una sola línea.";
        let mut p = Page {
            title: "Bienvenido a Niva Docs".into(),
            text: text.into(),
            cover: true,
            folder: "Personal".into(),
            ..Default::default()
        };
        for (tag, s) in [
            ("h2", "Una página en blanco"),
            ("h2", "Prueba el editor"),
            ("bold", "Ctrl + N"),
            ("purple", "Selecciona estas palabras"),
            (
                "quote",
                "Las buenas ideas suelen empezar con una sola línea.",
            ),
        ] {
            let i = text[..text.find(s).unwrap()].chars().count() as i32;
            p.styles.push((tag.into(), i, i + s.chars().count() as i32));
        }
        p
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Library {
    #[serde(default)]
    pub shared: Vec<usize>,
    #[serde(default)]
    pub appearance: u32,
    #[serde(default)]
    pub palettes: Vec<(String, [String; 4])>,
    #[serde(default = "spaces")]
    pub spaces: Vec<String>,
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub compact: bool,
    pub pages: Vec<Page>,
    pub current: usize,
}
fn spaces() -> Vec<String> {
    vec!["Mi espacio".into()]
}
impl Library {
    pub fn load(file: &Path) -> io::Result<Self> {
        let bytes = match fs::read(file) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    shared: vec![],
                    pages: vec![Page::welcome()],
                    current: 0,
                    spaces: spaces(),
                    active: 0,
                    compact: false,
                    appearance: 0,
                    palettes: vec![],
                });
            }
            Err(e) => return Err(e),
        };
        Self::parse(&bytes)
    }
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        let mut lib: Self = serde_json::from_slice(bytes)?;
        if let Some(p) = lib.pages.first_mut()
            && matches!(p.title.as_str(), "Bienvenido a Lira" | "Bienvenido a Liria")
            && p.text.starts_with("Este es tu espacio para escribir")
        {
            p.title = "Bienvenido a Niva Docs".into();
        }
        if lib.active >= lib.spaces.len()
            || lib.pages.iter().any(|p| p.space >= lib.spaces.len())
            || lib.current >= lib.pages.len()
        {
            return Err(io::Error::other("Índice de páginas inválido"));
        }
        if lib.pages.iter().enumerate().any(|(i, p)| {
            p.parent
                .is_some_and(|j| j >= i || lib.pages[j].space != p.space)
        }) {
            return Err(io::Error::other("Jerarquía de páginas inválida"));
        }
        for p in &lib.pages {
            let mut prev = -1;
            let chars = p.text.chars().collect::<Vec<_>>();
            for (i, block) in &p.blocks {
                if *i <= prev || chars.get(*i as usize) != Some(&'\u{fffc}') {
                    return Err(io::Error::other("Bloque mal ubicado"));
                }
                if let crate::blocks::Block::Table(rows) = block {
                    if rows.is_empty()
                        || rows.len() > 200
                        || rows[0].is_empty()
                        || rows[0].len() > 24
                        || rows.iter().any(|r| r.len() != rows[0].len())
                    {
                        return Err(io::Error::other("Tabla inválida"));
                    }
                }
                prev = *i;
            }
        }
        Ok(lib)
    }
    pub fn save(&self, file: &Path) -> io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        let dir = file.parent().unwrap();
        fs::create_dir_all(dir)?;
        let tmp = file.with_extension("tmp");
        let mut out = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        out.write_all(&serde_json::to_vec(self)?)?;
        out.sync_all()?;
        fs::rename(tmp, file)?;
        fs::File::open(dir)?.sync_all()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("niva-docs-{}", std::process::id()));
        let f = dir.join("pages.json");
        let mut l = Library::load(&f).unwrap();
        l.save(&f).unwrap();
        l.pages[0].title = "Bienvenido a Liria".into();
        l.save(&f).unwrap();
        l = Library::load(&f).unwrap();
        assert_eq!(l.pages[0].title, "Bienvenido a Niva Docs");
        l.pages.push(Page {
            title: "¡Día 🪻!".into(),
            favorite: true,
            ..Default::default()
        });
        l.current = 1;
        l.save(&f).unwrap();
        let x = Library::load(&f).unwrap();
        assert!(x.pages == l.pages && x.current == 1);
        fs::write(&f, "{").unwrap();
        assert!(Library::load(&f).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
