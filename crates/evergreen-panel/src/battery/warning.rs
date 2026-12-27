// SPDX-License-Identifier: GPL-3.0-or-later
//! Say it before a battery runs out. The power service turns the computer off
//! or puts it to sleep by itself soon after its last level, without a word.
use super::{Battery, Level, duration};
use crate::{
    notifications::Change,
    objects::{Properties, get, line},
};
use std::time::Duration;

/// Numbers of our own cards. Screenshots have the first one.
const CARD: u32 = 1;
const GADGETS: std::ops::Range<u32> = 2..crate::notifications::FAILED;

/// What the power service does when the battery is empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ending {
    #[default]
    Unknown,
    Off,
    Sleep,
}

impl Ending {
    pub fn parse(action: &str) -> Self {
        match action {
            "PowerOff" => Self::Off,
            "Hibernate" | "HybridSleep" | "Suspend" => Self::Sleep,
            _ => Self::Unknown,
        }
    }
}

impl Battery {
    fn warning(&self) -> (&'static str, String) {
        let left = match self.minutes {
            Some(minutes) => format!("{}% left, about {}.", self.charge, duration(minutes)),
            None => format!("{}% left.", self.charge),
        };
        // It loses charge even with a charger that is too weak.
        let charger = if self.plugged {
            "a stronger charger"
        } else {
            "the charger"
        };
        let end = match self.ending {
            Ending::Off => "turns off",
            Ending::Sleep => "goes to sleep",
            Ending::Unknown => "stops",
        };
        // A card shows three lines. What happens comes before the numbers.
        match self.level {
            Level::Fine | Level::Low => {
                let text = format!("{left} Connect {charger} soon.");
                ("Battery is low", text)
            }
            Level::Critical => {
                let text = format!(
                    "This computer {end} by itself soon. Save your work and connect {charger}. {left}"
                );
                ("Battery is almost empty", text)
            }
            Level::Empty => {
                let title = match self.ending {
                    Ending::Off => "Turning off now",
                    Ending::Sleep => "Going to sleep now",
                    Ending::Unknown => "Battery is empty",
                };
                let text = format!(
                    "Connect {charger} right away, or this computer {end} in a few seconds."
                );
                (title, text)
            }
        }
    }
}

/// Warns once for each level on the way down. A charger starts over.
#[derive(Default)]
pub struct Alarm {
    told: Level,
}

impl Alarm {
    pub fn update(&mut self, reading: &Result<Option<Battery>, ()>) -> Option<Change> {
        let battery = match reading {
            // It may answer again in a moment.
            Err(()) => return None,
            Ok(battery) => battery.as_ref(),
        };
        let Some(battery) = battery.filter(|b| !b.plugged || b.level != Level::Fine) else {
            let told = std::mem::take(&mut self.told);
            return (told != Level::Fine).then_some(Change::Withdraw(CARD));
        };
        if self.told == Level::Fine && battery.level == Level::Fine {
            return None;
        }
        let new = battery.level > self.told;
        self.told = self.told.max(battery.level);
        let (title, body) = battery.warning();
        let stay = (self.told == Level::Low).then_some(Duration::from_secs(12));
        let card = Change::warning(CARD, title, body, Some(battery.draw()), stay);
        // The charge moves a little up and down near a level.
        match card {
            Change::Show(card) if !new && battery.level == self.told => Some(Change::Renew(card)),
            card => new.then_some(card),
        }
    }
}

/// A mouse, a headset or something else with a battery of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gadget {
    key: String,
    name: String,
    /// Some only know that they are low.
    charge: Option<u8>,
    low: bool,
}

impl Gadget {
    pub fn read(path: &str, device: &Properties) -> Option<Self> {
        // The computer's own batteries are in the other reading.
        if get::<bool>(device, "PowerSupply")? || !get::<bool>(device, "IsPresent")? {
            return None;
        }
        let charge = get::<f64>(device, "Percentage").filter(|p| (0.0..=100.0).contains(p))?;
        let charging = matches!(get::<u32>(device, "State"), Some(1 | 4 | 5));
        let warned = matches!(get::<u32>(device, "WarningLevel"), Some(3..=5));
        let exact = matches!(get::<u32>(device, "BatteryLevel"), None | Some(0 | 1));
        let text = |key| get::<&str>(device, key).map(line).filter(|t| !t.is_empty());
        Some(Self {
            key: text("Serial").unwrap_or_else(|| path.to_owned()),
            name: text("Model").unwrap_or_else(|| "A wireless device".into()),
            charge: exact.then_some(charge.round() as u8),
            // The service has no opinion about devices of unknown state. Zero
            // is what they report before the first reading.
            low: !charging && (warned || (exact && charge > 0. && charge <= 10.)),
        })
    }

    fn recovered(&self) -> bool {
        !self.low && self.charge.is_none_or(|charge| charge > 15)
    }
}

/// One warning for each until it was charged. Many devices leave and return
/// all day to save power.
#[derive(Default)]
pub struct Gadgets {
    told: Vec<(u32, String)>,
}

