// SPDX-License-Identifier: GPL-3.0-or-later
//! Every card knows its height before it is drawn, so the surface is never
//! larger than what is on it and never covers a window for nothing.
use super::{Card, Change, Stack, content};
use crate::{
    Direction, Message, SEMIBOLD, flow,
    launcher::symbols::{Symbol, icon},
    pointer, quick,
};
use evergreen_settings::theme;
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill, Font, Pixels, mouse,
    widget::{button, column, container, image, keyed_column, mouse_area, text},
};
use std::time::Duration;

pub const WIDTH: u32 = 360;
const GAP: u32 = 8;
const PAD: u32 = 12;
const ICON: u32 = 36;
const HEAD: u32 = 24;
const LINE: u32 = 20;
const CHOICE: u32 = 32;
const TEXT: u32 = WIDTH - 2 * PAD - ICON - 12;

impl Card {
    pub fn new(id: u32, title: String, body: String, urgent: bool, stay: Option<Duration>) -> Self {
        Self {
            id,
            app: String::new(),
            entry: None,
            icon: None,
            title: content::wrap(&title, TEXT as f32, 15., SEMIBOLD, 2),
            body: content::wrap(&body, TEXT as f32, 14., Font::DEFAULT, 3),
            urgent,
            opens: false,
            resident: false,
            choices: Vec::new(),
            stay,
            seen: Duration::ZERO,
            shown: None,
        }
    }

    fn height(&self) -> u32 {
        let lines = (self.title.1 + self.body.1) as u32;
        let choices = if self.choices.is_empty() {
            0
        } else {
            10 + CHOICE
        };
        2 * PAD + (HEAD + lines * LINE).max(ICON) + choices
    }

    fn view(&self, icons: &quick::icons::Cache, dir: Direction) -> Element<'_, Message> {
        let id = self.id;
        let known = self.entry.as_deref();
        let picture = self
            .icon
            .clone()
            .or_else(|| icons.window_icon(known?)?.clone());
        let picture: Element<'_, Message> = match picture {
            Some(handle) => image(handle).width(ICON).height(ICON).into(),
            None => container(icon(Symbol::Bell, 24)).center(ICON).into(),
        };
        let mut app = known
            .and_then(|entry| icons.window_app(entry))
            .map(|app| app.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.app.clone());
        if self.urgent {
            app.push_str(if app.is_empty() {
                "Urgent"
            } else {
                " · Urgent"
            });
        }
        // On a left-to-right desktop, Arabic or Hebrew starts on its own side.
        // Place the block. Aligning a single right-to-left line inside a wider
        // text widget moves it out of view.
        let line = |value: String, size: f32, font: Font, color: Color, wrap| {
            let start = if content::right_to_left(&value) {
                Direction::Rtl.start()
            } else {
                dir.start()
            };
            let words = text(value)
                .size(size)
                .font(font)
                .color(color)
                .wrapping(wrap)
                .shaping(text::Shaping::Advanced)
                .line_height(text::LineHeight::Absolute(Pixels(LINE as f32)));
            container(words).width(Fill).align_x(start).clip(true)
        };
        let close = button(container(icon(Symbol::Close, 14)).center(HEAD))
            .padding(0)
            .on_press(Message::Notifications(Change::Dismiss(id)))
            .style(|_, status| {
                button::Style {
                    border: Border::default().rounded(theme::MARK_RADIUS),
                    ..Default::default()
                }
                .with_background(theme::fill(
                    Color::TRANSPARENT,
                    false,
                    status == button::Status::Hovered,
                    status == button::Status::Pressed,
                ))
            });
        let caption = line(app, 13., Font::DEFAULT, theme::MUTED, text::Wrapping::None);
        let head = flow![dir, caption, close].align_y(Center).height(HEAD);
        let mut words = column![head].width(TEXT);
        if self.title.1 > 0 {
            let title = self.title.0.clone();
            words = words.push(line(
                title,
                15.,
                SEMIBOLD,
                Color::WHITE,
                text::Wrapping::WordOrGlyph,
            ));
        }
        if self.body.1 > 0 {
            let body = self.body.0.clone();
            words = words.push(line(
                body,
                14.,
                Font::DEFAULT,
                theme::MUTED,
                text::Wrapping::WordOrGlyph,
            ));
        }
        let mut card = column![flow![dir, picture, words].spacing(12)].spacing(10);
        if !self.choices.is_empty() {
            let shown = content::choices(&self.choices, (WIDTH - 2 * PAD) as f32);
            let choices = self.choices[..shown].iter().map(|(key, label)| {
                let label = text(label.as_str())
                    .size(14)
                    .shaping(text::Shaping::Advanced)
                    .wrapping(text::Wrapping::None);
                button(container(label).center_x(Fill).center_y(Fill).clip(true))
                    .padding(0)
                    .width(Fill)
                    .height(CHOICE)
                    .on_press(Message::Notifications(Change::Choose(id, key.clone())))
                    .style(|_, status| crate::raised(status, false))
                    .into()
            });
            card = card.push(dir.row(choices.collect()).spacing(8).width(Fill));
        }
        let urgent = self.urgent;
        button(card)
            .padding(PAD as u16)
            .width(WIDTH)
            .height(self.height())
            .on_press_maybe(
                self.opens
                    .then(|| Message::Notifications(Change::Choose(id, "default".into()))),
            )
            .style(move |_, status| {
                button::Style {
                    text_color: Color::WHITE,
                    border: Border::default()
                        .color(if urgent { theme::ERROR } else { theme::EDGE })
                        .width(1)
                        .rounded(theme::PANEL_RADIUS),
                    ..Default::default()
                }
                .with_background(match status {
                    button::Status::Hovered => theme::CARD,
                    button::Status::Pressed => theme::HOVER,
                    _ => theme::SURFACE,
                })
            })
            .into()
    }
}

pub fn height<'a>(cards: impl Iterator<Item = &'a Card>) -> u32 {
    cards
        .map(|card| card.height() + GAP)
        .sum::<u32>()
        .saturating_sub(GAP)
}

impl Stack {
    pub fn view(&self, icons: &quick::icons::Cache, dir: Direction) -> Element<'_, Message> {
        // Follow the card, not the position. Otherwise a press on one could
        // finish on the next after the first leaves.
        let cards =
            keyed_column(self.shown().map(|card| (card.id, card.view(icons, dir)))).spacing(GAP);
        let stack = container(cards).width(Fill).height(Fill).align_bottom(Fill);
        pointer::ordered(
            mouse_area(stack)
                .interaction(mouse::Interaction::Idle)
                .on_move(|at| Message::Notifications(Change::Hover(at.x)))
                .on_exit(Message::Notifications(Change::Leave))
                .into(),
        )
    }
}
