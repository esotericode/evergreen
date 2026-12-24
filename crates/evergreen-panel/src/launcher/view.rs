// SPDX-License-Identifier: GPL-3.0-or-later
//! Draw Start on one grid: 36 pixel rows, 24 pixel icons and two text sizes.
use super::{
    EDGE, Entry, GAP, HEADING, INSET, Launcher, ROW, search, symbols::Symbol, symbols::icon,
};
use crate::{
    Message,
    direction::{Direction, flow},
};
use evergreen_settings::theme::{self, MUTED};
use evergreen_state::SessionAction;
use iced::{
    Border, Center, Color, Element, Fill, Padding, mouse,
    widget::{
        column, container, image, keyed_column, mouse_area, opaque, rule, scrollable, space, stack,
        text,
    },
    window,
};
use std::hash::{DefaultHasher, Hash, Hasher};

const SIDE: u32 = 200;
const CARD: u32 = SIDE + 2 * INSET;
/// The margin for the letters beside the list.
const LETTER: u32 = 20;
/// The scrollbar and the space before it.
const BAR: u32 = 10;
const SLOT: u32 = 24;
const STEP: usize = 8;

fn label<'a>(value: impl text::IntoFragment<'a>, size: u32) -> text::Text<'a> {
    text(value)
        .size(size)
        .shaping(text::Shaping::Advanced)
        .wrapping(text::Wrapping::None)
}

fn heading<'a>(value: impl text::IntoFragment<'a>, dir: Direction) -> Element<'a, Message> {
    strip(label(value, 12).font(crate::SEMIBOLD), dir)
}

fn caption<'a>(value: impl text::IntoFragment<'a>, dir: Direction) -> Element<'a, Message> {
    strip(label(value, 12), dir)
}

/// Iced draws the scrollbar at the physical right of the rows. From right to
/// left that is between them and what should line up with them.
fn bar(dir: Direction, count: usize, rows: usize) -> u32 {
    if dir == Direction::Rtl && count > rows {
        BAR
    } else {
        0
    }
}

