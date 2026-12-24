// SPDX-License-Identifier: GPL-3.0-or-later
//! Decode local installed icons on a worker. Renderers only see bounded RGBA buffers.
use crate::{
    Message,
    applications::{Application, Catalog},
};
pub use evergreen_settings::icons::load;
use evergreen_settings::icons::{self, Loaded};
use iced::{Task, widget::image::Handle};
use std::collections::HashMap;

#[derive(Default)]
pub struct Cache {
    apps: HashMap<String, std::sync::Arc<Application>>,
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
        self.apps = catalog
            .apps
            .iter()
            .filter_map(|app| {
                let icon = app.icon.as_ref()?;
                let id = app.id.strip_suffix(".desktop")?;
                self.icons.wants(icon).then(|| (id.to_owned(), app.clone()))
            })
            .collect();
        loading.map(Message::Icons)
    }

    pub fn receive(&mut self, batch: Loaded) -> Task<Message> {
        self.icons.receive(batch).map(Message::Icons)
    }

    pub fn window_app(&self, app_id: &str) -> Option<&Application> {
        self.apps.get(app_id).map(AsRef::as_ref)
    }

    pub fn window_icon(&self, app_id: &str) -> Option<&Option<Handle>> {
        let name = self.apps.get(app_id)?.icon.as_ref()?;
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
}
