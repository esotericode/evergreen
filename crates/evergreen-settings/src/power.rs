// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    Message, Preferences,
    chrome::{self, ACCENT, Actions, Fit, MUTED, SEMIBOLD, Symbol},
    config::{self, Delays, Power, PowerState},
};
use iced::{
    Border, Center, Color, Element, Fill, Task,
    keyboard::key::Named,
    widget::{column, container, pick_list, row, text},
};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Field {
    #[default]
    DimBattery,
    DimPlugged,
    OffBattery,
    OffPlugged,
    SleepBattery,
    SleepPlugged,
}

use Field::*;

impl Field {
    const ALL: [Self; 6] = [
        DimBattery,
        DimPlugged,
        OffBattery,
        OffPlugged,
        SleepBattery,
        SleepPlugged,
    ];

    fn options(self) -> &'static [u16] {
        match self {
            DimBattery | DimPlugged => &Delays::DIM,
            OffBattery | OffPlugged => &Delays::OFF,
            SleepBattery | SleepPlugged => &Delays::SLEEP,
        }
    }

    fn value(self, power: &mut Power) -> &mut u16 {
        match self {
            DimBattery => &mut power.dim.battery,
            DimPlugged => &mut power.dim.plugged,
            OffBattery => &mut power.off.battery,
            OffPlugged => &mut power.off.plugged,
            SleepBattery => &mut power.sleep.battery,
            SleepPlugged => &mut power.sleep.plugged,
        }
    }

    fn read(self, power: Power) -> u16 {
        match self {
            DimBattery => power.dim.battery,
            DimPlugged => power.dim.plugged,
            OffBattery => power.off.battery,
            OffPlugged => power.off.plugged,
            SleepBattery => power.sleep.battery,
            SleepPlugged => power.sleep.plugged,
        }
    }
}

#[derive(Default)]
pub struct Editor {
    saved: Power,
    selected: Power,
    field: Field,
    keyboard: bool,
    menu_open: bool,
    wrap_inputs: bool,
    pub dim: PowerState,
    pub off: PowerState,
    pub sleep: PowerState,
    pub error: Option<&'static str>,
}

impl Editor {
    pub fn reload(&mut self, saved: Power) {
        // A charger event must not move the cursor or discard a draft.
        if self.saved != saved {
            self.dismiss();
            self.saved = saved;
            self.selected = saved;
            self.error = None;
        }
    }

    fn available(&self, field: Field) -> bool {
        let state = match field {
            DimBattery | DimPlugged => self.dim,
            OffBattery | OffPlugged => self.off,
            SleepBattery | SleepPlugged => self.sleep,
        };
        matches!(
            state,
            PowerState::Battery | PowerState::Plugged | PowerState::Failed | PowerState::Blocked
        )
    }

    pub fn menu(&mut self, field: Option<Field>) {
        self.menu_open = field.is_some();
        if let Some(field) = field {
            self.keyboard = false;
            self.field = field;
        }
    }

    pub fn dismiss(&mut self) -> bool {
        // A pointer-opened Iced pick list otherwise keeps its overlay when
        // Escape reaches the page. Rebuild it only on keyboard dismissal.
        if std::mem::take(&mut self.menu_open) {
            self.wrap_inputs = !self.wrap_inputs;
            return true;
        }
        false
    }

    pub fn choose(&mut self, field: Field, seconds: u16) {
        self.menu(None);
        self.keyboard = false;
        if self.available(field) && field.options().contains(&seconds) {
            self.field = field;
            *field.value(&mut self.selected) = seconds;
            self.error = None;
        }
    }

    pub fn key(&mut self, key: Named) {
        let choices = self.field.options();
        let index = choices
            .iter()
            .position(|&v| v == self.field.read(self.selected))
            .unwrap();
        match key {
            Named::Escape => self.selected = self.saved,
            Named::Tab => {
                let fields = Field::ALL;
                let start = fields.iter().position(|&f| self.field == f).unwrap();
                if let Some(next) = (1..=fields.len())
                    .map(|i| fields[(start + i) % fields.len()])
                    .find(|&f| self.available(f))
                {
                    self.field = next;
                }
            }
            Named::ArrowUp | Named::ArrowDown => {
                // The same column two entries away is the next timer.
                // Skip rows that the current hardware cannot service.
                let fields = Field::ALL;
                let start = fields.iter().position(|&f| self.field == f).unwrap();
                let step = if key == Named::ArrowUp { -2 } else { 2 };
                let mut index = start;
                while let Some(i) = index.checked_add_signed(step).filter(|&i| i < fields.len()) {
                    if self.available(fields[i]) {
                        self.field = fields[i];
                        break;
                    }
                    index = i;
                }
            }
            Named::Home => self.choose(self.field, choices[0]),
            Named::End => self.choose(self.field, 0),
            Named::ArrowLeft if index > 0 => self.choose(self.field, choices[index - 1]),
            Named::ArrowRight if index + 1 < choices.len() => {
                self.choose(self.field, choices[index + 1])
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
                    config::save_power(saved, selected).map(|_| selected)
                })
                .await
                .unwrap_or(Err("Could not save settings"))
            },
            Message::PowerSaved,
        ))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Interval(u16);

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            0 => write!(f, "Never"),
            30 => write!(f, "30 sec"),
            3600 => write!(f, "1 hour"),
            n => write!(f, "{} min", n / 60),
        }
    }
}