fn strip(value: text::Text<'_>, dir: Direction) -> Element<'_, Message> {
    container(value.color(MUTED))
        .width(Fill)
        .align_x(dir.start())
        .center_y(HEADING)
        .padding([0, 8])
        .clip(true)
        .into()
}

fn symbol(item: &Entry) -> Symbol {
    match item {
        Entry::App(app) | Entry::Favorite(app) | Entry::Star(app, _) => match app.id.as_str() {
            crate::applications::SHORTCUTS => Symbol::Keys,
            crate::applications::ABOUT => Symbol::About,
            _ => Symbol::Settings,
        },
        Entry::Settings(_) => Symbol::Settings,
        Entry::Lock | Entry::Session(SessionAction::Lock) => Symbol::Lock,
        Entry::Desktop(false) => Symbol::Desktop,
        Entry::Desktop(true) => Symbol::Restore,
        Entry::Workspaces(_) => Symbol::Workspaces,
        Entry::Screenshot => Symbol::Screenshot,
        Entry::Power | Entry::Session(SessionAction::ShutDown) => Symbol::Power,
        Entry::Session(SessionAction::Sleep) => Symbol::Sleep,
        Entry::Session(SessionAction::Restart) => Symbol::Restart,
        Entry::Session(SessionAction::SignOut) | Entry::Exit => Symbol::Exit,
    }
}

impl Launcher {
    fn icon(&self, item: &Entry) -> Element<'static, Message> {
        let Some(app) = item.app().filter(|app| !app.builtin()) else {
            return container(icon(symbol(item), 20)).center(SLOT).into();
        };
        if let Some(handle) = self.icons.get(app) {
            return image(handle).width(SLOT).height(SLOT).into();
        }
        let letter = app.name.chars().next().unwrap_or('?').to_string();
        container(label(letter, 12))
            .center(SLOT)
            .style(|_| {
                container::Style {
                    text_color: Some(Color::from_rgb8(223, 232, 242)),
                    border: Border::default().rounded(theme::MARK_RADIUS),
                    ..Default::default()
                }
                .background(Color::from_rgb8(60, 71, 82))
            })
            .into()
    }

    /// The end of a row says what an application is, or the direct keys.
    fn hint(&self, item: &Entry) -> Option<String> {
        let hint = match item {
            Entry::App(app) if self.catalog.duplicates.contains(&app.lowercase) => {
                Some(app.id.as_str())
            }
            Entry::App(app) => app.generic_name.as_deref().or_else(|| {
                (self.catalog.terminal.as_ref() == Some(app)
                    && !app.name.eq_ignore_ascii_case("Terminal"))
                .then_some("Terminal")
            }),
            // The best match, but Enter waits for the full name.
            Entry::Session(_) if self.selected.is_none() && self.entries.first() == Some(item) => {
                Some("Press Down to select")
            }
            Entry::Session(SessionAction::SignOut) if !self.power_open => {
                Some("Ctrl+Super+Esc twice")
            }
            Entry::Lock => Some("Super+L"),
            Entry::Desktop(_) => Some("Super+D"),
            Entry::Workspaces(evergreen_state::Workspace::One) => Some("Super+PgDn"),
            Entry::Workspaces(evergreen_state::Workspace::Two) => Some("Super+PgUp"),
            Entry::Screenshot => Some("Print"),
            _ => None,
        };
        hint.map(str::to_owned)
    }

    fn style(&self, item: &Entry) -> (bool, bool, bool) {
        let over = self.hover.as_ref() == Some(item);
        (
            self.selected.as_ref() == Some(item),
            over,
            over && self.pressed.as_ref() == Some(item),
        )
    }

    fn row<'a>(&'a self, id: window::Id, item: &Entry, dir: Direction) -> Element<'a, Message> {
        let (selected, over, pressed) = self.style(item);
        let name = label(item.label().to_owned(), 14).color(Color::WHITE);
        let mut content = vec![
            self.icon(item),
            space::horizontal().width(GAP).into(),
            // On the card, leave room for the star before it appears.
            container(name)
                .max_width(if matches!(item, Entry::Favorite(_)) {
                    116.
                } else {
                    f32::INFINITY
                })
                .clip(true)
                .into(),
        ];
        let searching = !self.query.is_empty();
        let hint = matches!(item, Entry::App(_)) && (searching || selected || over)
            || searching && item.app().is_none();
        // The name keeps its room and the hint is cut first.
        let hint = hint.then(|| self.hint(item)).flatten();
        content.push(
            container(hint.map(|hint| label(hint, 12).color(MUTED)))
                .width(Fill)
                .align_x(dir.opposite().start())
                .padding(dir.padding(0., 8.))
                .clip(true)
                .into(),
        );
        // Keyboard users learn about the star from the row they are on.
        if (over || selected && !searching)
            && let Some(app) = item.app()
            && super::can_star(app)
        {
            let star = Entry::Star(app.clone(), matches!(item, Entry::Favorite(_)));
            content.push(self.star_button(id, star, dir));
        }
        let surface = container(dir.row(content).width(Fill).align_y(Center))
            .width(Fill)
            .center_y(ROW)
            .padding([0, 8])
            .style(move |_| crate::row_style(selected, over, pressed));
        clickable(id, item.clone(), surface.into())
    }

    fn star_button(&self, id: window::Id, star: Entry, dir: Direction) -> Element<'_, Message> {
        let kept = matches!(&star, Entry::Star(app, _) if self.favorites.has(&app.id));
        let over = self.star.as_ref() == Some(&star);
        let pressed = over && self.pressed.as_ref() == Some(&star);
        let glyph = icon(
            if kept {
                Symbol::StarFilled
            } else {
                Symbol::Star
            },
            16,
        );
        let cell = container(glyph).center(SLOT).style(move |_| {
            container::Style {
                border: Border::default().rounded(theme::MARK_RADIUS),
                ..Default::default()
            }
            .background(match (pressed, over) {
                (true, _) => theme::PRESSED,
                (_, true) => theme::RAISED_HOVER,
                _ => Color::TRANSPARENT,
            })
        });
        container(clickable(id, star, cell.into()))
            .padding(dir.padding(0., 8.))
            .into()
    }

    /// Power and Lock show their shape at rest, unlike the rows.
    fn button<'a>(&'a self, id: window::Id, item: Entry, dir: Direction) -> Element<'a, Message> {
        let (selected, over, pressed) = self.style(&item);
        let open = item == Entry::Power && self.power_open;
        let wide = item != Entry::Lock;
        let mut content = vec![container(icon(symbol(&item), 20)).center(SLOT).into()];
        if wide {
            content.push(space::horizontal().width(GAP).into());
            let name = label(item.label().to_owned(), 14);
            content.push(name.width(Fill).align_x(dir.start()).into());
        }
        if item == Entry::Power {
            content.push(icon(Symbol::Up, 14));
        }
        let surface = container(dir.row(content).width(Fill).align_y(Center))
            .center_y(ROW)
            .padding([0, if wide { 12 } else { 6 }])
            .width(if wide { Fill } else { ROW.into() })
            .style(move |_| {
                container::Style {
                    text_color: Some(Color::WHITE),
                    border: if selected {
                        theme::ring(true)
                    } else {
                        theme::ring(true).width(1).color(theme::EDGE)
                    },
                    ..Default::default()
                }
                .background(match (pressed, over, selected || open) {
                    (false, true, false) => theme::RAISED_HOVER,
                    (_, _, marked) => theme::fill(theme::RAISED, marked, over, pressed),
                })
            });
        clickable(id, item, surface.into())
    }

    fn side_column(&self, id: window::Id, dir: Direction) -> Element<'_, Message> {
        let starred = self.starred();
        let height = self.layout.card() as u32 * ROW;
        let rows: Element<'_, Message> = if starred.is_empty() {
            container(
                text("Point at an app and click its star to keep it here.")
                    .size(12)
                    .color(MUTED),
            )
            .width(Fill)
            .height(height)
            .align_x(dir.start())
            .padding(8)
            .into()
        } else {
            // Each row keeps its own state. When one leaves, the next has to
            // notice that it is under the pointer now.
            let rows = keyed_column(
                starred
                    .iter()
                    .map(|item| (key(item), self.row(id, item, dir))),
            );
            scrolling(id, &self.card.id, rows.width(SIDE), height)
        };
        let bar = bar(dir, starred.len(), self.layout.card());
        let aligned = |item| container(item).padding(dir.padding(0., bar as f32));
        let foot = self
            .settings()
            .map(|settings| aligned(self.row(id, &settings, dir)));
        let card = container(
            column![
                aligned(heading(self.favorites.error.unwrap_or("Favorites"), dir)),
                rows,
                foot
            ]
            .width(SIDE),
        )
        .padding(INSET as f32)
        .height(HEADING + self.layout.list() + 2 * INSET)
        .style(|_| {
            container::Style {
                border: Border::default().rounded(theme::PANEL_RADIUS),
                ..Default::default()
            }
            .background(theme::CARD)
        });
        // The line lies on the edge between two rows, so nothing moves for
        // it. It would cut into the fill of a marked row.
        let marked = [&self.selected, &self.hover]
            .into_iter()
            .any(|item| matches!(item, Some(Entry::Settings(_))));
        let line = (!marked).then(|| {
            container(rule::horizontal(1).style(crate::divider)).padding(Padding {
                top: (INSET + HEADING + height - 1) as f32,
                bottom: 0.,
                ..Padding::new(INSET as f32)
            })
        });
        let leave = self.button(id, self.leave(), dir);
        let controls = if self.lock {
            flow![dir, leave, self.button(id, Entry::Lock, dir)].spacing(EDGE)
        } else {
            flow![dir, leave]
        };
        column![stack![card, line], space::vertical(), controls]
            .width(CARD)
            .into()
    }

    fn list_column<'a>(
        &'a self,
        id: window::Id,
        launching: bool,
        dir: Direction,
        lost_focus: &'a std::cell::Cell<bool>,
    ) -> Element<'a, Message> {
        let count = self.entries.len();
        let searching = !self.query.is_empty();
        let title = match (searching, count) {
            _ if launching => "Opening application…".to_owned(),
            (false, _) => "Applications".to_owned(),
            (_, 0) => String::new(),
            (_, 1) => "1 match".to_owned(),
            _ => format!("{count} matches"),
        };
        let list: Element<'_, Message> = if count == 0 {
            let (first, second) = if searching {
                (
                    format!("No matches for “{}”", self.query.trim()),
                    "Press Esc to clear.",
                )
            } else {
                (
                    "No applications available".to_owned(),
                    "Check your installed applications.",
                )
            };
            container(
                column![label(first, 14), label(second, 14).color(MUTED)].align_x(dir.start()),
            )
            .width(Fill)
            .height(self.layout.list())
            .align_x(dir.start())
            .padding(dir.padding(8., (LETTER + 8) as f32))
            .clip(true)
            .into()
        } else {
            // Keep the full scroll range while laying out just the viewport
            // and some extra rows. Widgets remember the pointer by position,
            // so move the window of rows rarely and by more than one notch of
            // the wheel. Otherwise the wrong row can stay marked.
            let first = (self.list.offset as usize / ROW as usize)
                .min(count)
                .saturating_sub(2)
                / STEP
                * STEP;
            let end = (first + self.layout.rows + 5 + STEP).min(count);
            let top = self.list.top();
            let letter = |i: usize| initial(self.entries[i].label());
            let rows = column![space::vertical().height(first as u32 * ROW)]
                .extend((first..end).map(|i| {
                    // The top row repeats its letter while the list scrolls.
                    let show = !searching && (i == top || i == 0 || letter(i) != letter(i - 1));
                    let mark = container(
                        show.then(|| label(letter(i), 12).color(Color::from_rgb8(138, 146, 156))),
                    )
                    .center_x(LETTER)
                    .center_y(ROW);
                    flow![dir, mark, self.row(id, &self.entries[i], dir)].into()
                }))
                .push(space::vertical().height((count - end) as u32 * ROW));
            scrolling(id, &self.list.id, rows, self.layout.list())
        };
        let bar = bar(dir, count, self.layout.rows);
        let aligned = |item| container(item).padding(dir.padding(0., (LETTER + bar) as f32));
        let field = search::field(id, &self.query, dir, self.selected.is_none(), lost_focus);
        column![
            space::vertical().height(INSET),
            aligned(heading(title, dir)),
            list,
            space::vertical(),
            aligned(field)
        ]
        .width(Fill)
        .into()
    }

    /// The session actions, directly above their button.
    fn power_menu(&self, id: window::Id, dir: Direction) -> Element<'_, Message> {
        let (stay, close): (Vec<_>, Vec<_>) = self
            .session()
            .into_iter()
            .partition(|item| item == &Entry::Session(SessionAction::Sleep));
        let mut items = column![].width(SIDE);
        for item in &stay {
            items = items
                .push(self.row(id, item, dir))
                .push(space::vertical().height(3))
                .push(rule::horizontal(1).style(crate::divider))
                .push(space::vertical().height(4));
        }
        items = items.push(caption("These close all windows", dir));
        items = items.extend(close.iter().map(|item| self.row(id, item, dir)));
        let menu = container(items)
            .padding(INSET as f32)
            .style(crate::popup_style);
        // A press anywhere else only closes this menu. That includes the
        // button below it, where a second click of a double click lands.
        let place = container(opaque(menu))
            .width(Fill)
            .height(Fill)
            .align_x(dir.start())
            .align_bottom(Fill)
            .padding(Padding {
                bottom: (EDGE + ROW + INSET) as f32,
                ..Padding::new(EDGE as f32)
            });
        mouse_area(place)
            .interaction(mouse::Interaction::Idle)
            .on_press(Message::PowerClosed(id))
            .on_right_press(Message::PowerClosed(id))
            .on_middle_press(Message::PowerClosed(id))
            .into()
    }

    pub fn view<'a>(
        &'a self,
        id: window::Id,
        launching: bool,
        dir: Direction,
        lost_focus: &'a std::cell::Cell<bool>,
    ) -> Element<'a, Message> {
        let side = self.side_column(id, dir);
        let list = self.list_column(id, launching, dir, lost_focus);
        let gap = space::horizontal().width(GAP);
        let page = container(flow![dir, side, gap, list].height(Fill))
            .padding(EDGE as f32)
            .width(Fill)
            .height(Fill)
            .style(crate::popup_style);
        stack![page, self.power_open.then(|| self.power_menu(id, dir))].into()
    }
}

