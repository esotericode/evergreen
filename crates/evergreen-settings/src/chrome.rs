// SPDX-License-Identifier: GPL-3.0-or-later
//! The parts every page shares. A page supplies its heading and body, and the
//! frame keeps the edges, the action bar and the row states in one place.
use super::{Message, config::theme};
use iced::{
    Border, Center, Color, Element, Fill, Font, Size, Theme,
    keyboard::key::Named,
    widget::{button, column, container, image, pick_list, row, rule, scrollable, space, text},
};
use std::sync::LazyLock;

pub use theme::{
    ACCENT, CARD, ERROR, HOVER, LINE, MUTED, PANEL_RADIUS, PRESSED, RADIUS, SELECTED, SURFACE,
};
const INK: Color = Color::from_rgb8(20, 20, 20);

pub const SEMIBOLD: Font = Font {
    weight: iced::font::Weight::Semibold,
    ..Font::DEFAULT
};

#[derive(Clone, Copy)]
pub enum Symbol {
    Picture,
    Grid,
    Taskbar,
    About,
    Terminal,
    Globe,
    Back,
    Next,
    Empty,
    Touchpad,
    Lock,
    Power,
    Plug,
    Check,
}

const PATHS: [&str; 13] = [
    "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2z M3 16l5-5 5 5 3-3 5 5 M15.5 8.5h.1",
    "M4 4h6v6H4z M14 4h6v6h-6z M4 14h6v6H4z M14 14h6v6h-6z",
    "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2z M3 15h18 M6.5 17.5h3",
    "M21 12a9 9 0 1 1-18 0a9 9 0 1 1 18 0 M12 8v.2 M11 11h1v5h1",
    "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2z M7 9l3 3-3 3 M12.5 15h4",
    "M21 12a9 9 0 1 1-18 0a9 9 0 1 1 18 0 M3 12h18 M12 3c5 5 5 13 0 18 M12 3c-5 5-5 13 0 18",
    "M20 12H4 M11 5l-7 7 7 7",
    "M9 5l7 7-7 7",
    "M21 12a9 9 0 1 1-18 0a9 9 0 1 1 18 0 M8 12h8",
    "M4 4h16q2 0 2 2v12q0 2-2 2H4q-2 0-2-2V6q0-2 2-2z M2 15h20 M12 15v5",
    "M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2z M7 10V7a5 5 0 0 1 10 0v3 M12 14v3",
    "M4 6h13q2 0 2 2v8q0 2-2 2H4q-2 0-2-2V8q0-2 2-2z M22 10v4 M6 10v4 M10 10v4",
    "M8 3v5 M16 3v5 M5 8h14v3a7 7 0 0 1-14 0z M12 18v4",
];

pub fn symbol(symbol: Symbol, size: u32) -> image::Image {
    static LINES: LazyLock<[image::Handle; PATHS.len()]> =
        LazyLock::new(|| PATHS.map(|path| theme::drawing(path, "#dbe1e8")));
    static CHECK: LazyLock<image::Handle> =
        LazyLock::new(|| theme::drawing("M5 12.5l5 5 9.5-11", "#88caff"));
    let handle = LINES.get(symbol as usize).unwrap_or(&CHECK);
    image(handle.clone()).width(size).height(size)
}

/// How much room a page has. Short windows give up captions before controls.
#[derive(Clone, Copy)]
pub struct Fit {
    pub size: Size,
    pub compact: bool,
    pub narrow: bool,
}

impl Fit {
    pub fn new(size: Size) -> Self {
        Self {
            size,
            compact: size.height < 368.,
            narrow: size.width < 440.,
        }
    }

    fn side(self) -> u16 {
        if self.compact || self.narrow { 12 } else { 28 }
    }

    pub fn row(self) -> u32 {
        if self.compact { 36 } else { 46 }
    }

    pub fn icon(self) -> u32 {
        if self.compact { 22 } else { 28 }
    }
}

/// The status line and buttons at the bottom of a page with a draft.
pub struct Actions {
    pub status: String,
    pub error: bool,
    pub ready: bool,
    pub dirty: bool,
}

