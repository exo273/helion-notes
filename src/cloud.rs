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
