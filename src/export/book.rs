use super::*;
use lopdf::{Bookmark, Document, Object, ObjectId, dictionary};

pub(super) struct Chapter {
    pub page: Page,
    parent: Option<usize>,
    depth: usize,
}

// Use the same visible tree as the editor. Parent indices below refer to
// the snapshot, not the original library slots.
pub(super) fn branch(lib: &Library, recursive: bool) -> Vec<Chapter> {
    let mut children = vec![vec![]; lib.pages.len()];
    if recursive {
        for i in lib.current + 1..lib.pages.len() {
            if let Some(parent) = lib.visible_parent(i) {
                children[parent].push(i)
            }
        }
    }
    let mut result = Vec::new();
    let mut pending = vec![(lib.current, None, 0)];
    while let Some((id, parent, depth)) = pending.pop() {
        let index = result.len();
        result.push(Chapter {
            page: lib.pages[id].clone(),
            parent,
            depth,
        });
        pending.extend(
            children[id]
                .iter()
                .rev()
                .map(|&child| (child, Some(index), depth + 1)),
        );
    }
    result
}

// Padding percentages resolve against the printable width, independent
// of WebKit's print scale. A4 minus two 18 mm side margins is 174 mm.
const ROWS: usize = 20;
const TOP: i32 = 17;
const HEIGHT: i32 = 6;
const MARGIN: i32 = 17;

fn contents(chapters: &[Chapter], starts: &[usize]) -> String {
    use glib::markup_escape_text as esc;
    let title = esc(chapters[0].page.name());
    let mut s = format!(
        r#"<!doctype html><html lang='es'><meta charset='utf-8'><title>{title}</title>{PRINT}
    <style>
    section+section{{page-break-before:always;break-before:page}}
    header{{position:relative;padding-top:{TOP}%}}
    header aside,.line{{position:absolute;inset:0}}
    header div,.name{{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}
    header div{{font-size:10pt;color:#625c76}}
    h2{{margin:1mm 0;font-size:23pt}}
    .row{{position:relative;padding-top:{HEIGHT}%}}
    .line{{display:flex;align-items:center;border-bottom:1px solid #e7e4f0}}
    .name{{flex:1}}
    b{{color:#6744bd;font-size:10pt;padding-left:4mm}}
    </style>"#
    );
    for (chunk, items) in chapters.chunks(ROWS).enumerate() {
        s += &format!("<section><header><aside><div>{title}</div><h2>Índice</h2></aside></header>");
        for (j, ch) in items.iter().enumerate() {
            let i = chunk * ROWS + j;
            let indent = ch.depth.min(10) * 5;
            let weight = if ch.depth <= 1 { 600 } else { 400 };
            s += &format!(
                "<div class='row'><div class='line' style='padding-left:{indent}mm'><span class='name' style='font-weight:{weight}'>{}</span><b>{}</b></div></div>",
                esc(ch.page.name()),
                starts[i]
            );
        }
        s += "</section>";
    }
    s + "</html>"
}
