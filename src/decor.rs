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
