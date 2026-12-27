// SPDX-License-Identifier: GPL-3.0-or-later
//! Every card knows its height before it is drawn, so the surface is never
//! larger than what is on it and never covers a window for nothing.
use super::{
    Card, Change, Stack, content,
    list::{Focus, Part},
};
use crate::{
    Direction, Message, SEMIBOLD, flow,
    launcher::symbols::{Symbol, icon},
    pointer, quick, volume,
};
use evergreen_settings::{icons, theme};
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill, Font, Pixels, mouse,
    widget::{button, column, container, image, keyed_column, mouse_area, rule, scrollable, text},
    window,
};
use jiff::{Timestamp, ZonedDateTime};
use std::{sync::LazyLock, time::Duration};

pub const WIDTH: u32 = 360;
const GAP: u32 = 8;
const PAD: u32 = 12;
const ICON: u32 = 36;
const HEAD: u32 = 24;
const LINE: u32 = 20;
const CHOICE: u32 = 32;
const BESIDE_TEXT: u32 = 2 * PAD + ICON + 12;
pub const LIST_PADDING: u32 = 2 * PAD;

/// Reserve both outer margins and the list padding even for a single card.
pub fn card_width(bar: i32) -> u32 {
    if bar <= 0 {
        return WIDTH;
    }
    (bar as u32)
        .saturating_sub(2 * PAD + LIST_PADDING)
        .clamp(BESIDE_TEXT + HEAD, WIDTH)
}
const TITLE: u32 = 28;
const QUIET: u32 = 36;
const EMPTY: u32 = 64;
/// Everything in the list's surface around the cards.
pub const FRAME: u32 = PAD + TITLE + GAP + GAP + 1 + 4 + QUIET + 4;
/// More text than on a card, for whoever missed it.
const LINES: usize = 10;

/// How a card in the list differs from one above the clock.
#[derive(Clone, Copy)]
struct Listed {
    focus: Option<Part>,
}

impl Card {
    pub fn new(id: u32, title: String, body: String, urgent: bool, stay: Option<Duration>) -> Self {
        let mut card = Self {
            id,
            app: String::new(),
            entry: None,
            icon: None,
            original: (title, body),
            width: 0,
            title: Default::default(),
            body: Default::default(),
            full: None,
            urgent,
            opens: false,
            folder: None,
            resident: false,
            transient: false,
            choices: Vec::new(),
            stay,
            seen: Duration::ZERO,
            shown: None,
            arrived: Timestamp::now(),
            kept: false,
            unread: false,
        };
        card.reflow(WIDTH);
        card
    }

    pub(super) fn reflow(&mut self, width: u32) {
        if self.width == width {
            return;
        }
        self.width = width;
        let (title, body) = &self.original;
        let text = (width - BESIDE_TEXT) as f32;
        self.title = content::wrap(title, text, 15., SEMIBOLD, 2);
        let fit = |lines| content::wrap(body, text, 14., Font::DEFAULT, lines);
        self.body = fit(3);
        self.full = (self.body.0 != *body).then(|| fit(LINES));
    }

    fn body(&self, listed: bool) -> &(String, usize) {
        let full = self.full.as_ref().filter(|_| listed);
        full.unwrap_or(&self.body)
    }

    /// How many of the choices fit.
    pub fn offered(&self) -> usize {
        content::choices(&self.choices, (self.width - 2 * PAD) as f32)
    }

    pub fn height(&self, listed: bool) -> u32 {
        let lines = (self.title.1 + self.body(listed).1) as u32;
        let choices = if self.choices.is_empty() {
            0
        } else {
            10 + CHOICE
        };
        2 * PAD + (HEAD + lines * LINE).max(ICON) + choices
    }

