// SPDX-License-Identifier: GPL-3.0-or-later
//! The selection survives a catalogue refresh by desktop ID, never by index.
use super::{
    Message, Preferences,
    chrome::{self, Fit, MUTED},
    config::{self, desktop::App, desktop::Terminals},
};
use iced::{
    Element, Task,
    keyboard::key::Named,
    widget::{column, container, operation, text},
};

#[derive(Default)]
pub(super) struct Picker {
    pub apps: Terminals,
    active: Option<String>,
    selected: Option<String>,
    pub error: Option<&'static str>,
}

impl Picker {
    pub fn active_id(&self) -> Option<&String> {
        self.active.as_ref()
    }

    pub fn reload(&mut self, id: Option<String>) {
        if self.active != id {
            let conflict = self.selected != self.active && self.selected != id;
            self.active = id.clone();
            self.select(id);
            if conflict {
                self.error = Some("Default changed elsewhere. Choose again.");
            }
        }
    }

    pub fn select(&mut self, id: Option<String>) {
        self.selected = id;
        self.error = None;
    }

    fn available(&self, choice: &Option<String>) -> bool {
        choice
            .as_ref()
            .is_none_or(|id| self.apps.items.iter().any(|app| app.id == *id))
    }

    pub fn index(&self) -> usize {
        self.apps
            .items
            .iter()
            .position(|app| Some(&app.id) == self.selected.as_ref())
            .map_or(0, |i| i + 1)
    }

    pub fn reveal(&self) -> Task<Message> {
        operation::snap_to(
            "terminals",
            operation::RelativeOffset {
                x: 0.,
                y: self.index() as f32 / self.apps.items.len().max(1) as f32,
            },
        )
    }

    pub fn key(&mut self, key: Named) -> Task<Message> {
        use Named::*;
        let index = match key {
            ArrowUp | ArrowLeft => self.index().saturating_sub(1),
            ArrowDown | ArrowRight => (self.index() + 1).min(self.apps.items.len()),
            Home => 0,
            End => self.apps.items.len(),
            Escape => {
                self.select(self.active.clone());
                return self.reveal();
            }
            _ => return Task::none(),
        };
        self.select(index.checked_sub(1).map(|i| self.apps.items[i].id.clone()));
        self.reveal()
    }

    pub fn save(&mut self) -> Task<Message> {
        let expected = self.active.clone();
        let next = self.selected.clone();
        self.error = None;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    config::save_terminal(expected.as_deref(), next.as_deref())?;
                    Ok(next)
                })
                .await
                .unwrap_or(Err("Could not save settings"))
            },
            Message::TerminalSaved,
        )
    }

    /// The saved app while it is installed.
    pub fn chosen(&self) -> Option<&App> {
        let id = self.active.as_ref()?;
        self.apps.items.iter().find(|app| app.id == *id)
    }

    pub fn dirty(&self) -> bool {
        self.active != self.selected
    }

    pub fn summary(&self) -> &str {
        match (&self.active, self.chosen()) {
            (None, _) => "Automatic",
            (_, Some(app)) => &app.name,
            _ => "Unavailable",
        }
    }
}

impl Preferences {
    pub(super) fn terminal_ready(&self) -> bool {
        let picker = &self.terminal;
        self.active.is_some()
            && self.invalid.is_none()
            && !self.saving
            && picker.dirty()
            && picker.available(&picker.selected)
    }

    pub(super) fn terminals(&self, fit: Fit) -> Element<'_, Message> {
        let picker = &self.terminal;
        let mut list = column![].spacing(2);
        if let Some(Some(id)) = [&picker.selected, &picker.active]
            .into_iter()
            .find(|id| !picker.available(id))
        {
            list = list.push(
                container(text(format!("Unavailable · {id}")).size(13).color(MUTED))
                    .padding([5, 10]),
            );
        }
        list = list.push(self.choice(
            fit,
            Message::Terminal(None),
            None,
            Some(&picker.apps.automatic),
            picker.active.is_none(),
            picker.selected.is_none(),
        ));
        for app in &picker.apps.items {
            list = list.push(
                self.choice(
                    fit,
                    Message::Terminal(Some(app.id.clone())),
                    Some(app),
                    picker
                        .apps
                        .duplicates
                        .contains(&app.name)
                        .then_some(app.id.as_str()),
                    picker.active.as_ref() == Some(&app.id),
                    picker.selected.as_ref() == Some(&app.id),
                ),
            );
        }
        chrome::list("terminals", list)
    }

    pub(super) fn terminal_status(&self) -> (&'static str, bool) {
        let picker = &self.terminal;
        let error = self.invalid.or(picker.error);
        let status = if let Some(error) = error {
            error
        } else if self.saving {
            "Saving…"
        } else if self.active.is_none() {
            "Loading…"
        } else if !picker.available(&picker.selected) {
            "Unavailable. Choose another."
        } else if self.terminal_ready() {
            "Unsaved change"
        } else {
            ""
        };
        (status, error.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_change_cancels_a_conflicting_selection_only() {
        let mut picker = Picker::default();
        picker.reload(Some("first.desktop".into()));
        picker.select(Some("second.desktop".into()));
        picker.reload(Some("first.desktop".into()));
        assert_eq!(picker.selected.as_deref(), Some("second.desktop"));
        picker.reload(None);
        assert_eq!(picker.selected, None);
        assert!(picker.error.is_some());
        picker.select(Some("gone.desktop".into()));
        assert!(picker.error.is_none());
        assert!(!picker.available(&picker.selected));
        let _ = picker.key(Named::Escape);
        assert_eq!(picker.selected, picker.active);
    }
}
