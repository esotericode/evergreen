// SPDX-License-Identifier: GPL-3.0-or-later
//! An application's own menu above its tray icon. A submenu takes the place
//! of the menu it is in, so everything stays in one surface.
use super::dbusmenu::{Answer, Entry, Mark, Request};
use crate::{
    Message, controls,
    direction::{Direction, flow},
    pointer,
    tasks::layout::{fitted, measure},
};
use evergreen_settings::theme;
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill, Font, Task,
    keyboard::key::Named,
    widget::{Id, button, container, image, operation, rule, scrollable, space, text},
    window,
};
use iced_exwlshell::reexport::LayerSize;
use std::sync::LazyLock;
use tokio::sync::mpsc;

const ROW: u32 = 32;
const DIVIDER: u32 = 9;
const EDGE: u32 = 8;
const NARROW: f32 = 168.;
const WIDE: f32 = 340.;
/// The taskbar and a gap at either end.
const AROUND: u32 = 68;
const QUIET: Color = Color::from_rgb8(138, 146, 156);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Leaves a submenu.
    Back,
    Entry(i32),
    /// Activates the icon, for an application without a menu.
    Open,
    /// Moves the icon behind the arrow or back.
    Tuck,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Stay,
    Close,
    Failed,
    /// These belong to one icon.
    Activate(u64),
    Tuck(u64),
}

/// Waiting for the first answer. Nothing is on screen yet.
pub struct Pending {
    pub item: u64,
    pub token: u64,
    /// The distance of the icon from the end of the taskbar.
    pub inset: i32,
    pub keyboard: bool,
    pub requests: mpsc::Sender<Request>,
}

pub struct AppMenu {
    pub item: u64,
    pub token: u64,
    title: String,
    /// Whether the icon is behind the arrow, if that can change.
    tucked: Option<bool>,
    requests: mpsc::Sender<Request>,
    /// The submenus on the way to these entries.
    path: Vec<(i32, String)>,
    /// The path that the application was asked for.
    wanted: Vec<(i32, String)>,
    content: Answer,
    selected: Option<Row>,
    keyboard: bool,
    output: u32,
    size: (u32, u32),
    list: Id,
    offset: f32,
}

