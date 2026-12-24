// SPDX-License-Identifier: GPL-3.0-or-later
//! The favorites on screen, and suggestions until the user chooses some.
use crate::{Message, applications::Catalog, kept::Kept};
use evergreen_settings::lists::FAVORITES;
use iced::Task;

pub struct Favorites {
    ids: Vec<String>,
    /// Every favorite since the menu opened, in order. One that was removed by
    /// mistake returns to its place when it gets its star back.
    places: Vec<String>,
    kept: Kept,
    pub error: Option<&'static str>,
}

impl Default for Favorites {
    fn default() -> Self {
        Self {
            ids: Vec::new(),
            places: Vec::new(),
            kept: Kept::new(&FAVORITES),
            error: None,
        }
    }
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

    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Take the list from a new catalog.
    pub fn read(&mut self, old: &Catalog, new: &Catalog, loaded: bool, shown: bool) {
        self.kept
            .read(old.favorites.as_ref(), new.favorites.as_ref(), loaded);
        // A new application can change the suggestions. Not under the pointer.
        let wait = shown && loaded && self.kept.stored().is_none();
        if !self.kept.saving() && !wait {
            self.restore(new);
        }
    }

    fn restore(&mut self, catalog: &Catalog) {
        let ids = self
            .kept
            .stored()
            .cloned()
            .unwrap_or_else(|| suggestions(catalog));
        if self.ids != ids {
            self.places.clone_from(&ids);
            self.ids = ids;
        }
    }

    /// The menu closed.
    pub fn settle(&mut self, catalog: &Catalog) {
        if !self.kept.saving() {
            self.restore(catalog);
        }
        self.places.clone_from(&self.ids);
    }

    pub fn toggle(&mut self, id: &str) {
        self.error = None;
        if let Some(at) = self.ids.iter().position(|other| other == id) {
            self.ids.remove(at);
            return;
        }
        if self.ids.len() >= self.kept.most() {
            self.error = Some("Too many favorites");
            return;
        }
        if !self.places.iter().any(|other| other == id) {
            self.places.push(id.to_owned());
        }
        let ids = std::mem::take(&mut self.ids);
        self.ids = self
            .places
            .iter()
            .filter(|other| *other == id || ids.contains(other))
            .cloned()
            .collect();
    }

    pub fn save(&mut self) -> Task<Message> {
        self.kept.save(&self.ids, Message::FavoritesSaved)
    }

    pub fn saved(&mut self, result: Result<(), &'static str>, catalog: &Catalog) -> Task<Message> {
        self.kept.saved(result.is_ok(), catalog.favorites.as_ref());
        if let Err(error) = result {
            // Show what is really kept, and why the change is gone.
            self.restore(catalog);
            self.error = Some(error);
            return Task::none();
        }
        self.save()
    }
}
