use super::*;
use std::collections::HashMap;

type Position = (i32, blocks::History);
pub struct Tabs {
    pub bar: Row,
    strip: Row,
    ids: RefCell<Vec<usize>>,
    loaded: Cell<Option<usize>>,
    positions: RefCell<HashMap<usize, Position>>,
}
impl Tabs {
    pub fn new() -> Self {
        let strip = Row::new(Horizontal, 4);
        let pane = ScrolledWindow::builder()
            .child(&strip)
            .hexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let bar = Row::new(Horizontal, 4);
        bar.add_css_class("tab-strip");
        bar.append(&pane);
        Self {
            bar,
            strip,
            ids: Default::default(),
            loaded: Default::default(),
            positions: Default::default(),
        }
    }
    pub fn clear(&self, u: &Ui) {
        self.ids.borrow_mut().clear();
        self.positions.borrow_mut().clear();
        self.loaded.set(None);
        u.history.take();
    }
    pub fn enter(&self, u: &Ui) -> Option<Position> {
        let lib = u.lib.borrow();
        let id = lib.current;
        let old = self.loaded.replace(Some(id));
        let history = u.history.take();
        let mut ids = self.ids.borrow_mut();
        let mut positions = self.positions.borrow_mut();
        if let Some(prev) = old
            && ids.contains(&prev)
        {
            positions.insert(prev, (u.view.buffer().cursor_position(), history));
        }
        if !ids.contains(&id) {
            ids.push(id);
        }
        positions.remove(&id)
    }
    fn visible(&self, l: &Library) -> Vec<usize> {
        self.ids
            .borrow()
            .iter()
            .copied()
            .filter(|&i| l.pages[i].space == l.active)
            .collect()
    }
}

impl Ui {
    pub fn refresh_tabs(self: &Rc<Self>) {
        let lib = self.lib.borrow();
        let tabs = &self.tabs;
        let editing = self.paper.is_visible();
        tabs.ids
            .borrow_mut()
            .retain(|&id| !lib.pages[id].trash || (editing && id == lib.current));
        tabs.positions
            .borrow_mut()
            .retain(|id, _| tabs.ids.borrow().contains(id));
        let ids = tabs.visible(&lib);
        tabs.bar.set_visible(!ids.is_empty());
        while let Some(w) = tabs.strip.first_child() {
            tabs.strip.remove(&w);
        }
        for id in ids {
            let p = &lib.pages[id];
            let group = Row::new(Horizontal, 0);
            group.add_css_class("note-tab");
            group.set_hexpand(false);
            let title = item(
                if p.card {
                    "view-grid-symbolic"
                } else {
                    "text-x-generic-symbolic"
                },
                p.name(),
            );
            title.set_tooltip_text(Some(p.name()));
            bind(&title, self, move |u| u.open(id));
            group.append(&title);
            let close = icon("window-close-symbolic", "Cerrar pestaña");
            bind(&close, self, move |u| u.close_tab(id));
            group.append(&close);
            tabs.strip.append(&group);
            if editing && id == lib.current {
                group.add_css_class("selected-tab");
                group.add_tick_callback(|w, _| {
                    if let Some(strip) = w.parent()
                        && let Some(rect) = w.compute_bounds(&strip)
                        && let Some(pane) = strip
                            .ancestor(ScrolledWindow::static_type())
                            .and_downcast::<ScrolledWindow>()
                    {
                        pane.hadjustment()
                            .clamp_page(rect.x() as f64, (rect.x() + rect.width()) as f64);
                    }
                    glib::ControlFlow::Break
                });
            }
        }
    }
    fn close_tab(self: &Rc<Self>, id: usize) {
        if !self.save() {
            return;
        }
        let ids = self.tabs.visible(&self.lib.borrow());
        let Some(at) = ids.iter().position(|&i| i == id) else {
            return;
        };
        self.tabs.ids.borrow_mut().retain(|&i| i != id);
        self.tabs.positions.borrow_mut().remove(&id);
        if self.paper.is_visible() && self.lib.borrow().current == id {
            if let Some(&next) = ids
                .get(at + 1)
                .or_else(|| at.checked_sub(1).and_then(|i| ids.get(i)))
            {
                self.open(next);
            } else {
                self.browse();
            }
        } else {
            self.refresh_tabs();
        }
    }
    pub fn close_current(self: &Rc<Self>) {
        let id = self.lib.borrow().current;
        if self.paper.is_visible() {
            self.close_tab(id)
        }
    }
    pub fn cycle_tab(self: &Rc<Self>, step: isize) {
        let ids = self.tabs.visible(&self.lib.borrow());
        if ids.is_empty() {
            return;
        }
        let current = self.lib.borrow().current;
        let next = if self.paper.is_visible() {
            let at = ids.iter().position(|&id| id == current).unwrap_or(0);
            (at as isize + step).rem_euclid(ids.len() as isize) as usize
        } else {
            0
        };
        self.open(ids[next]);
        let view = self.view.clone();
        glib::idle_add_local_once(move || {
            view.grab_focus();
        });
    }
    pub fn backlinks(self: &Rc<Self>, lib: &Library) {
        let mut first = true;
        for (i, p) in lib.pages.iter().enumerate() {
            if i == lib.current || p.trash || p.space != lib.active {
                continue;
            }
            if p.styles
                .iter()
                .any(|(tag, _, _)| target(tag) == Some(lib.current))
                || p.blocks
                    .iter()
                    .any(|(_, b)| matches!(b,blocks::Block::Link(id,_) if *id==lib.current))
            {
                if first {
                    self.outline.append(&label("Enlaces entrantes", "section"));
                    first = false;
                }
                let btn = item("insert-link-symbolic", p.name());
                btn.set_tooltip_text(Some(p.name()));
                bind(&btn, self, move |u| u.open(i));
                self.outline.append(&btn);
            }
        }
    }
}
pub fn target(tag: &str) -> Option<usize> {
    tag.strip_prefix("page:")?.parse().ok()
}