/// The letter that a name is filed under. Digits and signs share one.
fn initial(name: &str) -> String {
    match name.chars().find(|c| !c.is_whitespace()) {
        Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
        _ => "#".to_owned(),
    }
}

fn scrolling<'a>(
    id: window::Id,
    list: &iced::widget::Id,
    rows: impl Into<Element<'a, Message>>,
    height: u32,
) -> Element<'a, Message> {
    let list = list.clone();
    scrollable(rows)
        .id(list.clone())
        .height(height)
        .width(Fill)
        .direction(theme::scrollbar(BAR - 6))
        .style(theme::scroller)
        .on_scroll(move |v| Message::Scroll(id, list.clone(), v.absolute_offset().y))
        .into()
}

fn key(item: &Entry) -> u64 {
    let mut hasher = DefaultHasher::new();
    item.app().map(|app| &app.id).hash(&mut hasher);
    hasher.finish()
}

fn clickable<'a>(
    id: window::Id,
    item: Entry,
    surface: Element<'a, Message>,
) -> Element<'a, Message> {
    mouse_area(surface)
        .interaction(mouse::Interaction::Pointer)
        .on_enter(Message::Hover(id, item.clone(), true))
        .on_exit(Message::Hover(id, item.clone(), false))
        .on_press(Message::Press(id, item.clone()))
        .on_release(Message::Release(id, item))
        .into()
}
