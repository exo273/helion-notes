use super::*;
impl Library {
    // Page slots are append-only. The loader rejects forward references and cycles.
    pub fn visible_parent(&self, i: usize) -> Option<usize> {
        let p = &self.pages[i];
        p.parent
            .filter(|&j| !p.trash && !self.pages[j].trash && self.pages[j].space == p.space)
    }
    pub fn align_children(&mut self) {
        let root = self.current;
        if let Some(parent) = self.pages[root].parent {
            if self.pages[parent].folder != self.pages[root].folder
                || self.pages[parent].space != self.pages[root].space
            {
                self.pages[root].parent = None;
            }
        }
        let mut branch = vec![false; self.pages.len()];
        branch[root] = true;
        for i in root + 1..self.pages.len() {
            if self.pages[i].parent.is_some_and(|p| branch[p]) {
                branch[i] = true;
                if self.pages[i].space != self.pages[root].space
                    || self.pages[i].folder != self.pages[root].folder
                {
                    self.pages[i].space = self.pages[root].space;
                    self.pages[i].folder = self.pages[root].folder.clone();
                    self.pages[i].pinned_cover = false;
                }
            }
        }
    }
    fn append_child(&mut self, card: bool) {
        let p = &self.pages[self.current];
        let page = Page {
            parent: Some(self.current),
            card,
            space: p.space,
            folder: p.folder.clone(),
            theme: p.theme,
            colors: p.colors.clone(),
            font: p.font,
            wide: p.wide,
            cover: card,
            landscape: self.pages.len() % 4,
            modified: glib::real_time(),
            ..Default::default()
        };
        self.current = self.pages.len();
        self.pages.push(page);
    }
}
fn clear(row: &Row) {
    while let Some(w) = row.first_child() {
        row.remove(&w)
    }
}
fn short(text: &str, css: &str) -> Label {
    let t = label(text, css);
    t.set_ellipsize(gtk::pango::EllipsizeMode::End);
    t.set_hexpand(true);
    t.set_max_width_chars(22);
    t
}
impl Ui {
    pub fn ascend(self: &Rc<Self>) {
        if self.home.property::<bool>("visible") {
            return;
        }
        let parent = {
            let l = self.lib.borrow();
            l.visible_parent(l.current)
        };
        if let Some(i) = parent {
            self.open(i)
        }
    }
    pub fn create_child(self: &Rc<Self>, card: bool) {
        if !self.save() {
            return;
        }
        if self.current().trash {
            self.status.set_text("Restaura la página primero");
            return;
        }
        self.link_child(card, String::new());
    }
    pub fn convert(self: &Rc<Self>, card: bool) {
        if self.current().trash {
            return;
        }
        let b = self.view.buffer();
        let (mut a, mut z) = editor::line(&b);
        let title = b.slice(&a, &z, true).to_string();
        if title.contains(['\u{fffc}', '\n']) {
            self.status.set_text("Selecciona un único párrafo de texto");
            return;
        }
        if !self.save() {
            return;
        }
        self.checkpoint(true);
        b.delete(&mut a, &mut z);
        b.place_cursor(&a);
        self.link_child(card, title)
    }
}
