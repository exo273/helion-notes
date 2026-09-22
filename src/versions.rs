use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};

const LIMIT: usize = 30;
const INTERVAL: i64 = 60_000_000;
pub fn identify(l: &mut Library) {
    let mut used = HashSet::new();
    for p in &mut l.pages {
        if !glib::uuid_string_is_valid(&p.local_id) || !used.insert(p.local_id.clone()) {
            p.local_id = glib::uuid_string_random().to_string();
            used.insert(p.local_id.clone());
        }
    }
}
#[derive(Default)]
pub struct State {
    last: RefCell<Option<Page>>,
    checkpoint: Cell<i64>,
}
impl State {
    pub fn reset(&self) {
        self.last.take();
        self.checkpoint.set(0);
    }
    pub fn persist(&self, l: &Library, file: &Path) -> io::Result<()> {
        let p = &l.pages[l.current];
        let now = glib::monotonic_time();
        if let Some(prev) = self.last.borrow().as_ref() {
            if prev.local_id != p.local_id {
                self.checkpoint.set(0);
            } else if prev != p
                && (self.checkpoint.get() == 0
                    || now - self.checkpoint.get() >= INTERVAL
                    || prev.trash != p.trash)
            {
                record(l, file, prev, "Automática")?;
                self.checkpoint.set(now);
            }
        }
        l.save(file)?;
        self.last.replace(Some(p.clone()));
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
struct Revision {
    page: Page,
    reason: String,
    links: HashMap<usize, String>,
}
fn folder(file: &Path, id: &str) -> io::Result<PathBuf> {
    if !glib::uuid_string_is_valid(id) {
        return Err(io::Error::other("Página sin identificar"));
    }
    Ok(file.with_file_name("versiones").join(id))
}
fn files(dir: &Path) -> io::Result<Vec<(i64, PathBuf)>> {
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|s| s == "json")
            && let Some(n) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse::<i64>().ok())
        {
            out.push((n, path));
        }
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.0));
    Ok(out)
}
pub fn record(l: &Library, file: &Path, p: &Page, reason: &str) -> io::Result<()> {
    let dir = folder(file, &p.local_id)?;
    let links = p
        .blocks
        .iter()
        .filter_map(|(_, b)| match b {
            blocks::Block::Link(i, _) => Some(*i),
            _ => None,
        })
        .chain(
            p.styles
                .iter()
                .filter_map(|(s, _, _)| navigation::target(s)),
        )
        .filter_map(|id| l.pages.get(id).map(|q| (id, q.local_id.clone())))
        .collect();
    let rev = Revision {
        page: p.clone(),
        reason: reason.into(),
        links,
    };
    let mut stamp = glib::real_time();
    while dir.join(format!("{stamp}.json")).exists() {
        stamp += 1
    }
    model::atomic(
        &dir.join(format!("{stamp}.json")),
        &serde_json::to_vec(&rev)?,
    )?;
    for (_, path) in files(&dir)?.into_iter().skip(LIMIT) {
        fs::remove_file(path)?;
    }
    Ok(())
}
