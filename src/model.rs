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
}
