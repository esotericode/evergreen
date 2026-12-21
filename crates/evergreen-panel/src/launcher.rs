// SPDX-License-Identifier: GPL-3.0-or-later
//! Menu filtering and navigation operate only on known entries.
mod search;
mod symbols;
use crate::{
    Message,
    applications::{Application, Catalog},
    direction::{Direction, flow},
};
use evergreen_state::Workspace;
use iced::widget::image;
use iced::{
    Border, Center, Color, Element, Fill, Task,
    keyboard::key::Named,
    mouse,
    widget::{button, column, container, mouse_area, operation, rule, scrollable, space, text},
    window,
};
use std::sync::Arc;
use symbols::{Symbol, icon};

const ROW: usize = 32;
const PAGE: usize = 5;
const HEADER: u32 = 38;
const SUBPAGE: u32 = HEADER + (PAGE * ROW) as u32;
const MUTED: Color = Color::from_rgb8(187, 197, 209);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    App(Arc<Application>),
    All,
    Lock,
    Desktop(bool),
    Workspaces,
    Workspace(Workspace),
    Shortcuts,
    About,
    Dismiss,
    Exit,
}

impl Entry {
    fn label(&self) -> &str {
        match self {
            Self::App(app) => &app.name,
            Self::All => "All applications",
            Self::Lock => "Lock screen",
            Self::Desktop(false) => "Show desktop",
            Self::Desktop(true) => "Restore windows",
            Self::Workspaces => "Workspaces",
            Self::Workspace(Workspace::One) => "Workspace 1",
            Self::Workspace(Workspace::Two) => "Workspace 2",
            Self::Shortcuts => "Keyboard shortcuts",
            Self::About => "About Evergreen",
            Self::Dismiss => "Close menu",
            Self::Exit => "Exit panel",
        }
    }
}

pub struct Launcher {
    pub icons: crate::quick::icons::Cache,
    pub catalog: Arc<Catalog>,
    pub query: String,
    pub all: bool,
    pub entries: Vec<Entry>,
    selected: Option<Entry>,
    pub hover: Option<Entry>,
    pub pressed: Option<Entry>,
    list_id: iced::widget::Id,
    offset: f32,
    info: Option<Entry>,
    standalone: bool,
    lock: bool,
    desktop: Option<bool>,
    workspace: Option<Workspace>,
}

impl Default for Launcher {
    fn default() -> Self {
        let mut menu = Self {
            icons: Default::default(),
            catalog: Arc::default(),
            query: String::new(),
            all: false,
            entries: Vec::new(),
            selected: None,
            hover: None,
            pressed: None,
            list_id: iced::widget::Id::unique(),
            offset: 0.,
            info: None,
            standalone: true,
            lock: false,
            desktop: None,
            workspace: None,
        };
        menu.rebuild();
        menu
    }
}

impl Launcher {
    pub fn open(
        &mut self,
        standalone: bool,
        desktop: Option<bool>,
        workspace: Option<Workspace>,
        lock: bool,
    ) {
        self.standalone = standalone;
        self.lock = lock && !standalone;
        self.desktop = desktop;
        self.workspace = workspace;
        self.home();
    }

    fn actions(&self) -> Vec<Entry> {
        let mut items = Vec::with_capacity(6);
        if self.lock {
            items.push(Entry::Lock);
        }
        items.extend(self.desktop.map(Entry::Desktop));
        if self.workspace.is_some() {
            items.push(Entry::Workspaces);
        }
        items.extend([Entry::Shortcuts, Entry::About, Entry::Dismiss]);
        if self.standalone {
            items.push(Entry::Exit);
        }
        items
    }

    fn exact_lock(&self) -> bool {
        let query = self.query.trim();
        self.lock
            && (query.eq_ignore_ascii_case("lock") || query.eq_ignore_ascii_case("lock screen"))
    }

