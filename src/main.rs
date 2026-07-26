mod agents;
mod blocks;
mod cloud;
mod code;
mod collection;
mod design;
mod diagram;
mod editor;
mod inspector;
mod library;
mod lists;
mod mcp;
mod model;
mod providers;
mod quick;
mod studio;
mod table;
mod tree;
use gtk::{
    ApplicationWindow, Box as Row, Button, Entry, Label, Orientation::*, ScrolledWindow, TextView,
    gdk, gio, glib, prelude::*,
};
use model::{Library, Page};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    time::Duration,
};
const ID: &str = "io.local.NivaDocs";
fn label(s: &str, css: &str) -> Label {
    let l = Label::new(Some(s));
    l.set_xalign(0.);
    l.add_css_class(css);
    l
}
fn icon(name: &str, hint: &str) -> Button {
    Button::builder()
        .icon_name(name)
        .tooltip_text(hint)
        .css_classes(["flat"])
        .focus_on_click(false)
        .build()
}
fn item(sym: &str, title: &str) -> Button {
    let row = Row::new(Horizontal, 10);
    row.append(&gtk::Image::from_icon_name(sym));
    let l = Label::new(Some(title));
    l.set_xalign(0.);
    l.set_hexpand(true);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l.set_max_width_chars(17);
    row.append(&l);
    Button::builder()
        .child(&row)
        .css_classes(["flat"])
        .focus_on_click(false)
        .build()
}
fn scroll(w: &impl IsA<gtk::Widget>) -> ScrolledWindow {
    ScrolledWindow::builder()
        .child(w)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build()
}
fn svg(data: &'static [u8]) -> gdk::Texture {
    gdk::Texture::from_bytes(&glib::Bytes::from_static(data)).unwrap()
}
struct Ui {
    panels: gtk::Stack,
    active_table: RefCell<std::rc::Weak<table::Table>>,
    cell_label: Label,
    live: RefCell<Vec<blocks::Live>>,
    history: RefCell<blocks::History>,
    children: Row,
    outline: Row,
    library_pane: ScrolledWindow,
    up: Button,
    design: design::Design,
    home: Row,
    grid: gtk::FlowBox,
    heading: Label,
    blank: Label,
    space: gtk::MenuButton,
    inspector: ScrolledWindow,
    actions: Vec<Button>,
    stats: Label,
    clamp: adw::Clamp,
    move_to: gtk::MenuButton,
    hidden: Cell<bool>,
    lib: RefCell<Library>,
    file: PathBuf,
    title: Entry,
    view: TextView,
    folder: Entry,
    list: Row,
    query: gtk::SearchEntry,
    cover: gtk::Picture,
    crumb: Label,
    status: Label,
    star: Button,
    trash: Button,
    nav: Vec<Button>,
    mode: Cell<usize>,
    dirty: Cell<bool>,
    loading: Cell<bool>,
    paper: ScrolledWindow,
    folder_list: Row,
    filter: RefCell<String>,
}
impl Ui {
    fn current(&self) -> Page {
        let l = self.lib.borrow();
        l.pages[l.current].clone()
    }
    fn change(&self, f: impl FnOnce(&mut Page)) {
        let mut l = self.lib.borrow_mut();
        let i = l.current;
        f(&mut l.pages[i]);
        self.dirty.set(true);
    }
    fn sync(&self) {
        let p = self.current();
        self.star.set_icon_name(if p.favorite {
            "starred-symbolic"
        } else {
            "non-starred-symbolic"
        });
        self.trash.set_icon_name(if p.trash {
            "edit-undo-symbolic"
        } else {
            "user-trash-symbolic"
        });
        self.trash.set_tooltip_text(Some(if p.trash {
            "Restaurar página"
        } else {
            "Mover a la papelera"
        }));
        self.crumb.set_text(&format!(
            "{}   /   {}",
            if p.trash {
                "Papelera"
            } else if p.folder.is_empty() {
                "Documentos"
            } else {
                &p.folder
            },
            p.name()
        ));
        if let Some(j) = self.lib.borrow().visible_parent(self.lib.borrow().current) {
            let parent = self.lib.borrow().pages[j].name().to_owned();
            self.crumb
                .set_text(&format!("{}   /   {}", parent, p.name()));
        }
        self.cover.set_visible(p.cover);
        self.decorate(&p);
    }
    fn save(&self) -> bool {
        if !self.dirty.get() {
            return true;
        }
        self.change(|p| {
            p.title = self.title.text().into();
            if p.folder != self.folder.text().trim() {
                p.pinned_cover = false;
            }
            p.folder = self.folder.text().trim().to_owned();
            self.capture_body(p);
        });
        if !self.loading.get() {
            self.lib.borrow_mut().touch();
            self.lib.borrow_mut().align_children();
        }
        self.sync();
        self.persist()
    }
    fn persist(&self) -> bool {
        match self.lib.borrow().save(&self.file) {
            Ok(()) => {
                self.dirty.set(false);
                self.status.set_text(&format!(
                    "Guardado  ·  {} palabras",
                    self.current().text.split_whitespace().count()
                ));
                true
            }
            Err(e) => {
                self.status.set_text("Error al guardar");
                self.status.set_tooltip_text(Some(&e.to_string()));
                false
            }
        }
    }
    fn load(self: &Rc<Self>) {
        self.leave_table();
        self.loading.set(true);
        let p = self.current();
        self.editing(true);
        self.cover.set_paintable(Some(&library::art(&p)));
        self.title.set_text(&p.title);
        self.folder.set_text(&p.folder);
        let b = self.view.buffer();
        b.set_enable_undo(false);
        self.restore_body(&p);
        self.history.replace(Default::default());
        self.paper.vadjustment().set_value(0.);
        self.loading.set(false);
        self.dirty.set(false);
        self.sync();
        self.persist();
        self.refresh();
    }
    fn create(self: &Rc<Self>) {
        if !self.save() {
            return;
        }
        let mut p = Page {
            space: self.lib.borrow().active,
            cover: true,
            landscape: self.lib.borrow().pages.len() % 4,
            modified: glib::real_time(),
            ..Default::default()
        };
        if self.mode.get() == 5 {
            p.folder = self.filter.borrow().clone()
        } else {
            self.mode.set(0)
        }
        self.query.set_text("");
        {
            let mut lib = self.lib.borrow_mut();
            lib.current = lib.pages.len();
            lib.pages.push(p);
        }
        self.load();
        self.title.grab_focus();
    }
    fn format(&self, k: &str) {
        if self.home.property::<bool>("visible") {
            return;
        }
        self.checkpoint(true);
        editor::format(&self.view.buffer(), k);
        self.dirty.set(true);
        self.view.grab_focus();
    }
}
fn bind(btn: &Button, ui: &Rc<Ui>, f: impl Fn(&Rc<Ui>) + 'static) {
    let weak = Rc::downgrade(ui);
    btn.connect_clicked(move |_| {
        if let Some(u) = weak.upgrade() {
            f(&u)
        }
    });
}
fn examples() -> bool {
    std::env::var("NIVA_EJEMPLOS").as_deref() == Ok("1")
}
