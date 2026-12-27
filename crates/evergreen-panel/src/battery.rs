// SPDX-License-Identifier: GPL-3.0-or-later
//! The battery beside the clock and the popup with its exact charge.
mod warning;
use crate::{
    Message, SEMIBOLD,
    controls::{glyph, small},
    direction::{Direction, flow},
    objects::{Properties, get},
    volume,
};
use evergreen_settings::theme;
use iced::{
    Alignment::Center,
    Color, Element, Fill,
    widget::{button, column, container, image, text},
};
use iced_exwlshell::reexport::LayerSize;
pub use warning::{Alarm, Ending, Gadget, Gadgets};

pub const SIZE: LayerSize = LayerSize::px(312, 76);

const BRIGHT: &str = "#edf1f6";
const DIM: &str = "#646b73";
const PLUGGED: &str = "#88caff";
const LOW: &str = "#ffc47a";
const CRITICAL: &str = "#ff8f80";

/// What the power service calls the state of a battery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    Charging,
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    #[default]
    Fine,
    Low,
    Critical,
    /// The service acts within seconds.
    Empty,
}

/// One reading of all batteries together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Battery {
    charge: u8,
    plugged: bool,
    state: State,
    level: Level,
    /// Minutes until it is full or empty, if the service can tell.
    minutes: Option<u32>,
    ending: Ending,
}

impl Battery {
    /// No reading if the computer has no battery. An error if it makes no
    /// sense, so a wrong charge is never shown.
    pub fn read(on_battery: bool, device: &Properties) -> Result<Option<Self>, ()> {
        if !get::<bool>(device, "IsPresent").ok_or(())? {
            return Ok(None);
        }
        let charge = get::<f64>(device, "Percentage").ok_or(())?;
        if !(0.0..=100.0).contains(&charge) {
            return Err(());
        }
        let state = match get::<u32>(device, "State") {
            Some(1) => State::Charging,
            Some(4) => State::Full,
            _ => State::Idle,
        };
        let level = match get::<u32>(device, "WarningLevel") {
            // The service has its own limits. It also warns if a charger is
            // too weak to keep up, and never while the battery charges.
            Some(3) => Level::Low,
            Some(4) => Level::Critical,
            Some(5) => Level::Empty,
            _ => Level::Fine,
        };
        let time = match state {
            _ if on_battery => "TimeToEmpty",
            State::Charging => "TimeToFull",
            _ => "",
        };
        Ok(Some(Self {
            charge: charge.round() as u8,
            plugged: !on_battery,
            state,
            level,
            minutes: get::<i64>(device, time)
                .and_then(|seconds| u32::try_from(seconds / 60).ok())
                .and_then(estimate),
            ending: Ending::default(),
        }))
    }

    pub fn low(&self) -> bool {
        self.level != Level::Fine
    }

    pub fn ends(self, ending: Ending) -> Self {
        Self { ending, ..self }
    }

    fn detail(&self) -> String {
        let time = self.minutes.map(duration);
        match (self.plugged, self.state, time) {
            (false, _, Some(time)) => format!("On battery, about {time} left"),
            (false, _, None) => "On battery".into(),
            (true, State::Charging, Some(time)) => format!("Charging, full in about {time}"),
            (true, State::Charging, None) => "Charging".into(),
            (true, State::Full, _) => "Fully charged".into(),
            (true, State::Idle, _) if self.low() => "The charger is too weak".into(),
            (true, State::Idle, _) => "Plugged in, not charging".into(),
        }
    }

