use super::*;
use std::{fs, io, path::Path};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
struct Card {
    origin: String,
    front: String,
    back: String,
    due: i64,
    days: i64,
}
fn now() -> i64 {
    glib::real_time() / 1_000_000
}
impl Card {
    fn grade(&mut self, grade: usize, time: i64) {
        let d = self.days.clamp(0, 365);
        self.days = match grade {
            0 => 0,
            1 => (d + 1) / 2,
            2 => 2 * d.max(1),
            _ => 3 * d + 4,
        }
        .clamp(if grade == 0 { 0 } else { 1 }, 365);
        self.due = time + if grade == 0 { 600 } else { self.days * 86400 };
    }
}
fn read(path: &Path) -> io::Result<Vec<Card>> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e),
    }
}
fn write(path: &Path, cards: &[Card]) -> io::Result<()> {
    model::atomic(path, &serde_json::to_vec(cards)?)
}
fn add(path: &Path, id: &str, text: &str) -> Result<usize, String> {
    if id.is_empty() {
        return Err("Guarda la página primero.".into());
    }
    let mut cards = read(path).map_err(|e| e.to_string())?;
    let start = cards.len();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Some((a, b)) = line
            .split_once('|')
            .map(|(a, b)| (a.trim(), b.trim()))
            .filter(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('|'))
        else {
            return Err(format!("Línea {} · usa pregunta | respuesta", i + 1));
        };
        if !cards
            .iter()
            .any(|c| c.origin == id && c.front == a && c.back == b)
        {
            cards.push(Card {
                origin: id.into(),
                front: a.into(),
                back: b.into(),
                days: 0,
                due: now(),
            });
        }
    }
    if cards.len() == start {
        return Err("Sin fichas nuevas. Revisa si están repetidas.".into());
    }
    write(path, &cards).map_err(|e| e.to_string())?;
    Ok(cards.len() - start)
}
pub fn import(u: &Ui, id: &str, text: &str) -> Result<String, String> {
    add(&u.file.with_file_name("fichas.json"), id, text)
        .map(|n| format!("Fichas nuevas · {n}. Repásalas en Estudiar."))
}