    fn view(
        &self,
        icons: &quick::icons::Cache,
        dir: Direction,
        listed: Option<Listed>,
    ) -> Element<'_, Message> {
        let id = self.id;
        let focus = listed.and_then(|look| look.focus);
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
            .style(move |_, status| {
                let selected = focus == Some(Part::Close);
                button::Style {
                    border: theme::ring(selected).rounded(theme::MARK_RADIUS),
                    ..Default::default()
                }
                .with_background(theme::fill(
                    Color::TRANSPARENT,
                    selected,
                    status == button::Status::Hovered,
                    status == button::Status::Pressed,
                ))
            });
        let caption = line(app, 13., Font::DEFAULT, theme::MUTED, text::Wrapping::None);
        let time = listed.map(|_| {
            text(when(self.arrived, &ZonedDateTime::now()))
                .size(13)
                .color(theme::MUTED)
                .wrapping(text::Wrapping::None)
        });
        let head = flow![dir, caption, time, close]
            .spacing(8)
            .align_y(Center)
            .height(HEAD);
        let mut words = column![head].width(self.width - BESIDE_TEXT);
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
        let body = self.body(listed.is_some());
        if body.1 > 0 {
            let body = body.0.clone();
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
            let shown = self.choices[..self.offered()].iter().enumerate();
            let choices = shown.map(|(index, (key, label))| {
                let selected = focus == Some(Part::Choice(index));
                let label = text(label.as_str())
                    .size(14)
                    .shaping(text::Shaping::Advanced)
                    .wrapping(text::Wrapping::None);
                button(container(label).center_x(Fill).center_y(Fill).clip(true))
                    .padding(0)
                    .width(Fill)
                    .height(CHOICE)
                    .on_press(Message::Notifications(Change::Choose(id, key.clone())))
                    .style(move |_, status| {
                        let mut style = crate::raised(status, selected);
                        if selected {
                            style.border = theme::ring(true);
                        }
                        style
                    })
                    .into()
            });
            card = card.push(dir.row(choices.collect()).spacing(8).width(Fill));
        }
        let urgent = self.urgent;
        button(card)
            .padding(PAD as u16)
            .width(self.width)
            .height(self.height(listed.is_some()))
            .on_press_maybe(
                self.opens
                    .then(|| Message::Notifications(Change::Choose(id, "default".into()))),
            )
            .style(move |_, status| {
                let selected = focus == Some(Part::Body);
                let border = if selected {
                    theme::ring(true)
                } else {
                    Border::default()
                        .color(if urgent { theme::ERROR } else { theme::EDGE })
                        .width(1)
                };
                // In the list the surface behind the card has its usual color.
                let (rest, hovered, pressed) = if listed.is_some() {
                    (theme::CARD, theme::HOVER, theme::PRESSED)
                } else {
                    (theme::SURFACE, theme::CARD, theme::HOVER)
                };
                button::Style {
                    text_color: Color::WHITE,
                    border: border.rounded(theme::PANEL_RADIUS),
                    ..Default::default()
                }
                .with_background(match status {
                    button::Status::Hovered => hovered,
                    button::Status::Pressed => pressed,
                    _ => rest,
                })
            })
            .into()
    }
}

/// The time of day, then the weekday, then the date.
fn when(at: Timestamp, now: &ZonedDateTime) -> String {
    let at = at.to_zoned_datetime(now.time_zone().clone());
    let format = match (now.date() - at.date()).get_days() {
        0 => "%H:%M",
        1..7 => "%a %H:%M",
        _ => "%b %-d",
    };
    at.strftime(format).to_string()
}

pub fn stacked(heights: impl Iterator<Item = u32>) -> u32 {
    heights
        .map(|height| height + GAP)
        .sum::<u32>()
        .saturating_sub(GAP)
}

pub fn height<'a>(cards: impl Iterator<Item = &'a Card>) -> u32 {
    stacked(cards.map(|card| card.height(false)))
}

pub fn tops(rows: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut top = 0;
    rows.iter()
        .map(|&(id, height)| {
            let at = top;
            top += height + GAP;
            (id, at)
        })
        .collect()
}

/// As tall as its cards, within what the taskbar leaves free.
pub fn list_height(rows: &[(u32, u32)], output: u32) -> u32 {
    let cards = stacked(rows.iter().map(|row| row.1)).max(EMPTY);
    let room = output.saturating_sub(crate::HEIGHT + 12);
    (FRAME + cards).min(room.max(FRAME + EMPTY))
}

