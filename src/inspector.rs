use super::*;

const FONTS: [&str; 3] = ["normal", "serif", "mono"];
impl Ui {
    pub fn leave_table(&self) {
        if self.panels.visible_child_name().as_deref() == Some("Celda") {
            self.panels.set_visible_child_name("Formato");
        }
    }
    pub fn decorate(&self, p: &Page) {
        self.design.apply(p);
        let choices = FONTS;
        let idx = p.font;
        {
            for (i, c) in choices.iter().enumerate() {
                if i == idx {
                    self.paper.add_css_class(c)
                } else {
                    self.paper.remove_css_class(c)
                }
            }
        }
        self.clamp.set_maximum_size(if p.wide { 1800 } else { 848 });
        let updated = if p.modified == 0 {
            "Sin fecha".to_owned()
        } else {
            glib::DateTime::from_unix_local(p.modified / 1_000_000)
                .unwrap()
                .format("%d/%m/%Y · %H:%M")
                .unwrap()
                .to_string()
        };
        self.stats.set_text(&format!(
            "{} palabras   ·   {} caracteres\n{} tareas abiertas   ·   {} completas\n\nÚltimo cambio\n{}",
            p.text.split_whitespace().count(),
            p.text.chars().count(),
            p.text.matches('☐').count(),
            p.text.matches('☑').count(),
            updated
        ));
    }
}
fn strip(parent: &Row) -> Row {
    let r = Row::new(Horizontal, 4);
    r.set_homogeneous(true);
    parent.append(&r);
    r
}
fn tool(row: &Row, text: &str, hint: &str) -> Button {
    let b = Button::builder()
        .tooltip_text(hint)
        .focus_on_click(false)
        .css_classes(["tool"])
        .build();
    let l = Label::new(None);
    l.set_markup(text);
    b.set_child(Some(&l));
    row.append(&b);
    b
}
fn group(parent: &Row, name: &str) {
    parent.append(&label(name, "section"));
}
fn action(parent: &Row, sym: &str, title: &str) -> Button {
    let btn = item(sym, title);
    btn.add_css_class("insert");
    parent.append(&btn);
    btn
}
fn tools(parent: &Row, u: &Rc<Ui>, keys: Vec<(&str, &'static str, &str)>) {
    let line = strip(parent);
    for (text, key, hint) in keys {
        let icon = text.ends_with("symbolic");
        let b = tool(&line, if icon { "" } else { text }, hint);
        if icon {
            b.set_icon_name(text)
        }
        bind(&b, u, move |u| u.format(key));
    }
}
