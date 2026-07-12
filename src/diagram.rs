use super::*;
use blocks::{Block, Data};
use std::{
    collections::BTreeMap,
    io::Write,
    process::{Command, Stdio},
};
pub const FLOW: &str = "LR\nIdea -> Borrador -> Revisión -> Publicación";
const TREE: &str = "TB\nProyecto -> Diseño -> Prototipo\nProyecto -> Desarrollo -> Pruebas\nProyecto -> Lanzamiento";
const CYCLE: &str = "LR\nPlanificar -> Hacer -> Medir -> Mejorar -> Planificar";
const DECISION: &str =
    "TB\nBorrador -> ¿Listo?\n¿Listo? -> Publicar\n¿Listo? -> Corregir -> Borrador";
fn graph(s: &str) -> Result<String, String> {
    if s.len() > 6000 {
        return Err("El diagrama supera los 6000 bytes".into());
    }
    let mut lines = s
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .peekable();
    let dir = match lines.peek() {
        Some(&"TB") | Some(&"TD") => {
            lines.next();
            "TB"
        }
        Some(&"LR") => {
            lines.next();
            "LR"
        }
        _ => "LR",
    };
    let mut out = format!(
        r##"digraph G {{
graph [bgcolor="transparent", rankdir={dir}, pad=0.12, nodesep=0.32, ranksep=0.46, size="10,6", fontname="Sans"];
node [fontname="Sans",fontsize=13,shape=box,style="rounded,filled",fontcolor="#25213c",margin="0.18,0.12",penwidth=1.4];
edge [color="#9486be",penwidth=1.8,arrowsize=0.75];
"##
    );
    let mut nodes = BTreeMap::new();
    let mut count = 0;
    for (i, line) in lines.enumerate() {
        let line = line.replace("-->", "->").replace('→', "->");
        let mut prev = None;
        for name in line.split("->").map(str::trim) {
            if name.is_empty() || name.chars().count() > 70 {
                return Err(format!("Revisa los nombres en la conexión {}", i + 1));
            }
            let n = nodes.len();
            let id = *nodes.entry(name.to_string()).or_insert(n);
            if id == n {
                let (border, fill) = [
                    ("#a48ae6", "#eee6ff"),
                    ("#76aedc", "#e1f1ff"),
                    ("#e6a254", "#ffefd6"),
                    ("#5ab396", "#d9f5eb"),
                    ("#e589a8", "#ffe3f0"),
                ][n % 5];
                let shape = if name.ends_with('?') {
                    "diamond"
                } else {
                    "box"
                };
                let text = name.replace('\\', "\\\\").replace('"', "\\\"");
                out += &format!(
                    "n{id} [label=\"{text}\",shape={shape},color=\"{border}\",fillcolor=\"{fill}\"];\n"
                );
            }
            if let Some(p) = prev {
                out += &format!("n{p} -> n{id};\n");
                count += 1;
            }
            prev = Some(id);
        }
    }
    if nodes.len() > 50 || count > 80 {
        return Err("Máximo 50 nodos y 80 conexiones".into());
    }
    if nodes.is_empty() {
        return Err("Escribe una conexión, por ejemplo Idea -> Plan".into());
    }
    Ok(out + "}")
}
pub fn render(s: &str) -> Result<Vec<u8>, String> {
    let src = graph(s)?;
    let mut child = Command::new("/usr/bin/dot")
        .arg("-Tsvg")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Se necesita Graphviz para dibujar")?;
    let ok = child
        .stdin
        .take()
        .unwrap()
        .write_all(src.as_bytes())
        .is_ok();
    let result = child.wait_with_output().map_err(|_| "No se pudo dibujar")?;
    if ok && result.status.success() {
        Ok(result.stdout)
    } else {
        Err("Revisa las conexiones".into())
    }
}
fn preview(r: &Row, s: &str, height: i32) -> bool {
    while let Some(w) = r.first_child() {
        r.remove(&w)
    }
    match render(s).and_then(|b| {
        let stream = gtk::gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(b));
        gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(
            &stream,
            1600,
            950,
            true,
            gtk::gio::Cancellable::NONE,
        )
        .map(|p| gdk::Texture::for_pixbuf(&p))
        .map_err(|e| e.to_string())
    }) {
        Ok(tex) => {
            let pic = gtk::Picture::for_paintable(&tex);
            pic.set_content_fit(gtk::ContentFit::Contain);
            let frame = gtk::Overlay::new();
            frame.set_height_request(
                height
                    .min((tex.height() as f32 / tex.width() as f32 * 540.) as i32 + 20)
                    .max(95),
            );
            frame.add_overlay(&pic);
            r.append(&frame);
            true
        }
        Err(error) => {
            let msg = label(&error, "error");
            msg.set_wrap(true);
            r.append(&msg);
            false
        }
    }
}
fn source(d: &Data) -> String {
    d.borrow().plain()
}