    fn rebuild(&mut self) {
        self.pressed = None;
        self.hover = None;
        self.entries.clear();
        if self.info == Some(Entry::Workspaces) {
            self.entries
                .extend([Workspace::One, Workspace::Two].map(Entry::Workspace));
        }
        if self.info.is_some() {
            return;
        }
        if !self.all && self.query.is_empty() {
            self.entries
                .extend(self.catalog.terminal.clone().map(Entry::App));
            for app in crate::quick::targets(&self.catalog).into_iter().flatten() {
                let entry = Entry::App(app);
                if self.entries.len() < 3 && !self.entries.contains(&entry) {
                    self.entries.push(entry);
                }
            }
            self.entries.push(Entry::All);
            self.entries.extend(self.actions());
            return;
        }
        let query = self.query.trim().to_lowercase();
        if !self.query.is_empty() && query.is_empty() {
            return;
        }
        let alias = !query.is_empty() && "terminal".contains(&query);
        for app in &self.catalog.apps {
            if app.lowercase.contains(&query)
                || (alias && self.catalog.terminal.as_ref() == Some(app))
            {
                self.entries.push(Entry::App(app.clone()));
            }
        }
        // Keep name matches and the selected terminal first. Fall back to
        // desktop metadata only on a miss, so "term" remains unambiguous.
        if !query.is_empty() && self.entries.is_empty() {
            self.entries.extend(
                self.catalog
                    .apps
                    .iter()
                    .filter(|app| app.aliases.iter().any(|alias| alias.contains(&query)))
                    .cloned()
                    .map(Entry::App),
            );
        }
        if !query.is_empty() {
            // "Clock" contains "lock". Keep the supervised command first
            // even if a desktop file has the very same name.
            let exact_lock = self.exact_lock();
            if exact_lock {
                self.entries.insert(0, Entry::Lock);
            }
            self.entries.extend(
                std::iter::once(Entry::All)
                    .chain(self.actions())
                    .filter(|entry| !exact_lock || entry != &Entry::Lock)
                    .filter(|entry| entry.label().to_lowercase().contains(&query)),
            );
        }
    }

    pub fn refresh(&mut self, catalog: Arc<Catalog>) -> Task<Message> {
        self.catalog = catalog;
        self.rebuild();
        // A replacement or removal must never arm the remaining match.
        self.selected = self
            .selected
            .take()
            .filter(|item| self.entries.contains(item));
        Task::batch([self.icons.refresh(&self.catalog), self.reveal()])
    }

    pub fn edit(&mut self, query: String) -> Task<Message> {
        self.query = query;
        self.info = None;
        self.offset = 0.;
        self.rebuild();
        self.selected = if self.query.is_empty() {
            None
        } else if self.exact_lock() {
            Some(Entry::Lock)
        } else if let [only] = &self.entries[..] {
            Some(only.clone())
        } else {
            self.selected
                .take()
                .filter(|item| self.entries.contains(item))
                .or_else(|| match self.query.trim().to_ascii_lowercase().as_str() {
                    "term" | "terminal" => self.catalog.terminal.clone().map(Entry::App),
                    _ => None,
                })
        };
        self.reveal()
    }

    pub fn home(&mut self) {
        self.all = false;
        let _ = self.edit(String::new());
    }

    pub fn show_all(&mut self) {
        self.all = true;
        let _ = self.edit(String::new());
    }

    pub fn show_info(&mut self, page: Entry) {
        self.home();
        if page == Entry::Workspaces {
            self.selected = self.workspace.map(Entry::Workspace);
        }
        self.info = Some(page);
        self.rebuild();
    }

    pub fn in_subpage(&self) -> bool {
        self.all || self.info.is_some()
    }

    fn visible(&self, index: usize) -> bool {
        let top = (index * ROW) as f32;
        top + ROW as f32 > self.offset && top < self.offset + (PAGE * ROW) as f32
    }

    pub fn choice(&self) -> Option<Entry> {
        // Wheel scrolling must not activate an off-screen row. A redraw
        // between two keyboard scroll operations may report an intermediate
        // offset, so keep the selection itself tied to the application.
        self.index()
            .filter(|&i| (!self.all && self.query.is_empty()) || self.visible(i))
            .map(|i| self.entries[i].clone())
    }

