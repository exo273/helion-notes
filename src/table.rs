use super::*;
use blocks::{Block, Data};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Value {
    Plain(String),
    Styled {
        raw: String,
        number: u8,
        align: u8,
        bold: bool,
    },
}
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::Plain(s.into())
    }
}
impl std::ops::Deref for Value {
    type Target = str;
    fn deref(&self) -> &str {
        match self {
            Self::Plain(s) | Self::Styled { raw: s, .. } => s,
        }
    }
}
impl Value {
    fn set(&mut self, s: String) {
        match self {
            Self::Plain(x) | Self::Styled { raw: x, .. } => *x = s,
        }
    }
    fn style(&mut self, k: &str) {
        if let Self::Plain(x) = self {
            *self = Self::Styled {
                raw: x.clone(),
                number: 0,
                align: 0,
                bold: false,
            }
        }
        if let Self::Styled {
            number,
            align,
            bold,
            ..
        } = self
        {
            match k {
                "num" => *number = 1,
                "pct" => *number = 2,
                "plain" => *number = 0,
                "al" => *align = 0,
                "ac" => *align = 1,
                "ar" => *align = 2,
                "bold" => *bold = !*bold,
                _ => {}
            }
        }
    }
    pub fn display(&self) -> String {
        if let Self::Styled { number, .. } = self
            && let Ok(v) = self.trim().replace(',', ".").parse::<f64>()
            && v.is_finite()
        {
            match number {
                1 => return format!("{v:.2}"),
                2 => return format!("{:.2} %", v * 100.),
                _ => {}
            }
        }
        self.to_string()
    }
    pub fn css(&self) -> String {
        if let Self::Styled { align, bold, .. } = self {
            format!(
                "text-align:{};font-weight:{}",
                ["left", "center", "right"][(*align as usize).min(2)],
                if *bold { "bold" } else { "inherit" }
            )
        } else {
            String::new()
        }
    }
}
pub type Cells = Vec<Vec<Value>>;
fn paste_rows(rows: &mut Cells, r: usize, c: usize, add: Cells) -> bool {
    let width = rows[0].len().max(c + add[0].len());
    let height = rows.len().max(r + add.len());
    if width > 24 || height > 200 {
        return false;
    }
    rows.resize(height, vec![]);
    for row in rows.iter_mut() {
        row.resize(width, "".into())
    }
    for (i, row) in add.into_iter().enumerate() {
        for (j, v) in row.into_iter().enumerate() {
            rows[r + i][c + j].set(v.to_string())
        }
    }
    true
}
pub fn parse(s: &str) -> Option<Cells> {
    let mut rows: Cells = s
        .trim_end_matches(['\r', '\n'])
        .lines()
        .map(|r| r.split('\t').map(Value::from).collect())
        .collect();
    let cols = rows.iter().map(Vec::len).max()?;
    if rows.len() > 200 || cols > 24 {
        return None;
    }
    for r in &mut rows {
        r.resize(cols, Value::from(""))
    }
    Some(rows)
}
fn sort(rows: &mut Cells, c: usize, desc: bool) {
    let number = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok();
    let numeric = rows[1..]
        .iter()
        .all(|r| r[c].is_empty() || number(&r[c]).is_some());
    rows[1..].sort_by(|a, b| {
        let (a, b) = (&a[c], &b[c]);
        if a.is_empty() || b.is_empty() {
            return a.is_empty().cmp(&b.is_empty());
        }
        let cmp = if numeric {
            number(a).unwrap().total_cmp(&number(b).unwrap())
        } else {
            a.to_lowercase().cmp(&b.to_lowercase())
        };
        if desc { cmp.reverse() } else { cmp }
    });
}
pub struct Table {
    data: Data,
    selected: Cell<(usize, usize)>,
    grid: gtk::Grid,
    pane: ScrolledWindow,
    loc: Label,
}
impl Table {
    fn select(&self, r: usize, c: usize) {
        self.selected.set((r, c));
        self.loc
            .set_text(&format!("{}{}", (b'A' + c as u8) as char, r + 1));
    }
}
