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
