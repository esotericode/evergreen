// SPDX-License-Identifier: GPL-3.0-or-later
//! Decode local installed icons on a worker. Renderers only see bounded RGBA buffers.
use crate::{
    Message,
    applications::{Application, Catalog},
};
use evergreen_settings::icons::{self, Loaded};
use iced::{Task, widget::image::Handle};
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub struct Cache {
    apps: HashMap<String, Arc<Application>>,
    icons: icons::Cache,
}

impl Cache {
    pub fn refresh(&mut self, catalog: &Catalog) -> Task<Message> {
        let quick = super::targets(catalog);
        let loading = self.icons.refresh(
            quick
                .iter()
                .flatten()
                .chain(catalog.terminal.iter())
                .chain(catalog.apps.iter())
                .chain(catalog.pages.iter().filter(|page| !page.builtin()))
                .filter_map(|app| app.icon.as_ref()),
        );
        // Match native Wayland app IDs to desktop files. A client-supplied
        // ID is only a lookup key here, never a path or icon name.
        let with_icon = |app: &&Arc<Application>| {
            let icon = app.icon.as_ref();
            icon.is_some_and(|icon| self.icons.wants(icon))
        };
        let apps: Vec<_> = catalog.apps.iter().filter(with_icon).collect();
        self.apps.clear();
        // The desktop ID counts most. Some windows use the name that the
        // desktop file announces instead, or write either of them differently.
        for (lower, class) in [(false, false), (false, true), (true, false), (true, true)] {
            for app in &apps {
                let name = match class {
                    true => app.window_class.as_deref(),
                    false => app.id.strip_suffix(".desktop"),
                };
                let Some(name) = name.filter(|name| !name.is_empty()) else {
                    continue;
                };
                let name = match lower {
                    true => name.to_lowercase(),
                    false => name.to_owned(),
                };
                self.apps.entry(name).or_insert_with(|| (*app).clone());
            }
        }
        loading.map(Message::Icons)
    }

    pub fn receive(&mut self, batch: Loaded) -> Task<Message> {
        self.icons.receive(batch).map(Message::Icons)
    }

    pub fn window_app(&self, app_id: &str) -> Option<&Application> {
        let exact = self.apps.get(app_id);
        let found = exact.or_else(|| self.apps.get(&app_id.to_lowercase()));
        found.map(AsRef::as_ref)
    }

    pub fn window_icon(&self, app_id: &str) -> Option<&Option<Handle>> {
        let name = self.window_app(app_id)?.icon.as_ref()?;
        Some(self.icons.get(name).unwrap_or(&None))
    }

    pub fn get(&self, app: &Application) -> Option<Handle> {
        self.icons.get(app.icon.as_ref()?)?.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_icons_follow_the_current_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let read = |icon: &str| {
            std::fs::write(
                dir.path().join("writer.desktop"),
                format!(
                    "[Desktop Entry]\nType=Application\nName=Writer\nIcon={icon}\nExec=/bin/true\n"
                ),
            )
            .unwrap();
            Catalog::read(std::iter::once(dir.path().to_owned()), None)
        };
        let mut cache = Cache::default();
        let catalog = read("new-icon");
        let _ = cache.refresh(&catalog);
        let icon = Handle::from_rgba(1, 1, vec![255; 4]);
        let _ = cache.receive(vec![("new-icon".into(), Some(icon))]);
        assert!(cache.get(&catalog.apps[0]).is_some());
        assert_eq!(cache.window_app("writer"), Some(catalog.apps[0].as_ref()));
        assert!(cache.window_icon("writer").unwrap().is_some());
        assert!(cache.window_icon("../writer").is_none());
    }

    #[test]
    fn a_window_can_use_the_name_that_its_desktop_file_announces() {
        let dir = tempfile::tempdir().unwrap();
        for (id, class) in [
            ("hello", "org.example.Hello"),
            ("chat", ""),
            ("other", "chat"),
        ] {
            let entry = format!(
                "[Desktop Entry]\nType=Application\nName={id}\nIcon=some-icon\nExec=/bin/true\nStartupWMClass={class}\n"
            );
            std::fs::write(dir.path().join(format!("{id}.desktop")), entry).unwrap();
        }
        let mut cache = Cache::default();
        let _ = cache.refresh(&Catalog::read(std::iter::once(dir.path().to_owned()), None));
        let name = |app_id: &str| cache.window_app(app_id).map(|app| app.name.as_str());
        assert_eq!(name("org.example.Hello"), Some("hello"));
        assert_eq!(name("org.example.hello"), Some("hello"));
        assert_eq!(name("Chat"), Some("chat"), "the desktop ID comes first");
        assert_eq!(name(""), None);
    }
}
