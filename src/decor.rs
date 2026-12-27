use super::*;
use gtk::{TextBuffer, TextIter, TextTag, graphene::Rect, gsk::RoundedRect};

pub const KINDS: [(&str, &str, &str, &str); 4] = [
    ("focus", "Enfoque", "▏", "#a783f7"),
    ("fill", "Bloque", "▰", "#4f9cf8"),
    ("frame", "Marco", "▢", "#22b48f"),
    ("line", "Línea", "━", "#ea9949"),
];

pub fn parse(key: &str) -> Option<(&str, &str)> {
    let (kind, c) = key.strip_prefix("deco:")?.split_once(':')?;
    (KINDS.iter().any(|k| k.0 == kind)
        && c.len() == 7
        && c.starts_with('#')
        && c[1..].bytes().all(|v| v.is_ascii_hexdigit()))
    .then_some((kind, c))
}
pub fn ensure(b: &TextBuffer, key: &str) -> bool {
    if parse(key).is_none() {
        return false;
    }
    if b.tag_table().lookup(key).is_none() {
        let tag = TextTag::builder()
            .name(key)
            .left_margin(16)
            .right_margin(12)
            .pixels_above_lines(10)
            .pixels_below_lines(11)
            .build();
        b.tag_table().add(&tag);
    }
    true
}
fn at(start: &TextIter) -> Option<String> {
    let mut it = *start;
    loop {
        for t in it.tags() {
            if let Some(n) = t.name()
                && parse(&n).is_some()
            {
                return Some(n.to_string());
            }
        }
        if !it.forward_to_tag_toggle(None::<&TextTag>) || it.line() != start.line() {
            return None;
        }
    }
}
pub fn apply(b: &TextBuffer, key: &str) {
    let (mut a, mut z) = editor::line(b);
    let clear = key == "deco:none";
    if !clear && !ensure(b, key) {
        return;
    }
    if a == z && !clear {
        let start = a.offset();
        b.insert(&mut z, "Texto");
        a = b.iter_at_offset(start);
        b.select_range(&z, &a)
    }
    let mut old = vec![];
    b.tag_table().foreach(|tag| {
        if tag.name().is_some_and(|n| parse(&n).is_some()) {
            old.push(tag.clone())
        }
    });
    for t in old {
        b.remove_tag(&t, &a, &z)
    }
    if clear {
        return;
    }
    while a < z {
        let mut end = a;
        if !end.ends_line() {
            end.forward_to_line_end();
        }
        if a < end && !b.slice(&a, &end, true).contains('\u{fffc}') {
            b.apply_tag_by_name(key, &a, &end)
        }
        if !a.forward_line() {
            break;
        }
    }
}
pub fn css(key: &str) -> Option<String> {
    let (kind, c) = parse(key)?;
    let rule = match kind {
        "focus" => format!("border-left:4px solid {c}"),
        "fill" => format!("background:{c}29;border-radius:9px"),
        "frame" => format!("border:2px solid {c};border-radius:9px"),
        _ => format!("border-bottom:2px solid {c}"),
    };
    Some(format!(
        "display:block;padding:9px 14px;margin:3px 0;{rule}"
    ))
}
mod imp {
    use super::*;
    use gtk::subclass::prelude::*;
    #[derive(Default)]
    pub struct PaperText;
    #[glib::object_subclass]
    impl ObjectSubclass for PaperText {
        const NAME: &'static str = "NivaPaperText";
        type Type = super::PaperText;
        type ParentType = TextView;
    }
    impl ObjectImpl for PaperText {}
    impl WidgetImpl for PaperText {}
    impl TextViewImpl for PaperText {
        fn snapshot_layer(&self, layer: gtk::TextViewLayer, snapshot: gtk::Snapshot) {
            if layer == gtk::TextViewLayer::BelowText {
                let v = self.obj();
                let width = v.width() as f32;
                let mut it = v.buffer().start_iter();
                while !it.is_end() {
                    if let Some(key) = it
                        .tags()
                        .iter()
                        .filter_map(|t| t.name())
                        .find(|n| parse(n).is_some())
                        && let Some((kind, c)) = parse(&key)
                    {
                        let (y, h) = v.line_yrange(&it);
                        if h > 6 && width > 8. {
                            let y = y as f32 + 2.;
                            let h = h as f32 - 5.;
                            let mut color = gdk::RGBA::parse(c).unwrap();
                            let rect = Rect::new(1., y, width - 2., h);
                            let frame = RoundedRect::from_rect(rect, 9.);
                            match kind {
                                "focus" => {
                                    let r = Rect::new(2., y, 4., h);
                                    snapshot.push_rounded_clip(&RoundedRect::from_rect(r, 2.));
                                    snapshot.append_color(&color, &r);
                                    snapshot.pop()
                                }
                                "fill" => {
                                    color.set_alpha(0.16);
                                    snapshot.push_rounded_clip(&frame);
                                    snapshot.append_color(&color, &rect);
                                    snapshot.pop()
                                }
                                "frame" => snapshot.append_border(&frame, &[1.6; 4], &[color; 4]),
                                _ => snapshot.append_color(
                                    &color,
                                    &Rect::new(1., y + h - 2., width - 2., 2.),
                                ),
                            }
                        }
                        if !it.forward_line() {
                            break;
                        }
                    } else if !it.forward_to_tag_toggle(None::<&TextTag>) {
                        break;
                    }
                }
            }
            self.parent_snapshot_layer(layer, snapshot)
        }
    }
}
glib::wrapper! {
 pub struct PaperText(ObjectSubclass<imp::PaperText>) @extends TextView, gtk::Widget, @implements gtk::Accessible,gtk::Buildable,gtk::ConstraintTarget,gtk::Scrollable;
}

