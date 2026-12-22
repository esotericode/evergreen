// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    Message, Preferences,
    chrome::{self, ACCENT, Actions, Fit, MUTED, SEMIBOLD, Symbol},
    config::{self, Dimming, PowerState},
};
use iced::{
    Center, Element, Fill, Task,
    keyboard::key::Named,
    widget::{column, container, row, space, text},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Profile {
    #[default]
    Battery,
    Plugged,
}

impl Profile {
    fn value(self, settings: Dimming) -> u16 {
        match self {
            Self::Battery => settings.battery,
            Self::Plugged => settings.plugged,
        }
    }
}

#[derive(Default)]
pub struct Editor {
    saved: Dimming,
    selected: Dimming,
    profile: Profile,
    keyboard: bool,
    pub state: PowerState,
    pub error: Option<&'static str>,
}

impl Editor {
    pub fn reload(&mut self, saved: Dimming) {
        // A power source change should never move the keyboard cursor,
        // discard an edit or apply it to the other power profile.
        if self.saved != saved {
            self.saved = saved;
            self.selected = saved;
            self.error = None;
        }
    }

    pub fn choose(&mut self, profile: Profile, seconds: u16) {
        self.profile = profile;
        self.keyboard = false;
        match profile {
            Profile::Battery => self.selected.battery = seconds,
            Profile::Plugged => self.selected.plugged = seconds,
        }
        self.error = None;
    }

    pub fn key(&mut self, key: Named) {
        let choices = Dimming::SECONDS;
        let index = choices
            .iter()
            .position(|&v| v == self.profile.value(self.selected))
            .unwrap();
        match key {
            Named::Escape => self.selected = self.saved,
            Named::Tab => {
                self.profile = match self.profile {
                    Profile::Battery => Profile::Plugged,
                    Profile::Plugged => Profile::Battery,
                }
            }
            Named::ArrowUp => self.profile = Profile::Battery,
            Named::ArrowDown => self.profile = Profile::Plugged,
            Named::Home => self.choose(self.profile, choices[0]),
            Named::End => self.choose(self.profile, choices[choices.len() - 1]),
            Named::ArrowLeft if index > 0 => self.choose(self.profile, choices[index - 1]),
            Named::ArrowRight if index + 1 < choices.len() => {
                self.choose(self.profile, choices[index + 1])
            }
            _ => return,
        }
        self.error = None;
        self.keyboard = key != Named::Escape;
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
                    config::save_dimming(saved, selected).map(|_| selected)
                })
                .await
                .unwrap_or(Err("Could not save settings"))
            },
            Message::DimSaved,
        ))
    }
}

fn duration(seconds: u16, small: bool) -> String {
    match seconds {
        0 => "Never".into(),
        30 => if small { "30 s" } else { "30 sec" }.into(),
        n => format!("{} {}", n / 60, if small { "m" } else { "min" }),
    }
}

impl Preferences {
    pub fn power_editable(&self) -> bool {
        self.active.is_some()
            && self.invalid.is_none()
            && !self.saving
            && !matches!(
                self.power.state,
                PowerState::Unavailable | PowerState::NoBacklight
            )
    }

    pub fn power(&self, fit: Fit) -> Element<'_, Message> {
        let editor = &self.power;
        let editable = self.power_editable();
        let dirty = editor.saved != editor.selected;
        let tight = fit.size.height < 420.;
        let small = fit.size.width < 420.;
        let gap = if tight || small { 4 } else { 8 };
        let inset: u16 = if tight {
            5
        } else if small {
            9
        } else {
            16
        };
        let profile = |kind: Profile| {
            let (name, icon, source) = match kind {
                Profile::Battery => ("On battery", Symbol::Power, PowerState::Battery),
                Profile::Plugged => ("Plugged in", Symbol::Plug, PowerState::Plugged),
            };
            let selected = kind.value(editor.selected);
            let saved = kind.value(editor.saved);
            let title = row![
                chrome::symbol(icon, if tight { 16 } else { 19 }),
                text(name).size(if tight { 13 } else { 15 }).font(SEMIBOLD)
            ]
            .push((editor.state == source).then(|| text("In use").color(ACCENT).size(12)))
            .push(space::horizontal())
            .push((saved != selected && !small).then(|| {
                text(format!("Saved · {}", duration(saved, false)))
                    .color(MUTED)
                    .size(13)
            }))
            .align_y(Center)
            .spacing(if tight { 6 } else { 10 });
            let times = row(Dimming::SECONDS.into_iter().map(|seconds| {
                let current = seconds == selected;
                chrome::interval(
                    duration(seconds, small),
                    if small {
                        12
                    } else if tight {
                        13
                    } else {
                        14
                    },
                    tight,
                    current,
                    current && editor.keyboard && kind == editor.profile,
                    editable.then_some(Message::Dim(kind, seconds)),
                )
            }))
            .spacing(gap);
            container(column![title, times].spacing(if tight { 4 } else { 12 }))
                .padding(inset)
                .width(Fill)
        };
        let controls = chrome::card(column![
            profile(Profile::Battery),
            chrome::line(),
            profile(Profile::Plugged)
        ]);
        let note = "Move the pointer or press a key to restore brightness. Dimming leaves sleep and screen lock settings unchanged.";
        let body = column![controls]
            .push((!tight).then(|| container(text(note).size(13).color(MUTED)).padding([0, 4])))
            .spacing(16);
        let error = self.invalid.or(editor.error).or(match editor.state {
            PowerState::NoBacklight => Some("No supported backlight"),
            PowerState::Unavailable => Some("Power status unavailable"),
            PowerState::Failed => Some("Brightness change failed"),
            _ => None,
        });
        let status = if let Some(error) = error {
            error
        } else if self.saving {
            "Saving…"
        } else if dirty {
            "Not applied"
        } else if editor.saved == Dimming::default() {
            "Dimming off"
        } else {
            "Settings saved"
        };
        let heading = if tight {
            chrome::heading(fit, "Dim screen after inactivity", None)
        } else {
            chrome::heading(
                fit,
                "Power",
                Some("Dim the built-in screen after inactivity"),
            )
        };
        chrome::page(
            fit,
            chrome::WIDTH,
            heading,
            body.into(),
            Some(Actions {
                status: status.into(),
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
    fn changing_power_source_keeps_draft_and_keyboard_target() {
        let mut edit = Editor {
            state: PowerState::Plugged,
            ..Editor::default()
        };
        edit.key(Named::Home);
        edit.key(Named::Tab);
        edit.state = PowerState::Battery;
        edit.reload(Dimming::default());
        edit.key(Named::ArrowLeft);
        assert_eq!(
            edit.selected,
            Dimming {
                battery: 30,
                plugged: 600
            }
        );
        edit.key(Named::Escape);
        assert_eq!(edit.selected, Dimming::default());
        edit.choose(Profile::Battery, 60);
        edit.key(Named::ArrowRight);
        assert_eq!(
            edit.selected,
            Dimming {
                battery: 120,
                plugged: 0
            }
        );
    }
}
