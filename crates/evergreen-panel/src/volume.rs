// SPDX-License-Identifier: GPL-3.0-or-later
//! The trial bar and its on-demand output volume surface.
use crate::{
    Message, SEMIBOLD,
    direction::{Direction, flow},
};
use evergreen_panel::audio::{Edit, Reading, Snapshot};
use evergreen_settings::theme;
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill,
    keyboard::key::Named,
    widget::{button, column, container, image, slider, text},
    window,
};
use iced_exwlshell::reexport::LayerSize;
use std::sync::LazyLock;

pub const SIZE: LayerSize = LayerSize::px(336, 106);

fn glyph(reading: Option<&Reading>) -> image::Handle {
    static ICONS: LazyLock<[image::Handle; 5]> = LazyLock::new(|| {
        let speaker = "M3 9H7L12 5V19L7 15H3Z";
        let waves = "M15.5 9A4.5 4.5 0 0 1 15.5 15";
        [
            theme::drawing(&format!("{speaker} M16 12H21"), "#abb4be"),
            theme::drawing(
                &format!("{speaker} M16 9.5L21 14.5 M21 9.5L16 14.5"),
                "#edf1f6",
            ),
            theme::drawing(speaker, "#edf1f6"),
            theme::drawing(&format!("{speaker} {waves}"), "#edf1f6"),
            theme::drawing(
                &format!("{speaker} {waves} M18.5 6A8.5 8.5 0 0 1 18.5 18"),
                "#edf1f6",
            ),
        ]
    });
    let index = match reading {
        Some(Reading::Output { muted: true, .. }) => 1,
        Some(r) => match r.percent() {
            None => 0,
            Some(0) => 2,
            Some(1..=49) => 3,
            _ => 4,
        },
        None => 0,
    };
    ICONS[index].clone()
}

pub fn speaker(
    snapshot: Option<&Snapshot>,
    enabled: bool,
    selected: bool,
) -> Element<'static, Message> {
    let icon = image(glyph(snapshot.map(|s| &s.reading)))
        .width(20)
        .height(20);
    button(container(icon).center_x(34).center_y(32))
        .padding(0)
        .on_press_maybe(enabled.then_some(Message::VolumeOpen))
        .style(move |_, state| surface(state, selected, false))
        .into()
}

fn surface(state: button::Status, selected: bool, inset: bool) -> button::Style {
    let color = match state {
        button::Status::Pressed => theme::PRESSED,
        button::Status::Hovered => theme::HOVER,
        _ if selected => theme::SELECTED,
        _ if inset => theme::CARD,
        _ => theme::BAR,
    };
    button::Style {
        border: Border::default()
            .rounded(5)
            .width(if selected { 1.5 } else { 0. })
            .color(theme::ACCENT),
        text_color: Color::WHITE,
        ..Default::default()
    }
    .with_background(color)
}

pub fn key(reading: &Reading, key: Named) -> Option<Edit> {
    use Named::*;
    let Reading::Output { muted, .. } = reading else {
        return None;
    };
    Some(match key {
        Enter | Space => Edit::Mute(!muted),
        ArrowUp | ArrowRight => Edit::Step(1),
        ArrowDown | ArrowLeft => Edit::Step(-1),
        PageUp => Edit::Step(10),
        PageDown => Edit::Step(-10),
        Home => Edit::Level(0),
        End => Edit::Level(100),
        _ => return None,
    })
}

pub fn popup(id: window::Id, snapshot: Option<&Snapshot>, dir: Direction) -> Element<'_, Message> {
    let reading = snapshot.map(|s| &s.reading);
    let contents: Element<'_, Message> = match reading {
        Some(
            r @ Reading::Output {
                description, muted, ..
            },
        ) => {
            let muted = *muted;
            let level = r.percent().unwrap_or_default();
            let failed = snapshot.is_some_and(|s| s.failed);
            let name = if failed {
                "Could not change volume"
            } else {
                description.as_str()
            };
            let title = container(
                crate::tasks::layout::title(name, 224., 15., SEMIBOLD).color(if failed {
                    theme::ERROR
                } else {
                    Color::WHITE
                }),
            )
            .width(Fill)
            .height(22)
            .align_x(dir.start())
            .clip(true);
            let amount = text(format!("{level}%"))
                .size(16)
                .font(SEMIBOLD)
                .color(if muted { theme::MUTED } else { theme::ACCENT });
            let toggle = button(
                container(
                    flow![
                        dir,
                        image(glyph(Some(r))).width(18).height(18),
                        text(if muted { "Unmute" } else { "Mute" }).size(14)
                    ]
                    .spacing(7)
                    .align_y(Center),
                )
                .center_x(96)
                .center_y(34),
            )
            .padding(0)
            .on_press(Message::VolumeEdit(id, Edit::Mute(!muted)))
            .style(move |_, state| surface(state, muted, true));
            let track = slider(0..=100u8, level.min(100) as u8, move |value| {
                Message::VolumeEdit(id, Edit::Level(value))
            })
            .height(34)
            .width(Fill)
            .style(move |theme, state| {
                let mut style = slider::default(theme, state).with_circular_handle(
                    if matches!(state, slider::Status::Active) {
                        7.
                    } else {
                        8.
                    },
                );
                let fill = if muted { theme::MUTED } else { theme::ACCENT };
                style.rail.backgrounds = (fill.into(), Color::from_rgb8(84, 88, 93).into());
                style.handle.background = fill.into();
                style
            });
            column![
                flow![dir, title, amount].spacing(12).align_y(Center),
                flow![dir, toggle, track].spacing(14).align_y(Center)
            ]
            .spacing(12)
            .width(Fill)
            .into()
        }
        _ => {
            let message = match reading {
                Some(Reading::NoOutput) => "No audio output connected",
                None => "Checking audio…",
                _ => "Audio service unavailable",
            };
            column![
                text("Volume").size(15).font(SEMIBOLD),
                text(message).size(14).color(theme::MUTED)
            ]
            .spacing(10)
            .align_x(dir.start())
            .width(Fill)
            .into()
        }
    };
    container(contents)
        .padding([0, 18])
        .width(Fill)
        .center_y(Fill)
        .style(crate::popup_style)
        .into()
}
