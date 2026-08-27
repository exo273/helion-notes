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

fn link(doc: &mut Document, page: ObjectId, rect: [i32; 4], target: ObjectId) -> lopdf::Result<()> {
    let id = doc.add_object(dictionary! {
        "Type"=>"Annot","Subtype"=>"Link",
        "Rect"=>rect.into_iter().map(Object::from).collect::<Vec<_>>(),
        "Border"=>vec![0.into(),0.into(),0.into()],
        "Dest"=>vec![target.into(),"Fit".into()]
    });
    let p = doc.get_dictionary_mut(page)?;
    if !p.has(b"Annots") {
        p.set("Annots", Vec::<Object>::new());
    }
    p.get_mut(b"Annots")?.as_array_mut()?.push(id.into());
    Ok(())
}

fn footer(
    doc: &mut Document,
    page: ObjectId,
    font: ObjectId,
    number: usize,
    total: usize,
    index: Option<ObjectId>,
    parent: Option<ObjectId>,
) -> lopdf::Result<()> {
    let resources = doc.get_or_create_resources(page)?.as_dict_mut()?;
    if !resources.has(b"Font") {
        resources.set("Font", dictionary! {});
    }
    resources
        .get_mut(b"Font")?
        .as_dict_mut()?
        .set("NivaNav", font);
    let mut text = format!(
        "Q q 0.38 0.35 0.47 rg BT /NivaNav 9 Tf 1 0 0 1 495 25 Tm ({number} / {total}) Tj "
    );
    if let Some(target) = index {
        text += r"0.39 0.24 0.73 rg 1 0 0 1 51 25 Tm (Volver al \355ndice) Tj ";
        link(doc, page, [48, 17, 118, 39], target)?;
    }
    if let Some(target) = parent {
        text += r"1 0 0 1 140 25 Tm (P\341gina superior) Tj ";
        link(doc, page, [136, 17, 211, 39], target)?;
    }
    text += "ET Q";
    // Isolate the WebKit transform (top-left origin) from the PDF footer.
    let save = doc.add_object(lopdf::Stream::new(dictionary! {}, b"q\n".to_vec()));
    doc.add_page_contents(page, text.into_bytes())?;
    doc.get_dictionary_mut(page)?
        .get_mut(b"Contents")?
        .as_array_mut()?
        .insert(0, save.into());
    Ok(())
}