impl Gadgets {
    pub fn update(&mut self, devices: &[Gadget]) -> Vec<Change> {
        let mut changes = Vec::new();
        self.told.retain(|(id, key)| {
            let charged = devices.iter().any(|d| d.key == *key && d.recovered());
            if charged {
                changes.push(Change::Withdraw(*id));
            }
            !charged
        });
        for device in devices.iter().filter(|device| device.low) {
            if self.told.iter().any(|(_, key)| *key == device.key) {
                continue;
            }
            let free = |id: &u32| !self.told.iter().any(|(used, _)| used == id);
            let Some(id) = GADGETS.clone().find(free) else {
                break;
            };
            self.told.push((id, device.key.clone()));
            let title = format!("{} is low on battery", device.name);
            let body = match device.charge {
                Some(charge) => format!("{charge}% left. Charge it soon."),
                None => "Charge it soon.".into(),
            };
            let stay = Some(Duration::from_secs(12));
            changes.push(Change::warning(id, &title, body, None, stay));
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battery::State;
    use zbus::Variant;

    fn battery(level: Level, plugged: bool) -> Result<Option<Battery>, ()> {
        Ok(Some(Battery {
            charge: 5,
            plugged,
            state: State::Idle,
            level,
            minutes: Some(7),
            ending: Ending::Off,
        }))
    }

    #[test]
    fn each_level_warns_once_until_a_charger_comes() {
        use Level::{Critical, Empty, Fine, Low};
        let mut alarm = Alarm::default();
        let mut next = |level, plugged| match alarm.update(&battery(level, plugged)) {
            None => "",
            Some(Change::Show(_)) => "show",
            Some(Change::Renew(_)) => "renew",
            Some(Change::Withdraw(_)) => "withdraw",
            Some(other) => panic!("{other:?}"),
        };
        assert_eq!(next(Fine, false), "");
        assert_eq!(next(Low, false), "show");
        assert_eq!(next(Low, false), "renew");
        // Around a level the charge can go up again for a moment.
        assert_eq!(next(Fine, false), "");
        assert_eq!(next(Low, false), "renew");
        assert_eq!(next(Critical, false), "show");
        assert_eq!(next(Low, false), "");
        assert_eq!(next(Empty, false), "show");
        assert_eq!(next(Fine, true), "withdraw");
        assert_eq!(next(Fine, true), "");
        assert_eq!(next(Critical, false), "show");
        // A charger that cannot keep up does not save anything.
        assert_eq!(next(Critical, true), "renew");
        assert_eq!(next(Empty, true), "show");
    }

    #[test]
    fn a_silent_service_changes_nothing_and_a_missing_battery_ends_it() {
        let mut alarm = Alarm::default();
        assert!(alarm.update(&Err(())).is_none());
        assert!(alarm.update(&Ok(None)).is_none());
        assert!(alarm.update(&battery(Level::Low, false)).is_some());
        assert!(alarm.update(&Err(())).is_none());
        assert!(matches!(
            alarm.update(&Ok(None)),
            Some(Change::Withdraw(CARD))
        ));
    }

    #[test]
    fn warnings_say_what_will_happen() {
        let text = |level, plugged, ending: &str| {
            let mut battery = battery(level, plugged).unwrap().unwrap();
            battery.ending = Ending::parse(ending);
            let (title, body) = battery.warning();
            format!("{title}: {body}")
        };
        for (shown, expected) in [
            (
                text(Level::Low, false, "PowerOff"),
                "Battery is low: 5% left, about 7 min. Connect the charger soon.",
            ),
            (
                text(Level::Critical, false, "PowerOff"),
                "Battery is almost empty: This computer turns off by itself soon. Save your work and connect the charger. 5% left, about 7 min.",
            ),
            (
                text(Level::Critical, true, "Ignore"),
                "Battery is almost empty: This computer stops by itself soon. Save your work and connect a stronger charger. 5% left, about 7 min.",
            ),
            (
                text(Level::Empty, false, "HybridSleep"),
                "Going to sleep now: Connect the charger right away, or this computer goes to sleep in a few seconds.",
            ),
            (
                text(Level::Empty, true, "PowerOff"),
                "Turning off now: Connect a stronger charger right away, or this computer turns off in a few seconds.",
            ),
        ] {
            assert_eq!(shown, expected);
        }
    }

    fn gadget(charge: f64, state: u32, warning: u32, coarse: u32) -> Option<Gadget> {
        let own = |value: Variant<'_>| value.try_to_owned().unwrap();
        let device = [
            ("PowerSupply", own(false.into())),
            ("IsPresent", own(true.into())),
            ("Model", own("Mouse\u{202e}\n".into())),
            ("Percentage", own(charge.into())),
            ("State", own(state.into())),
            ("WarningLevel", own(warning.into())),
            ("BatteryLevel", own(coarse.into())),
        ]
        .map(|(key, value)| (key.to_owned(), value))
        .into();
        Gadget::read("/mouse", &device)
    }

    #[test]
    fn devices_are_low_by_their_own_measure() {
        let low = |charge, state, warning, coarse| gadget(charge, state, warning, coarse).unwrap();
        assert_eq!(low(50., 2, 1, 1).name, "Mouse");
        assert!(!low(50., 2, 1, 1).low);
        assert!(low(10., 0, 0, 1).low);
        assert!(!low(10., 1, 1, 1).low);
        assert!(!low(0., 0, 0, 1).low);
        // A coarse one has a made-up charge.
        assert_eq!(low(5., 2, 4, 4).charge, None);
        assert!(low(5., 2, 4, 4).low);
        assert!(gadget(f64::NAN, 2, 1, 1).is_none());
        assert!(Gadget::read("/none", &Properties::new()).is_none());
    }

    #[test]
    fn a_device_that_comes_and_goes_warns_once() {
        let mut gadgets = Gadgets::default();
        let low = [gadget(8., 2, 3, 1).unwrap()];
        assert!(matches!(gadgets.update(&low)[..], [Change::Show(_)]));
        assert!(gadgets.update(&[]).is_empty());
        assert!(gadgets.update(&low).is_empty());
        let charging = [gadget(9., 1, 1, 1).unwrap()];
        assert!(gadgets.update(&charging).is_empty());
        let full = [gadget(90., 2, 1, 1).unwrap()];
        assert!(matches!(gadgets.update(&full)[..], [Change::Withdraw(2)]));
        assert!(matches!(gadgets.update(&low)[..], [Change::Show(_)]));
    }
}
