use super::*;
use gtk::TextChildAnchor as Anchor;
use serde::{Deserialize, Serialize};
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub enum Block {
    Table(table::Cells),
    Diagram(String),
    Code(String, String),
    Media(studio::Media),
    Collection(collection::Collection),
    Link(usize, String),
}
impl Block {
    pub fn table() -> Self {
        Self::Table(vec![
            vec!["Concepto".into(), "Detalle".into(), "Estado".into()],
            vec!["".into(); 3],
            vec!["".into(); 3],
        ])
    }
    pub fn plain(&self) -> String {
        match self {
            Self::Table(rows) => rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Self::Diagram(s) | Self::Code(_, s) => s.clone(),
            Self::Media(m) => m.source.to_string(),
            Self::Collection(c) => Self::Table(c.rows()).plain(),
            Self::Link(_, s) => s.clone(),
        }
    }
    pub fn html(&self) -> String {
        use glib::markup_escape_text as esc;
        match self {
            Self::Table(rows) => {
                let mut out = String::from("<table>");
                for (i, r) in rows.iter().enumerate() {
                    let tag = if i == 0 { "th" } else { "td" };
                    out += "<tr>";
                    for cell in r {
                        out += &format!(
                            "<{tag} style='{}'>{}</{tag}>",
                            cell.css(),
                            esc(&cell.display())
                        );
                    }
                    out += "</tr>"
                }
                out + "</table>"
            }
            Self::Code(_, s) => format!("<pre><code>{}</code></pre>", esc(s)),
            Self::Media(m) => m.html(),
            Self::Collection(c) => {
                format!("<h3>{}</h3>{}", esc(&c.title), Self::Table(c.rows()).html())
            }
            Self::Link(_, s) => format!("<strong>{}</strong>", esc(s)),
            Self::Diagram(s) => match diagram::render(s) {
                Ok(svg) => format!(
                    "<img alt='{}' style='max-width:100%' src='data:image/svg+xml;base64,{}'>",
                    esc(s),
                    glib::base64_encode(&svg)
                ),
                Err(_) => format!("<pre>{}</pre>", esc(s)),
            },
        }
    }
}
pub type Data = Rc<RefCell<Block>>;
pub struct Live {
    anchor: Anchor,
    data: Data,
    pub container: Row,
}
#[derive(Default)]
pub struct History {
    past: Vec<(Page, i32)>,
    future: Vec<(Page, i32)>,
    last: i64,
}
impl Ui {
    pub fn capture_body(&self, p: &mut Page) {
        let b = self.view.buffer();
        self.live.borrow_mut().retain(|x| !x.anchor.is_deleted());
        editor::capture(&b, p);
        p.blocks = self
            .live
            .borrow()
            .iter()
            .filter(|x| !x.anchor.is_deleted())
            .map(|x| {
                (
                    b.iter_at_child_anchor(&x.anchor).offset(),
                    x.data.borrow().clone(),
                )
            })
            .collect();
        p.blocks.sort_by_key(|x| x.0);
    }
    fn snapshot(&self) -> (Page, i32) {
        let mut p = Page::default();
        self.capture_body(&mut p);
        (p, self.view.buffer().cursor_position())
    }
    pub fn checkpoint(&self, force: bool) {
        if self.loading.get() {
            return;
        }
        let mut h = self.history.borrow_mut();
        let now = glib::monotonic_time();
        if !force && now - h.last < 600_000 && h.future.is_empty() {
            return;
        }
        h.last = if force { 0 } else { now };
        let s = self.snapshot();
        if h.past.last().is_none_or(|x| x.0 != s.0) {
            h.past.push(s)
        }
        if h.past.len() > 80 {
            h.past.remove(0);
        }
        h.future.clear();
    }
}
