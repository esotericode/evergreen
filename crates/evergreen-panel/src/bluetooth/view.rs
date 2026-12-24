// SPDX-License-Identifier: GPL-3.0-or-later
//! Draw the Bluetooth button and the list of devices.
use super::{
    Bluetooth, Event, Failure, Look, Part, Question, Search, Step,
    state::{Device, Kind, Radio},
};
use crate::{
    Message, SEMIBOLD, controls,
    controls::{card, glyph, small, title},
    direction::{Direction, flow},
    pointer, volume,
};
use evergreen_settings::theme;
use iced::{
    Alignment::Center,
    Color, Element, Fill,
    widget::{button, column, container, image, scrollable, space, text},
    window,
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::LazyLock,
};
use zbus::OwnedObjectPath;

pub const WIDTH: u32 = 336;
const EDGE: u32 = 8;
const HEAD: u32 = 52;
const NOTE: u32 = 40;
const ROW: u32 = 38;
const GAP: u32 = 2;
/// A row with a second line, such as the state or a problem.
const TALL: u32 = 56;
const LINE: u32 = 20;
const CODE: u32 = 34;
/// The name, a line, the buttons and the space around them.
const FORM: u32 = ROW + LINE + 8 + 32 + 10;
/// Eight devices, and half of the next one to show that there are more.
const MOST: u32 = 8 * (ROW + GAP) + ROW / 2;
/// The taskbar and a gap at either end.
const AROUND: u32 = 68;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Device(OwnedObjectPath),
    Search,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Glyph {
    Off,
    On,
    Connected,
    Device(Kind),
    InUse(Kind),
    Search,
    Remove,
}

const KINDS: [Kind; 8] = [
    Kind::Headphones,
    Kind::Speaker,
    Kind::Mouse,
    Kind::Keyboard,
    Kind::Gamepad,
    Kind::Phone,
    Kind::Computer,
    Kind::Other,
];
const RUNE: &str = "M7.2 7.2l9.6 9.6L12 21.5v-19l4.8 4.7-9.6 9.6";

fn shape(kind: Kind) -> &'static str {
    match kind {
        Kind::Headphones => {
            "M4 15.5V13a8 8 0 0 1 16 0v2.5M4 14h2.5q1 0 1 1v4q0 1-1 1H6q-2 0-2-2zM20 14h-2.5q-1 0-1 1v4q0 1 1 1h.5q2 0 2-2z"
        }
        Kind::Speaker => {
            "M8 3h8q2 0 2 2v14q0 2-2 2H8q-2 0-2-2V5q0-2 2-2zM15.2 14.5a3.2 3.2 0 1 1-6.4 0a3.2 3.2 0 1 1 6.4 0M12 7.1v.1"
        }
        Kind::Mouse => "M12 3a5 5 0 0 1 5 5v8a5 5 0 0 1-10 0V8a5 5 0 0 1 5-5zM12 7v3.5",
        Kind::Keyboard => {
            "M4.5 6h15q2 0 2 2v8q0 2-2 2h-15q-2 0-2-2V8q0-2 2-2zM6.5 10v.1M10.2 10v.1M13.8 10v.1M17.5 10v.1M8 14h8"
        }
        Kind::Gamepad => {
            "M7.5 7h9q4 0 4.6 5l.5 3.6q.3 2.4-1.7 2.4-1.2 0-2.1-1.3L16.5 15h-9l-1.3 1.7Q5.3 18 4.1 18q-2 0-1.7-2.4L2.9 12Q3.5 7 7.5 7zM8 9.7v2.8M6.6 11.1h2.8M15 10v.1M17.2 12v.1"
        }
        Kind::Phone => "M9 2.5h6q2 0 2 2v15q0 2-2 2H9q-2 0-2-2v-15q0-2 2-2zM11 18.5h2",
        Kind::Computer => "M5 4.5h14q2 0 2 2V14q0 2-2 2H5q-2 0-2-2V6.5q0-2 2-2zM8.5 20h7M12 16v4",
        Kind::Other => RUNE,
    }
}

