use super::*;
use blocks::Block;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
type Res<T> = Result<T, String>;
#[derive(Default, Serialize, Deserialize)]
struct Binding {
    uri: String,
    base: String,
}
fn hash(data: &[u8]) -> String {
    glib::compute_checksum_for_data(glib::ChecksumType::Sha256, data)
        .unwrap()
        .to_string()
}
fn remap(p: &mut Page, ids: &HashMap<usize, usize>, space: usize) {
    p.parent = p.parent.and_then(|i| ids.get(&i).copied());
    p.space = space;
    p.image = None;
    for (_, b) in &mut p.blocks {
        if let Block::Link(i, title) = b {
            if let Some(j) = ids.get(i) {
                *i = *j
            } else {
                *i = usize::MAX;
                *title = "Página no disponible".into()
            }
        }
    }
}
fn snapshot(l: &Library) -> Res<Vec<u8>> {
    let indexes: Vec<_> = l
        .pages
        .iter()
        .enumerate()
        .filter(|(_, p)| p.space == l.active)
        .map(|(i, _)| i)
        .collect();
    let ids = indexes.iter().enumerate().map(|(a, &b)| (b, a)).collect();
    let pages = indexes
        .iter()
        .map(|&i| {
            let mut p = l.pages[i].clone();
            remap(&mut p, &ids, 0);
            p
        })
        .collect();
    let copy = Library {
        active: 0,
        current: 0,
        pages,
        spaces: vec![l.spaces[l.active].clone()],
        shared: vec![],
        palettes: vec![],
        appearance: 0,
        compact: false,
    };
    serde_json::to_vec(&copy).map_err(|e| e.to_string())
}
fn merge(local: &Library, data: &[u8], fork: bool) -> Res<Library> {
    let remote = Library::parse(data).map_err(|_| "Archivo de Niva inválido o vacío")?;
    if remote.spaces != [local.spaces[local.active].clone()] {
        return Err("El archivo corresponde a otro espacio.".into());
    }
    let mut out = local.clone();
    if fork {
        let name = format!(
            "{} · copia {}",
            local.spaces[local.active],
            glib::DateTime::now_local()
                .unwrap()
                .format("%d-%m %H.%M.%S")
                .unwrap()
        );
        out.active = out.spaces.len();
        out.spaces.push(name);
    }
    let target = out.active;
    let mut index = HashMap::new();
    out.pages.retain(|p| p.space != target);
    for (i, (old, _)) in local
        .pages
        .iter()
        .enumerate()
        .filter(|(_, p)| p.space != target)
        .enumerate()
    {
        index.insert(old, i);
    }
    for p in &mut out.pages {
        let img = p.image.clone();
        remap(p, &index, p.space);
        p.image = img;
    }
    let start = out.pages.len();
    let ids = (0..remote.pages.len()).map(|i| (i, i + start)).collect();
    let originals: Vec<_> = local.pages.iter().filter(|p| p.space == target).collect();
    for (i, mut p) in remote.pages.into_iter().enumerate() {
        let invalid = p.blocks.iter().any(|(_, b)| match b {
            Block::Collection(c) => c.mode > 2 || c.records.iter().any(|r| r.status > 2),
            _ => false,
        });
        if p.image.is_some() || invalid {
            return Err("Datos externos incompatibles".into());
        }
        remap(&mut p, &ids, target);
        if let Some(old) = originals.get(i).filter(|old| old.title == p.title) {
            p.image = old.image.clone();
        }
        out.pages.push(p)
    }
    out.current = start;
    Ok(out)
}
#[derive(Debug, PartialEq)]
enum Plan {
    Same,
    Push,
    Pull,
    Conflict,
}
fn plan(base: &str, local: &str, remote: &str, empty: bool) -> Plan {
    if local == remote {
        Plan::Same
    } else if local == base || empty {
        Plan::Pull
    } else if remote == base {
        Plan::Push
    } else {
        Plan::Conflict
    }
}
fn folder(s: &str) -> Res<gio::File> {
    let s = s.trim();
    if s.starts_with('/') {
        return Ok(gio::File::for_path(s));
    }
    let addr = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("davs://"))
        .ok_or("Usa la URL HTTPS de WebDAV o selecciona una carpeta.")?;
    if addr.starts_with('/') || addr.is_empty() || addr.contains(['?', '#', '@']) {
        return Err("Usa una URL WebDAV sin contraseña ni parámetros.".into());
    }
    Ok(gio::File::for_uri(&format!("davs://{addr}")))
}
async fn exchange(
    file: &gio::File,
    local: Vec<u8>,
    base: &str,
    empty: bool,
    fork: bool,
) -> Res<(Option<Vec<u8>>, String, String)> {
    let a = hash(&local);
    let (data, tag) = match file.load_contents_future().await {
        Ok(v) => v,
        Err(e) if e.matches(gio::IOErrorEnum::NotFound) => {
            if fork || empty || !base.is_empty() {
                return Err("No se encontró el archivo remoto. Comprueba la carpeta y el nombre del espacio.".into());
            }
            let f = file
                .create_future(gio::FileCreateFlags::PRIVATE, glib::Priority::DEFAULT)
                .await
                .map_err(|e| e.to_string())?;
            let (_, _, error) = f
                .write_all_future(local, glib::Priority::DEFAULT)
                .await
                .map_err(|(_, e)| e.to_string())?;
            f.close_future(glib::Priority::DEFAULT)
                .await
                .map_err(|e| e.to_string())?;
            if let Some(e) = error {
                return Err(e.to_string());
            }
            return Ok((None, a, "Espacio subido".into()));
        }
        Err(e) => return Err(e.to_string()),
    };
    let b = hash(&data);
    let choice = if fork {
        Plan::Pull
    } else {
        plan(base, &a, &b, empty)
    };
    match choice {
        Plan::Same => Ok((None, a, "Todo al día".into())),
        Plan::Push => {
            let tag = tag.as_deref().ok_or("El servidor no permite comprobar cambios. No se sobrescribió el archivo.")?;
            file.replace_contents_future(local, Some(tag), false, gio::FileCreateFlags::PRIVATE)
                .await
                .map_err(|(_, e)| e.to_string())?;
            Ok((None, a, "Cambios subidos".into()))
        }
        Plan::Pull => Ok((Some(data.to_vec()), b, "Cambios descargados".into())),
        Plan::Conflict => Err("Las dos versiones difieren. Usa «Descargar copia» para revisarlas en espacios separados.".into()),
    }
}
async fn sync(u: &Rc<Ui>, win: &gtk::Window, uri: &str, fork: bool) -> Res<String> {
    if !u.save() {
        return Err("No se pudo guardar la biblioteca.".into());
    }
    let dir = folder(uri)?;
    let l = u.lib.borrow().clone();
    let id = l.active;
    let empty = !l.pages.iter().any(|p| p.space == id);
    let local = snapshot(&l)?;
    let name = format!(
        "Niva-{}.json",
        glib::Uri::escape_string(&l.spaces[id], None, true)
    );
    let file = dir.child(name);
    let path = u.file.with_file_name(format!("nextcloud-{id}.json"));
    let old = read(&path);
    let base = if old.uri == uri { &old.base } else { "" };
    if empty && !base.is_empty() && !fork {
        return Err(
            "El espacio local está vacío. Usa Descargar copia para recuperar las notas remotas."
                .into(),
        );
    }
    if dir.has_uri_scheme("davs") {
        let op = gtk::MountOperation::new(Some(win));
        if let Err(e) = dir
            .mount_enclosing_volume_future(gio::MountMountFlags::NONE, Some(&op))
            .await
        {
            if !e.matches(gio::IOErrorEnum::AlreadyMounted) {
                return Err(e.to_string());
            }
        }
    }
    let (data, base, msg) = exchange(&file, local, base, empty, fork).await?;
    if let Some(data) = data {
        let next = merge(&l, &data, fork)?;
        if !win.is_visible()
            || u.dirty.get()
            || serde_json::to_vec(&*u.lib.borrow()).ok() != serde_json::to_vec(&l).ok()
        {
            return Err("La biblioteca cambió. Vuelve a sincronizar.".into());
        }
        l.save(
            &u.file
                .with_file_name(format!("antes-nextcloud-{}.json", glib::real_time())),
        )
        .map_err(|e| e.to_string())?;
        next.save(&u.file).map_err(|e| e.to_string())?;
        u.lib.replace(next);
        u.mode.set(0);
        u.query.set_text("");
        u.spaces();
        u.browse();
    }
    if !fork {
        let conf = serde_json::to_vec(&Binding {
            uri: uri.into(),
            base,
        })
        .unwrap();
        gio::File::for_path(path)
            .replace_contents(
                &conf,
                None,
                false,
                gio::FileCreateFlags::PRIVATE,
                gio::Cancellable::NONE,
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(msg)
}
fn read(path: &std::path::Path) -> Binding {
    std::fs::read(path)
        .ok()
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or_default()
}
pub fn dialog(u: &Rc<Ui>) {
    let Some(parent) = u.space.root().and_downcast::<ApplicationWindow>() else {
        return;
    };
    let win = gtk::Window::builder()
        .title("Nextcloud")
        .modal(true)
        .transient_for(&parent)
        .default_width(490)
        .build();
    let row = Row::new(Vertical, 12);
    row.add_css_class("connections");
    win.set_child(Some(&row));
    let id = u.lib.borrow().active;
    row.append(&label(&u.lib.borrow().spaces[id], "brand"));
    let info = label(
        "Sincronización manual de este espacio, incluida la papelera. Las portadas externas se quedan en el equipo. Usa una carpeta de Nextcloud o la dirección WebDAV de Archivos → Configuración.",
        "subdued",
    );
    info.set_wrap(true);
    info.set_max_width_chars(50);
    row.append(&info);
    let path = u.file.with_file_name(format!("nextcloud-{id}.json"));
    let entry = Entry::builder()
        .placeholder_text("https://…/remote.php/dav/files/usuario/")
        .text(read(&path).uri)
        .build();
    row.append(&entry);
    let choose = Button::with_label("Elegir carpeta sincronizada…");
    row.append(&choose);
    let w = win.downgrade();
    let e = entry.clone();
    choose.connect_clicked(move |_| {
        if let Some(w) = w.upgrade() {
            let e = e.clone();
            gtk::FileDialog::new().select_folder(Some(&w), gio::Cancellable::NONE, move |r| {
                if let Ok(f) = r {
                    e.set_text(
                        &f.path()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_else(|| f.uri().into()),
                    )
                }
            })
        }
    });
    let state = label(
        "La primera sincronización crea un archivo por espacio.",
        "subdued",
    );
    state.set_wrap(true);
    state.set_max_width_chars(50);
    row.append(&state);
    let line = Row::new(Horizontal, 8);
    line.set_homogeneous(true);
    row.append(&line);
    for (name, fork) in [("Descargar copia", true), ("Sincronizar ahora", false)] {
        let b = Button::with_label(name);
        if !fork {
            b.add_css_class("suggested-action")
        }
        line.append(&b);
        let w = win.downgrade();
        let state = state.clone();
        let e = entry.clone();
        bind(&b, u, move |u| {
            let Some(w) = w.upgrade() else { return };
            let u = u.clone();
            let state = state.clone();
            let uri = e.text().trim().to_owned();
            w.set_sensitive(false);
            w.set_deletable(false);
            state.set_text("Sincronizando…");
            glib::spawn_future_local(async move {
                let res = sync(&u, &w, &uri, fork).await;
                w.set_sensitive(true);
                w.set_deletable(true);
                match res {
                    Ok(_) if fork => w.close(),
                    Ok(s) | Err(s) => state.set_text(&s),
                }
            });
        });
    }
    win.present();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Library {
        Library::parse(include_bytes!("../engines/samples.json")).unwrap()
    }
    #[test]
    fn isolation() {
        let mut l = sample();
        l.pages[0].image = Some("/tmp/external.jpg".into());
        l.spaces.push("Otro".into());
        l.shared.push(0);
        l.pages.push(Page {
            space: 1,
            title: "Privada".into(),
            ..Default::default()
        });
        let data = snapshot(&l).unwrap();
        let one = Library::parse(&data).unwrap();
        assert_eq!(one.pages.len(), 4);
        assert!(one.shared.is_empty());
        assert!(one.pages[0].image.is_none());
        let copy = merge(&l, &data, false).unwrap();
        assert_eq!(copy.pages[0].title, "Privada");
        assert_eq!(copy.pages[2].parent, Some(1));
        assert!(copy.pages[1].image.is_some());
        assert!(matches!(copy.pages[1].blocks[0].1, Block::Link(2, _)));
        assert_eq!(data, snapshot(&copy).unwrap());
        let fork = merge(&l, &data, true).unwrap();
        assert_eq!(fork.pages.len(), 9);
        assert!(!fork.shared.contains(&fork.active));
        assert_eq!(fork.pages[6].parent, Some(5));
        assert!(merge(&l, b"{}", false).is_err());
    }
    #[test]
    fn versions() {
        assert_eq!(plan("a", "a", "b", false), Plan::Pull);
        assert_eq!(plan("a", "b", "a", false), Plan::Push);
        assert_eq!(plan("a", "b", "c", false), Plan::Conflict);
        assert_eq!(plan("", "a", "b", false), Plan::Conflict);
        assert_eq!(plan("", "a", "b", true), Plan::Pull);
        assert_eq!(plan("", "b", "b", false), Plan::Same);
        assert!(folder("https://user:pass@example.org").is_err());
        assert!(
            folder("https://example.org/remote.php/dav/files/jane")
                .unwrap()
                .has_uri_scheme("davs")
        );
    }
    #[test]
    fn folder_roundtrip() {
        let path = std::env::temp_dir().join(format!("niva-{}.json", glib::uuid_string_random()));
        let file = gio::File::for_path(&path);
        glib::MainContext::new().block_on(async {
            let mut l = sample();
            let original = snapshot(&l).unwrap();
            let (_, base, _) = exchange(&file, original.clone(), "", false, false)
                .await
                .unwrap();
            l.pages[0].title = "Nuevo".into();
            let data = snapshot(&l).unwrap();
            let (_, next, _) = exchange(&file, data.clone(), &base, false, false)
                .await
                .unwrap();
            let (remote, _, _) = exchange(&file, original, &base, false, false)
                .await
                .unwrap();
            assert_eq!(remote.unwrap(), data);
            assert!(exchange(&file, vec![0], &base, false, false).await.is_err());
            assert_eq!(hash(&std::fs::read(&path).unwrap()), next);
        });
        std::fs::remove_file(path).unwrap()
    }
}
