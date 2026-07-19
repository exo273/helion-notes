use super::*;
use std::collections::BTreeMap;

impl Library {
    pub fn touch(&mut self) {
        self.pages[self.current].modified = glib::real_time();
    }
    fn matches(&self, p: &Page, mode: usize, folder: &str, q: &str) -> bool {
        p.space == self.active
            && p.trash == (mode == 2)
            && match mode {
                1 => p.favorite,
                4 => p.text.contains('☐') || p.text.contains('☑'),
                5 => p.folder == folder,
                3 => !p.folder.is_empty(),
                _ => true,
            }
            && (q.is_empty()
                || format!("{} {} {}", p.title, p.text, p.folder)
                    .to_lowercase()
                    .contains(q)
                || p.blocks
                    .iter()
                    .any(|(_, b)| b.plain().to_lowercase().contains(q)))
    }
}
pub fn art(p: &Page) -> gdk::Texture {
    if let Some(ref path) = p.image
        && let Ok(tex) = gdk::Texture::from_filename(path)
    {
        return tex;
    }
    svg(match p.landscape {
        1 => include_bytes!("../bosque.svg"),
        2 => include_bytes!("../dunas.svg"),
        3 => include_bytes!("../noche.svg"),
        _ => include_bytes!("../portada.svg"),
    })
}
fn reset(r: &Row) {
    while let Some(w) = r.first_child() {
        r.remove(&w)
    }
}
fn clipped(text: &str, css: &str) -> Label {
    let l = label(text, css);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l.set_max_width_chars(21);
    l
}
fn card(p: &Page, title: &str, detail: &str, compact: bool) -> Button {
    let inner = Row::new(if compact { Horizontal } else { Vertical }, 0);
    let cover = gtk::Picture::for_paintable(&art(p));
    cover.set_content_fit(gtk::ContentFit::Cover);
    cover.set_size_request(
        if compact { 112 } else { 206 },
        if compact { 76 } else { 112 },
    );
    cover.set_hexpand(!compact);
    let frame = gtk::Overlay::new();
    frame.set_child(Some(&Row::new(Vertical, 0)));
    frame.add_overlay(&cover);
    frame.set_size_request(
        if compact { 112 } else { 206 },
        if compact { 76 } else { 112 },
    );
    frame.set_overflow(gtk::Overflow::Hidden);
    inner.append(&frame);
    let desc = Row::new(Vertical, 6);
    desc.add_css_class("description");
    desc.set_hexpand(true);
    desc.append(&clipped(title, "title-4"));
    desc.append(&clipped(detail, "subdued"));
    if !compact {
        let snippet = p
            .text
            .replace('\u{fffc}', " ")
            .split_whitespace()
            .take(35)
            .collect::<Vec<_>>()
            .join(" ");
        let t = clipped(&snippet, "snippet");
        t.set_wrap(true);
        t.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        t.set_lines(3);
        t.set_height_request(56);
        t.set_yalign(0.);
        desc.append(&t);
    }
    inner.append(&desc);
    let b = Button::builder()
        .child(&inner)
        .css_classes(["book"])
        .tooltip_text(title)
        .build();
    b.set_overflow(gtk::Overflow::Hidden);
    b
}
impl Ui {
    pub fn editing(&self, on: bool) {
        self.home.set_visible(!on);
        self.paper.set_visible(on);
        self.inspector.set_visible(on && !self.hidden.get());
        for w in &self.actions {
            w.set_visible(on)
        }
        self.status.set_visible(on);
    }
    pub fn toggle_tools(&self) {
        if self.paper.is_visible() {
            self.hidden.set(!self.hidden.get());
            self.inspector.set_visible(!self.hidden.get());
        }
    }
    pub fn browse(self: &Rc<Self>) {
        if !self.save() {
            self.status.set_visible(true);
            return;
        }
        self.editing(false);
        self.refresh();
    }
    pub fn open(self: &Rc<Self>, i: usize) {
        if self.save() {
            self.lib.borrow_mut().current = i;
            self.load();
            self.view.grab_focus();
        }
    }
    fn book(self: &Rc<Self>, f: &str) {
        self.mode.set(5);
        *self.filter.borrow_mut() = f.into();
        self.query.set_text("");
        self.browse();
    }
    pub fn spaces(self: &Rc<Self>) {
        let lib = self.lib.borrow();
        let active = &lib.spaces[lib.active];
        let short = if active.chars().count() > 20 {
            format!("{}…", active.chars().take(19).collect::<String>())
        } else {
            active.clone()
        };
        self.space.set_label(&short);
        self.space.set_tooltip_text(Some(active));
        for (chooser, moving) in [(&self.space, false), (&self.move_to, true)] {
            let pop = gtk::Popover::new();
            let menu = Row::new(Vertical, 3);
            for (i, s) in lib.spaces.iter().enumerate() {
                let b = item(
                    if i == lib.active {
                        "object-select-symbolic"
                    } else {
                        "folder-symbolic"
                    },
                    s,
                );
                b.set_tooltip_text(Some(s));
                b.set_sensitive(!moving || i != lib.active);
                menu.append(&b);
                let popup = pop.downgrade();
                bind(&b, self, move |u| {
                    if let Some(pop) = popup.upgrade() {
                        pop.popdown()
                    }
                    if !u.save() {
                        return;
                    }
                    if moving {
                        u.change(|p| {
                            p.space = i;
                            p.parent = None;
                            p.pinned_cover = false;
                        });
                        if !u.save() {
                            return;
                        }
                    }
                    u.switch(i);
                });
            }
            let pane = scroll(&menu);
            pane.set_vexpand(false);
            pane.set_width_request(238);
            pane.set_propagate_natural_width(true);
            pane.set_max_content_width(330);
            pop.add_css_class("spaces-menu");
            pane.set_max_content_height(360);
            pane.set_propagate_natural_height(true);
            pop.set_child(Some(&pane));
            chooser.set_popover(Some(&pop))
        }
    }
    fn switch(self: &Rc<Self>, i: usize) {
        self.lib.borrow_mut().active = i;
        self.query.set_text("");
        self.mode.set(0);
        self.spaces();
        self.browse();
        if !self.persist() {
            self.status.set_visible(true)
        }
    }
}
