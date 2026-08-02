use super::*;
use blocks::Block;
const ITEMS: &[(&str, &str)] = &[
    ("Título", "h1"),
    ("Subtítulo", "h2"),
    ("Encabezado", "h3"),
    ("Lista con viñetas", "bullet"),
    ("Lista numerada", "number"),
    ("Tarea", "task"),
    ("Tabla simple", "table"),
    ("Colección · Tabla", "grid"),
    ("Galería", "gallery"),
    ("Kanban", "kanban"),
    ("Diagrama Mermaid", "Mermaid"),
    ("Fórmula TeX", "TeX"),
    ("Pizarrón", "Pizarrón"),
    ("Imagen o archivo fuente", "import"),
    ("Bloque de código", "codeblock"),
    ("Página", "page"),
    ("Tarjeta", "card"),
    ("Cita", "quote"),
    ("Separador", "sep"),
    ("Fecha de hoy", "date"),
    ("Insertar /", "literal"),
];
fn clean(s: &str) -> String {
    s.to_lowercase()
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u")
}
pub fn run(u: &Rc<Ui>, k: &str) {
    u.view.grab_focus();
    match k {
        "import" => studio::import(u),
        "table" => u.insert_block(Block::table()),
        "grid" | "gallery" | "kanban" => {
            u.insert_block(Block::Collection(collection::Collection {
                mode: match k {
                    "grid" => 0,
                    "gallery" => 1,
                    _ => 2,
                },
                ..Default::default()
            }))
        }
        "Mermaid" | "TeX" | "Pizarrón" => studio::insert(u, k),
        "codeblock" => u.insert_block(Block::Code("rust".into(), String::new())),
        "page" | "card" => u.create_child(k == "card"),
        "sep" | "literal" | "date" => {
            let b = u.view.buffer();
            b.begin_user_action();
            let text = match k {
                "sep" => "────────────────────\n".to_string(),
                "literal" => "/".to_string(),
                _ => glib::DateTime::now_local()
                    .unwrap()
                    .format("%d/%m/%Y")
                    .unwrap()
                    .to_string(),
            };
            b.insert_at_cursor(&text);
            b.end_user_action();
        }
        _ => u.format(k),
    }
}