fn fold(s: &str) -> String {
    s.to_lowercase()
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u")
        .replace('ü', "u")
}
struct ResultRow {
    id: usize,
    title: String,
    location: String,
    body: String,
    modified: i64,
}
fn entries(lib: &Library, link: bool) -> Vec<ResultRow> {
    lib.pages
        .iter()
        .enumerate()
        .filter(|(i, p)| p.space == lib.active && !p.trash && (!link || *i != lib.current))
        .map(|(i, p)| {
            let mut location = if p.folder.is_empty() {
                lib.spaces[lib.active].clone()
            } else {
                p.folder.clone()
            };
            if let Some(j) = lib.visible_parent(i) {
                location += &format!("  /  {}", lib.pages[j].name());
            }
            let mut body = fold(&p.text);
            for (_, block) in &p.blocks {
                if !matches!(block, blocks::Block::Media(_)) {
                    body.push(' ');
                    body += &fold(&block.plain());
                }
            }
            ResultRow {
                id: i,
                title: p.name().into(),
                location,
                body,
                modified: p.modified,
            }
        })
        .collect()
}
fn matches<'a>(entries: &'a [ResultRow], query: &str) -> Vec<&'a ResultRow> {
    let q = fold(query.trim());
    let mut found = Vec::new();
    for r in entries {
        let title = fold(&r.title);
        let score = if q.is_empty() || title == q {
            0
        } else if title.starts_with(&q) {
            1
        } else if title.contains(&q) {
            2
        } else if fold(&r.location).contains(&q) {
            3
        } else if r.body.contains(&q) {
            4
        } else {
            continue;
        };
        found.push((score, std::cmp::Reverse(r.modified), r));
    }
    found.sort_by_key(|x| (x.0, x.1));
    found.into_iter().map(|x| x.2).collect()
}

fn insert(u: &Rc<Ui>, id: usize, end: i32) {
    let b = u.view.buffer();
    if end < 2 || end > b.char_count() {
        return;
    }
    let mut a = b.iter_at_offset(end - 2);
    let mut z = b.iter_at_offset(end);
    if b.slice(&a, &z, true) != "[[" {
        return;
    }
    let text = u.lib.borrow().pages[id].name().to_string();
    let tag = format!("page:{id}");
    editor::ensure(&b, &tag);
    b.delete(&mut a, &mut z);
    u.checkpoint(true);
    b.insert_with_tags_by_name(&mut a, &text, &[&tag]);
    b.place_cursor(&a);
    u.view.grab_focus();
}
