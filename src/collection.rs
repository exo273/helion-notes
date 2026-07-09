use super::*;
use blocks::{Block, Data};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub name: String,
    pub note: String,
    pub status: usize,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub mode: usize,
    pub title: String,
    pub records: Vec<Record>,
}
const STATES: [&str; 3] = ["Pendiente", "En curso", "Listo"];
impl Default for Collection {
    fn default() -> Self {
        Self {
            mode: 0,
            title: "Colección".into(),
            records: vec![Record::default()],
        }
    }
}
impl Collection {
    pub fn rows(&self) -> table::Cells {
        let mut rows = vec![vec!["Título".into(), "Detalle".into(), "Estado".into()]];
        rows.extend(self.records.iter().map(|x| {
            vec![
                x.name.as_str().into(),
                x.note.as_str().into(),
                STATES[x.status.min(2)].into(),
            ]
        }));
        rows
    }
}
struct Board {
    data: Data,
    body: Row,
    token: String,
}
impl Board {
    fn change(&self, u: &Ui, force: bool, f: impl FnOnce(&mut Collection)) {
        u.checkpoint(force);
        if let Block::Collection(c) = &mut *self.data.borrow_mut() {
            f(c);
            u.dirty.set(true)
        }
    }
    fn entry(self: &Rc<Self>, u: &Rc<Ui>, i: usize, k: usize, s: &str) -> Entry {
        let e = Entry::builder()
            .text(s)
            .placeholder_text(["Título", "Detalle", "Colección"][k])
            .width_chars(5)
            .hexpand(true)
            .has_frame(false)
            .build();
        if k != 1 {
            e.add_css_class("heading")
        }
        let (weak, ui) = (Rc::downgrade(self), Rc::downgrade(u));
        e.connect_changed(move |e| {
            if let (Some(b), Some(u)) = (weak.upgrade(), ui.upgrade()) {
                b.change(&u, false, |c| {
                    let val = e.text().to_string();
                    if k == 2 {
                        c.title = val
                    } else if let Some(r) = c.records.get_mut(i) {
                        if k == 0 { r.name = val } else { r.note = val }
                    }
                });
            }
        });
        e
    }
}
