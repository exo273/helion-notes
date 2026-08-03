use super::*;
use blocks::Block;
const ITEMS: &[(&str, &str)] = &[
    ("Título", "h1"),
    ("Subtítulo", "h2"),
    ("Encabezado", "h3"),
    ("Lista con viñetas", "bullet"),
    ("Lista numerada", "number"),
    ("Tarea", "task"),
    ("Tabla simple", "table"),
    ("Colección · Tabla", "grid"),
    ("Galería", "gallery"),
    ("Kanban", "kanban"),
    ("Diagrama Mermaid", "Mermaid"),
    ("Fórmula TeX", "TeX"),
    ("Pizarrón", "Pizarrón"),
    ("Imagen o archivo fuente", "import"),
    ("Bloque de código", "codeblock"),
    ("Página", "page"),
    ("Tarjeta", "card"),
    ("Cita", "quote"),
    ("Separador", "sep"),
    ("Fecha de hoy", "date"),
    ("Insertar /", "literal"),
];
fn clean(s: &str) -> String {
    s.to_lowercase()
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u")
}
pub fn run(u: &Rc<Ui>, k: &str) {
    u.view.grab_focus();
    match k {
        "import" => studio::import(u),
        "table" => u.insert_block(Block::table()),
        "grid" | "gallery" | "kanban" => {
            u.insert_block(Block::Collection(collection::Collection {
                mode: match k {
                    "grid" => 0,
                    "gallery" => 1,
                    _ => 2,
                },
                ..Default::default()
            }))
        }
        "Mermaid" | "TeX" | "Pizarrón" => studio::insert(u, k),
        "codeblock" => u.insert_block(Block::Code("rust".into(), String::new())),
        "page" | "card" => u.create_child(k == "card"),
        "sep" | "literal" | "date" => {
            let b = u.view.buffer();
            b.begin_user_action();
            let text = match k {
                "sep" => "────────────────────\n".to_string(),
                "literal" => "/".to_string(),
                _ => glib::DateTime::now_local()
                    .unwrap()
                    .format("%d/%m/%Y")
                    .unwrap()
                    .to_string(),
            };
            b.insert_at_cursor(&text);
            b.end_user_action();
        }
        _ => u.format(k),
    }
}
fn commands(u: &Rc<Ui>) {
    let b = u.view.buffer();
    let at = b.iter_at_offset(b.cursor_position());
    let r = u.view.iter_location(&at);
    let Some(wrap) = u.view.parent().and_downcast::<gtk::Overlay>() else {
        return;
    };
    let pop = gtk::Frame::builder()
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Start)
        .css_classes(["commands"])
        .build();
    pop.set_margin_start(r.x().min((u.view.width() - 285).max(0)).max(0));
    pop.set_margin_top(if r.y() > 360 {
        r.y() - 339
    } else {
        r.y() + r.height() + 2
    });
    wrap.add_overlay(&pop);
    let col = Row::new(Vertical, 6);
    let input = Entry::builder()
        .placeholder_text("Buscar bloque…")
        .width_chars(25)
        .build();
    col.append(&input);
    let list = Row::new(Vertical, 1);
    let pane = ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(270)
        .build();
    col.append(&pane);
    let mut options = Vec::new();
    for &(name, k) in ITEMS {
        let btn = item(
            match k {
                "page" => "text-x-generic-symbolic",
                "card" | "table" | "grid" | "gallery" | "kanban" => "view-grid-symbolic",
                "task" => "checkbox-checked-symbolic",
                "bullet" | "number" => "view-list-symbolic",
                _ => "list-add-symbolic",
            },
            name,
        );
        let p = pop.downgrade();
        bind(&btn, u, move |u| {
            if let Some(p) = p.upgrade() {
                dismiss(&p)
            }
            run(u, k)
        });
        list.append(&btn);
        options.push((clean(name), btn));
    }
    let empty = label("Sin resultados", "subdued");
    empty.set_visible(false);
    list.append(&empty);
    let opts = options.clone();
    input.connect_changed(move |e| {
        let q = clean(&e.text());
        let mut found = false;
        let prefix = opts.iter().any(|(s, _)| s.starts_with(q.trim()));
        for (s, b) in &opts {
            let on = if prefix {
                s.starts_with(q.trim())
            } else {
                s.contains(q.trim())
            };
            b.set_visible(on);
            if on && !found {
                b.add_css_class("chosen")
            } else {
                b.remove_css_class("chosen")
            }
            found |= on;
        }
        empty.set_visible(!found);
        pane.vadjustment().set_value(0.);
    });
    input.connect_activate(move |_| {
        if let Some((_, b)) = options.iter().find(|(_, b)| b.property::<bool>("visible")) {
            b.emit_clicked()
        }
    });
    pop.set_child(Some(&col));
    let focus = gtk::EventControllerFocus::new();
    let parent = pop.downgrade();
    focus.connect_leave(move |_| {
        if let Some(p) = parent.upgrade() {
            glib::idle_add_local_once(move || dismiss(&p));
        }
    });
    pop.add_controller(focus);
    let esc = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(u);
    esc.connect_key_pressed(move |_, k, _, _| {
        if k == gdk::Key::Escape
            && let Some(u) = weak.upgrade()
        {
            u.view.grab_focus();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    pop.add_controller(esc);
    if let Some(btn) = list.first_child() {
        btn.add_css_class("chosen")
    }
    input.grab_focus();
    #[cfg(debug_assertions)]
    if std::env::var_os("NIVA_DEMO").is_some() {
        input.set_text("ta");
    }
}
fn dismiss(p: &gtk::Frame) {
    if let Some(w) = p.parent().and_downcast::<gtk::Overlay>() {
        w.remove_overlay(p)
    }
}
pub fn wire(u: &Rc<Ui>, wrap: &gtk::Overlay) {
    let bar = Row::new(Horizontal, 2);
    bar.add_css_class("floating");
    bar.set_visible(false);
    bar.set_halign(gtk::Align::Start);
    bar.set_valign(gtk::Align::Start);
    for (text, k, hint) in [
        ("<b>B</b>", "bold", "Negrita"),
        ("<i>I</i>", "italic", "Cursiva"),
        ("<u>U</u>", "underline", "Subrayar"),
        ("<s>S</s>", "strike", "Tachar"),
        ("&lt;/&gt;", "code", "Código"),
        ("●", "hl#ffdf30", "Amarillo"),
        ("●", "hl#4cdab5", "Menta"),
        ("●", "hl#b698ff", "Lavanda"),
        ("×", "reset-mark", "Quitar resaltado"),
    ] {
        let l = Label::new(None);
        l.set_markup(text);
        if let Some(c) = k.strip_prefix("hl") {
            l.set_markup(&format!("<span foreground='{c}' size='large'>●</span>"))
        }
        let b = Button::builder()
            .child(&l)
            .tooltip_text(hint)
            .focus_on_click(false)
            .css_classes(["flat"])
            .build();
        bar.append(&b);
        bind(&b, u, move |u| u.format(k));
    }
    wrap.add_overlay(&bar);
    let weak = Rc::downgrade(u);
    let pending = Rc::new(Cell::new(false));
    let floating = bar.downgrade();
    u.view.buffer().connect_mark_set(move |_, _, m| {
        if !matches!(m.name().as_deref(), Some("insert" | "selection_bound"))
            || pending.replace(true)
        {
            return;
        }
        let weak = weak.clone();
        let pending = pending.clone();
        let w = floating.clone();
        glib::timeout_add_local_once(Duration::from_millis(85), move || {
            pending.set(false);
            let (Some(bar), Some(u)) = (w.upgrade(), weak.upgrade()) else {
                return;
            };
            let b = u.view.buffer();
            let Some((a, z)) = b.selection_bounds() else {
                bar.set_visible(false);
                return;
            };
            if b.slice(&a, &z, true).contains('\u{fffc}') {
                bar.set_visible(false);
                return;
            }
            position(&bar, &u, &a, &z);
        });
    });
    let weak = Rc::downgrade(u);
    let button = bar.downgrade();
    glib::timeout_add_local(Duration::from_millis(240), move || {
        let (Some(u), Some(bar)) = (weak.upgrade(), button.upgrade()) else {
            return glib::ControlFlow::Break;
        };
        if bar.is_visible()
            && let Some((a, z)) = u.view.buffer().selection_bounds()
        {
            position(&bar, &u, &a, &z)
        }
        glib::ControlFlow::Continue
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(u);
    keys.connect_key_pressed(move |_, k, _, m| {
        use gdk::{Key as K, ModifierType as M};
        let Some(u) = weak.upgrade() else {
            return glib::Propagation::Proceed;
        };
        if !u.view.has_focus() {
            return glib::Propagation::Proceed;
        }
        let b = u.view.buffer();
        let at = b.iter_at_offset(b.cursor_position());
        if k == K::Escape && bar.is_visible() {
            bar.set_visible(false)
        } else if (k == K::slash
            && !m.intersects(M::CONTROL_MASK | M::ALT_MASK)
            && at.starts_line()
            && at.ends_line()
            && !b.has_selection())
            || (k == K::space && m.contains(M::CONTROL_MASK))
        {
            commands(&u)
        } else if m.contains(M::ALT_MASK | M::SHIFT_MASK) && matches!(k, K::Up | K::Down) {
            u.shift_line(at.line(), k == K::Down)
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    });
    u.view.add_controller(keys)
}