impl Glyph {
    fn draw(self) -> image::Handle {
        const BRIGHT: &str = "#edf1f6";
        const DIM: &str = "#646b73";
        const QUIET: &str = "#bbc5d1";
        let line = |path: &str, color: &str| format!(r#"<path d="{path}" stroke="{color}"/>"#);
        glyph(&match self {
            Self::Off => line(RUNE, DIM) + &line("M4.5 4.5l15 15", BRIGHT),
            Self::On => line(RUNE, BRIGHT),
            Self::Connected => {
                let dot = |x| format!(r#"<circle cx="{x}" cy="12" r="1.5" fill="{BRIGHT}"/>"#);
                line(RUNE, BRIGHT) + &dot("3.6") + &dot("20.4")
            }
            Self::Device(kind) => line(shape(kind), QUIET),
            Self::InUse(kind) => line(shape(kind), "#88caff"),
            Self::Search => line("M16.5 10.5a6 6 0 1 1-12 0a6 6 0 1 1 12 0M15 15l5 5", QUIET),
            Self::Remove => line(
                "M5 7h14M10 7V4.5h4V7M7 7l.8 12.5h8.4L17 7M10.4 10.8v5M13.6 10.8v5",
                QUIET,
            ),
        })
    }

    fn image(self, size: u32) -> image::Image {
        type Images = Vec<(Glyph, image::Handle)>;
        static IMAGES: LazyLock<Images> = LazyLock::new(|| {
            [
                Glyph::Off,
                Glyph::On,
                Glyph::Connected,
                Glyph::Search,
                Glyph::Remove,
            ]
            .into_iter()
            .chain(KINDS.map(Glyph::Device))
            .chain(KINDS.map(Glyph::InUse))
            .map(|glyph| (glyph, glyph.draw()))
            .collect()
        });
        let found = IMAGES.iter().find(|(glyph, _)| *glyph == self);
        image(found.unwrap_or(&IMAGES[0]).1.clone())
            .width(size)
            .height(size)
    }
}

fn explain(failure: Failure, new: bool) -> &'static str {
    match failure {
        Failure::Away => "No answer. Is it on and nearby?",
        Failure::Refused => "The device refused",
        Failure::Keys if new => "The codes did not match",
        Failure::Keys => "Forget it here and pair it again",
        Failure::Useless => "This computer cannot use it",
        Failure::Busy => "Busy. Try again in a moment",
        Failure::Unconnected => "Paired, but could not connect",
        Failure::Cancelled | Failure::Other if new => "Could not pair",
        Failure::Cancelled | Failure::Other => "Could not connect",
    }
}

fn press(id: window::Id, part: Part) -> Message {
    Message::Bluetooth(Event::Press(id, part))
}

fn hash(row: &Row) -> u64 {
    let mut hasher = DefaultHasher::new();
    row.hash(&mut hasher);
    hasher.finish()
}

impl Bluetooth {
    /// The button on the taskbar.
    pub fn button(
        &self,
        enabled: bool,
        selected: bool,
        compact: bool,
    ) -> Element<'static, Message> {
        let width = if compact { 28 } else { 34 };
        let glyph = if !self.on() {
            Glyph::Off
        } else if self.snapshot.known.iter().any(|device| device.connected) {
            Glyph::Connected
        } else {
            Glyph::On
        };
        button(container(glyph.image(20)).center_x(width).center_y(32))
            .padding(0)
            .on_press_maybe(enabled.then_some(Message::Bluetooth(Event::Open)))
            .style(move |_, state| volume::surface(state, selected, false))
            .into()
    }

    fn problem(&self, path: &OwnedObjectPath) -> Option<Failure> {
        self.failure
            .as_ref()
            .filter(|(failed, _)| failed.as_ref() == Some(path))
            .map(|(_, failure)| *failure)
    }

