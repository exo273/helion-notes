use crate::model::Page;
use gtk::{TextBuffer, TextIter, TextTag, pango, prelude::*};

pub const COLORS: [(&str, &str); 24] = [
    ("snow", "#ffffff"),
    ("mist", "#d1d5db"),
    ("gray", "#6b7280"),
    ("graphite", "#374151"),
    ("black", "#171717"),
    ("slate", "#8893ab"),
    ("scarlet", "#b91c1c"),
    ("rose", "#db2777"),
    ("peach", "#ffb682"),
    ("indigo", "#7776e8"),
    ("cyan", "#21b8ce"),
    ("red", "#eb555d"),
    ("gold", "#cca029"),
    ("purple", "#a783f7"),
    ("blue", "#4f9cf8"),
    ("green", "#22b48f"),
    ("orange", "#ea9949"),
    ("pink", "#eb6999"),
    ("mint", "#86efac"),
    ("pine", "#15803d"),
    ("ocean", "#0369a1"),
    ("navy", "#1d4ed8"),
    ("violet", "#7c3aed"),
    ("lemon", "#fde047"),
];
pub const MARKS: [&str; 24] = [
    "#ffe097", "#fef08a", "#fed7aa", "#fecaca", "#fbcfe8", "#e9d5ff", "#c7d2fe", "#bfdbfe",
    "#a5f3fc", "#99f6e4", "#bbf7d0", "#d9f99d", "#805915", "#645811", "#884526", "#913342",
    "#88295c", "#713c91", "#443a90", "#204d86", "#145770", "#125750", "#205738", "#40561b",
];
pub fn paint(key: &str) -> Option<(bool, &str)> {
    if key == "highlight" {
        return Some((true, MARKS[0]));
    }
    if let Some((_, c)) = COLORS.iter().find(|(n, _)| *n == key) {
        return Some((false, *c));
    }
    let c = key
        .strip_prefix("bg")
        .or_else(|| key.strip_prefix("hl"))
        .or_else(|| key.strip_prefix("fg"))?;
    (c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|v| v.is_ascii_hexdigit()))
        .then_some((!key.starts_with("fg"), c))
}
pub fn contrast(c: &str) -> &'static str {
    let rgb = u32::from_str_radix(&c[1..], 16).unwrap();
    let channel = |n: u32| {
        let v = ((rgb >> n) & 255) as f64 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    if 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0) > 0.179 {
        "#101014"
    } else {
        "#ffffff"
    }
}
fn ensure(b: &TextBuffer, key: &str) -> bool {
    let table = b.tag_table();
    if table.lookup(key).is_some() {
        return true;
    }
    let Some((bg, c)) = paint(key) else {
        return false;
    };
    let t = TextTag::builder().name(key);
    let tag = if key.starts_with("hl") {
        let mut color = gtk::gdk::RGBA::parse(c).unwrap();
        color.set_alpha(0.4);
        t.background_rgba(&color).build()
    } else if bg {
        t.background(c).foreground(contrast(c)).build()
    } else {
        t.foreground(c).build()
    };
    table.add(&tag);
    // Explicit ink must always override the marker's automatic contrast.
    if bg {
        tag.set_priority(table.lookup("quote").unwrap().priority() + 1)
    }
    true
}
