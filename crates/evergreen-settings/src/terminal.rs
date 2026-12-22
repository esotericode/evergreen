// SPDX-License-Identifier: GPL-3.0-or-later
//! The selection survives a catalogue refresh by desktop ID, never by index.
use super::{ACCENT, MUTED, Message, Preferences, config, footer, heading, rgb};
use config::desktop::Terminals;
use iced::{
    Border, Center, Color, Element, Fill, Size, Task,
    keyboard::key::Named,
    widget::{button, column, container, operation, row, scrollable, text},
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

    fn choice<'a>(
        &self,
        id: Option<&String>,
        name: &'a str,
        detail: Option<String>,
        compact: bool,
    ) -> Element<'a, Message> {
        let selected = self.selected.as_ref() == id;
        let current = self.active.as_ref() == id;
        let mut label = column![text(name).size(15).wrapping(text::Wrapping::None)]
            .width(Fill)
            .clip(true);
        if let Some(detail) = detail {
            label = label.push(
                text(detail)
                    .size(12)
                    .color(MUTED)
                    .wrapping(text::Wrapping::None),
            );
        }
        let ring = container(iced::widget::space())
            .width(16)
            .height(16)
            .style(move |_| {
                container::Style::default().border(
                    Border::default()
                        .rounded(10)
                        .width(if selected { 5 } else { 1 })
                        .color(if selected { ACCENT } else { MUTED }),
                )
            });
        let mut line = row![ring, label].spacing(12).align_y(Center);
        if current {
            line = line.push(text("Current").size(13).color(ACCENT));
        }
        button(container(line).center_y(Fill))
            .width(Fill)
            .height(if compact { 42 } else { 50 })
            .padding([2, 12])
            .on_press(Message::Terminal(id.cloned()))
            .style(move |_, status| {
                let color = match (selected, status) {
                    (_, button::Status::Pressed) => rgb(43, 65, 84),
                    (true, _) => rgb(45, 58, 72),
                    (false, button::Status::Hovered) => rgb(58, 58, 58),
                    _ => rgb(41, 41, 41),
                };
                button::Style {
                    background: Some(color.into()),
                    text_color: Color::WHITE,
                    border: Border::default().rounded(7),
                    ..Default::default()
                }
            })
            .into()
    }
}

impl Preferences {
    pub(super) fn terminal_ready(&self) -> bool {
        let picker = &self.terminal;
        self.active.is_some()
            && self.invalid.is_none()
            && !self.saving
            && picker.active != picker.selected
            && picker.available(&picker.selected)
    }

    pub(super) fn applications(&self, size: Size) -> Element<'_, Message> {
        let picker = &self.terminal;
        let compact = size.height < 368.;
        let narrow = size.width < 508.;
        let padding = if compact {
            8
        } else if narrow {
            12
        } else {
            24
        };
        let gap = if compact { 6 } else { 16 };
        let note = if narrow {
            "For Evergreen’s Terminal shortcuts."
        } else {
            "Choose which app opens from Evergreen’s Terminal shortcuts."
        };
        let header = column![
            heading("Default terminal", compact),
            text(note).size(if compact { 12 } else { 14 }).color(MUTED)
        ]
        .spacing(4);
        let mut list = column![].spacing(4);
        if let Some(Some(id)) = [&picker.selected, &picker.active]
            .into_iter()
            .find(|id| !picker.available(id))
        {
            list = list.push(
                container(text(format!("Unavailable · {id}")).size(13).color(MUTED)).padding(8),
            );
        }
        list = list.push(picker.choice(
            None,
            "Automatic",
            Some(picker.apps.automatic.clone()),
            compact,
        ));
        for app in &picker.apps.items {
            list = list.push(
                picker.choice(
                    Some(&app.id),
                    &app.name,
                    picker
                        .apps
                        .duplicates
                        .contains(&app.name)
                        .then(|| app.id.clone()),
                    compact,
                ),
            );
        }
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
        let body = scrollable(list).spacing(6).id("terminals").height(Fill);
        container(
            column![
                header,
                body,
                footer(status.into(), error.is_some(), self.terminal_ready())
            ]
            .spacing(gap),
        )
        .max_width(1000)
        .padding(padding)
        .center(Fill)
        .into()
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