impl Actions {
    /// Every page uses the same words. A saved page has nothing to report, so
    /// its line stays empty unless `idle` names a state worth knowing.
    pub fn new(
        error: Option<&str>,
        saving: bool,
        loaded: bool,
        ready: bool,
        dirty: bool,
        idle: &str,
    ) -> Self {
        let status = match error {
            Some(error) => error,
            None if saving => "Saving…",
            None if !loaded => "Loading…",
            None if dirty => "Not applied",
            None => idle,
        };
        Self {
            status: status.into(),
            error: error.is_some(),
            ready: ready && !saving,
            dirty: dirty && !saving,
        }
    }
}

/// On a maximized window keep labels within reach of their controls.
pub const WIDTH: f32 = 760.;

pub fn page<'a>(
    fit: Fit,
    width: f32,
    header: Element<'a, Message>,
    body: Element<'a, Message>,
    actions: Option<Actions>,
) -> Element<'a, Message> {
    let side = fit.side();
    let top = if fit.compact {
        8
    } else if fit.narrow {
        14
    } else {
        24
    };
    let gap = if fit.compact { 6 } else { 14 };
    let content = container(
        container(column![header, container(body).height(Fill)].spacing(gap))
            .max_width(width)
            .width(Fill),
    )
    .center_x(Fill)
    .padding(
        iced::Padding::from([0, side])
            .top(top)
            .bottom(if fit.compact { 6 } else { 16 }),
    )
    .height(Fill);
    let mut page = column![content];
    if let Some(actions) = actions {
        page = page
            .push(line())
            .push(container(footer(actions)).padding([if fit.compact { 5 } else { 11 }, side]));
    }
    page.into()
}

pub fn heading<'a>(fit: Fit, title: &'static str, note: Option<&'a str>) -> Element<'a, Message> {
    let title = text(title)
        .font(SEMIBOLD)
        .size(if fit.compact { 16 } else { 20 });
    column![title]
        .push(
            note.filter(|_| !fit.compact)
                .map(|note| text(note).size(13).color(MUTED)),
        )
        .spacing(4)
        .into()
}

/// One of the two parts of a page. `value` names what the other part would
/// show, when nothing else on the page says it.
pub struct Part<'a> {
    pub name: &'static str,
    pub value: Option<&'a str>,
    pub selected: bool,
    pub show: Message,
}

/// A page with two parts keeps the switch beside its name. Where they do not
/// both fit, the list of pages still shows the name.
pub fn tabbed<'a>(
    fit: Fit,
    width: f32,
    title: &'static str,
    parts: [Part<'a>; 2],
    action: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let room = width.min(fit.size.width - 2. * f32::from(fit.side()));
    let roomy = room >= 500.;
    let tabs = parts.map(|part| {
        let name = text(part.name)
            .size(if fit.narrow { 13 } else { 14 })
            .font(SEMIBOLD);
        let value = part.value.filter(|_| roomy && !fit.compact).map(|value| {
            container(
                text(value)
                    .size(13)
                    .color(MUTED)
                    .wrapping(text::Wrapping::None),
            )
            .max_width(104)
            .clip(true)
        });
        let selected = part.selected;
        button(row![name].push(value).spacing(8).align_y(Center))
            .padding([6, if fit.narrow { 8 } else { 12 }])
            .on_press_maybe((!selected).then_some(part.show))
            .style(move |_, status| row_style(selected, status))
            .into()
    });
    row![]
        .push(roomy.then(|| heading(fit, title, None)))
        .push(row(tabs).spacing(4))
        .push(space::horizontal())
        .push(action)
        .spacing(16)
        .align_y(Center)
        .into()
}

/// What a control means, below the card that holds it.
pub fn note<'a>(value: &'a str) -> Element<'a, Message> {
    text(value).size(13).color(MUTED).into()
}

