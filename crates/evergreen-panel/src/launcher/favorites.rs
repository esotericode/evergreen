// SPDX-License-Identifier: GPL-3.0-or-later
//! The favorites on screen, ahead of the file that keeps them.
use crate::{Message, applications::Catalog};
use evergreen_settings::favorites as file;
use iced::Task;

#[derive(Default)]
pub struct Favorites {
    ids: Vec<String>,
    /// Rows on the card. A removed one stays until the menu closes, so a
    /// second click brings it back and nothing moves under the pointer.
    shown: Vec<String>,
    /// What the file holds. `None` until the user changes something.
    stored: Option<Vec<String>>,
    saving: Option<Vec<String>>,
    pub error: Option<&'static str>,
}

/// One application for each everyday task that the taskbar does not cover.
fn suggestions(catalog: &Catalog) -> Vec<String> {
    let quick = crate::quick::targets(catalog);
    let mut found: Vec<Option<&String>> = Vec::new();
    for app in &catalog.apps {
        if let Some(place) = app.suggested
            && catalog.terminal.as_ref() != Some(app)
            && !quick.iter().flatten().any(|target| target == app)
        {
            found.resize(found.len().max(place + 1), None);
            found[place].get_or_insert(&app.id);
        }
    }
    found.into_iter().flatten().cloned().collect()
}

impl Favorites {
    pub fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|other| other == id)
    }

    pub fn shown(&self) -> &[String] {
        &self.shown
    }

    /// Take the list from a new catalog, unless it only repeats what the last
    /// one said. A scan can start before a save and arrive after it.
    pub fn read(&mut self, old: &Catalog, new: &Catalog, loaded: bool, shown: bool) {
        if !loaded || (self.saving.is_none() && old.favorites != new.favorites) {
            self.stored.clone_from(&new.favorites);
        }
        // A new application can change the suggestions. Not under the pointer.
        let wait = shown && loaded && self.stored.is_none();
        if self.saving.is_none() && !wait {
            self.restore(new);
        }
    }

    fn restore(&mut self, catalog: &Catalog) {
        let ids = self.stored.clone().unwrap_or_else(|| suggestions(catalog));
        if self.ids != ids {
            self.shown.clone_from(&ids);
            self.ids = ids;
        }
    }

    /// The menu closed, so rows may move again.
    pub fn settle(&mut self, catalog: &Catalog) {
        if self.saving.is_none() {
            self.restore(catalog);
        }
        self.shown.clone_from(&self.ids);
    }

    /// Returns true if the application was added.
    pub fn toggle(&mut self, id: &str) -> bool {
        self.error = None;
        if let Some(at) = self.ids.iter().position(|other| other == id) {
            self.ids.remove(at);
            return false;
        }
        if self.ids.len() >= file::MOST {
            self.error = Some("Too many favorites");
            return false;
        }
        if self.shown.iter().any(|other| other == id) {
            // Return a removed favorite to its old place.
            let ids = std::mem::take(&mut self.ids);
            self.ids = self
                .shown
                .iter()
                .filter(|other| *other == id || ids.contains(other))
                .cloned()
                .collect();
            return false;
        }
        self.ids.push(id.to_owned());
        self.shown.push(id.to_owned());
        true
    }

    /// Write one change at a time, off the input path.
    pub fn save(&mut self) -> Task<Message> {
        if self.saving.is_some() || self.stored.as_ref() == Some(&self.ids) {
            return Task::none();
        }
        let (old, next) = (self.stored.clone(), self.ids.clone());
        self.saving = Some(next.clone());
        let write = move || {
            let path = file::path().ok_or("Missing config directory")?;
            file::save(&path, old.as_deref(), &next)
        };
        Task::perform(
            async move {
                tokio::task::spawn_blocking(write)
                    .await
                    .unwrap_or(Err("Could not save favorites"))
            },
            Message::FavoritesSaved,
        )
    }

    pub fn saved(&mut self, result: Result<(), &'static str>, catalog: &Catalog) -> Task<Message> {
        let written = self.saving.take();
        match result {
            Ok(()) => {
                self.stored = written;
                self.save()
            }
            Err(error) => {
                // Show what is really kept, and why the change is gone.
                self.stored.clone_from(&catalog.favorites);
                self.restore(catalog);
                self.error = Some(error);
                Task::none()
            }
        }
    }
}