enum Line<'a> {
    Title(&'a str),
    Note(&'static str),
    Divider,
    Row(Row, &'a str, bool, bool, Mark),
}

impl Line<'_> {
    fn height(&self) -> u32 {
        match self {
            Self::Divider => DIVIDER,
            _ => ROW,
        }
    }
}

fn level(path: &[(i32, String)]) -> i32 {
    path.last().map_or(0, |(id, _)| *id)
}

impl AppMenu {
    pub fn new(
        pending: Pending,
        title: &str,
        tucked: Option<bool>,
        content: Answer,
        output: u32,
    ) -> Self {
        let mut menu = Self {
            item: pending.item,
            token: pending.token,
            title: title.into(),
            tucked,
            requests: pending.requests,
            path: Vec::new(),
            wanted: Vec::new(),
            content,
            selected: None,
            keyboard: pending.keyboard,
            output,
            size: (0, 0),
            list: Id::unique(),
            offset: 0.,
        };
        if menu.keyboard {
            menu.selected = menu.first();
        }
        menu.size = menu.fitting();
        menu
    }

    fn lines(&self) -> Vec<Line<'_>> {
        let mut lines = Vec::new();
        if let Some((_, name)) = self.path.last() {
            lines.push(Line::Row(Row::Back, name, true, false, Mark::None));
            lines.push(Line::Divider);
        } else if !self.title.is_empty() {
            lines.push(Line::Title(&self.title));
        }
        match &self.content {
            Answer::Entries(_, entries) if entries.is_empty() => {
                lines.push(Line::Note("Nothing to choose here"));
            }
            Answer::Entries(_, entries) => {
                lines.extend(entries.iter().map(|entry| match entry {
                    Entry::Separator => Line::Divider,
                    Entry::Command {
                        id,
                        label,
                        enabled,
                        submenu,
                        mark,
                    } => Line::Row(Row::Entry(*id), label, *enabled, *submenu, *mark),
                }));
            }
            Answer::Silent | Answer::Gone => lines.push(Line::Note("The app does not answer")),
            Answer::NoMenu => lines.push(Line::Row(Row::Open, "Open", true, false, Mark::None)),
        }
        if self.path.is_empty()
            && let Some(tucked) = self.tucked
        {
            let name = if tucked {
                "Show on taskbar"
            } else {
                "Hide icon"
            };
            lines.push(Line::Divider);
            lines.push(Line::Row(Row::Tuck, name, true, false, Mark::None));
        }
        lines
    }

    fn rows(&self) -> Vec<Row> {
        self.lines()
            .iter()
            .filter_map(|line| match line {
                Line::Row(row, _, true, ..) => Some(*row),
                _ => None,
            })
            .collect()
    }

    fn first(&self) -> Option<Row> {
        let rows = self.rows();
        let entry = rows.iter().find(|row| **row != Row::Back);
        entry.or(rows.first()).copied()
    }

    fn fitting(&self) -> (u32, u32) {
        let lines = self.lines();
        let marked = lines
            .iter()
            .any(|line| matches!(line, Line::Row(.., Mark::Check(_) | Mark::Radio(_))));
        let widest = lines
            .iter()
            .map(|line| match line {
                Line::Title(name) => measure(name, 13., Font::DEFAULT),
                Line::Note(note) => measure(note, 14., Font::DEFAULT),
                Line::Divider => 0.,
                Line::Row(row, name, _, submenu, _) => {
                    let arrows =
                        f32::from(u8::from(*submenu)) + f32::from(u8::from(*row == Row::Back));
                    measure(name, 14., Font::DEFAULT) + 24. * arrows
                }
            })
            .fold(0., f32::max);
        let extra = if marked { 28. } else { 0. } + 2. * EDGE as f32 + 22.;
        let width = (widest + extra).ceil().clamp(NARROW, WIDE) as u32;
        let height = lines.iter().map(Line::height).sum::<u32>() + 2 * EDGE;
        let most = if self.output == 0 {
            u32::MAX
        } else {
            self.output.saturating_sub(AROUND).max(160)
        };
        (width, height.min(most))
    }

    pub fn width(&self) -> u32 {
        self.size.0
    }

    pub fn size(&self) -> LayerSize {
        LayerSize::px(self.size.0, self.size.1)
    }

    /// Fit the surface to the rows, and keep the selected one in sight.
    pub fn fit(&mut self, id: window::Id) -> (Option<LayerSize>, Task<Message>) {
        let size = self.fitting();
        let resized = std::mem::replace(&mut self.size, size) != size;
        let room = (size.1 - 2 * EDGE) as f32;
        let mut top = 0;
        let mut total = 0;
        for line in self.lines() {
            if matches!(line, Line::Row(row, ..) if Some(row) == self.selected) {
                top = total;
            }
            total += line.height();
        }
        let before = self.offset;
        if self.selected.is_some() {
            self.offset = self.offset.max((top + ROW) as f32 - room).min(top as f32);
        }
        self.offset = self.offset.min(total as f32 - room).max(0.);
        let task = if self.offset != before {
            self.list = Id::unique();
            let offset = scrollable::AbsoluteOffset {
                x: None,
                y: Some(self.offset),
            };
            operation::scroll_to(self.list.clone(), offset)
                .chain(Task::done(Message::RedrawWindow(id)))
        } else {
            Task::none()
        };
        (resized.then(|| self.size()), task)
    }

    pub fn scrolled(&mut self, id: &Id, y: f32) {
        if self.list == *id {
            self.offset = y;
        }
    }

    pub fn answer(&mut self, answer: Answer) {
        match answer {
            // Another one follows, with the whole menu.
            Answer::Gone => return self.wanted.clear(),
            // A change to a menu that is no longer wanted.
            Answer::Entries(id, _) if id != level(&self.wanted) => return,
            Answer::NoMenu | Answer::Silent => self.wanted.clear(),
            Answer::Entries(..) => {}
        }
        let left = (self.wanted.len() < self.path.len()).then(|| level(&self.path));
        let entered = self.wanted.len() > self.path.len();
        self.path = self.wanted.clone();
        self.content = answer;
        let rows = self.rows();
        if entered || left.is_some() {
            self.offset = 0.;
            self.list = Id::unique();
            let back = left.map(Row::Entry).filter(|row| rows.contains(row));
            self.selected = back.or_else(|| self.first()).filter(|_| self.keyboard);
        } else if !self.selected.is_some_and(|row| rows.contains(&row)) {
            self.selected = None;
        }
    }

    fn ask(&self, request: Request) -> Action {
        let close = matches!(request, Request::Choose(_));
        if self.requests.try_send(request).is_err() {
            Action::Failed
        } else if close {
            Action::Close
        } else {
            Action::Stay
        }
    }

    fn back(&mut self, outside: Action) -> Action {
        self.wanted = self.path.clone();
        if self.wanted.pop().is_some() {
            self.ask(Request::Show(level(&self.wanted)))
        } else {
            outside
        }
    }

    pub fn choose(&mut self, row: Row) -> Action {
        self.keyboard &= self.selected == Some(row);
        // It may have gone, or may no longer be possible.
        if !self.rows().contains(&row) {
            return Action::Stay;
        }
        match row {
            Row::Open => Action::Activate(self.item),
            Row::Tuck => Action::Tuck(self.item),
            Row::Back => self.back(Action::Stay),
            Row::Entry(id) => {
                let submenu = self.lines().iter().find_map(|line| match line {
                    Line::Row(at, name, _, true, _) if *at == row => Some((*name).to_owned()),
                    _ => None,
                });
                let Some(name) = submenu else {
                    return self.ask(Request::Choose(id));
                };
                self.wanted = self.path.clone();
                self.wanted.push((id, name));
                self.ask(Request::Show(id))
            }
        }
    }

    pub fn key(&mut self, key: Named) -> Action {
        use Named::*;
        self.keyboard = true;
        let rows = self.rows();
        let at = rows.iter().position(|row| Some(*row) == self.selected);
        let submenu = |row: Row| {
            self.lines()
                .iter()
                .any(|line| matches!(line, Line::Row(at, _, _, true, _) if *at == row))
        };
        let next = match (key, at) {
            (Escape, _) => return self.back(Action::Close),
            (ArrowLeft, _) => return self.back(Action::Stay),
            (Enter | Space, Some(at)) => return self.choose(rows[at]),
            (ArrowRight, Some(at)) if submenu(rows[at]) => return self.choose(rows[at]),
            (Home, _) | (ArrowDown, None) => 0,
            (End, _) | (ArrowUp, None) => rows.len().saturating_sub(1),
            (ArrowDown, Some(at)) => (at + 1) % rows.len(),
            (ArrowUp, Some(at)) => (at + rows.len() - 1) % rows.len(),
            _ => return Action::Stay,
        };
        self.selected = rows.get(next).copied();
        Action::Stay
    }

    pub fn popup(&self, id: window::Id, dir: Direction) -> Element<'_, Message> {
        let lines = self.lines();
        let marked = lines
            .iter()
            .any(|line| matches!(line, Line::Row(.., Mark::Check(_) | Mark::Radio(_))));
        // Follow the entry, not its position. A press on one that moves away
        // must not finish on another.
        let rows = lines.iter().enumerate().map(|(at, line)| {
            let key = match line {
                Line::Row(Row::Entry(id), ..) => u64::from(id.cast_unsigned()),
                Line::Row(Row::Back, ..) => 1 << 32,
                Line::Row(Row::Open, ..) => 2 << 32,
                Line::Row(Row::Tuck, ..) => 3 << 32,
                _ => (4 << 32) + at as u64,
            };
            (key, self.line(id, line, marked, dir))
        });
        let list = self.list.clone();
        let rows = scrollable(controls::keyed(rows).width(self.size.0 as f32 - 2. * EDGE as f32))
            .id(self.list.clone())
            .width(Fill)
            .height(Fill)
            .direction(theme::scrollbar(0))
            .style(theme::scroller)
            .on_scroll(move |view| Message::Scroll(id, list.clone(), view.absolute_offset().y));
        pointer::ordered(
            container(rows)
                .padding(EDGE as u16)
                .width(Fill)
                .height(Fill)
                .style(crate::popup_style)
                .into(),
        )
    }

    fn line(
        &self,
        id: window::Id,
        line: &Line<'_>,
        marked: bool,
        dir: Direction,
    ) -> Element<'static, Message> {
        let inside = self.size.0 as f32 - 2. * EDGE as f32 - 20.;
        let plain = |value: &str, size: f32, width: f32, color| {
            text(fitted(value, width, size, Font::DEFAULT).into_owned())
                .size(size)
                .color(color)
                .shaping(text::Shaping::Advanced)
                .wrapping(text::Wrapping::None)
        };
        let still = |label: text::Text<'static>| {
            container(label)
                .padding([0, 10])
                .width(Fill)
                .align_x(dir.start())
                .center_y(ROW)
                .into()
        };
        let (row, name, enabled, submenu, mark) = match line {
            Line::Title(name) => return still(plain(name, 13., inside, theme::MUTED)),
            Line::Note(note) => return still(plain(note, 14., inside, theme::MUTED)),
            Line::Divider => {
                return container(rule::horizontal(1).style(crate::divider))
                    .center_y(DIVIDER)
                    .into();
            }
            Line::Row(row, name, enabled, submenu, mark) => {
                (*row, *name, *enabled, *submenu, *mark)
            }
        };
        let color = if enabled { Color::WHITE } else { QUIET };
        let taken = if marked { 28. } else { 0. }
            + if submenu { 24. } else { 0. }
            + if row == Row::Back { 24. } else { 0. };
        let mark = marked.then(|| {
            container(match mark {
                Mark::None => space().into(),
                Mark::Check(on) => theme::checkbox(on),
                Mark::Radio(on) => radio(on),
            })
            .center_x(20)
        });
        let label = container(plain(name, 14., inside - taken, color))
            .width(Fill)
            .align_x(dir.start())
            .clip(true);
        let content = flow![
            dir,
            (row == Row::Back).then(|| arrow(dir == Direction::Rtl, true)),
            mark,
            label,
            submenu.then(|| arrow(dir == Direction::Ltr, enabled)),
        ]
        .spacing(8)
        .align_y(Center);
        let selected = self.selected == Some(row);
        let entry = button(container(content).center_y(Fill))
            .padding([0, 10])
            .width(Fill)
            .height(ROW)
            .style(move |_, status| {
                button::Style {
                    text_color: Color::WHITE,
                    border: theme::ring(selected),
                    ..Default::default()
                }
                .with_background(theme::fill(
                    Color::TRANSPARENT,
                    selected,
                    status == button::Status::Hovered,
                    status == button::Status::Pressed,
                ))
            })
            .on_press_maybe(enabled.then_some(Message::AppMenu(id, row)));
        entry.into()
    }
}