fn footer(actions: Actions) -> Element<'static, Message> {
    let Actions {
        status,
        error,
        ready,
        dirty,
    } = actions;
    row![
        text(status)
            .size(13)
            .width(Fill)
            .color(if error { ERROR } else { MUTED })
    ]
    .push(dirty.then(|| {
        button(container(text("Undo").size(14)).center_x(56))
            .padding([6, 8])
            .on_press(Message::Key(Named::Escape))
            .style(plain)
    }))
    .push(
        button(container(text("Apply").size(14)).center_x(72))
            .padding([6, 8])
            .on_press_maybe(ready.then_some(Message::Apply))
            .style(|_, status| {
                let (background, text_color) = match status {
                    button::Status::Disabled => (CARD, Color::from_rgb8(140, 140, 140)),
                    button::Status::Pressed => (Color::from_rgb8(106, 171, 229), INK),
                    button::Status::Hovered => (Color::from_rgb8(166, 215, 255), INK),
                    button::Status::Active => (ACCENT, INK),
                };
                filled(background, text_color)
            }),
    )
    .spacing(8)
    .align_y(Center)
    .into()
}

fn filled(background: Color, text_color: Color) -> button::Style {
    button::Style {
        background: Some(background.into()),
        text_color,
        border: Border::default().rounded(RADIUS),
        ..Default::default()
    }
}

/// A secondary button that keeps a visible edge at rest.
pub fn quiet(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => filled(theme::RAISED_HOVER, Color::WHITE),
        button::Status::Pressed => filled(PRESSED, Color::WHITE),
        button::Status::Disabled => filled(CARD, Color::from_rgb8(140, 140, 140)),
        button::Status::Active => filled(HOVER, Color::WHITE),
    }
}

/// A button without a surface until it is pointed at.
pub fn plain(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => filled(HOVER, Color::WHITE),
        button::Status::Pressed => filled(PRESSED, Color::WHITE),
        _ => filled(Color::TRANSPARENT, Color::WHITE),
    }
}

/// Where Enter acts next. The value itself is not selected.
pub fn cursor_style(cursor: bool, status: button::Status) -> button::Style {
    match status {
        button::Status::Active if cursor => filled(Color::from_rgb8(53, 53, 53), Color::WHITE),
        _ => row_style(false, status),
    }
}

/// Rows have no boxes of their own. As in Start, only the chosen or pointed row
/// is filled.
pub fn row_style(selected: bool, status: button::Status) -> button::Style {
    let color = theme::fill(
        Color::TRANSPARENT,
        selected,
        status == button::Status::Hovered,
        status == button::Status::Pressed,
    );
    filled(color, Color::WHITE)
}

/// Iced 0.14 has no close command for a pick list. Opened with the pointer it
/// keeps its overlay when Escape reaches the page, so a keyboard dismissal
/// changes the parent instead. That resets the overlay and keeps the draft.
#[derive(Default)]
pub struct Dropdown {
    open: bool,
    wrap: bool,
}

impl Dropdown {
    pub fn set(&mut self, open: bool) {
        self.open = open;
    }

    pub fn dismiss(&mut self) -> bool {
        let open = std::mem::take(&mut self.open);
        self.wrap ^= open;
        open
    }

    pub fn show<'a>(&self, input: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
        if self.wrap {
            row![input.into()].width(Fill).into()
        } else {
            input.into()
        }
    }
}

/// One value out of a fixed list. A draft that differs from the saved value is
/// tinted, and `cursor` marks where the arrow keys act.
pub fn select<'a, T: Clone + PartialEq + ToString + 'a>(
    options: Vec<T>,
    value: T,
    cursor: bool,
    changed: bool,
    choose: impl Fn(T) -> Message + 'a,
    [opened, closed]: [Message; 2],
) -> pick_list::PickList<'a, T, Vec<T>, T, Message> {
    pick_list(options, Some(value), choose)
        .on_open(opened)
        .on_close(closed)
        .width(Fill)
        .style(move |theme, status| {
            let mut style = pick_list::default(theme, status);
            let hover = !matches!(status, pick_list::Status::Active);
            style.background = theme::fill(SURFACE, changed, hover, false).into();
            style.border = Border::default()
                .rounded(RADIUS)
                .width(if cursor { 2. } else { 1. })
                .color(if cursor || changed || hover {
                    ACCENT
                } else {
                    LINE
                });
            style.text_color = if changed { ACCENT } else { Color::WHITE };
            style.handle_color = MUTED;
            style
        })
        .menu_style(|theme| {
            let mut style = iced::widget::overlay::menu::default(theme);
            style.background = CARD.into();
            style.text_color = Color::WHITE;
            style.selected_background = SELECTED.into();
            style.selected_text_color = ACCENT;
            style.border = Border::default().rounded(RADIUS).width(1.).color(LINE);
            style
        })
}

