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
    pub fn travel(self: &Rc<Self>, redo: bool) {
        let mut h = self.history.borrow_mut();
        let now = self.snapshot();
        let from = if redo { &mut h.future } else { &mut h.past };
        while from.last().is_some_and(|x| x.0 == now.0) {
            from.pop();
        }
        let Some((p, offset)) = from.pop() else {
            return;
        };
        if redo {
            h.past.push(now)
        } else {
            h.future.push(now)
        }
        h.last = 0;
        drop(h);
        self.loading.set(true);
        self.restore_body(&p);
        let b = self.view.buffer();
        b.place_cursor(&b.iter_at_offset(offset.min(b.char_count())));
        self.loading.set(false);
        self.dirty.set(true);
        self.view.grab_focus();
    }
    pub fn restore_body(self: &Rc<Self>, p: &Page) {
        self.live.borrow_mut().clear();
        let b = self.view.buffer();
        b.set_text(&p.text);
        for (at, data) in &p.blocks {
            if *at < 0 || *at >= b.char_count() {
                continue;
            }
            let mut a = b.iter_at_offset(*at);
            if a.char() != '\u{fffc}' || a.child_anchor().is_some() {
                continue;
            }
            let mut z = a;
            z.forward_char();
            b.delete(&mut a, &mut z);
            self.mount(&mut a, data.clone());
        }
        editor::styles(&b, p);
    }
    fn mount(self: &Rc<Self>, at: &mut gtk::TextIter, block: Block) {
        let b = self.view.buffer();
        let anchor = b.create_child_anchor(at);
        let data = Rc::new(RefCell::new(block));
        let outer = Row::new(Vertical, 6);
        outer.add_css_class("embedded");
        let header = Row::new(Horizontal, 4);
        outer.append(&header);
        let body = Row::new(Vertical, 0);
        outer.append(&body);
        let initial = data.borrow().clone();
        let text = label(
            match &initial {
                Block::Collection(_) => "Colección",
                Block::Link(..) => "Subpágina",
                Block::Table(_) => "Tabla",
                Block::Code(..) => "Código",
                Block::Media(m) => &m.kind,
                Block::Diagram(_) => "Diagrama",
            },
            "heading",
        );
        header.append(&text);
        let tools = Row::new(Horizontal, 3);
        tools.set_hexpand(true);
        header.append(&tools);
        for (name, hint, down) in [
            ("go-up-symbolic", "Subir bloque", false),
            ("go-down-symbolic", "Bajar bloque", true),
        ] {
            let btn = icon(name, hint);
            header.append(&btn);
            let a = anchor.clone();
            bind(&btn, self, move |u| {
                if !a.is_deleted() {
                    let line = u.view.buffer().iter_at_child_anchor(&a).line();
                    u.shift_line(line, down)
                }
            });
        }
        let copy = icon("edit-copy-symbolic", "Copiar contenido");
        header.append(&copy);
        let del = icon(
            "edit-delete-symbolic",
            "Eliminar bloque · Ctrl+Z para recuperar",
        );
        header.append(&del);
        let d = data.clone();
        bind(&copy, self, move |u| {
            u.view.clipboard().set_text(&d.borrow().plain())
        });
        let mark = anchor.clone();
        bind(&del, self, move |u| {
            if mark.is_deleted() {
                return;
            }
            u.checkpoint(true);
            let b = u.view.buffer();
            let mut a = b.iter_at_child_anchor(&mark);
            let mut z = a;
            z.forward_char();
            if z.ends_line() {
                z.forward_char();
            }
            b.delete(&mut a, &mut z);
            u.view.grab_focus();
        });
        match &initial {
            Block::Collection(c) => collection::build(self, &tools, &body, &data, c.mode),
            Block::Link(i, old) => {
                let l = self.lib.borrow();
                if let Some(p) = l.pages.get(*i).filter(|p| !p.trash && p.space == l.active) {
                    let btn = self.child_button(*i, p);
                    body.append(&btn);
                    *data.borrow_mut() = Block::Link(*i, p.name().into());
                    text.set_text(if p.card { "Tarjeta" } else { "Página" });
                    copy.set_visible(false);
                } else {
                    body.append(&label(&format!("{old} · Página no disponible"), "subdued"))
                }
                del.set_tooltip_text(Some(
                    "Quitar el enlace. Se conserva la página en el índice.",
                ));
            }
            Block::Table(_) => table::build(self, &tools, &body, &data),
            Block::Diagram(_) => diagram::build(self, &tools, &body, &data),
            Block::Media(m) => studio::build(self, &tools, &body, &data, m),
            Block::Code(k, s) => code::build(self, &tools, &body, &data, k, s),
        }
        outer.set_width_request((self.view.width() - 12).max(300));
        self.view.add_child_at_anchor(&outer, &anchor);
        self.live.borrow_mut().push(Live {
            anchor,
            data,
            container: outer,
        });
    }
}
