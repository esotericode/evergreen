// SPDX-License-Identifier: GPL-3.0-or-later
//! Draw the network button and the list of networks.
use super::{
    Event, Failure, Form, List, PASSWORD, Part, Secret, Wifi, field, plausible,
    state::{Access, Current, Key, Link, Network, Phase, Radio},
};
use crate::{
    Message, SEMIBOLD,
    direction::{Direction, flow},
    pointer, tasks, volume,
};
use evergreen_settings::theme;
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill,
    widget::{
        button, column, container, image, keyed_column, mouse_area, scrollable, space, stack, text,
        text_input,
    },
    window,
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::LazyLock,
};

pub const WIDTH: u32 = 336;
const EDGE: u32 = 8;
const HEAD: u32 = 52;
const CURRENT: u32 = 56;
const LABEL: u32 = 32;
const NOTE: u32 = 40;
const ROW: u32 = 38;
const GAP: u32 = 2;
/// A row with the reason why it did not work.
const FAILED: u32 = 56;
const FORM: u32 = 124;
const PROBLEM: u32 = 24;
/// Eight networks, and half of the next one to show that there are more.
const MOST: u32 = 8 * (ROW + GAP) + ROW / 2;
/// The taskbar and a gap at either end.
const AROUND: u32 = 68;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Glyph {
    Unknown,
    Offline,
    Joining,
    Bars(u8),
    LimitedBars(u8),
    UsedBars(u8),
    Cable,
    LimitedCable,
    Lock,
    Show,
    Hide,
}

const ARCS: [&str; 3] = [
    "M8.6 15.6a4.8 4.8 0 0 1 6.8 0",
    "M5.6 12.4a9 9 0 0 1 12.8 0",
    "M2.6 9.2a13.3 13.3 0 0 1 18.8 0",
];

