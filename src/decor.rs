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
