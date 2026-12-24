// SPDX-License-Identifier: GPL-3.0-or-later
//! A list on screen that is ahead of the file that keeps it.
use crate::Message;
use evergreen_settings::lists::List;
use iced::Task;

pub struct Kept {
    list: &'static List,
    /// What the file holds. `None` until the user changes something.
    stored: Option<Vec<String>>,
    saving: Option<Vec<String>>,
}

impl Kept {
    pub fn new(list: &'static List) -> Self {
        Self {
            list,
            stored: None,
            saving: None,
        }
    }

    pub fn stored(&self) -> Option<&Vec<String>> {
        self.stored.as_ref()
    }

    pub fn saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn most(&self) -> usize {
        self.list.most
    }

    /// Take the list from a new catalog, unless it only repeats what the last
    /// one said. A scan can start before a save and arrive after it.
    pub fn read(&mut self, old: Option<&Vec<String>>, new: Option<&Vec<String>>, loaded: bool) {
        if !loaded || (self.saving.is_none() && old != new) {
            self.stored = new.cloned();
        }
    }

    /// Write one change at a time, off the input path.
    pub fn save(
        &mut self,
        names: &[String],
        done: fn(Result<(), &'static str>) -> Message,
    ) -> Task<Message> {
        if self.saving.is_some() || self.stored.as_deref() == Some(names) {
            return Task::none();
        }
        let (list, old, next) = (self.list, self.stored.clone(), names.to_vec());
        self.saving = Some(next.clone());
        let write = move || {
            let path = list.path().ok_or("Missing config directory")?;
            list.save(&path, old.as_deref(), &next)
        };
        Task::perform(
            async move {
                tokio::task::spawn_blocking(write)
                    .await
                    .unwrap_or(Err("Could not save the list"))
            },
            done,
        )
    }

    /// After an error the list is what the last catalog found.
    pub fn saved(&mut self, worked: bool, found: Option<&Vec<String>>) {
        let written = self.saving.take();
        self.stored = if worked { written } else { found.cloned() };
    }
}