    /// The top and height of each row, below each other.
    pub(super) fn tops(&self) -> Vec<(Row, u32, u32)> {
        let Some(list) = self.list.as_ref().filter(|_| self.on()) else {
            return Vec::new();
        };
        let device = |device: &&Device| {
            let height = match self.look(device) {
                Look::Idle if self.problem(&device.path).is_some() => TALL,
                Look::Idle => ROW,
                Look::Connected | Look::Busy => TALL,
                Look::Asking => FORM + CODE,
                Look::Forgetting => FORM,
            };
            (Row::Device(device.path.clone()), height)
        };
        let (known, nearby) = self.devices();
        let nothing = list.search == Search::Over && nearby.is_empty();
        let search = if list.search == Search::Running || nothing {
            TALL
        } else {
            ROW
        };
        let mut top = 0;
        known
            .iter()
            .map(device)
            .chain([(Row::Search, search)])
            .chain(nearby.iter().map(device))
            .map(|(row, height)| {
                let place = (row, top, height);
                top += height + GAP;
                place
            })
            .collect()
    }

    fn note(&self) -> Option<&'static str> {
        match self.snapshot.radio {
            Radio::Missing => Some("The Bluetooth adapter is gone"),
            Radio::Blocked => Some("A switch or key on this computer turned it off"),
            _ if !self.on() => Some("Turn it on to connect devices"),
            _ => None,
        }
    }

    pub(super) fn fitting(&self) -> u32 {
        let body = match (&self.list, self.note()) {
            (Some(list), None) => {
                let last = list.tops.last();
                last.map_or(0, |(_, top, height)| top + height).min(MOST)
            }
            _ => NOTE,
        };
        let most = if self.output == 0 {
            u32::MAX
        } else {
            self.output.saturating_sub(AROUND).max(240)
        };
        (HEAD + body + EDGE).min(most)
    }

    /// The height left for the rows.
    pub(super) fn room(&self) -> u32 {
        self.fitting().saturating_sub(HEAD + EDGE)
    }

    fn selected(&self, part: &Part) -> bool {
        self.list
            .as_ref()
            .is_some_and(|list| list.focus.as_ref() == Some(part))
            // Show where the arrows are while it searches, too.
            && (self.usable(part) || *part == Part::Search)
    }

    fn action(
        &self,
        id: window::Id,
        label: &'static str,
        width: u32,
        part: Part,
        primary: bool,
    ) -> Element<'static, Message> {
        let look = (self.selected(&part), primary);
        let message = self.usable(&part).then(|| press(id, part));
        controls::action(label, width, message, look)
    }

    /// In use, or on its way there.
    fn active(&self, id: window::Id, device: &Device, dir: Direction) -> Element<'static, Message> {
        let doing = self.doing(&device.path).map(|doing| doing.step);
        let status = match (doing, device.battery) {
            (Some(Step::Pairing), _) => "Pairing…".into(),
            (Some(Step::Connecting), _) => "Connecting…".into(),
            (Some(Step::Leaving), _) => "Disconnecting…".into(),
            (Some(Step::Forgetting), _) => "Removing…".into(),
            (None, Some(battery)) => format!("Battery {battery}%"),
            (None, None) => "Connected".into(),
        };
        let icon = if doing.is_none() {
            Glyph::InUse(device.kind)
        } else {
            Glyph::Device(device.kind)
        };
        let label = match doing {
            None => Some("Disconnect"),
            Some(Step::Pairing | Step::Connecting) => Some("Cancel"),
            Some(Step::Leaving | Step::Forgetting) => None,
        };
        let room = if label.is_some() { 142. } else { 246. };
        let name = column![title(&device.name, room, true), small(status, theme::MUTED)]
            .spacing(1)
            .align_x(dir.start())
            .width(Fill)
            .clip(true);
        let leave = label.map(|label| {
            let part = Part::Leave(device.path.clone());
            self.action(id, label, 96, part, false)
        });
        container(
            flow![dir, icon.image(20), name, leave]
                .spacing(12)
                .align_y(Center),
        )
        .padding([0, 10])
        .width(Fill)
        .center_y(TALL)
        .style(card)
        .into()
    }

    fn idle(
        &self,
        id: window::Id,
        device: &Device,
        new: bool,
        dir: Direction,
    ) -> Element<'static, Message> {
        let part = Part::Device(device.path.clone());
        let failure = self.problem(&device.path);
        let name = column![title(&device.name, if new { 246. } else { 206. }, false)]
            .push(failure.map(|failure| small(explain(failure, new), theme::ERROR)))
            .spacing(1)
            .align_x(dir.start())
            .width(Fill)
            .clip(true);
        let remove = (!new).then(|| {
            let part = Part::Remove(device.path.clone());
            let selected = self.selected(&part);
            button(container(Glyph::Remove.image(16)).center(28))
                .padding(0)
                .on_press(press(id, part))
                .style(move |_, status| surface(status, selected, Color::TRANSPARENT))
        });
        let content = flow![dir, Glyph::Device(device.kind).image(20), name, remove]
            .spacing(12)
            .align_y(Center)
            .height(Fill);
        let selected = self.selected(&part);
        button(content)
            .padding(
                dir.opposite()
                    .padding(10., if new { 10. } else { 5. })
                    .top(0)
                    .bottom(0),
            )
            .width(Fill)
            .height(if failure.is_some() { TALL } else { ROW })
            .on_press(press(id, part))
            .style(move |_, status| surface(status, selected, theme::SURFACE))
            .into()
    }

    /// A row that waits for an answer.
    fn form(
        &self,
        id: window::Id,
        device: &Device,
        question: Option<&Question>,
        dir: Direction,
    ) -> Element<'static, Message> {
        let part = |part: fn(OwnedObjectPath) -> Part| part(device.path.clone());
        let words = match question {
            None => "Forget this device?",
            Some(Question::Same(_)) => "Does the device show the same number?",
            Some(Question::Type { .. }) => "Type this on the device, then press Enter",
        };
        let code = question.map(|question| {
            let (code, typed) = match question {
                Question::Same(number) => (format!("{number:06}"), 0),
                Question::Type { code, typed } => (code.clone(), usize::from(*typed)),
            };
            let split = code
                .char_indices()
                .nth(typed)
                .map_or(code.len(), |(at, _)| at);
            let digits = |digits: &str, color| {
                text(digits.to_owned())
                    .size(22)
                    .font(SEMIBOLD)
                    .color(color)
                    .wrapping(text::Wrapping::None)
            };
            // Digits run left to right in every language.
            container(iced::widget::row![
                digits(&code[..split], theme::MUTED),
                digits(&code[split..], Color::WHITE)
            ])
            .width(Fill)
            .align_x(dir.start())
            .center_y(CODE)
        });
        let answers = match question {
            None => flow![
                dir,
                space::horizontal(),
                self.action(id, "Cancel", 84, part(Part::Keep), false),
                self.action(id, "Forget", 84, part(Part::Forget), false)
            ],
            Some(Question::Same(_)) => flow![
                dir,
                space::horizontal(),
                self.action(id, "Cancel", 84, part(Part::Leave), false),
                self.action(id, "Pair", 84, part(Part::Agree), true)
            ],
            Some(Question::Type { .. }) => flow![
                dir,
                space::horizontal(),
                self.action(id, "Cancel", 84, part(Part::Leave), false)
            ],
        };
        let head = flow![
            dir,
            Glyph::Device(device.kind).image(20),
            container(title(&device.name, 250., true))
                .width(Fill)
                .align_x(dir.start())
                .clip(true)
        ]
        .spacing(12)
        .align_y(Center)
        .height(ROW);
        container(column![
            head,
            container(small(words, theme::MUTED))
                .width(Fill)
                .align_x(dir.start())
                .center_y(LINE),
            code,
            space().height(8),
            answers.spacing(8)
        ])
        .padding([0, 10])
        .width(Fill)
        .height(if question.is_some() {
            FORM + CODE
        } else {
            FORM
        })
        .style(card)
        .into()
    }

    fn finder(
        &self,
        id: window::Id,
        state: Search,
        none: bool,
        dir: Direction,
    ) -> Element<'static, Message> {
        let running = state == Search::Running;
        let (label, hint) = match state {
            Search::Running => (
                "Looking for new devices…",
                Some("Set the device to pairing mode"),
            ),
            Search::Over if none => ("Look again", Some("No new devices found")),
            _ => ("Look for new devices", None),
        };
        let height = if hint.is_some() { TALL } else { ROW };
        let label = column![text(label).size(14).wrapping(text::Wrapping::None)]
            .push(hint.map(|hint| small(hint, theme::MUTED)))
            .spacing(1)
            .align_x(dir.start())
            .width(Fill);
        let content = flow![dir, Glyph::Search.image(20), label]
            .spacing(12)
            .align_y(Center)
            .height(Fill);
        let selected = self.selected(&Part::Search);
        button(content)
            .padding([0, 10])
            .width(Fill)
            .height(height)
            .on_press_maybe((!running).then(|| press(id, Part::Search)))
            .style(move |_, status| surface(status, selected, theme::SURFACE))
            .into()
    }

    pub fn popup(&self, id: window::Id, dir: Direction) -> Element<'_, Message> {
        let Some(list) = &self.list else {
            return space().into();
        };
        let name = match &self.failure {
            Some((None, _)) => text("Could not switch Bluetooth").color(theme::ERROR),
            _ => text("Bluetooth"),
        };
        let switched = matches!(self.snapshot.radio, Radio::On | Radio::Off).then(|| {
            let selected = self.selected(&Part::Switch);
            controls::switch(self.on(), selected, dir, press(id, Part::Switch))
        });
        let head = container(
            flow![
                dir,
                container(name.size(15).font(SEMIBOLD))
                    .width(Fill)
                    .align_x(dir.start()),
                switched
            ]
            .align_y(Center),
        )
        .padding([0, 10])
        .center_y(HEAD);
        let body: Element<'_, Message> = if let Some(note) = self.note() {
            container(text(note).size(14).color(theme::MUTED))
                .width(Fill)
                .align_x(dir.start())
                .padding([0, 10])
                .center_y(NOTE)
                .into()
        } else {
            let (known, nearby) = self.devices();
            let device = |device: &&Device, new| {
                let row = match self.look(device) {
                    Look::Idle => self.idle(id, device, new, dir),
                    Look::Connected | Look::Busy => self.active(id, device, dir),
                    Look::Forgetting => self.form(id, device, None, dir),
                    Look::Asking => {
                        let question = self.doing(&device.path);
                        let question = question.and_then(|doing| doing.question.as_ref());
                        self.form(id, device, question, dir)
                    }
                };
                (hash(&Row::Device(device.path.clone())), row)
            };
            // Follow the device, not the position. Otherwise a press on one
            // row could finish on another.
            let rows = controls::keyed(
                known
                    .iter()
                    .map(|known| device(known, false))
                    .chain([(
                        hash(&Row::Search),
                        self.finder(id, list.search, nearby.is_empty(), dir),
                    )])
                    .chain(nearby.iter().map(|new| device(new, true))),
            )
            .spacing(GAP)
            .width(WIDTH - 2 * EDGE);
            let region = list.id.clone();
            scrollable(rows)
                .id(list.id.clone())
                .width(Fill)
                .height(self.room())
                .direction(theme::scrollbar(3))
                .style(theme::scroller)
                .on_scroll(move |view| {
                    Message::Scroll(id, region.clone(), view.absolute_offset().y)
                })
                .into()
        };
        pointer::ordered(
            container(column![head, body].width(Fill))
                .padding([0, EDGE as u16])
                .width(Fill)
                .height(Fill)
                .style(crate::popup_style)
                .into(),
        )
    }
}

fn surface(status: button::Status, selected: bool, rest: Color) -> button::Style {
    button::Style {
        text_color: Color::WHITE,
        border: theme::ring(selected),
        ..Default::default()
    }
    .with_background(theme::fill(
        rest,
        selected,
        status == button::Status::Hovered,
        status == button::Status::Pressed,
    ))
}