    fn draw(&self) -> image::Handle {
        let (line, fill) = match self.level {
            Level::Critical | Level::Empty => (CRITICAL, CRITICAL),
            Level::Low => (LOW, LOW),
            Level::Fine if self.plugged => (BRIGHT, PLUGGED),
            Level::Fine => (BRIGHT, BRIGHT),
        };
        // A little always shows, so a low battery never looks unreadable.
        let width = 13.4 * f32::from(self.charge.max(6)) / 100.;
        let body = format!(
            r#"{CASE}<rect x="4" y="9" width="{width}" height="6" rx=".8" fill="{fill}" stroke="none"/>"#
        );
        glyph(&if self.plugged {
            // It has the place of the terminal, so the whole charge stays
            // visible. Leave a gap on whatever color is behind it.
            let bolt = "M21.2 5.4L17 12.4h2.6l-1 6.2 4.6-7.6h-2.8z";
            format!(
                r##"<mask id="a" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24"><rect width="24" height="24" fill="white"/><path d="{bolt}" fill="black" stroke="black" stroke-width="2.4"/></mask><g mask="url(#a)" stroke="{line}">{body}</g><path d="{bolt}" fill="{line}"/>"##
            )
        } else {
            format!(r#"<g stroke="{line}">{body}{TERMINAL}</g>"#)
        })
    }
}

const CASE: &str = r#"<path d="M4 6.4h13.4q2.4 0 2.4 2.4v6.4q0 2.4-2.4 2.4H4q-2.4 0-2.4-2.4V8.8q0-2.4 2.4-2.4z" stroke-width="1.6"/>"#;
const TERMINAL: &str = r#"<path d="M22.4 10.4v3.2"/>"#;

/// The service's estimates move all the time. Long ones do not need minutes.
fn estimate(minutes: u32) -> Option<u32> {
    match minutes {
        0 => None,
        1..60 => Some(minutes),
        // Nothing useful lasts longer than this.
        60..=2880 => Some((minutes + 5) / 10 * 10),
        _ => None,
    }
}

fn duration(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// What the taskbar knows. It draws a symbol once per reading.
#[derive(Default)]
pub struct Meter {
    seen: Option<(Option<Battery>, image::Handle)>,
}

impl Meter {
    /// A computer without a battery shows none, and so does one that never
    /// had a reading. A battery that stops answering stays in its place.
    pub fn update(&mut self, reading: Result<Option<Battery>, ()>) {
        self.seen = match reading {
            Ok(None) => None,
            Err(()) if self.seen.is_none() => None,
            Err(()) => {
                let symbol = format!(r#"<g stroke="{DIM}">{CASE}{TERMINAL}</g>"#);
                Some((None, glyph(&symbol)))
            }
            Ok(Some(battery)) => {
                let symbol = battery.draw();
                Some((Some(battery), symbol))
            }
        };
    }

    pub fn present(&self) -> bool {
        self.seen.is_some()
    }

    pub fn button(
        &self,
        enabled: bool,
        selected: bool,
        compact: bool,
    ) -> Option<Element<'static, Message>> {
        let (_, symbol) = self.seen.as_ref()?;
        let width = if compact { 28 } else { 34 };
        let symbol = image(symbol.clone()).width(22).height(22);
        Some(
            button(container(symbol).center_x(width).center_y(32))
                .padding(0)
                .on_press_maybe(enabled.then_some(Message::BatteryOpen))
                .style(move |_, state| volume::surface(state, selected, false))
                .into(),
        )
    }

    pub fn popup(&self, dir: Direction) -> Element<'static, Message> {
        let (charge, detail) = match &self.seen {
            Some((Some(battery), _)) => (format!("{}%", battery.charge), battery.detail()),
            _ => ("Battery".into(), "The charge is not available".into()),
        };
        let symbol = self
            .seen
            .as_ref()
            .map(|(_, symbol)| image(symbol.clone()).width(36).height(36));
        let label = column![
            text(charge).size(18).font(SEMIBOLD).color(Color::WHITE),
            small(detail, theme::MUTED)
        ]
        .spacing(2)
        .align_x(dir.start())
        .width(Fill);
        container(flow![dir, symbol, label].spacing(14).align_y(Center))
            .padding([0, 18])
            .width(Fill)
            .center_y(Fill)
            .style(crate::popup_style)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::Variant;

    fn device(charge: f64, state: u32, warning: u32, empty: i64, full: i64) -> Properties {
        let own = |value: Variant<'_>| value.try_to_owned().unwrap();
        [
            ("IsPresent", own(true.into())),
            ("Percentage", own(charge.into())),
            ("State", own(state.into())),
            ("WarningLevel", own(warning.into())),
            ("TimeToEmpty", own(empty.into())),
            ("TimeToFull", own(full.into())),
        ]
        .map(|(key, value)| (key.to_owned(), value))
        .into()
    }

    #[test]
    fn details_name_the_source_and_the_time() {
        let detail = |on_battery, device: &Properties| {
            let battery = Battery::read(on_battery, device).unwrap().unwrap();
            format!("{} {}", battery.charge, battery.detail())
        };
        for (on_battery, device, shown) in [
            (
                true,
                device(72.6, 2, 1, 11_460, 0),
                "73 On battery, about 3 h 10 min left",
            ),
            (true, device(100., 2, 1, 0, 0), "100 On battery"),
            (true, device(0., 2, 4, 59, 0), "0 On battery"),
            (
                true,
                device(9., 2, 3, 1_500, 0),
                "9 On battery, about 25 min left",
            ),
            (
                false,
                device(40., 1, 1, 0, 3_600),
                "40 Charging, full in about 1 h",
            ),
            (false, device(40., 1, 1, 0, 0), "40 Charging"),
            (false, device(100., 4, 1, 0, 0), "100 Fully charged"),
            (
                false,
                device(80., 5, 1, 0, 0),
                "80 Plugged in, not charging",
            ),
            // An old estimate says nothing useful.
            (
                false,
                device(80., 2, 1, 900_000, 0),
                "80 Plugged in, not charging",
            ),
            (false, device(4., 2, 4, 0, 0), "4 The charger is too weak"),
        ] {
            assert_eq!(detail(on_battery, &device), shown);
        }
    }

    #[test]
    fn a_wrong_or_missing_charge_is_not_shown() {
        for bad in [f64::NAN, f64::INFINITY, -1., 101.] {
            assert!(Battery::read(true, &device(bad, 2, 1, 0, 0)).is_err());
        }
        assert!(Battery::read(true, &Properties::new()).is_err());
        let mut absent = device(50., 0, 1, 0, 0);
        absent.insert(
            "IsPresent".into(),
            Variant::from(false).try_to_owned().unwrap(),
        );
        assert_eq!(Battery::read(false, &absent), Ok(None));
    }

    #[test]
    fn only_a_battery_that_was_there_can_be_unavailable() {
        let mut meter = Meter::default();
        meter.update(Err(()));
        assert!(!meter.present());
        meter.update(Battery::read(true, &device(50., 2, 1, 0, 0)));
        assert!(meter.present());
        meter.update(Err(()));
        assert!(meter.present());
        meter.update(Ok(None));
        assert!(!meter.present());
    }

    #[test]
    fn the_service_sets_the_level() {
        let level = |on_battery, warning| {
            Battery::read(on_battery, &device(5., 2, warning, 0, 0))
                .unwrap()
                .unwrap()
                .level
        };
        assert_eq!(level(true, 1), Level::Fine);
        assert_eq!(level(true, 3), Level::Low);
        assert_eq!(level(true, 4), Level::Critical);
        assert_eq!(level(true, 5), Level::Empty);
        assert_eq!(level(false, 1), Level::Fine);
        // It turns the computer off all the same.
        assert_eq!(level(false, 4), Level::Critical);
    }
}