impl Glyph {
    fn draw(self) -> image::Handle {
        const BRIGHT: &str = "#edf1f6";
        const DIM: &str = "#646b73";
        let fan = |bars: u8, color: &str| {
            let dot = if bars == 0 { DIM } else { color };
            let arcs: String = (0_u8..)
                .zip(ARCS)
                .map(|(i, arc)| {
                    let color = if i < bars { color } else { DIM };
                    format!(r#"<path d="{arc}" stroke="{color}"/>"#)
                })
                .collect();
            format!(r#"{arcs}<circle cx="12" cy="19" r="1.5" fill="{dot}" stroke="none"/>"#)
        };
        let line = |path: &str, color: &str| format!(r#"<path d="{path}" stroke="{color}"/>"#);
        // Leave a gap around the mark, on whatever color is behind it.
        let limited = |inner: String| {
            format!(
                r##"<mask id="a" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24"><rect width="24" height="24" fill="white" stroke="none"/><rect x="15.4" y="10" width="7.2" height="14" rx="3.6" fill="black" stroke="none"/></mask><g mask="url(#a)">{inner}</g><path d="M19 13.2v4.6M19 21.6v.1" stroke="#ffcf8a" stroke-width="2.6"/>"##
            )
        };
        let socket = "M4 5h16v11h-3.5v3.5h-9V16H4zM8.5 5v4M12 5v4M15.5 5v4";
        let eye = "M2.5 12C5 7.5 8.3 5.5 12 5.5S19 7.5 21.5 12C19 16.5 15.7 18.5 12 18.5S5 16.5 2.5 12zM15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0";
        let body = match self {
            Self::Unknown => fan(0, DIM),
            Self::Offline => fan(0, DIM) + &line("M4.5 4.5l15 15", BRIGHT),
            // The dot is lit and the waves are still to come.
            Self::Joining => {
                fan(0, DIM)
                    + &format!(r#"<circle cx="12" cy="19" r="2.2" fill="{BRIGHT}" stroke="none"/>"#)
            }
            Self::Bars(bars) => fan(bars, BRIGHT),
            Self::UsedBars(bars) => fan(bars, "#88caff"),
            Self::LimitedBars(bars) => limited(fan(bars, BRIGHT)),
            Self::Cable => line(socket, BRIGHT),
            Self::LimitedCable => limited(line(socket, BRIGHT)),
            Self::Lock => line(
                "M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2zM7 10V7a5 5 0 0 1 10 0v3",
                "#bbc5d1",
            ),
            Self::Show => line(eye, "#bbc5d1"),
            Self::Hide => line(eye, "#bbc5d1") + &line("M4.5 4.5l15 15", BRIGHT),
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round">{body}</svg>"#
        );
        evergreen_settings::icons::svg(svg.as_bytes()).expect("built-in icon")
    }

    fn image(self, size: u32) -> image::Image {
        use Glyph::*;
        const ALL: [Glyph; 17] = [
            Unknown,
            Offline,
            Joining,
            Bars(1),
            Bars(2),
            Bars(3),
            LimitedBars(1),
            LimitedBars(2),
            LimitedBars(3),
            UsedBars(1),
            UsedBars(2),
            UsedBars(3),
            Cable,
            LimitedCable,
            Lock,
            Show,
            Hide,
        ];
        static IMAGES: LazyLock<[image::Handle; ALL.len()]> =
            LazyLock::new(|| ALL.map(Glyph::draw));
        let at = ALL.iter().position(|glyph| *glyph == self).unwrap_or(0);
        image(IMAGES[at].clone()).width(size).height(size)
    }
}

fn explain(failure: Failure) -> &'static str {
    match failure {
        Failure::Password => "The network did not accept this password",
        Failure::Unsure => "Could not connect. Check the password",
        Failure::Address => "The network did not answer in time",
        Failure::Range => "The network is out of range",
        Failure::Denied => "This account may not change networks",
        Failure::Unsaved => "Connected, but could not be saved",
        Failure::Other => "Could not connect",
    }
}

fn press(id: window::Id, part: Part) -> Message {
    Message::Network(Event::Press(id, part))
}

fn hash(key: &Key) -> u64 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

fn small<'a>(value: impl text::IntoFragment<'a>, color: Color) -> text::Text<'a> {
    text(value)
        .size(13)
        .color(color)
        .wrapping(text::Wrapping::None)
}

fn action(
    id: window::Id,
    label: &'static str,
    width: u32,
    part: Option<Part>,
    (selected, primary): (bool, bool),
) -> Element<'static, Message> {
    let usable = part.is_some();
    let label = text(label).size(14).wrapping(text::Wrapping::None);
    button(container(label).center_x(width).center_y(32))
        .padding(0)
        .on_press_maybe(part.map(|part| press(id, part)))
        .style(move |_, status| {
            let rest = if primary && usable {
                theme::SELECTED
            } else {
                theme::RAISED
            };
            let border = match (selected, primary && usable) {
                (true, _) => theme::ring(true),
                (_, true) => theme::ring(true).width(1),
                _ => theme::ring(true).width(1).color(theme::EDGE),
            };
            button::Style {
                text_color: if usable { Color::WHITE } else { theme::MUTED },
                border,
                ..Default::default()
            }
            .with_background(theme::fill(
                rest,
                selected,
                status == button::Status::Hovered,
                status == button::Status::Pressed,
            ))
        })
        .into()
}

fn switch(id: window::Id, on: bool, selected: bool, dir: Direction) -> Element<'static, Message> {
    let knob = container(space()).width(14).height(14).style(|_| {
        container::Style {
            border: Border::default().rounded(7),
            ..Default::default()
        }
        .background(Color::WHITE)
    });
    let track = container(knob)
        .width(38)
        .height(20)
        .padding(3)
        .align_x(if on { dir.opposite() } else { dir }.start())
        .style(move |_| {
            container::Style {
                border: Border::default().rounded(10),
                ..Default::default()
            }
            .background(if on {
                Color::from_rgb8(77, 134, 184)
            } else {
                theme::TRACK
            })
        });
    button(track)
        .padding(4)
        .on_press(press(id, Part::Switch))
        .style(move |_, status| {
            button::Style {
                border: theme::ring(selected),
                ..Default::default()
            }
            .with_background(theme::fill(
                theme::SURFACE,
                false,
                status == button::Status::Hovered,
                status == button::Status::Pressed,
            ))
        })
        .into()
}

