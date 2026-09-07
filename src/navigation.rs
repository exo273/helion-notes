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
}