    pub fn navigate(&mut self, key: Named) -> Task<Message> {
        use Named::*;
        let n = self.entries.len();
        if n == 0 {
            return Task::none();
        }
        let current = self.index();
        let index = match key {
            ArrowDown => current.map_or(0, |i| (i + 1) % n),
            ArrowUp => current.map_or(n - 1, |i| (i + n - 1) % n),
            PageDown => current.map_or(PAGE - 1, |i| i + PAGE).min(n - 1),
            PageUp => current.unwrap_or(n).saturating_sub(PAGE),
            Home if self.all && self.query.is_empty() => 0,
            End if self.all && self.query.is_empty() => n - 1,
            _ => return Task::none(),
        };
        self.pressed = None;
        self.selected = Some(self.entries[index].clone());
        self.reveal()
    }

    fn index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.entries.iter().position(|item| item == selected)
    }

    fn reveal(&mut self) -> Task<Message> {
        if !self.all && self.query.is_empty() {
            return Task::none();
        }
        if let Some(i) = self.index() {
            self.offset = self.offset.clamp(
                ((i + 1).saturating_sub(PAGE) * ROW) as f32,
                (i * ROW) as f32,
            );
        }
        self.offset = self
            .offset
            .min((self.entries.len().saturating_sub(PAGE) * ROW) as f32);
        // Several keys can be delivered together. Iced runs their operations
        // asynchronously, so only the newest one may move the current list.
        self.list_id = iced::widget::Id::unique();
        operation::scroll_to(
            self.list_id.clone(),
            scrollable::AbsoluteOffset {
                x: 0.,
                y: self.offset,
            },
        )
    }

    pub fn scrolled(&mut self, list: iced::widget::Id, y: f32) {
        if list != self.list_id || self.offset == y || !self.all && self.query.is_empty() {
            return;
        }
        self.offset = y;
        self.pressed = None;
    }

    fn symbol(&self, item: &Entry, size: u32) -> Element<'static, Message> {
        let symbol = match item {
            Entry::All => Symbol::Grid,
            Entry::Lock => Symbol::Lock,
            Entry::Desktop(false) => Symbol::Desktop,
            Entry::Desktop(true) => Symbol::Restore,
            Entry::Workspaces | Entry::Workspace(_) => Symbol::Workspaces,
            Entry::Shortcuts => Symbol::Keys,
            Entry::Dismiss => Symbol::Close,
            Entry::Exit => Symbol::Exit,
            Entry::About => Symbol::About,
            Entry::App(app) => {
                if let Some(handle) = self.icons.get(app) {
                    return image(handle).width(size).height(size).into();
                }
                let letter = app.name.chars().next().unwrap_or('?').to_string();
                return container(text(letter).size(12).shaping(text::Shaping::Advanced))
                    .center(size)
                    .style(|_| {
                        container::Style {
                            text_color: Some(Color::from_rgb8(223, 232, 242)),
                            border: Border::default().rounded(5),
                            ..Default::default()
                        }
                        .background(Color::from_rgb8(60, 71, 82))
                    })
                    .into();
            }
        };
        icon(symbol, 19)
    }

    fn item<'a>(&self, id: window::Id, item: &'a Entry, dir: Direction) -> Element<'a, Message> {
        let active = Some(item) == self.selected.as_ref();
        let hovered = Some(item) == self.hover.as_ref();
        let pressed = Some(item) == self.pressed.as_ref();
        let home = !self.all && self.query.is_empty();
        let terminal = matches!(item, Entry::App(app) if self.catalog.terminal.as_ref()==Some(app));
        let title = if home && item == &Entry::Lock {
            "Lock"
        } else if home && terminal {
            "Terminal"
        } else {
            item.label()
        };
        let label = text(title)
            .size(14)
            .shaping(text::Shaping::Advanced)
            .wrapping(text::Wrapping::None);
        let size = if home { 22 } else { 20 };
        let mut content = Vec::with_capacity(4);
        content.push(container(self.symbol(item, size)).center(22).into());
        content.push(
            container(label)
                .width(Fill)
                .align_x(dir.start())
                .clip(true)
                .into(),
        );
        let hint = match item {
            Entry::App(app) if !home && self.catalog.duplicates.contains(&app.lowercase) => {
                Some(app.id.as_str())
            }
            Entry::App(app) if home && terminal && app.name != "Terminal" => {
                Some(app.name.as_str())
            }
            Entry::App(_) if !home && terminal && !self.query.is_empty() => Some("Terminal"),
            Entry::Workspace(w) if self.workspace == Some(*w) => Some("Current"),
            Entry::Workspaces => self.workspace.map(|w| {
                if w == Workspace::One {
                    "1 of 2"
                } else {
                    "2 of 2"
                }
            }),
            Entry::Dismiss => Some("Esc"),
            Entry::Lock if !home => Some("Super+L"),
            Entry::Desktop(_) => Some("Super+D"),
            _ => None,
        };
        if let Some(hint) = hint {
            content.push(
                container(
                    text(hint)
                        .shaping(text::Shaping::Advanced)
                        .size(12)
                        .color(MUTED)
                        .wrapping(text::Wrapping::None),
                )
                .max_width(if home { 76 } else { 190 })
                .clip(true)
                .into(),
            );
        } else if item == &Entry::All {
            content.push(text(self.catalog.apps.len()).size(12).color(MUTED).into());
        }
        if matches!(
            item,
            Entry::All | Entry::Workspaces | Entry::Shortcuts | Entry::About
        ) {
            content.push(icon(
                if dir == Direction::Rtl {
                    Symbol::Back
                } else {
                    Symbol::Next
                },
                14,
            ));
        }
        let surface = container(dir.row(content).width(Fill).spacing(10).align_y(Center))
            .width(Fill)
            .center_y(
                if home
                    && item != &Entry::Lock
                    && (self.workspace.is_none()
                        || matches!(item, Entry::App(_) | Entry::All | Entry::Workspace(_)))
                {
                    40
                } else {
                    ROW as u32
                },
            )
            .padding([0, 8])
            .style(move |_| {
                let color = if pressed && hovered {
                    Color::from_rgb8(64, 75, 86)
                } else if active {
                    Color::from_rgb8(45, 58, 72)
                } else if hovered {
                    Color::from_rgb8(57, 57, 57)
                } else {
                    Color::TRANSPARENT
                };
                container::Style {
                    text_color: Some(Color::WHITE),
                    border: Border {
                        width: 1.,
                        radius: 5.into(),
                        color: if active && hovered {
                            Color::from_rgb8(179, 220, 255)
                        } else if active {
                            Color::from_rgb8(136, 202, 255)
                        } else {
                            Color::TRANSPARENT
                        },
                    },
                    ..Default::default()
                }
                .background(color)
            });
        mouse_area(surface)
            .interaction(mouse::Interaction::Pointer)
            .on_enter(Message::Hover(id, item.clone(), true))
            .on_exit(Message::Hover(id, item.clone(), false))
            .on_press(Message::Press(id, item.clone()))
            .on_release(Message::Release(id, item.clone()))
            .into()
    }

    fn list(&self, id: window::Id, dir: Direction) -> Element<'_, Message> {
        let count = self.entries.len();
        let title = if self.query.is_empty() {
            "All applications"
        } else {
            "Search results"
        };
        let unit = match (self.query.is_empty(), count) {
            (true, 1) => "app",
            (true, _) => "apps",
            (false, 1) => "match",
            (false, _) => "matches",
        };
        let header = header(id, title, Some(format!("{count} {unit}")), dir);
        let list: Element<'_, Message> = if count == 0 {
            let empty = if self.query.is_empty() {
                "No applications available"
            } else {
                "No matches"
            };
            container(
                column![
                    icon(Symbol::Search, 22),
                    text(empty).size(15),
                    text(if self.query.is_empty() {
                        "Check your installed applications."
                    } else {
                        "Try a different name or press Esc to clear."
                    })
                    .size(13)
                    .color(MUTED)
                ]
                .spacing(7)
                .align_x(Center),
            )
            .center(Fill)
            .into()
        } else {
            // Keep the full scroll range while laying out just the viewport
            // and two extra rows on each side.
            let first = (self.offset as usize / ROW).min(count).saturating_sub(2);
            let end = (first + PAGE + 5).min(count);
            let rows = column![space::vertical().height((first * ROW) as f32)]
                .extend(
                    self.entries[first..end]
                        .iter()
                        .map(|item| self.item(id, item, dir)),
                )
                .push(space::vertical().height(((count - end) * ROW) as f32));
            let list_id = self.list_id.clone();
            scrollable(rows)
                .id(list_id.clone())
                .height((PAGE * ROW) as f32)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(6)
                        .scroller_width(6)
                        .spacing(6),
                ))
                .on_scroll(move |v| Message::Scroll(id, list_id.clone(), v.absolute_offset().y))
                .into()
        };
        column![header, list].height(SUBPAGE).into()
    }

    fn front(&self, id: window::Id, launching: bool, dir: Direction) -> Element<'_, Message> {
        let all = self
            .entries
            .iter()
            .position(|item| item == &Entry::All)
            .expect("home has an applications list");
        let mut apps = column![section(
            dir,
            if launching {
                "OPENING APPLICATION…"
            } else {
                "APPLICATIONS"
            }
        )]
        .width(Fill)
        .align_x(dir.start())
        .height(192);
        if all == 0 {
            apps = apps
                .push(container(text("No shortcuts configured").size(13).color(MUTED)).padding(8));
        }
        apps = apps
            .extend(
                self.entries[..all]
                    .iter()
                    .map(|item| self.item(id, item, dir)),
            )
            .push(space::vertical())
            .push(self.item(id, &self.entries[all], dir));
        let mut rest = &self.entries[all + 1..];
        // Lock uses the heading row so it remains visible without moving
        // any desktop actions or shrinking the applications list.
        let heading = if let [lock @ Entry::Lock, rows @ ..] = rest {
            rest = rows;
            flow![
                dir,
                section(dir, "DESKTOP"),
                container(self.item(id, lock, dir)).width(94)
            ]
            .into()
        } else {
            section(dir, "DESKTOP")
        };
        let mut desktop = column![heading]
            .width(Fill)
            .align_x(dir.start())
            .height(192);
        if !self.standalone && self.desktop.is_none() {
            desktop = desktop.push(
                container(
                    flow![
                        dir,
                        container(icon(Symbol::Desktop, 19)).center(22),
                        text("Show desktop")
                            .size(14)
                            .color(Color::from_rgb8(150, 150, 150)),
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .padding([0, 8])
                .center_y(if self.workspace.is_some() { 32 } else { 40 }),
            );
        }
        desktop = desktop.extend(rest.iter().map(|item| self.item(id, item, dir)));
        flow![dir, apps, rule::vertical(1).style(crate::divider), desktop]
            .spacing(12)
            .height(192)
            .into()
    }

    fn information(&self, id: window::Id, page: &Entry, dir: Direction) -> Element<'_, Message> {
        let mut body = column![header(id, page.label(), None, dir)].height(SUBPAGE);
        if page == &Entry::Workspaces {
            body = body
                .extend(self.entries.iter().map(|entry| self.item(id, entry, dir)))
                .push(space::vertical())
                .push(shortcut(dir, "Switch workspace", "Super + PgUp / PgDn"))
                .push(shortcut(
                    dir,
                    "Move focused window",
                    "Super + Shift + PgUp / PgDn",
                ))
                .push(space::vertical().height(4));
        } else if page == &Entry::Shortcuts {
            for (label, keys) in [
                ("Open the menu", "Alt + F1"),
                ("Switch windows", "Alt + Tab  /  Alt + Shift + Tab"),
                ("Select a task", "Super + T"),
                ("Focus the tray", "Super + B"),
                ("Show or restore the desktop", "Super + D"),
                ("Quick launch", "Super + 1, 2 or 3"),
            ] {
                body = body.push(shortcut(dir, label, keys));
            }
        } else {
            body = body.push(
                container(
                    column![
                        flow![
                            dir,
                            crate::brand_mark(),
                            text("Evergreen Desktop").size(20).font(crate::SEMIBOLD)
                        ]
                        .spacing(10)
                        .align_y(Center),
                        text("A Wayland desktop built with River, Rust and Iced.").size(14),
                        text(concat!("Development build ", env!("CARGO_PKG_VERSION")))
                            .size(13)
                            .color(MUTED)
                    ]
                    .spacing(8)
                    .align_x(Center),
                )
                .center(Fill),
            );
        }
        body.into()
    }

    pub fn view<'a>(
        &'a self,
        id: window::Id,
        launching: bool,
        dir: Direction,
        lost_focus: &'a std::cell::Cell<bool>,
    ) -> Element<'a, Message> {
        let content = if let Some(page) = &self.info {
            self.information(id, page, dir)
        } else if self.all || !self.query.is_empty() {
            self.list(id, dir)
        } else {
            self.front(id, launching, dir)
        };
        container(column![
            content,
            space::vertical(),
            search::field(id, &self.query, dir, lost_focus)
        ])
        // The taller navigation header grows upwards. Keep search and the
        // first result at the same height on every page.
        .padding(
            iced::Padding::new(12.).top(if self.in_subpage() || !self.query.is_empty() {
                12. - (HEADER - ROW as u32) as f32
            } else {
                12.
            }),
        )
        .width(Fill)
        .height(Fill)
        .style(crate::popup_style)
        .into()
    }
}

