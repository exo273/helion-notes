use super::*;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

const ICONS: [&str; 7] = [
    "folder-symbolic",
    "user-home-symbolic",
    "starred-symbolic",
    "bookmark-new-symbolic",
    "applications-science-symbolic",
    "folder-music-symbolic",
    "folder-pictures-symbolic",
];

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    binding: usize,
    icon: usize,
    remote: Option<String>,
}
impl Library {
    // Older libraries used the position in the list as the Nextcloud binding.
    // Once assigned, a binding must never be reused after removing a space.
    fn init_settings(&mut self) {
        if self.settings.is_empty() {
            self.next_binding = self.spaces.len();
            self.settings = (0..self.spaces.len())
                .map(|binding| Settings {
                    binding,
                    icon: 0,
                    remote: None,
                })
                .collect();
        }
    }
    pub fn valid_bindings(&self) -> bool {
        let mut seen = HashSet::new();
        (self.settings.is_empty() && self.next_binding == 0)
            || (self.settings.len() == self.spaces.len()
                && self.next_binding < usize::MAX
                && self
                    .settings
                    .iter()
                    .all(|s| s.binding < self.next_binding && seen.insert(s.binding)))
    }
    pub fn binding(&self, file: &Path, id: usize) -> PathBuf {
        let key = self.settings.get(id).map_or(id, |s| s.binding);
        file.with_file_name(format!("nextcloud-{key}.json"))
    }
    pub fn remote(&self, id: usize) -> &str {
        self.settings
            .get(id)
            .and_then(|s| s.remote.as_deref())
            .unwrap_or(&self.spaces[id])
    }
    pub fn space_icon(&self, id: usize) -> &'static str {
        self.settings
            .get(id)
            .and_then(|s| ICONS.get(s.icon))
            .copied()
            .unwrap_or(ICONS[0])
    }
    pub fn name_taken(&self, name: &str, skip: Option<usize>) -> bool {
        let name = name.trim().to_lowercase();
        self.spaces.iter().enumerate().any(|(i, s)| {
            Some(i) != skip
                && (s.trim().to_lowercase() == name || self.remote(i).to_lowercase() == name)
        })
    }
    pub fn add_space(&mut self, name: String) -> usize {
        self.init_settings();
        self.settings.push(Settings {
            binding: self.next_binding,
            icon: 0,
            remote: None,
        });
        self.next_binding += 1;
        self.spaces.push(name);
        self.spaces.len() - 1
    }
    pub(crate) fn edit_space(
        &mut self,
        id: usize,
        name: &str,
        icon: usize,
        linked: bool,
    ) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(tr("Nombre").into());
        }
        if self.name_taken(name, Some(id)) {
            return Err(tr("Ese nombre ya está en uso.").into());
        }
        self.init_settings();
        let settings = &mut self.settings[id];
        if linked && name != self.spaces[id] {
            settings
                .remote
                .get_or_insert_with(|| self.spaces[id].clone());
        }
        self.spaces[id] = name.into();
        settings.icon = icon;
        Ok(())
    }
    fn remove_space(&mut self, id: usize) -> Result<(), String> {
        if self.spaces.len() <= 1 || id >= self.spaces.len() {
            return Err(tr("Debe quedar al menos un espacio.").into());
        }
        self.init_settings();
        self.spaces.remove(id);
        self.settings.remove(id);
        let shift = |i: usize| i - usize::from(i > id);
        self.shared.retain(|&i| i != id);
        for i in &mut self.shared {
            *i = shift(*i)
        }
        self.active = shift(self.active).min(self.spaces.len() - 1);
        let ids: HashMap<_, _> = self
            .pages
            .iter()
            .enumerate()
            .filter(|(_, p)| p.space != id)
            .enumerate()
            .map(|(new, (old, _))| (old, new))
            .collect();
        self.pages.retain(|p| p.space != id);
        for p in &mut self.pages {
            let image = p.image.take();
            cloud::remap(p, &ids, shift(p.space));
            p.image = image;
        }
        if self.pages.is_empty() {
            self.pages.push(Page {
                space: self.active,
                ..Page::default()
            });
        }
        self.current = ids
            .get(&self.current)
            .copied()
            .or_else(|| self.pages.iter().position(|p| p.space == self.active))
            .unwrap_or(0);
        Ok(())
    }
}

fn apply(u: &Rc<Ui>, id: usize, edit: Option<(&str, usize)>) -> Result<(), String> {
    if u.cloud.busy() {
        return Err(tr("Sincronizando…").into());
    }
    if !u.save() {
        return Err(tr("Error al guardar").into());
    }
    let mut next = u.lib.borrow().clone();
    if let Some((name, icon)) = edit {
        let linked = next.binding(&u.file, id).exists();
        next.edit_space(id, name, icon, linked)?;
    } else {
        let backup = u
            .file
            .with_file_name(format!("antes-eliminar-espacio-{}.json", glib::real_time()));
        next.save(&backup).map_err(|e| e.to_string())?;
        next.remove_space(id)?;
    }
    versions::identify(&mut next);
    next.save(&u.file).map_err(|e| e.to_string())?;
    if edit.is_none() {
        u.tabs.clear(u);
        u.versions.reset();
    }
    u.lib.replace(next);
    u.spaces();
    if edit.is_none() {
        u.cloud.removed(u);
        u.mode.set(0);
        u.query.set_text("");
        u.browse();
    } else {
        u.refresh()
    }
    Ok(())
}