fn bell_icon(quiet: bool, unread: bool) -> image::Handle {
    const DOT: &str = r##"<circle cx="18" cy="6" r="4" fill="#88caff" stroke="none"/>"##;
    // Leave a gap around the stroke and the dot. A mask keeps it clear on
    // every state of the button behind it.
    static ICONS: LazyLock<[image::Handle; 4]> = LazyLock::new(|| {
        [(false, false), (false, true), (true, false), (true, true)].map(|(quiet, unread)| {
            let (color, slash, gap) = if quiet {
                (
                    "#abb4be",
                    r##"<path d="M4 3.5L20 20.5" stroke="#abb4be"/>"##,
                    r#"<path d="M5.6 2L21.6 19" stroke="black" stroke-width="2.4"/>"#,
                )
            } else {
                ("#edf1f6", "", "")
            };
            // The stroke leaves only specks of the bell next to the dot.
            let (dot, radius) = match (unread, quiet) {
                (false, _) => ("", 0.),
                (true, false) => (DOT, 5.8),
                (true, true) => (DOT, 8.),
            };
            let hole = |radius| {
                format!(r#"<circle cx="18" cy="6" r="{radius}" fill="black" stroke="none"/>"#)
            };
            let (bell, slashed) = (hole(radius), hole(f32::min(radius, 5.8)));
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"><mask id="a" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24"><rect width="24" height="24" fill="white" stroke="none"/>{gap}{bell}</mask><mask id="b" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24"><rect width="24" height="24" fill="white" stroke="none"/>{slashed}</mask><path mask="url(#a)" d="M6 17v-6a6 6 0 0 1 12 0v6l1.5 2h-15z M10 21.5h4" stroke="{color}"/><g mask="url(#b)">{slash}</g>{dot}</svg>"#
            );
            icons::svg(svg.as_bytes()).expect("built-in icon")
        })
    });
    ICONS[usize::from(quiet) * 2 + usize::from(unread)].clone()
}

impl Stack {
    /// The button beside the clock. A dot means something arrived since the
    /// list was last open. A stroke through the bell means Do Not Disturb.
    pub fn bell(&self, enabled: bool, selected: bool, compact: bool) -> Element<'static, Message> {
        let unread = self.cards.iter().any(|card| card.unread);
        let icon = image(bell_icon(self.quiet, unread)).width(20).height(20);
        let width = if compact { 28 } else { 34 };
        button(container(icon).center_x(width).center_y(32))
            .padding(0)
            .on_press_maybe(enabled.then_some(Message::NotificationList))
            .style(move |_, state| volume::surface(state, selected, false))
            .into()
    }

    pub fn list<'a>(
        &'a self,
        id: window::Id,
        icons: &quick::icons::Cache,
        dir: Direction,
    ) -> Element<'a, Message> {
        let Some(list) = &self.list else {
            return iced::widget::space().into();
        };
        let cards = self.listed();
        let title = container(text("Notifications").size(15).font(SEMIBOLD))
            .width(Fill)
            .align_x(dir.start());
        let selected = list.focus == Some(Focus::Clear);
        let clear = (!cards.is_empty()).then(|| {
            button(
                container(text("Clear all").size(13))
                    .center_y(TITLE)
                    .padding([0, 12]),
            )
            .padding(0)
            .on_press(Message::Notifications(Change::Clear))
            .style(move |_, status| {
                let mut style = crate::raised(status, selected);
                if selected {
                    style.border = theme::ring(true);
                }
                style
            })
        });
        let head =
            container(flow![dir, title, clear].align_y(Center).height(TITLE)).width(self.width);
        let body: Element<'_, Message> = if cards.is_empty() {
            container(text("No notifications").size(14).color(theme::MUTED))
                .center_x(self.width)
                .center_y(Fill)
                .into()
        } else {
            let row = |card: &'a Card| {
                let focus = match list.focus {
                    Some(Focus::Card(id, part)) if id == card.id => Some(part),
                    _ => None,
                };
                (card.id, card.view(icons, dir, Some(Listed { focus })))
            };
            let rows = keyed_column(cards.into_iter().map(row)).spacing(GAP);
            let name = list.id.clone();
            scrollable(rows.width(self.width))
                .id(name.clone())
                .width(Fill)
                .height(Fill)
                .direction(theme::scrollbar(3))
                .style(theme::scroller)
                .on_scroll(move |view| Message::Scroll(id, name.clone(), view.absolute_offset().y))
                .into()
        };
        let selected = list.focus == Some(Focus::Quiet);
        let note = self.quiet.then(|| {
            text("Urgent ones still appear")
                .size(13)
                .color(theme::MUTED)
                .wrapping(text::Wrapping::None)
        });
        let label = container(text("Do Not Disturb").size(14))
            .width(Fill)
            .align_x(dir.start());
        let quiet = button(
            flow![dir, theme::checkbox(self.quiet), label, note]
                .spacing(10)
                .align_y(Center)
                .height(Fill),
        )
        .padding([0, 8])
        .width(self.width)
        .height(QUIET)
        .on_press(Message::Notifications(Change::Quiet))
        .style(move |_, status| {
            button::Style {
                text_color: Color::WHITE,
                border: theme::ring(selected),
                ..Default::default()
            }
            .with_background(theme::fill(
                theme::SURFACE,
                selected,
                status == button::Status::Hovered,
                status == button::Status::Pressed,
            ))
        });
        let foot = column![
            container(rule::horizontal(1).style(crate::divider)).width(self.width),
            quiet
        ]
        .spacing(4);
        let column = column![column![head, body].spacing(GAP).height(Fill), foot].spacing(GAP);
        // The scrollbar uses the margin beside the cards.
        pointer::ordered(
            container(column)
                .padding(iced::Padding {
                    top: PAD as f32,
                    right: 3.,
                    bottom: 4.,
                    left: PAD as f32,
                })
                .width(Fill)
                .height(Fill)
                .style(crate::popup_style)
                .into(),
        )
    }

    pub fn view(&self, icons: &quick::icons::Cache, dir: Direction) -> Element<'_, Message> {
        // Follow the card, not the position. Otherwise a press on one could
        // finish on the next after the first leaves.
        let cards = keyed_column(
            self.shown()
                .map(|card| (card.id, card.view(icons, dir, None))),
        )
        .spacing(GAP);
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

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{SignedDuration, civil::date, tz};

    #[test]
    fn a_message_shows_when_it_arrived() {
        let zone = tz::offset(1).to_time_zone();
        let now = date(2026, 12, 23)
            .at(0, 30, 0, 0)
            .to_zoned_datetime(zone)
            .unwrap();
        let ago = |minutes| when(now.timestamp() - SignedDuration::from_mins(minutes), &now);
        assert_eq!(ago(25), "00:05");
        assert_eq!(ago(31), "Tue 23:59");
        assert_eq!(ago(6 * 1440), "Thu 00:30");
        assert_eq!(ago(7 * 1440), "Dec 16");
        // The clock was set back since.
        assert_eq!(ago(-1440), "Dec 24");
    }

    #[test]
    fn narrow_output_rewraps_new_and_updated_cards_without_losing_text() {
        use super::super::{Mode, Stack};
        use std::time::Instant;

        let mut stack = Stack::default();
        let now = Instant::now();
        let body = "Meeting postponed until tomorrow. ".repeat(6);
        let card = |title: &str| Box::new(Card::new(1, title.into(), body.clone(), false, None));
        stack.place(Mode::Open, 640, 360);
        stack.update(Change::Show(card("First")), now);
        assert_eq!(stack.cards[0].width, 312);
        stack.update(Change::Show(card("Replacement")), now);
        assert_eq!(stack.cards[0].width, 312);
        stack.update(Change::Renew(card("Later")), now);
        let wide = card("Later");
        assert!(stack.cards[0].body(false).0.len() < wide.body(false).0.len());
        assert!(stack.place(Mode::Open, 640, 1280));
        assert_eq!(stack.cards[0].title, wide.title);
        assert_eq!(stack.cards[0].body(false), wide.body(false));
        assert_eq!(stack.cards[0].body(true), wide.body(true));
        assert!(!stack.place(Mode::Open, 640, 640));
    }

    #[test]
    fn the_list_shows_more_of_a_long_message() {
        let body = "The meeting moved to a later time. ".repeat(12);
        let long = Card::new(1, "Title".into(), body, false, None);
        assert_eq!(long.body(false).1, 3);
        assert!(long.body(true).1 > 5);
        assert!(long.height(true) > long.height(false));
        let short = Card::new(1, "Title".into(), "Text".into(), false, None);
        assert!(short.full.is_none());
        assert_eq!(short.height(true), short.height(false));
    }
}
