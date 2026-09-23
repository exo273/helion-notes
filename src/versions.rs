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
fn read(path: &Path, id: &str) -> io::Result<Revision> {
    let rev: Revision = serde_json::from_slice(&fs::read(path)?)?;
    if rev.page.local_id != id {
        return Err(io::Error::other("La versión pertenece a otra página"));
    }
    Ok(rev)
}
fn recovered(l: &Library, rev: Revision, copy: bool) -> io::Result<Library> {
    let mut next = l.clone();
    let current = &l.pages[l.current];
    let mut p = rev.page;
    if p.local_id != current.local_id {
        return Err(io::Error::other("La página cambió"));
    }
    let ids: HashMap<_, _> = l
        .pages
        .iter()
        .enumerate()
        .filter(|(_, x)| x.space == current.space)
        .map(|(i, x)| (x.local_id.as_str(), i))
        .collect();
    let remap = |i: usize| rev.links.get(&i).and_then(|s| ids.get(s.as_str()).copied());
    for (_, b) in &mut p.blocks {
        if let blocks::Block::Link(i, _) = b {
            *i = remap(*i).unwrap_or(usize::MAX);
        }
    }
    p.styles.retain_mut(|(tag, _, _)| {
        let Some(i) = navigation::target(tag) else {
            return true;
        };
        let Some(j) = remap(i) else { return false };
        *tag = format!("page:{j}");
        true
    });
    p.modified = glib::real_time();
    p.parent = current.parent;
    p.folder = current.folder.clone();
    p.space = current.space;
    p.favorite = current.favorite;
    p.pinned_cover = current.pinned_cover && !copy;
    p.trash = false;
    if copy {
        p.local_id = glib::uuid_string_random().to_string();
        p.title = format!("{} · Recuperada", p.name());
        next.current = next.pages.len();
        next.pages.push(p);
    } else {
        next.pages[l.current] = p;
    }
    Library::parse(&serde_json::to_vec(&next)?)
}
fn restore(u: &Rc<Ui>, path: &Path, copy: bool) -> io::Result<()> {
    if !u.save() {
        return Err(io::Error::other("No se pudo guardar la página actual"));
    }
    let p = u.current();
    let next = recovered(&u.lib.borrow(), read(path, &p.local_id)?, copy)?;
    if !copy {
        record(&u.lib.borrow(), &u.file, &p, "Antes de restaurar")?;
    }
    next.save(&u.file)?;
    u.versions.reset();
    if !copy {
        u.history.take();
    }
    u.lib.replace(next);
    u.load();
    Ok(())
}
pub fn manual(u: &Rc<Ui>) {
    if !u.save() {
        return;
    }
    match record(&u.lib.borrow(), &u.file, &u.current(), "Manual") {
        Ok(()) => u.status.set_text("Versión guardada"),
        Err(e) => u.status.set_text(&format!("Error de versión · {e}")),
    }
}
fn excerpt(p: &Page) -> String {
    let text = p.text.replace('\u{fffc}', "◈");
    let mut s = text.chars().take(6000).collect::<String>();
    for (_, block) in &p.blocks {
        if !matches!(block, blocks::Block::Media(_)) {
            s.push_str("\n\n");
            s.extend(block.plain().chars().take(500));
        }
        if s.chars().count() > 6500 {
            break;
        }
    }
    s
}
