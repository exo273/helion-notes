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

pub fn dialog(u: &Rc<Ui>, id: usize) {
    let Some(parent) = u.space.root().and_downcast::<ApplicationWindow>() else {
        return;
    };
    if !u.save() {
        u.status.set_visible(true);
        return;
    }
    let lib = u.lib.borrow();
    let original = lib.spaces[id].clone();
    let count = lib.pages.iter().filter(|p| p.space == id).count();
    let dlg = gtk::Window::builder()
        .title(tr("Editar espacio"))
        .transient_for(&parent)
        .modal(true)
        .resizable(false)
        .build();
    let col = Row::new(Vertical, 12);
    col.add_css_class("connections");
    dlg.set_child(Some(&col));
    let entry = Entry::builder()
        .text(&original)
        .max_length(40.max(original.chars().count() as i32))
        .activates_default(true)
        .build();
    col.append(&label(tr("Nombre"), "section"));
    col.append(&entry);
    col.append(&label(tr("Icono"), "section"));
    let icons = Row::new(Horizontal, 5);
    let mut group = None;
    let chosen = Rc::new(Cell::new(0));
    for (i, s) in ICONS.iter().enumerate() {
        let b = gtk::ToggleButton::builder().icon_name(*s).build();
        b.set_group(group.as_ref());
        group.get_or_insert_with(|| b.clone());
        let value = chosen.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                value.set(i)
            }
        });
        b.set_active(*s == lib.space_icon(id));
        icons.append(&b);
    }
    col.append(&icons);
    if lib.binding(&u.file, id).exists() {
        let info = label(
            &format!(
                "Nextcloud · Meridian-{}.json\n{}",
                glib::Uri::escape_string(lib.remote(id), None, true),
                tr("El nombre remoto no cambia.")
            ),
            "subdued",
        );
        info.set_wrap(true);
        info.set_max_width_chars(36);
        col.append(&info);
    }
    let error = label("", "error");
    error.set_wrap(true);
    error.set_max_width_chars(36);
    error.set_visible(false);
    col.append(&error);
    let actions = Row::new(Horizontal, 8);
    let delete = icon("user-trash-symbolic", tr("Eliminar espacio"));
    delete.add_css_class("error");
    delete.set_sensitive(lib.spaces.len() > 1);
    if !delete.is_sensitive() {
        let note = label(tr("Debe quedar al menos un espacio."), "subdued");
        note.set_wrap(true);
        note.set_max_width_chars(36);
        col.append(&note);
    }
    let spacer = Row::new(Horizontal, 0);
    spacer.set_hexpand(true);
    let cancel = Button::with_label(tr("Cancelar"));
    let save = Button::with_label(tr("Guardar cambios"));
    save.add_css_class("suggested-action");
    actions.append(&delete);
    actions.append(&spacer);
    actions.append(&cancel);
    actions.append(&save);
    col.append(&actions);
    dlg.set_default_widget(Some(&save));
    let win = dlg.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(w) = win.upgrade() {
            w.close()
        }
    });
    let win = dlg.downgrade();
    let warning = error.clone();
    bind(&save, u, move |u| {
        match apply(u, id, Some((&entry.text(), chosen.get()))) {
            Ok(()) => {
                if let Some(w) = win.upgrade() {
                    w.close()
                }
            }
            Err(e) => {
                warning.set_text(&e);
                warning.set_visible(true);
                entry.grab_focus();
            }
        }
    });
    let win = dlg.downgrade();
    bind(&delete, u, move |u| {
        let Some(w) = win.upgrade() else { return };
        let alert=gtk::AlertDialog::builder()
            .message(format!("{} · {}",tr("Eliminar espacio"),original))
            .detail(format!("{} · {count}\n\n{}",tr("Documentos"),tr("Se eliminarán las páginas locales, incluida la papelera. Se guardará una copia de seguridad. Nextcloud no se modificará.")))
            .buttons([tr("Cancelar"),tr("Eliminar espacio")]).cancel_button(0).default_button(0).build();
        let u = u.clone();
        let error = error.clone();
        glib::spawn_future_local(async move {
            if matches!(alert.choose_future(Some(&w)).await, Ok(1)) && w.is_visible() {
                match apply(&u, id, None) {
                    Ok(()) => w.close(),
                    Err(e) => {
                        error.set_text(&e);
                        error.set_visible(true);
                    }
                }
            }
        });
    });
    dlg.present();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn library() -> Library {
        Library::parse(include_bytes!("../engines/samples.json")).unwrap()
    }
    #[test]
    fn rename_and_icon_survive_reload() {
        let mut l = library();
        let name = l.spaces[0].clone();
        l.add_space("Álbum".into());
        assert!(l.edit_space(0, "  ", 2, true).is_err());
        assert!(l.edit_space(0, " álbum ", 2, true).is_err());
        l.edit_space(0, " Archivo ", 2, true).unwrap();
        l.edit_space(0, "Final", 3, true).unwrap();
        let copy = Library::parse(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(copy.spaces[0], "Final");
        assert_eq!(copy.remote(0), name);
        assert_eq!(copy.space_icon(0), ICONS[3]);
        assert!(copy.name_taken(&name, None));
    }
    #[test]
    fn remove_remaps_links_permissions_and_bindings() {
        let mut l = library();
        let file = Path::new("documentos.json");
        l.spaces = vec!["Uno".into(), "Dos".into(), "Tres".into()];
        l.active = 2;
        l.shared = vec![1, 2];
        l.current = 3;
        l.pages = vec![
            Page {
                space: 1,
                trash: true,
                ..Default::default()
            },
            Page {
                space: 2,
                text: "\u{fffc}".into(),
                blocks: vec![(0, blocks::Block::Link(3, "Child".into()))],
                image: Some("cover".into()),
                ..Default::default()
            },
            Page {
                space: 1,
                ..Default::default()
            },
            Page {
                space: 2,
                parent: Some(1),
                text: "a".into(),
                styles: vec![("page:1".into(), 0, 1), ("page:2".into(), 0, 1)],
                ..Default::default()
            },
        ];
        l.remove_space(1).unwrap();
        assert_eq!(l.active, 1);
        assert_eq!(l.shared, [1]);
        assert_eq!(l.current, 1);
        assert_eq!(l.pages.len(), 2);
        assert_eq!(l.pages[1].parent, Some(0));
        assert_eq!(l.pages[1].styles, vec![("page:0".into(), 0, 1)]);
        assert_eq!(l.pages[0].image, Some("cover".into()));
        assert!(matches!(l.pages[0].blocks[0].1, blocks::Block::Link(1, _)));
        assert_eq!(l.binding(file, 1), Path::new("nextcloud-2.json"));
        l.add_space("Cuatro".into());
        assert_eq!(l.binding(file, 2), Path::new("nextcloud-3.json"));
        Library::parse(&serde_json::to_vec(&l).unwrap()).unwrap();
    }
    #[test]
    fn last_space_and_empty_survivor() {
        let mut l = library();
        assert!(l.remove_space(0).is_err());
        l.add_space("Otro".into());
        l.remove_space(0).unwrap();
        assert_eq!(l.spaces, ["Otro"]);
        assert_eq!(l.current, 0);
        assert!(l.pages[0].text.is_empty());
        Library::parse(&serde_json::to_vec(&l).unwrap()).unwrap();
    }
}