fn shortcut(dir: Direction, label: &'static str, keys: &'static str) -> Element<'static, Message> {
    container(
        flow![
            dir,
            text(label).size(14),
            space::horizontal(),
            crate::key_cap(keys)
        ]
        .align_y(Center),
    )
    .center_y(26)
    .padding([0, 10])
    .into()
}

fn header(
    id: window::Id,
    title: &str,
    count: Option<String>,
    dir: Direction,
) -> Element<'static, Message> {
    let arrow = if dir == Direction::Rtl {
        Symbol::ArrowRight
    } else {
        Symbol::ArrowLeft
    };
    let back = button(
        flow![dir, icon(arrow, 18), text("Back").size(14)]
            .spacing(6)
            .align_y(Center),
    )
    .padding([7, 9])
    .style(|_, status| {
        button::Style {
            text_color: Color::WHITE,
            border: Border::default().rounded(5),
            ..Default::default()
        }
        .with_background(match status {
            button::Status::Hovered => Color::from_rgb8(57, 57, 57),
            button::Status::Pressed => Color::from_rgb8(64, 75, 86),
            _ => Color::TRANSPARENT,
        })
    })
    .on_press(Message::Home(id));
    // Equal side slots keep the title centered as the count changes.
    let bar = flow![
        dir,
        container(back).width(100).align_x(dir.start()),
        container(text(title.to_owned()).size(15).font(crate::SEMIBOLD)).center_x(Fill),
        container(count.map(|s| text(s).size(12).color(MUTED)))
            .width(100)
            .padding([0, 8])
            .align_x(dir.opposite().start())
    ]
    .align_y(Center)
    .height(HEADER - 4);
    column![
        bar,
        rule::horizontal(1).style(crate::divider),
        space::vertical().height(3)
    ]
    .into()
}