pub fn panel(u: &Rc<Ui>, parent: &Row) {
    let head = Row::new(Horizontal, 4);
    let title = label("Decoraciones", "section");
    title.set_hexpand(true);
    head.append(&title);
    let clear = icon("edit-clear-symbolic", "Quitar decoración de los párrafos");
    bind(&clear, u, |u| u.format("deco:none"));
    head.append(&clear);
    parent.append(&head);
    let mut row = Row::new(Horizontal, 6);
    for (i, (key, name, symbol, initial)) in KINDS.into_iter().enumerate() {
        if i % 2 == 0 {
            row = Row::new(Horizontal, 6);
            row.set_homogeneous(true);
            parent.append(&row)
        }
        let group = Row::new(Horizontal, 1);
        group.add_css_class("linked");
        row.append(&group);
        let button = Button::builder()
            .label(name)
            .focus_on_click(false)
            .hexpand(true)
            .css_classes(["decoration"])
            .build();
        button.set_widget_name(&format!("deco-{key}"));
        let paint = Button::builder()
            .focus_on_click(false)
            .tooltip_text(format!("Elegir color de {name}"))
            .css_classes(["deco-color"])
            .build();
        let chip = Label::new(None);
        paint.set_child(Some(&chip));
        group.append(&button);
        group.append(&paint);
        let update = move |c: &str| {
            chip.set_markup(&format!(
                "<span foreground='{c}' weight='bold' size='large'>{symbol}</span>"
            ))
        };
        update(initial);
        let color = Rc::new(RefCell::new(initial.to_owned()));
        let active = color.clone();
        bind(&button, u, move |u| {
            let style = format!("deco:{key}:{}", active.borrow());
            u.format(&style)
        });
        let update = Rc::new(update);
        let change = update.clone();
        let current = color.clone();
        bind(&paint, u, move |u| {
            let Some(win) = u.view.root().and_downcast::<ApplicationWindow>() else {
                return;
            };
            let weak = Rc::downgrade(u);
            let page = u.lib.borrow().current;
            let change = change.clone();
            let current = current.clone();
            let start = gdk::RGBA::parse(&*current.borrow()).unwrap();
            gtk::ColorDialog::builder()
                .title(format!("Color de {name}"))
                .modal(true)
                .with_alpha(false)
                .build()
                .choose_rgba(
                    Some(&win),
                    Some(&start),
                    gio::Cancellable::NONE,
                    move |result| {
                        if let (Some(u), Ok(c)) = (weak.upgrade(), result)
                            && u.lib.borrow().current == page
                        {
                            let byte = |v: f32| (v * 255.).round() as u8;
                            let hex = format!(
                                "#{:02x}{:02x}{:02x}",
                                byte(c.red()),
                                byte(c.green()),
                                byte(c.blue())
                            );
                            change(&hex);
                            current.replace(hex.clone());
                            u.format(&format!("deco:{key}:{hex}"))
                        }
                    },
                )
        });
        let btn = button.downgrade();
        let refresh = move |b: &TextBuffer| {
            let Some(btn) = btn.upgrade() else { return };
            let selection = at(&editor::line(b).0);
            if let Some((k, c)) = selection.as_deref().and_then(parse)
                && k == key
            {
                btn.add_css_class("selected-deco");
                update(c);
                color.replace(c.to_owned());
            } else {
                btn.remove_css_class("selected-deco")
            }
        };
        let refresh = Rc::new(refresh);
        let f = refresh.clone();
        u.view
            .buffer()
            .connect_cursor_position_notify(move |b| f(b));
        for sig in ["apply-tag", "remove-tag"] {
            let f = refresh.clone();
            u.view.buffer().connect_local(sig, true, move |v| {
                if v[1]
                    .get::<TextTag>()
                    .ok()
                    .and_then(|t| t.name())
                    .is_some_and(|s| s.starts_with("deco:"))
                {
                    f(&v[0].get::<TextBuffer>().unwrap());
                }
                None
            });
        }
    }
}
#[test]
fn colors() {
    assert_eq!(parse("deco:fill:#e24900"), Some(("fill", "#e24900")));
    assert!(parse("deco:fill:#ffaa0;").is_none());
    assert!(parse("deco:x:#aaaaaa").is_none());
}
