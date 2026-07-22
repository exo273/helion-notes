use super::*;
use gtk::TextBuffer as Buf;
#[derive(Debug, Clone)]
struct Prefix {
    kind: &'static str,
    indent: usize,
    len: i32,
    done: bool,
}
fn parse(s: &str) -> Option<Prefix> {
    let t = s.trim_start_matches(' ');
    let indent = s.len() - t.len();
    let (kind, n) = if t.starts_with("☐ ") || t.starts_with("☑ ") {
        ("task", 1)
    } else if t.starts_with("• ")
        || t.starts_with("◦ ")
        || t.starts_with("▪ ")
        || t.starts_with("- ")
    {
        ("bullet", 1)
    } else {
        let (num, _) = t.split_once(". ")?;
        if num.is_empty() || num.len() > 8 || !num.bytes().all(|x| x.is_ascii_digit()) {
            return None;
        }
        ("number", num.len() + 1)
    };
    let ws = t.chars().skip(n).take_while(|&x| x == ' ').count();
    Some(Prefix {
        kind,
        indent,
        len: (indent + n + ws) as i32,
        done: t.starts_with('☑'),
    })
}
fn prefix(kind: &str, indent: usize, num: usize, done: bool) -> String {
    let marker = match kind {
        "task" => {
            if done {
                "☑  ".into()
            } else {
                "☐  ".into()
            }
        }
        "number" => format!("{num}. "),
        _ => ["•  ", "◦  ", "▪  "][indent / 2 % 3].into(),
    };
    " ".repeat(indent) + &marker
}
fn read(b: &Buf, i: i32) -> String {
    let a = b.iter_at_line(i).unwrap();
    let mut z = a;
    if !z.ends_line() {
        z.forward_to_line_end();
    }
    b.slice(&a, &z, true).into()
}
fn replace(b: &Buf, i: i32, len: i32, s: &str) {
    let mut a = b.iter_at_line(i).unwrap();
    let mut end = a;
    end.forward_chars(len);
    if len > 0 {
        b.delete(&mut a, &mut end);
    }
    if !s.is_empty() {
        b.insert(&mut a, s);
    }
}
fn normalize(b: &Buf, first: i32, last: i32) {
    let mut i = first.max(0);
    while i > 0 && parse(&read(b, i - 1)).is_some() {
        i -= 1
    }
    let mut levels = std::collections::BTreeMap::<usize, usize>::new();
    while i < b.line_count() {
        let text = read(b, i);
        if let Some(p) = parse(&text) {
            levels.retain(|&k, _| k <= p.indent);
            if p.kind == "number" {
                let num = levels.entry(p.indent).or_default();
                *num += 1;
                let target = prefix("number", p.indent, *num, false);
                if !text.starts_with(&target) {
                    replace(b, i, p.len, &target)
                }
            } else {
                levels.remove(&p.indent);
            }
        } else {
            if i > last {
                break;
            }
            levels.clear();
        }
        i += 1;
    }
}
pub fn format(b: &Buf, key: &str) -> bool {
    let pos = b.iter_at_offset(b.cursor_position());
    let selected = b.selection_bounds().is_some();
    let (a, z) = b.selection_bounds().unwrap_or((pos, pos));
    let first = a.line();
    let last = if z.starts_line() && z.line() > first {
        z.line() - 1
    } else {
        z.line()
    };
    let indent = matches!(key, "indent" | "outdent");
    let lines = (first..=last).map(|n| read(b, n)).collect::<Vec<_>>();
    if indent && lines.iter().all(|s| parse(s).is_none()) {
        return false;
    }
    let remove = lines
        .iter()
        .all(|s| parse(s).is_some_and(|p| p.kind == key));
    b.begin_user_action();
    for (j, text) in lines.iter().enumerate().rev() {
        if text.contains('\u{fffc}') {
            continue;
        }
        let i = first + j as i32;
        let old = parse(text);
        let len = old.as_ref().map_or(0, |o| o.len);
        let d = old.as_ref().map_or(0, |o| o.indent);
        let new = if indent {
            let Some(p) = old else { continue };
            prefix(
                p.kind,
                if key == "indent" {
                    (d + 2).min(24)
                } else {
                    d.saturating_sub(2)
                },
                1,
                p.done,
            )
        } else if remove {
            String::new()
        } else {
            prefix(key, d, 1, old.is_some_and(|o| o.done))
        };
        replace(b, i, len, &new);
    }
    normalize(b, first, last + 1);
    if selected {
        let start = b.iter_at_line(first).unwrap();
        let mut end = b.iter_at_line(last).unwrap();
        if !end.ends_line() {
            end.forward_to_line_end();
        }
        b.select_range(&end, &start);
    }
    b.end_user_action();
    true
}