fn section(dir: Direction, label: &'static str) -> Element<'static, Message> {
    container(text(label).size(12).color(MUTED).font(crate::SEMIBOLD))
        .width(Fill)
        .align_x(dir.start())
        .center_y(32)
        .padding([0, 8])
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn put(root: &Path, id: &str, name: &str) {
        fs::write(
            root.join(format!("{id}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec=/bin/true %U\n"),
        )
        .unwrap();
    }

    fn read(root: &Path) -> Arc<Catalog> {
        Arc::new(Catalog::read(std::iter::once(root.to_owned()), None))
    }

    #[test]
    fn only_a_supervised_locker_offers_lock_in_the_menu_and_search() {
        let mut launcher = Launcher::default();
        for (standalone, lock) in [(true, false), (true, true), (false, false)] {
            launcher.open(standalone, None, None, lock);
            assert!(!launcher.entries.contains(&Entry::Lock));
            let _ = launcher.edit("lock screen".into());
            assert!(launcher.entries.is_empty());
        }
        launcher.open(false, None, None, true);
        assert_eq!(&launcher.entries[..2], &[Entry::All, Entry::Lock]);
        let _ = launcher.navigate(Named::ArrowDown);
        let _ = launcher.navigate(Named::ArrowDown);
        assert_eq!(launcher.choice(), Some(Entry::Lock));
        launcher.home();
        let _ = launcher.edit("LOCK SCREEN".into());
        assert_eq!(launcher.choice(), Some(Entry::Lock));
        launcher.show_all();
        assert!(!launcher.entries.contains(&Entry::Lock));
    }

    #[test]
    fn exact_lock_search_prefers_the_builtin_over_app_names() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "clock", "Clock");
        put(dir.path(), "duplicate", "Lock Screen");
        let mut launcher = Launcher::default();
        let _ = launcher.refresh(read(dir.path()));
        launcher.open(false, None, None, true);
        for query in ["lock", " LOCK screen "] {
            let _ = launcher.edit(query.into());
            assert_eq!(launcher.entries.first(), Some(&Entry::Lock));
            assert_eq!(launcher.choice(), Some(Entry::Lock));
            assert_eq!(
                launcher
                    .entries
                    .iter()
                    .filter(|e| **e == Entry::Lock)
                    .count(),
                1
            );
            let _ = launcher.navigate(Named::ArrowDown);
            assert!(matches!(launcher.choice(), Some(Entry::App(_))));
        }
    }

    #[test]
    fn supervised_actions_reach_the_last_row_without_exposing_panel_exit() {
        let dir = tempfile::tempdir().unwrap();
        for id in ["alpha", "beta", "gamma"] {
            put(dir.path(), id, id);
        }
        let mut catalog = read(dir.path());
        Arc::get_mut(&mut catalog).unwrap().quick_launch = vec![
            "alpha.desktop".into(),
            "beta.desktop".into(),
            "gamma.desktop".into(),
        ];
        let mut launcher = Launcher::default();
        let _ = launcher.refresh(catalog);
        launcher.open(false, Some(false), Some(Workspace::One), false);
        assert_eq!(launcher.entries.len(), 9);
        let _ = launcher.navigate(Named::ArrowUp);
        assert_eq!(launcher.choice(), Some(Entry::Dismiss));
        let _ = launcher.edit("exit panel".into());
        assert_eq!(launcher.choice(), None);
        launcher.show_info(Entry::Shortcuts);
        let _ = launcher.navigate(Named::ArrowDown);
        assert_eq!(launcher.choice(), None);
        let _ = launcher.edit("show desktop".into());
        assert_eq!(launcher.choice(), Some(Entry::Desktop(false)));
        launcher.open(false, Some(true), Some(Workspace::Two), false);
        let _ = launcher.edit("restore windows".into());
        assert_eq!(launcher.choice(), Some(Entry::Desktop(true)));
    }

    #[test]
    fn search_uses_cached_desktop_metadata_after_names() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "browser", "Browser");
        put(
            dir.path(),
            "edit",
            "Editor\nGenericName=Text Editor\nKeywords=Files;Browser;",
        );
        let mut menu = Launcher::default();
        let _ = menu.refresh(read(dir.path()));
        drop(dir);
        for (query, expected) in [
            ("browser", "Browser"),
            ("FILES", "Editor"),
            ("Text Editor", "Editor"),
        ] {
            let _ = menu.edit(query.into());
            assert_eq!(menu.choice().unwrap().label(), expected);
        }
    }

    #[test]
    fn search_while_icons_are_pending() {
        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "garden",
            "Garden\nKeywords=Orchard;\nIcon=garden",
        );
        let catalog = read(dir.path());
        let app = catalog.apps[0].clone();
        let mut panel = crate::Panel::new(crate::shell::channel().1, true, false);
        let _ = panel.update(Message::OutputAdded(1));
        // Leave the icon worker task pending until after the edits.
        let _pending = panel.update(Message::Catalog(catalog));
        let _ = panel.update(Message::Toggle);
        let id = panel.menu.popup.unwrap();
        dir.close().unwrap();

        // scripts/check-search traces this synchronous part of a menu edit.
        eprintln!("B12_FILTER_BEGIN");
        for query in ["ga", "garden", "orchard"] {
            let _ = panel.update(Message::Search(id, query.into()));
            assert_eq!(panel.launcher.choice(), Some(Entry::App(app.clone())));
            assert!(panel.launcher.icons.get(&app).is_none());
        }
        for query in ["garden.txt", "https://garden.invalid", "   "] {
            let _ = panel.update(Message::Search(id, query.into()));
            assert!(panel.launcher.entries.is_empty());
            assert_eq!(panel.launcher.choice(), None);
            let _ = panel.update(Message::Submit(id));
            assert_eq!(panel.menu.popup, Some(id));
        }
        let _ = panel.update(Message::Escape(id));
        assert!(panel.launcher.query.is_empty());
        let _ = panel.update(Message::Search(id, "garden".into()));
        eprintln!("B12_FILTER_END");

        let icon = iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]);
        let _ = panel.update(Message::Icons(vec![("garden".to_owned(), Some(icon))]));
        assert!(panel.launcher.icons.get(&app).is_some());
        assert_eq!(panel.launcher.choice(), Some(Entry::App(app)));
    }

    #[test]
    fn filter_stays_within_menu_entries() {
        let mut menu = Launcher::default();
        let _ = menu.edit("EVER".into());
        assert_eq!(menu.choice(), Some(Entry::About));
        for miss in ["notes.txt", "https://example.org", "; exit", "   "] {
            let _ = menu.edit(miss.into());
            let _ = menu.navigate(Named::ArrowDown);
            assert!(menu.entries.is_empty());
            assert_eq!(menu.choice(), None);
        }
    }

    #[test]
    fn enter_requires_a_unique_or_chosen_entry() {
        let mut menu = Launcher::default();
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::ArrowDown);
        assert_eq!(menu.choice(), Some(Entry::All));
        let _ = menu.edit("e".into());
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::ArrowUp);
        assert_eq!(menu.choice(), Some(Entry::Exit));
        let _ = menu.edit("close".into());
        assert_eq!(menu.choice(), Some(Entry::Dismiss));
        let _ = menu.edit("term".into());
        assert_eq!(menu.choice(), None);
    }

    #[test]
    fn edits_preserve_an_explicit_duplicate_and_use_only_cached_names() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "b", "Éditeur");
        put(dir.path(), "a", "ÉDITEUR");
        let catalog = read(dir.path());
        assert!(catalog.duplicates.contains("éditeur"));
        assert_eq!(catalog.apps[0].id, "a.desktop");
        let second = Entry::App(catalog.apps[1].clone());
        let mut menu = Launcher::default();
        let _ = menu.refresh(catalog);
        dir.close().unwrap();
        let _ = menu.edit("édi".into());
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::ArrowUp);
        let _ = menu.edit("Éditeur".into());
        assert_eq!(menu.choice(), Some(second));
    }

    #[test]
    fn replacing_command_under_the_same_name_and_id_cancels_selection() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "app", "Calendar");
        let mut menu = Launcher::default();
        let _ = menu.refresh(read(dir.path()));
        let _ = menu.edit("calendar".into());
        menu.pressed = menu.choice();
        assert!(menu.pressed.is_some());
        fs::write(
            dir.path().join("app.desktop"),
            "[Desktop Entry]\nType=Application\nName=Calendar\nExec=/bin/false\n",
        )
        .unwrap();
        let _ = menu.refresh(read(dir.path()));
        assert!(menu.pressed.is_none());
        assert_eq!(menu.choice(), None);
        assert_eq!(menu.entries.len(), 1);
    }

    #[test]
    fn a_late_scroll_report_cannot_undo_a_second_page_down() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..14 {
            put(dir.path(), &i.to_string(), &format!("Editor {i:02}"));
        }
        let mut menu = Launcher::default();
        let _ = menu.refresh(read(dir.path()));
        menu.show_all();
        let _ = menu.navigate(Named::Home);
        let _ = menu.navigate(Named::PageDown);
        let earlier = menu.list_id.clone();
        let old_offset = menu.offset;
        let _ = menu.navigate(Named::PageDown);
        menu.scrolled(earlier, old_offset);
        assert_eq!(menu.choice().unwrap().label(), "Editor 10");
        assert_eq!(menu.offset, (6 * ROW) as f32);
    }

    #[test]
    fn scrolling_and_filtering_keep_the_selected_target_visible() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..32 {
            put(dir.path(), &i.to_string(), &format!("Editor {i:02}"));
        }
        let mut menu = Launcher::default();
        let _ = menu.refresh(read(dir.path()));
        menu.show_all();
        let _ = menu.navigate(Named::End);
        assert_eq!(menu.choice().unwrap().label(), "Editor 31");
        assert_eq!(menu.offset, (27 * ROW) as f32);
        menu.scrolled(menu.list_id.clone(), 0.);
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::Home);
        assert_eq!(menu.choice().unwrap().label(), "Editor 00");
        let _ = menu.navigate(Named::ArrowUp);
        let _ = menu.edit("31".into());
        assert_eq!(menu.choice().unwrap().label(), "Editor 31");
        assert_eq!(menu.offset, 0.);
    }
}