impl Preferences {
    pub fn power_editable(&self) -> bool {
        self.active.is_some() && self.invalid.is_none() && !self.saving
    }

    pub fn power(&self, fit: Fit) -> Element<'_, Message> {
        let edit = &self.power;
        let editable = self.power_editable();
        let dirty = edit.saved != edit.selected;
        let tight = fit.size.height < 490.;
        let narrow = fit.size.width < 450.;
        let size = if tight || narrow { 12 } else { 14 };
        let inset = if tight {
            4
        } else if narrow {
            9
        } else {
            16
        };
        let gap = if narrow { 5 } else { 12 };
        let source = [edit.off, edit.dim, edit.sleep]
            .into_iter()
            .find(|v| matches!(v, PowerState::Battery | PowerState::Plugged))
            .unwrap_or_default();
        let header = |icon, name: &'static str, state| {
            let current = source == state;
            let label = text(name).font(SEMIBOLD).size(size).color(if current {
                ACCENT
            } else {
                Color::WHITE
            });
            let title = row![]
                .push((!narrow).then(|| chrome::symbol(icon, 18)))
                .push(label)
                .spacing(7)
                .align_y(Center);
            let mut column = column![title].align_x(Center).spacing(3);
            if !tight {
                column = column.push(
                    text(if current { "In use" } else { "" })
                        .size(12)
                        .color(MUTED),
                );
            }
            container(column).center_x(Fill)
        };
        let field = |field: Field| -> Element<'_, Message> {
            let value = Interval(field.read(edit.selected));
            let current = edit.field == field && edit.keyboard;
            let changed = field.read(edit.saved) != value.0;
            if !editable || !edit.available(field) {
                return container(text(value.to_string()).color(MUTED).size(size))
                    .center_x(Fill)
                    .into();
            }
            let options = field
                .options()
                .iter()
                .copied()
                .map(Interval)
                .collect::<Vec<_>>();
            let input = pick_list(options, Some(value), move |v| Message::Delay(field, v.0))
                .on_open(Message::DelayMenu(Some(field)))
                .on_close(Message::DelayMenu(None))
                .width(Fill)
                .text_size(size)
                .padding([if tight { 4 } else { 8 }, if narrow { 6 } else { 12 }])
                .style(move |theme, status| {
                    let mut style = pick_list::default(theme, status);
                    let hover = !matches!(status, pick_list::Status::Active);
                    style.background = if hover {
                        chrome::HOVER
                    } else if changed {
                        chrome::SELECTED
                    } else {
                        chrome::SURFACE
                    }
                    .into();
                    style.border = Border::default()
                        .rounded(6)
                        .width(if current { 2. } else { 1. })
                        .color(if current || changed || hover {
                            ACCENT
                        } else {
                            chrome::LINE
                        });
                    style.text_color = if changed { ACCENT } else { Color::WHITE };
                    style.handle_color = MUTED;
                    style
                })
                .menu_style(|theme| {
                    let mut style = iced::widget::overlay::menu::default(theme);
                    style.background = chrome::CARD.into();
                    style.text_color = Color::WHITE;
                    style.selected_background = chrome::SELECTED.into();
                    style.selected_text_color = ACCENT;
                    style.border = Border::default().rounded(6).width(1.).color(chrome::LINE);
                    style
                });
            // Iced 0.14 has no close command for a pick list. Changing the
            // parent resets its local overlay without dropping the draft.
            if edit.wrap_inputs {
                row![input].width(Fill).into()
            } else {
                input.into()
            }
        };
        let first = |label: &'static str| text(label).size(size).width(Fill);
        let headings = row![
            first(if narrow { "Idle" } else { "After inactivity" }).color(MUTED),
            header(Symbol::Power, "On battery", PowerState::Battery),
            header(Symbol::Plug, "Plugged in", PowerState::Plugged)
        ]
        .spacing(gap)
        .align_y(Center);
        let entry = |label, battery, plugged| {
            container(
                row![first(label).font(SEMIBOLD), field(battery), field(plugged)]
                    .align_y(Center)
                    .spacing(gap),
            )
            .padding(inset)
        };
        let card = chrome::card(column![
            container(headings).padding(inset),
            chrome::line(),
            entry("Dim screen", DimBattery, DimPlugged),
            chrome::line(),
            entry(
                if narrow {
                    "Screen off"
                } else {
                    "Turn screen off"
                },
                OffBattery,
                OffPlugged
            ),
            chrome::line(),
            entry(
                if narrow { "Sleep" } else { "Automatic sleep" },
                SleepBattery,
                SleepPlugged
            )
        ]);
        let wake_unlocked = edit.selected.sleep != Delays::default() && !self.lock.saved.automatic;
        let note = if wake_unlocked {
            "Automatic locking is off. The computer can wake without asking for a password."
        } else if [true, false].iter().any(|&battery| {
            matches!((edit.selected.off.delay(battery), edit.selected.dim.delay(battery)),
                (Some(off), Some(dim)) if off <= dim)
        }) {
            "When the screen turns off at or before the dimming time, it skips dimming. Sleep has its own timer."
        } else {
            "All timers start after your last activity. Never turns off that timer only. Choose whether to lock on wake in Screen Lock."
        };
        let body = column![card]
            .push(
                (fit.size.height >= 370.)
                    .then(|| container(text(note).size(13).color(MUTED)).padding([0, 4])),
            )
            .spacing(14);
        let error = self.invalid.or(edit.error).or(match (edit.dim, edit.off) {
            (PowerState::Failed, _) => Some("Brightness change failed"),
            (_, PowerState::Failed) => Some("Display power request failed"),
            _ if edit.sleep == PowerState::Failed => Some("Automatic sleep failed"),
            _ if !edit.available(OffBattery)
                && !edit.available(DimBattery)
                && !edit.available(SleepBattery) =>
            {
                Some("Power controls unavailable")
            }
            _ if !edit.available(DimBattery) => Some("Dimming unavailable"),
            _ if !edit.available(OffBattery) => Some("Screen off unavailable"),
            _ if !edit.available(SleepBattery) => Some("Sleep unavailable"),
            _ => None,
        });
        let status = if let Some(error) = error {
            error.to_owned()
        } else if self.saving {
            "Saving…".into()
        } else if wake_unlocked && fit.size.height < 370. {
            "No auto-lock".into()
        } else if dirty && !narrow && edit.field.read(edit.saved) != edit.field.read(edit.selected)
        {
            format!(
                "Not applied · Saved {}",
                Interval(edit.field.read(edit.saved))
            )
        } else if dirty {
            "Not applied".into()
        } else if edit.sleep == PowerState::Blocked {
            "Sleep postponed".into()
        } else if edit.saved == Power::default() {
            "All timers off".into()
        } else {
            "Settings saved".into()
        };
        chrome::page(
            fit,
            chrome::WIDTH,
            chrome::heading(fit, "Power", None),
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
    fn changing_power_source_keeps_draft_and_keyboard_target() {
        let mut edit = Editor {
            dim: PowerState::Plugged,
            off: PowerState::Plugged,
            ..Editor::default()
        };
        edit.key(Named::Home);
        edit.key(Named::Tab);
        edit.dim = PowerState::Battery;
        edit.reload(Power::default());
        edit.key(Named::ArrowLeft);
        edit.key(Named::ArrowDown);
        edit.key(Named::ArrowLeft);
        assert_eq!(
            edit.selected.dim,
            Delays {
                battery: 30,
                plugged: 600
            }
        );
        assert_eq!(
            edit.selected.off,
            Delays {
                battery: 0,
                plugged: 3600
            }
        );
        edit.key(Named::Escape);
        assert_eq!(edit.selected, Power::default());
    }

    #[test]
    fn sleep_has_independent_profiles_and_never_is_reachable_without_display_controls() {
        let mut edit = Editor {
            sleep: PowerState::Plugged,
            ..Editor::default()
        };
        edit.key(Named::ArrowDown);
        assert_eq!(edit.field, SleepBattery);
        edit.key(Named::Home);
        edit.key(Named::Tab);
        edit.key(Named::ArrowLeft);
        assert_eq!(
            edit.selected.sleep,
            Delays {
                battery: 60,
                plugged: 3600
            }
        );
        edit.sleep = PowerState::Failed;
        edit.key(Named::End);
        assert_eq!(edit.selected.sleep.plugged, 0);
        edit.key(Named::Escape);
        assert_eq!(edit.selected, Power::default());
    }

    #[test]
    fn skip_unavailable_controls_but_keep_other_timer_available() {
        let mut edit = Editor {
            dim: PowerState::NoBacklight,
            off: PowerState::Battery,
            ..Editor::default()
        };
        edit.key(Named::Tab);
        assert_eq!(edit.field, OffBattery);
        edit.key(Named::Home);
        edit.choose(DimBattery, 60);
        assert_eq!(edit.selected.off.battery, 30);
        assert_eq!(edit.selected.dim.battery, 0);
    }
}
