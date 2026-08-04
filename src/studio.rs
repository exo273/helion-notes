use super::*;
use blocks::{Block, Data};
use serde::{Deserialize, Serialize};
use webkit6::prelude::*;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Media {
    pub kind: String,
    pub source: Rc<String>,
    pub png: Rc<String>,
}
impl Media {
    pub fn html(&self) -> String {
        format!(
            "<figure><img style='max-width:100%' alt='{}' src='data:image/png;base64,{}'></figure>",
            glib::markup_escape_text(&self.kind),
            glib::markup_escape_text(&self.png)
        )
    }
    fn texture(&self) -> Option<gdk::Texture> {
        gdk::Texture::from_bytes(&glib::Bytes::from_owned(glib::base64_decode(&self.png))).ok()
    }
}
fn show(body: &Row, m: &Media) {
    while let Some(w) = body.first_child() {
        body.remove(&w)
    }
    if let Some(t) = m.texture() {
        let p = gtk::Picture::for_paintable(&t);
        p.set_content_fit(gtk::ContentFit::Contain);
        let frame = gtk::Overlay::new();
        frame.set_height_request((t.height() * 640 / t.width().max(1)).clamp(68, 340));
        frame.add_overlay(&p);
        frame.add_css_class("media");
        body.append(&frame)
    } else {
        body.append(&label("Vista previa no disponible", "subdued"))
    }
}
pub fn build(u: &Rc<Ui>, tools: &Row, body: &Row, d: &Data, m: &Media) {
    show(body, m);
    if m.kind != "Imagen" {
        let edit = Button::with_label("Editar");
        tools.append(&edit);
        let data = d.clone();
        let row = body.downgrade();
        bind(&edit, u, move |u| {
            let Block::Media(old) = data.borrow().clone() else {
                return;
            };
            let d = data.clone();
            let row = row.clone();
            launch(u, &old.kind, &old.source, false, move |u, m| {
                if let Some(row) = row.upgrade() {
                    u.checkpoint(true);
                    show(&row, &m);
                    *d.borrow_mut() = Block::Media(m);
                    u.dirty.set(true)
                }
            });
        });
    }
    let export = icon("document-save-as-symbolic", "Guardar archivo fuente");
    tools.append(&export);
    let data = d.clone();
    bind(&export, u, move |u| {
        let Block::Media(old) = data.borrow().clone() else {
            return;
        };
        let file = match old.kind.as_str() {
            "Imagen" => "imagen.png",
            "Mermaid" => "diagrama.mmd",
            "TeX" => "formula.tex",
            _ => "dibujo.excalidraw",
        };
        let Some(win) = u.view.root().and_downcast::<ApplicationWindow>() else {
            return;
        };
        let parent = win.clone();
        gtk::FileDialog::builder().initial_name(file).build().save(
            Some(&win),
            gio::Cancellable::NONE,
            move |r| {
                if let Ok(f) = r
                    && let Some(path) = f.path()
                {
                    let result = if old.kind == "Imagen" {
                        std::fs::write(path, glib::base64_decode(&old.png))
                    } else {
                        std::fs::write(path, old.source.as_bytes())
                    };
                    if let Err(e) = result {
                        error(&parent, &e.to_string())
                    }
                }
            },
        );
    });
}