impl List {
    /// The top and height of each row, below each other.
    pub(super) fn tops(&self, failure: Option<&(Option<Key>, Failure)>) -> Vec<(Key, u32, u32)> {
        let mut top = 0;
        self.rows
            .iter()
            .map(|network| {
                let failed = failure.is_some_and(|(key, _)| key.as_ref() == Some(&network.key));
                let height = match (self.asks(&network.key), failed) {
                    (true, true) => FORM + PROBLEM,
                    (true, false) => FORM,
                    (false, true) => FAILED,
                    (false, false) => ROW,
                };
                let row = (network.key.clone(), top, height);
                top += height + GAP;
                row
            })
            .collect()
    }
}

impl Wifi {
    /// The button on the taskbar.
    pub fn button(
        &self,
        enabled: bool,
        selected: bool,
        compact: bool,
    ) -> Element<'static, Message> {
        let width = if compact { 28 } else { 34 };
        let joining = self.joining.is_some();
        let glyph = match self.snapshot.link {
            _ if joining => Glyph::Joining,
            Link::Unknown => Glyph::Unknown,
            Link::Offline => Glyph::Offline,
            Link::Joining => Glyph::Joining,
            Link::Wifi {
                bars,
                limited: false,
            } => Glyph::Bars(bars),
            Link::Wifi { bars, .. } => Glyph::LimitedBars(bars),
            Link::Cable { limited: false } => Glyph::Cable,
            Link::Cable { .. } => Glyph::LimitedCable,
        };
        button(container(glyph.image(20)).center_x(width).center_y(32))
            .padding(0)
            .on_press_maybe(enabled.then_some(Message::Network(Event::Open)))
            .style(move |_, state| volume::surface(state, selected, false))
            .into()
    }

    fn note(&self) -> Option<&'static str> {
        let list = self.list.as_ref()?;
        let current = self.current().is_some();
        Some(match self.snapshot.radio {
            _ if self.snapshot.link == Link::Unknown => "The network service does not answer",
            Radio::Missing if matches!(self.snapshot.link, Link::Cable { .. }) => {
                "Connected by cable"
            }
            Radio::Missing => "This computer has no Wi-Fi adapter",
            Radio::Blocked => "A switch or key on this computer turned it off",
            _ if !self.on() => "Turn it on to see networks nearby",
            _ if !list.rows.is_empty() => return None,
            _ if !self.snapshot.searched => "Looking for networks…",
            _ if current => "No other networks nearby",
            _ => "No networks nearby",
        })
    }

    /// Everything but the rows.
    fn frame(&self) -> u32 {
        let current = self.on() && self.current().is_some();
        let label = current && self.note().is_none();
        HEAD + if current { CURRENT } else { 0 }
            + if label {
                LABEL
            } else {
                EDGE * u32::from(current)
            }
            + EDGE
    }

    pub(super) fn fitting(&self) -> u32 {
        let body = match (&self.list, self.note()) {
            (Some(list), None) => {
                let rows = list.tops(self.failure.as_ref());
                let total = rows.last().map_or(0, |(_, top, height)| top + height);
                total.min(MOST)
            }
            _ => NOTE,
        };
        let most = if self.output == 0 {
            u32::MAX
        } else {
            self.output.saturating_sub(AROUND).max(240)
        };
        (self.frame() + body).min(most)
    }

    /// The height left for the rows.
    pub(super) fn room(&self) -> u32 {
        self.fitting().saturating_sub(self.frame())
    }

    fn selected(&self, part: &Part) -> bool {
        self.list
            .as_ref()
            .is_some_and(|list| list.focus.as_ref() == Some(part))
    }

    fn connection(
        &self,
        id: window::Id,
        current: &Current,
        dir: Direction,
    ) -> Element<'static, Message> {
        let joining = current.phase == Phase::Joining;
        let status = match current.phase {
            Phase::Joining => "Connecting…",
            Phase::Connected => "Connected",
            Phase::Limited => "Connected, no internet",
            Phase::Portal => "Sign in with a browser",
        };
        let glyph = if joining {
            Glyph::Joining
        } else {
            Glyph::UsedBars(current.network.bars)
        };
        let name = title(&current.network.name, 142., true);
        let label = column![name, small(status, theme::MUTED)]
            .spacing(1)
            .align_x(dir.start())
            .width(Fill)
            .clip(true);
        let leave = action(
            id,
            if joining { "Cancel" } else { "Disconnect" },
            96,
            Some(Part::Leave),
            (self.selected(&Part::Leave), false),
        );
        container(
            flow![dir, glyph.image(20), label, leave]
                .spacing(12)
                .align_y(Center),
        )
        .padding([0, 10])
        .width(Fill)
        .center_y(CURRENT)
        .style(card)
        .into()
    }

    fn row(&self, id: window::Id, network: &Network, dir: Direction) -> Element<'static, Message> {
        let part = Part::Row(network.key.clone());
        let selected = self.selected(&part);
        let failure = self.problem(&network.key);
        let usable = network.saved || network.key.access != Access::Other;
        let hint = if network.saved {
            Some("Saved")
        } else {
            (!usable).then_some("Not supported yet")
        };
        let room = match hint {
            None => 230.,
            Some("Saved") => 184.,
            Some(_) => 116.,
        };
        let name = title(&network.name, room, false);
        let label = column![name]
            .push(failure.map(|failure| small(explain(failure), theme::ERROR)))
            .spacing(1)
            .align_x(dir.start())
            .width(Fill)
            .clip(true);
        // Under an explanation there is no room beside the name.
        let hint = hint.filter(|_| failure.is_none());
        let lock = container((network.key.access != Access::Open).then(|| Glyph::Lock.image(14)))
            .width(14);
        let content = flow![
            dir,
            Glyph::Bars(network.bars).image(20),
            label,
            hint.map(|hint| small(hint, theme::MUTED)),
            lock
        ]
        .spacing(12)
        .align_y(Center)
        .height(Fill);
        let height = if failure.is_some() { FAILED } else { ROW };
        button(content)
            .padding([0, 10])
            .width(Fill)
            .height(height)
            .on_press_maybe(usable.then(|| press(id, part)))
            .style(move |_, status| {
                button::Style {
                    text_color: if usable { Color::WHITE } else { theme::MUTED },
                    border: theme::ring(selected),
                    ..Default::default()
                }
                .with_background(theme::fill(
                    theme::SURFACE,
                    selected,
                    status == button::Status::Hovered,
                    status == button::Status::Pressed,
                ))
            })
            .into()
    }

    fn problem(&self, key: &Key) -> Option<Failure> {
        self.failure
            .as_ref()
            .filter(|(failed, _)| failed.as_ref() == Some(key))
            .map(|(_, failure)| *failure)
    }

    fn form<'a>(
        &self,
        id: window::Id,
        network: &Network,
        form: &'a Form,
        dir: Direction,
    ) -> Element<'a, Message> {
        let failure = self.problem(&network.key);
        let head = flow![
            dir,
            Glyph::Bars(network.bars).image(20),
            container(title(&network.name, 250., true))
                .width(Fill)
                .align_x(dir.start())
                .clip(true)
        ]
        .spacing(12)
        .align_y(Center)
        .height(ROW);
        let input = text_input("Password", &form.password.0)
            .id(PASSWORD)
            .secure(!form.visible)
            .size(14)
            .line_height(iced::Pixels(18.))
            .padding(dir.opposite().padding(10., 40.).top(8).bottom(8))
            .align_x(dir.start())
            .on_input(move |value| Message::Network(Event::Password(id, Secret(value))))
            .style(move |theme, status| {
                let mut style = theme::field(theme, status);
                if failure.is_some() {
                    style.border = style.border.color(theme::ERROR).width(1.5);
                }
                style
            });
        let shown = self.selected(&Part::Show);
        let eye = button(
            container(
                if form.visible {
                    Glyph::Hide
                } else {
                    Glyph::Show
                }
                .image(18),
            )
            .center(28),
        )
        .padding(0)
        .on_press(press(id, Part::Show))
        .style(move |_, status| {
            button::Style {
                border: theme::ring(shown),
                ..Default::default()
            }
            .with_background(theme::fill(
                Color::TRANSPARENT,
                shown,
                status == button::Status::Hovered,
                status == button::Status::Pressed,
            ))
        });
        let eye = container(eye)
            .width(Fill)
            .align_x(dir.opposite().start())
            .center_y(34)
            .padding([0, 4]);
        let ready = plausible(&form.password.0);
        let buttons = flow![
            dir,
            space::horizontal(),
            action(
                id,
                "Cancel",
                84,
                Some(Part::Cancel),
                (self.selected(&Part::Cancel), false)
            ),
            action(
                id,
                if failure.is_some() {
                    "Try again"
                } else {
                    "Connect"
                },
                90,
                ready.then_some(Part::Join),
                (self.selected(&Part::Join), true)
            )
        ]
        .spacing(8);
        let problem = failure.map(|failure| {
            container(small(explain(failure), theme::ERROR))
                .width(Fill)
                .align_x(dir.start())
                .center_y(PROBLEM)
        });
        container(
            column![
                head,
                stack![field::watch(id, input), eye],
                problem,
                space().height(8),
                buttons
            ]
            .width(Fill),
        )
        .padding([0, 10])
        .width(Fill)
        .height(FORM + if failure.is_some() { PROBLEM } else { 0 })
        .style(card)
        .into()
    }

    pub fn popup(&self, id: window::Id, dir: Direction) -> Element<'_, Message> {
        let Some(list) = &self.list else {
            return space().into();
        };
        let name = match (&self.failure, self.snapshot.radio) {
            (Some((None, failure)), _) => text(explain(*failure)).color(theme::ERROR),
            (_, Radio::Missing) => text("Network"),
            _ => text("Wi-Fi"),
        };
        let switched = matches!(self.snapshot.radio, Radio::On | Radio::Off)
            .then(|| switch(id, self.on(), self.selected(&Part::Switch), dir));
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
        let mut content = column![head].width(Fill);
        let current = self.current().filter(|_| self.on());
        if let Some(current) = &current {
            content = content.push(self.connection(id, current, dir));
        }
        if let Some(note) = self.note() {
            if current.is_some() {
                content = content.push(space().height(EDGE));
            }
            content = content.push(
                container(text(note).size(14).color(theme::MUTED))
                    .width(Fill)
                    .align_x(dir.start())
                    .padding([0, 10])
                    .center_y(NOTE),
            );
        } else {
            if current.is_some() {
                content = content.push(
                    container(small("Other networks", theme::MUTED))
                        .width(Fill)
                        .align_x(dir.start())
                        .padding([0, 10])
                        .center_y(LABEL),
                );
            }
            // Follow the network, not the position. Otherwise a press on one
            // row could finish on another.
            let rows = keyed_column(list.rows.iter().map(|network| {
                let row = match list.form.as_ref().filter(|form| form.key == network.key) {
                    Some(form) => self.form(id, network, form, dir),
                    None => self.row(id, network, dir),
                };
                (hash(&network.key), row)
            }))
            .spacing(GAP)
            .width(WIDTH - 2 * EDGE);
            let region = list.id.clone();
            content = content.push(
                scrollable(mouse_area(rows).on_enter(Message::Network(Event::Touch(id))))
                    .id(list.id.clone())
                    .width(Fill)
                    .height(self.room())
                    .direction(theme::scrollbar(3))
                    .style(theme::scroller)
                    .on_scroll(move |view| {
                        Message::Scroll(id, region.clone(), view.absolute_offset().y)
                    }),
            );
        }
        pointer::ordered(
            container(content)
                .padding([0, EDGE as u16])
                .width(Fill)
                .height(Fill)
                .style(crate::popup_style)
                .into(),
        )
    }
}

fn title(name: &str, width: f32, strong: bool) -> text::Text<'static> {
    let font = if strong {
        SEMIBOLD
    } else {
        iced::Font::DEFAULT
    };
    text(tasks::layout::fitted(name, width, 14., font).into_owned())
        .size(14)
        .font(font)
        .shaping(text::Shaping::Advanced)
        .wrapping(text::Wrapping::None)
}

fn card(_: &iced::Theme) -> container::Style {
    container::Style {
        border: Border::default().rounded(theme::RADIUS),
        ..Default::default()
    }
    .background(theme::CARD)
}
