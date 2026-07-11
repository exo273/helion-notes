use super::*;
pub fn appearance(mode: u32) {
    adw::StyleManager::default().set_color_scheme(match mode {
        1 => adw::ColorScheme::ForceLight,
        2 => adw::ColorScheme::ForceDark,
        _ => adw::ColorScheme::Default,
    });
}
const NAMES: [&str; 8] = [
    "Sistema", "Crema", "Noche", "Salvia", "Lavanda", "Cielo", "Grafito", "Coral",
];
// Paper, border, ink, surrounding canvas.
fn palette(i: usize) -> [&'static str; 4] {
    match i {
        1 => ["#fff6e4", "#d3ac76", "#413527", "#e9d9bf"],
        2 => ["#20243b", "#626bab", "#eef0ff", "#121526"],
        3 => ["#e4f2e9", "#84b39c", "#193d34", "#c3d9cf"],
        4 => ["#f7f4ff", "#af98e8", "#342b50", "#dcd5ef"],
        5 => ["#f6fbff", "#7fb1d7", "#1b3754", "#c5ddf0"],
        6 => ["#222224", "#796944", "#f3d693", "#393735"],
        7 => ["#fff3ef", "#e6a7a2", "#632f3a", "#efcbc5"],
        _ if adw::StyleManager::default().is_dark() => ["#242428", "#414147", "#f3f3f5", "#18181b"],
        _ => ["#ffffff", "#dcdce4", "#242429", "#efeff4"],
    }
}
fn colors(p: &Page) -> [String; 4] {
    let base = palette(p.theme);
    std::array::from_fn(|i| {
        p.colors[i]
            .as_ref()
            .and_then(|v| gdk::RGBA::parse(v).ok())
            .map(|c| c.to_string())
            .unwrap_or_else(|| base[i].into())
    })
}
fn provider() -> gtk::CssProvider {
    let css = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 3,
    );
    css
}
pub struct Design {
    page: gtk::CssProvider,
    links: gtk::CssProvider,
    custom: Row,
}
impl Design {
    pub fn new() -> Self {
        Self {
            page: provider(),
            links: provider(),
            custom: Row::new(Vertical, 4),
        }
    }
    pub fn apply(&self, p: &Page) {
        let [bg, edge, ink, canvas] = colors(p);
        let mut css = format!(
            ".canvas,.canvas viewport{{background:{canvas};}} .canvas .paper{{background:{bg};color:{ink};border:2px solid {edge};}} .canvas .entrytitle,.canvas .entrytitle text,.canvas .editor,.canvas .editor text{{background:transparent;color:{ink};caret-color:{ink};}} .canvas .entrytitle{{border-bottom:1px solid alpha({ink},.15);}}"
        );
        for (i, c) in [bg, edge, ink, canvas].iter().enumerate() {
            css += &format!("#sw{i}{{background:{c};}}")
        }
        for (i, _) in NAMES.iter().enumerate() {
            let [bg, edge, ink, _] = palette(i);
            css += &format!("#preset{i}{{background:{bg};color:{ink};border:2px solid {edge};}}");
            if p.theme == i && p.colors.iter().all(Option::is_none) {
                css += &format!("#preset{i}{{box-shadow:0 0 0 2px @accent_color;}}")
            }
        }
        self.page.load_from_string(&css)
    }
    pub fn cards(&self, l: &Library, ids: &[usize]) {
        let mut s = String::new();
        for &i in ids {
            let [bg, edge, ink, _] = colors(&l.pages[i]);
            s += &format!(
                "button#child{i}{{background:{bg};border:1px solid {edge};color:{ink};}} button#child{i}:hover{{border-color:@accent_color;box-shadow:0 2px 6px rgba(0,0,0,.16);}}"
            );
        }
        self.links.load_from_string(&s);
    }
    fn saved(&self, u: &Rc<Ui>) {
        while let Some(w) = self.custom.first_child() {
            self.custom.remove(&w)
        }
        for (i, (name, colors)) in u.lib.borrow().palettes.iter().enumerate() {
            let row = Row::new(Horizontal, 4);
            let b = item("applications-graphics-symbolic", name);
            let del = icon("edit-delete-symbolic", "Quitar estilo guardado");
            let values = colors.clone();
            bind(&b, u, move |u| {
                u.change(|p| p.colors = values.clone().map(Some));
                u.sync()
            });
            bind(&del, u, move |u| {
                if u.save() {
                    u.lib.borrow_mut().palettes.remove(i);
                    u.persist();
                    u.design.saved(u)
                }
            });
            row.append(&b);
            row.append(&del);
            self.custom.append(&row);
        }
    }
}
