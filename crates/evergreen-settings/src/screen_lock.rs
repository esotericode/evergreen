// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    Message, Preferences,
    chrome::{self, Actions, Fit, MUTED, SEMIBOLD},
    config::{self, ScreenLock},
    power::Interval,
};
use iced::{
    Center, Element, Fill, Task,
    keyboard::key::Named,
    widget::{button, column, container, row, text},
};

#[derive(Default)]
pub struct Editor {
    pub(super) saved: ScreenLock,
    selected: ScreenLock,
    keyboard: bool,
    pub menu: chrome::Dropdown,
    pub error: Option<&'static str>,
}

impl Editor {
    pub fn reload(&mut self, saved: ScreenLock) {
        if self.saved != saved {
            self.menu.dismiss();
            self.saved = saved;
            self.selected = saved;
            self.error = None;
        }
    }

    pub fn timeout(&mut self, minutes: u8) {
        self.menu.set(false);
        self.keyboard = false;
        if self.selected.automatic {
            self.selected.idle_minutes = minutes;
            self.error = None;
        }
    }

    pub fn key(&mut self, key: Named) {
        let choices = ScreenLock::MINUTES;
        let index = choices
            .iter()
            .position(|&v| v == self.selected.idle_minutes)
            .unwrap();
        match key {
            Named::Escape => self.selected = self.saved,
            Named::Space => self.selected.automatic = !self.selected.automatic,
            Named::Home => self.timeout(choices[0]),
            Named::End => self.timeout(choices[choices.len() - 1]),
            Named::ArrowLeft | Named::ArrowUp if index > 0 => self.timeout(choices[index - 1]),
            Named::ArrowRight | Named::ArrowDown if index + 1 < choices.len() => {
                self.timeout(choices[index + 1])
            }
            _ => return,
        }
        self.keyboard = !matches!(key, Named::Escape | Named::Space);
        self.error = None;
    }

    pub fn save(&mut self) -> Option<Task<Message>> {
        let (saved, selected) = (self.saved, self.selected);
        if saved == selected {
            return None;
        }
        self.error = None;
        Some(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    config::save_screen_lock(saved, selected).map(|_| selected)
                })
                .await
                .unwrap_or(Err("Could not save settings"))
            },
            Message::LockSaved,
        ))
    }
}

impl Preferences {
    pub fn screen_lock(&self, fit: Fit) -> Element<'_, Message> {
        let editor = &self.lock;
        let selected = editor.selected;
        let enabled = selected.automatic;
        let editable = self.active.is_some() && self.invalid.is_none() && !self.saving;
        let dirty = selected != editor.saved;
        let tight = fit.compact || fit.size.height < 420.;
        let inset: u16 = if tight { 5 } else { 16 };
        let explanation = if !enabled {
            "Lock the screen yourself before stepping away. It will stay unlocked after sleep or a user switch."
        } else if tight || fit.narrow {
            "Locks on sleep or user switch."
        } else if selected.idle_minutes == 0 {
            "Still locks before sleep and when switching users."
        } else {
            "Locks before sleep and when switching users."
        };
        let caption = text(explanation)
            .size(13)
            .color(if enabled { MUTED } else { chrome::ERROR });
        let label = column![text("Lock automatically").size(14).font(SEMIBOLD), caption]
            .spacing(4)
            .width(Fill);
        let toggle = button(
            row![config::theme::checkbox(enabled), label]
                .spacing(12)
                .width(Fill),
        )
        .padding(inset)
        .on_press_maybe(editable.then_some(Message::Key(Named::Space)))
        .style(|_, status| chrome::row_style(false, status));

        let mut controls = column![toggle];
        if enabled {
            let value = Interval(u16::from(selected.idle_minutes) * 60);
            let size = if tight || fit.narrow { 13 } else { 14 };
            let delay: Element<'_, Message> = if editable {
                let options = ScreenLock::MINUTES
                    .iter()
                    .map(|&minutes| Interval(u16::from(minutes) * 60))
                    .collect();
                let input = chrome::select(
                    options,
                    value,
                    editor.keyboard,
                    selected.idle_minutes != editor.saved.idle_minutes,
                    |v| Message::Timeout((v.0 / 60) as u8),
                    [Message::TimeoutMenu(true), Message::TimeoutMenu(false)],
                )
                .text_size(size)
                .padding([if tight { 4 } else { 8 }, 12]);
                editor.menu.show(input)
            } else {
                text(value.to_string()).size(size).color(MUTED).into()
            };
            controls = controls.push(chrome::line()).push(
                container(
                    row![
                        text("Lock after inactivity")
                            .size(size)
                            .font(SEMIBOLD)
                            .width(Fill),
                        container(delay).width(if fit.narrow { 110 } else { 160 })
                    ]
                    .spacing(12)
                    .align_y(Center),
                )
                .padding(inset),
            );
        }

        let body = column![chrome::card(controls)]
            .push(
                (!tight || !enabled)
                    .then(|| chrome::note("Lock anytime with Super+L or Start → Lock.")),
            )
            .spacing(if tight { 6 } else { 14 });
        chrome::page(
            fit,
            chrome::WIDTH,
            chrome::heading(fit, "Screen Lock", None),
            body.into(),
            Some(Actions::new(
                self.invalid.or(editor.error),
                self.saving,
                self.active.is_some(),
                editable && dirty,
                dirty,
                "",
            )),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_only_changes_idle_and_manual_keeps_the_timeout() {
        let mut editor = Editor::default();
        editor.key(Named::End);
        assert!(editor.selected.automatic);
        assert_eq!(editor.selected.idle_ms(), None);
        editor.key(Named::ArrowLeft);
        editor.key(Named::Space);
        editor.key(Named::Home);
        assert_eq!(editor.selected.idle_minutes, 60);
        assert_eq!(editor.selected.idle_ms(), None);
        editor.key(Named::Space);
        assert_eq!(editor.selected.idle_ms(), Some(3_600_000));
        editor.reload(ScreenLock::default());
        assert_ne!(editor.selected, editor.saved);
        editor.key(Named::Escape);
        assert_eq!(editor.selected, editor.saved);
        assert!(editor.save().is_none());
    }
}