fn arrow(right: bool, bright: bool) -> Element<'static, Message> {
    static ARROWS: LazyLock<[image::Handle; 4]> = LazyLock::new(|| {
        ["#6d747c", "#bbc5d1"]
            .map(|color| {
                ["M14.5 5.5L8 12l6.5 6.5", "M9.5 5.5L16 12l-6.5 6.5"]
                    .map(|path| theme::drawing(path, color))
            })
            .concat()
            .try_into()
            .expect("four arrows")
    });
    let at = 2 * usize::from(bright) + usize::from(right);
    image(ARROWS[at].clone()).width(16).height(16).into()
}

fn radio(on: bool) -> Element<'static, Message> {
    let round = |size: u32, fill: Color, edge: Option<Color>| {
        container(space()).width(size).height(size).style(move |_| {
            container::Style::default().background(fill).border(
                Border::default()
                    .rounded(size / 2)
                    .width(if edge.is_some() { 1.5 } else { 0. })
                    .color(edge.unwrap_or(fill)),
            )
        })
    };
    let ring = round(
        18,
        if on { theme::SELECTED } else { theme::SURFACE },
        Some(if on { theme::ACCENT } else { theme::MUTED }),
    );
    if on {
        iced::widget::stack![
            ring,
            container(round(8, theme::ACCENT, None))
                .center_x(18)
                .center_y(18)
        ]
        .into()
    } else {
        ring.into()
    }
}

#[cfg(test)]
mod tests;
