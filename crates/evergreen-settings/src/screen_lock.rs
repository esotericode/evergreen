// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    Message, Preferences,
    chrome::{self, ACCENT, Actions, Fit, MUTED, SEMIBOLD, Symbol},
    config::{self, ScreenLock},
};
use iced::{
    Border, Center, Element, Fill, Task,
    keyboard::key::Named,
    widget::{button, column, container, row, text},
};

#[derive(Default)]
pub struct Editor {
    saved: ScreenLock,
    selected: ScreenLock,
    pub error: Option<&'static str>,
}

impl Editor {
    pub fn reload(&mut self, saved: ScreenLock) {
        if self.saved != saved {
            self.saved = saved;
            self.selected = saved;
            self.error = None;
        }
    }

    pub fn timeout(&mut self, minutes: u8) {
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
            Named::ArrowLeft if index > 0 => self.timeout(choices[index - 1]),
            Named::ArrowRight if index + 1 < choices.len() => self.timeout(choices[index + 1]),
            Named::ArrowUp if index >= 4 => self.timeout(choices[index - 4]),
            Named::ArrowDown if index < 4 => self.timeout(choices[index + 4]),
            _ => return,
        }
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

fn duration(minutes: u8) -> String {
    match minutes {
        0 => "Never".into(),
        60 => "1 hour".into(),
        n => format!("{n} min"),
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
        let inset: u16 = if tight { 5 } else { 14 };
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
        let label = column![text("Lock automatically").size(15).font(SEMIBOLD), caption]
            .spacing(4)
            .width(Fill);
        let toggle = button(
            row![chrome::checkbox(enabled), label]
                .spacing(12)
                .width(Fill),
        )
        .padding(inset)
        .on_press_maybe(editable.then_some(Message::Key(Named::Space)))
        .style(|_, status| chrome::row_style(false, status));

        let mut controls = column![toggle];
        if enabled {
            let choice = |minutes| {
                let current = selected.idle_minutes == minutes;
                let label = text(duration(minutes)).size(if fit.narrow { 13 } else { 14 });
                button(container(label).center_x(Fill))
                    .width(Fill)
                    .padding([if tight { 4 } else { 9 }, 2])
                    .on_press_maybe(editable.then_some(Message::Timeout(minutes)))
                    .style(move |_, status| {
                        let mut style = chrome::row_style(current, status);
                        style.border = Border::default().rounded(6).width(1.).color(if current {
                            ACCENT
                        } else {
                            chrome::LINE
                        });
                        if current {
                            style.text_color = ACCENT;
                        }
                        style
                    })
            };
            let gap = if tight || fit.narrow { 4 } else { 8 };
            let mut times = column![
                text("Lock after inactivity")
                    .size(if tight { 13 } else { 14 })
                    .font(SEMIBOLD)
            ]
            .spacing(gap);
            for group in ScreenLock::MINUTES.chunks(4) {
                times = times
                    .push(row(group.iter().map(|&minutes| choice(minutes).into())).spacing(gap));
            }
            controls = controls
                .push(chrome::line())
                .push(container(times).padding(inset));
        }

        let shortcut = row![
            chrome::symbol(Symbol::Lock, 17),
            text("Lock anytime with Super+L or Start → Lock.")
                .color(MUTED)
                .size(13)
        ]
        .spacing(9)
        .align_y(Center);
        let body = column![chrome::card(controls)]
            .push((!tight || !enabled).then_some(container(shortcut).padding([0, 4])))
            .spacing(if tight { 6 } else { 16 });
        let error = self.invalid.or(editor.error);
        let status = if let Some(error) = error {
            error.into()
        } else if self.saving {
            "Saving…".into()
        } else if dirty && fit.narrow {
            "Not applied".into()
        } else {
            let saved = if !editor.saved.automatic {
                "Manual only".into()
            } else if editor.saved.idle_minutes == 0 {
                "Sleep and user switch only".into()
            } else {
                format!(
                    "After {} of inactivity",
                    duration(editor.saved.idle_minutes)
                )
            };
            if dirty {
                format!("Saved setting · {saved}")
            } else {
                saved
            }
        };
        chrome::page(
            fit,
            chrome::WIDTH,
            chrome::heading(fit, "Screen Lock", None),
            body.into(),
            Some(Actions {
                status,
                error: error.is_some(),
                ready: editable && dirty,
                dirty: dirty && !self.saving,
            }),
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