pub fn checkbox(checked: bool) -> Element<'static, Message> {
    container(
        checked
            .then(|| symbol(Symbol::Check, 16))
            .map(Element::from)
            .unwrap_or_else(|| space().into()),
    )
    .center_x(20)
    .center_y(20)
    .style(move |_| {
        container::Style::default()
            .background(if checked { SELECTED } else { SURFACE })
            .border(
                Border::default()
                    .rounded(theme::MARK_RADIUS)
                    .width(1.5)
                    .color(if checked { ACCENT } else { MUTED }),
            )
    })
    .into()
}

pub fn line() -> Element<'static, Message> {
    rule::horizontal(1)
        .style(|_: &Theme| rule::Style {
            color: LINE,
            radius: 0.into(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        })
        .into()
}

pub fn card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(4)
        .width(Fill)
        .style(|_| {
            container::Style::default()
                .background(CARD)
                .border(Border::default().rounded(PANEL_RADIUS))
        })
        .into()
}

/// A card that is only as tall as its rows and scrolls once they don't fit.
pub fn list<'a>(id: &'static str, rows: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    card(
        scrollable(rows)
            .id(id)
            .width(Fill)
            .direction(theme::scrollbar(4))
            .style(theme::scroller),
    )
}

pub struct Choice<'a> {
    pub icon: Element<'a, Message>,
    pub name: &'a str,
    pub detail: Option<&'a str>,
    /// The saved value.
    pub current: bool,
    /// The value Apply would save.
    pub selected: bool,
    /// Where Enter acts next. In a plain list this is the selected row.
    pub cursor: bool,
}

pub fn choice<'a>(fit: Fit, action: Message, item: Choice<'a>) -> Element<'a, Message> {
    let line = row![item.icon, label(fit, item.name, item.detail, Color::WHITE)]
        .push((item.current && !item.selected).then(|| text("Current").size(12).color(MUTED)))
        .push(item.selected.then(|| symbol(Symbol::Check, 18)))
        .spacing(12)
        .align_y(Center);
    let cursor = item.cursor;
    button(container(line).center_y(Fill))
        .width(Fill)
        .height(fit.row())
        .padding([0, 10])
        .on_press(action)
        .style(move |_, status| row_style(cursor, status))
        .into()
}

/// A name with an optional second line. Long names are clipped, not wrapped.
pub fn label<'a>(
    fit: Fit,
    name: &'a str,
    detail: Option<&'a str>,
    color: Color,
) -> Element<'a, Message> {
    let mut label = column![
        text(name)
            .size(14)
            .color(color)
            .wrapping(text::Wrapping::None)
    ]
    .width(Fill)
    .spacing(if fit.compact { 0 } else { 1 })
    .clip(true);
    if let Some(detail) = detail {
        label = label.push(
            text(detail)
                .size(if fit.compact { 11 } else { 12 })
                .color(MUTED)
                .wrapping(text::Wrapping::None),
        );
    }
    label.into()
}

/// The three stripes from the Evergreen button.
pub fn brand(unit: u32) -> Element<'static, Message> {
    let stripe = |width: u32| {
        container(space::horizontal())
            .width(width * unit)
            .height(3 * unit)
            .style(|_| container::Style::default().background(Color::WHITE))
    };
    column![stripe(16), stripe(12), stripe(8)]
        .spacing(3 * unit)
        .into()
}
