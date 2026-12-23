// SPDX-License-Identifier: GPL-3.0-or-later
//! Menu filtering and navigation operate only on known entries.
mod search;
pub mod symbols;
use crate::{
    Message,
    applications::{Application, Catalog},
    direction::{Direction, flow},
};
use evergreen_settings::theme::{self, HOVER, MUTED, PRESSED};
use evergreen_state::{SessionAction, Workspace};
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

// Size against the usable height River gives the menu background, including
// on a short, high-scale output. Home and every subpage share the same box.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    header: u32,
    page: usize,
    row: usize,
    body: u32,
    footer: u32,
    gap: u32,
}

impl Layout {
    const REGULAR: Self = Self {
        header: 44,
        page: 6,
        row: 40,
        body: 180,
        footer: 48,
        gap: 14,
    };
    const COMPACT: Self = Self {
        header: 36,
        page: 5,
        row: 32,
        body: 120,
        footer: 34,
        gap: 10,
    };
    pub const WIDTH: u32 = 496;

    pub fn for_height(available: u32) -> Self {
        if available >= Self::REGULAR.height() + 12 {
            Self::REGULAR
        } else {
            Self::COMPACT
        }
    }

    fn content(self) -> u32 {
        self.header + (self.page * self.row) as u32
    }

    pub fn height(self) -> u32 {
        // Outer padding, content, gap, search field.
        24 + self.content() + self.gap + 38
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    App(Arc<Application>),
    All,
    Lock,
    Desktop(bool),
    Workspaces(Workspace),
    Shortcuts,
    /// The same application as in the full list, under its short name.
    Settings(Arc<Application>),
    About,
    /// The page with the session actions below.
    Power,
    Session(SessionAction),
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
            Self::Workspaces(_) => "Workspaces",
            Self::Shortcuts => "Keyboard shortcuts",
            Self::Settings(_) => "Settings",
            Self::About => "About Evergreen",
            Self::Power => "Power",
            Self::Session(action) => match action {
                SessionAction::Lock => "Lock screen",
                SessionAction::Sleep => "Sleep",
                SessionAction::SignOut => "Sign out",
                SessionAction::Restart => "Restart",
                SessionAction::ShutDown => "Shut down",
            },
            Self::Exit => "Exit panel",
        }
    }

    // Other desktops use these names. They only help the search.
    fn aliases(&self) -> &'static [&'static str] {
        match self {
            Self::Session(SessionAction::Sleep) => &["suspend"],
            Self::Session(SessionAction::SignOut) => &["log out", "logout", "log off"],
            Self::Session(SessionAction::Restart) => &["reboot"],
            Self::Session(SessionAction::ShutDown) => &["shutdown", "power off", "turn off"],
            _ => &[],
        }
    }

    fn names(&self) -> impl Iterator<Item = String> {
        std::iter::once(self.label())
            .chain(self.aliases().iter().copied())
            .map(str::to_lowercase)
    }

    fn detail(&self) -> Option<&'static str> {
        match self {
            Self::Session(SessionAction::Sleep) => Some("Keep windows open and save power"),
            Self::Session(SessionAction::SignOut) => Some("Close all windows and end this session"),
            Self::Session(SessionAction::Restart) => {
                Some("Close all windows and restart the computer")
            }
            Self::Session(SessionAction::ShutDown) => {
                Some("Close all windows and turn off the computer")
            }
            _ => None,
        }
    }
}

pub struct Launcher {
    pub layout: Layout,
    pub icons: crate::quick::icons::Cache,
    pub catalog: Arc<Catalog>,
    /// The first application list has arrived.
    loaded: bool,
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
    /// The supervisor can reach the login service.
    power: bool,
    desktop: Option<bool>,
    workspace: Option<Workspace>,
}

impl Default for Launcher {
    fn default() -> Self {
        let mut menu = Self {
            layout: Layout::REGULAR,
            icons: Default::default(),
            catalog: Arc::default(),
            loaded: false,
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
            power: false,
            desktop: None,
            workspace: None,
        };
        menu.rebuild();
        menu
    }
}

impl Launcher {
    pub fn new(power: bool) -> Self {
        Self {
            power,
            ..Self::default()
        }
    }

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

    fn settings(&self) -> Option<Entry> {
        self.catalog
            .apps
            .iter()
            .find(|app| app.id == "evergreen-settings.desktop")
            .cloned()
            .map(Entry::Settings)
    }

    fn actions(&self) -> Vec<Entry> {
        let mut items = Vec::with_capacity(6);
        if self.lock {
            items.push(Entry::Lock);
        }
        items.extend(self.desktop.map(Entry::Desktop));
        items.extend(self.workspace.map(Entry::Workspaces));
        // Settings has its own About page. Offer the one in the menu only when
        // Settings is missing or the user searches for it.
        let about = self
            .settings()
            .filter(|_| self.query.is_empty())
            .unwrap_or(Entry::About);
        let last = if self.standalone {
            Entry::Exit
        } else {
            Entry::Power
        };
        items.extend([Entry::Shortcuts, about, last]);
        items
    }

    fn session(&self) -> Vec<Entry> {
        use SessionAction::*;
        let (standalone, power) = (self.standalone, self.power);
        [Sleep, SignOut, Restart, ShutDown]
            .into_iter()
            .filter(move |action| !standalone && (power || *action == SignOut))
            .map(Entry::Session)
            .collect()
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
        if let Some(page) = &self.info {
            if page == &Entry::Power {
                self.entries = self.session();
            }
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
                    .chain(self.session())
                    .filter(|entry| !exact_lock || entry != &Entry::Lock)
                    .filter(|entry| entry.names().any(|name| name.contains(&query))),
            );
        }
    }

    pub fn refresh(&mut self, catalog: Arc<Catalog>) -> Task<Message> {
        self.catalog = catalog;
        let first = !std::mem::replace(&mut self.loaded, true);
        if first && self.info.is_none() && !self.query.is_empty() {
            // Typing can start before the list is ready. Search again as if
            // it had been there, or Enter would ignore the match on screen.
            let query = std::mem::take(&mut self.query);
            let search = self.edit(query);
            return Task::batch([self.icons.refresh(&self.catalog), search]);
        }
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
        let name = self.query.trim().to_lowercase();
        self.selected = if self.query.is_empty() {
            None
        } else if self.exact_lock() {
            Some(Entry::Lock)
        } else if let [only] = &self.entries[..]
            // Part of a name must not arm a restart. Its full name can.
            && (!matches!(only, Entry::Session(_)) || only.names().any(|n| n == name))
        {
            Some(only.clone())
        } else {
            // Any edit drops a session action. Backspace after its full name
            // must not leave Enter ready to restart the computer.
            self.selected
                .take()
                .filter(|item| !matches!(item, Entry::Session(_)) && self.entries.contains(item))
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
        self.info = Some(page);
        self.rebuild();
    }

    pub fn in_subpage(&self) -> bool {
        self.all || self.info.is_some()
    }

    fn visible(&self, index: usize) -> bool {
        let top = (index * self.layout.row) as f32;
        top + self.layout.row as f32 > self.offset
            && top < self.offset + (self.layout.page * self.layout.row) as f32
    }

    pub fn choice(&self) -> Option<Entry> {
        // Wheel scrolling must not activate an off-screen row. A redraw
        // between two keyboard scroll operations may report an intermediate
        // offset, so keep the selection itself tied to the application.
        self.index()
            .filter(|&i| (!self.all && self.query.is_empty()) || self.visible(i))
            .map(|i| self.entries[i].clone())
    }

    // Horizontal arrows belong to the search field whenever it has text.
    pub fn workspace_step(&self, key: Named) -> Option<Entry> {
        if self.query.is_empty()
            && matches!(
                (&self.selected, key),
                (Some(Entry::Workspaces(Workspace::One)), Named::ArrowRight)
                    | (Some(Entry::Workspaces(Workspace::Two)), Named::ArrowLeft)
            )
        {
            self.choice()
        } else {
            None
        }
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
            PageDown => current
                .map_or(self.layout.page - 1, |i| i + self.layout.page)
                .min(n - 1),
            PageUp => current.unwrap_or(n).saturating_sub(self.layout.page),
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
                ((i + 1).saturating_sub(self.layout.page) * self.layout.row) as f32,
                (i * self.layout.row) as f32,
            );
        }
        self.offset = self
            .offset
            .min((self.entries.len().saturating_sub(self.layout.page) * self.layout.row) as f32);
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
            Entry::Workspaces(_) => Symbol::Workspaces,
            Entry::Shortcuts => Symbol::Keys,
            Entry::Power | Entry::Session(SessionAction::ShutDown) => Symbol::Power,
            Entry::Session(SessionAction::Lock) => Symbol::Lock,
            Entry::Session(SessionAction::Sleep) => Symbol::Sleep,
            Entry::Session(SessionAction::Restart) => Symbol::Restart,
            Entry::Session(SessionAction::SignOut) | Entry::Exit => Symbol::Exit,
            Entry::Settings(_) => Symbol::Settings,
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
                            border: Border::default().rounded(theme::MARK_RADIUS),
                            ..Default::default()
                        }
                        .background(Color::from_rgb8(60, 71, 82))
                    })
                    .into();
            }
        };
        icon(symbol, 20)
    }

    fn item<'a>(
        &self,
        id: window::Id,
        item: &'a Entry,
        dir: Direction,
        height: u32,
    ) -> Element<'a, Message> {
        let active = Some(item) == self.selected.as_ref();
        let hovered = Some(item) == self.hover.as_ref();
        let pressed = Some(item) == self.pressed.as_ref();
        let home = !self.all && self.query.is_empty();
        let terminal = matches!(item, Entry::App(app) if self.catalog.terminal.as_ref()==Some(app));
        let detailed = home
            && self.layout == Layout::REGULAR
            && matches!(item, Entry::App(_) | Entry::Session(_));
        let workspace = matches!(item, Entry::Workspaces(_));
        let title = if home && workspace {
            "Workspace"
        } else if home && item == &Entry::Lock {
            "Lock"
        } else if home && terminal && !detailed {
            "Terminal"
        } else {
            item.label()
        };
        let label = text(title)
            .size(if detailed { 15 } else { 14 })
            .shaping(text::Shaping::Advanced)
            .wrapping(text::Wrapping::None);
        let lock_button = home && item == &Entry::Lock;
        let size = if home && self.layout == Layout::REGULAR {
            32
        } else {
            22
        };
        let slot = if lock_button {
            20
        } else if home && matches!(item, Entry::App(_) | Entry::All) {
            size
        } else {
            24
        };
        let mut content = Vec::with_capacity(4);
        content.push(container(self.symbol(item, size)).center(slot).into());
        let mut lines = column![label].spacing(1).align_x(dir.start());
        if detailed {
            let role = match item {
                Entry::App(_) if terminal => {
                    (!title.eq_ignore_ascii_case("Terminal")).then_some("Terminal")
                }
                Entry::App(app) => app.generic_name.as_deref(),
                _ => item.detail(),
            };
            if let Some(role) = role {
                lines = lines.push(
                    text(role)
                        .size(12)
                        .color(MUTED)
                        .shaping(text::Shaping::Advanced)
                        .wrapping(text::Wrapping::None),
                );
            }
        }
        content.push(
            container(lines)
                .width(Fill)
                .align_x(dir.start())
                .clip(true)
                .into(),
        );
        let hint = match item {
            Entry::App(app) if !home && self.catalog.duplicates.contains(&app.lowercase) => {
                Some(app.id.as_str())
            }
            Entry::App(app) if home && terminal && !detailed && app.name != "Terminal" => {
                Some(app.name.as_str())
            }
            Entry::App(_) if !home && terminal && !self.query.is_empty() => Some("Terminal"),
            Entry::Session(SessionAction::SignOut) if !home => Some("Ctrl+Super+Esc twice"),
            Entry::Lock if !home => Some("Super+L"),
            Entry::Desktop(_) => Some("Super+D"),
            _ => None,
        };
        if let Entry::Workspaces(current) = item {
            content.push(self.workspace_control(id, *current, dir));
        } else if let Some(hint) = hint {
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
            Entry::All | Entry::Shortcuts | Entry::About | Entry::Power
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
            .center_y(height)
            .padding(
                // Center the workspace arrow above the chevron below it.
                dir.padding(if workspace { 2. } else { 8. }, 8.)
                    .top(0)
                    .bottom(0),
            )
            .style(move |_| {
                let hovered = hovered && !workspace;
                let style = crate::row_style(active, hovered, pressed && hovered);
                if lock_button && !active && !hovered {
                    style.background(theme::RAISED)
                } else {
                    style
                }
            });
        if workspace {
            // Only the active arrow takes presses. The number and the
            // unavailable direction must never trigger a switch.
            surface.into()
        } else {
            Self::clickable(id, item, surface.into())
        }
    }

    fn clickable<'a>(
        id: window::Id,
        item: &Entry,
        surface: Element<'a, Message>,
    ) -> Element<'a, Message> {
        mouse_area(surface)
            .interaction(mouse::Interaction::Pointer)
            .on_enter(Message::Hover(id, item.clone(), true))
            .on_exit(Message::Hover(id, item.clone(), false))
            .on_press(Message::Press(id, item.clone()))
            .on_release(Message::Release(id, item.clone()))
            .into()
    }

    fn workspace_control(
        &self,
        id: window::Id,
        current: Workspace,
        dir: Direction,
    ) -> Element<'static, Message> {
        let item = Entry::Workspaces(current);
        let arrow = |next: bool| -> Element<'static, Message> {
            let enabled = next == (current == Workspace::One);
            let symbol = if next == (dir == Direction::Ltr) {
                Symbol::Next
            } else {
                Symbol::Back
            };
            let glyph =
                symbols::graphic(symbol, 16).opacity(if enabled { 1.0_f32 } else { 0.34_f32 });
            let cell = container(glyph).center(26);
            if !enabled {
                return cell.into();
            }
            let color = if self.pressed.as_ref() == Some(&item) {
                PRESSED
            } else if self.hover.as_ref() == Some(&item) {
                theme::RAISED_HOVER
            } else {
                theme::RAISED
            };
            let cell = cell.style(move |_| {
                container::Style {
                    border: Border::default().rounded(theme::RADIUS),
                    ..Default::default()
                }
                .background(color)
            });
            Self::clickable(id, &item, cell.into())
        };
        let count = if current == Workspace::One {
            "1 / 2"
        } else {
            "2 / 2"
        };
        let count = container(text(count).size(13).color(Color::WHITE)).center_x(36);
        flow![dir, arrow(false), count, arrow(true)]
            .align_y(Center)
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
        let header = header(
            id,
            title,
            (count > 0).then(|| format!("{count} {unit}")),
            dir,
            self.layout.header,
        );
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
            let first = (self.offset as usize / self.layout.row)
                .min(count)
                .saturating_sub(2);
            let end = (first + self.layout.page + 5).min(count);
            let rows = column![space::vertical().height((first * self.layout.row) as f32)]
                .extend(
                    self.entries[first..end]
                        .iter()
                        .map(|item| self.item(id, item, dir, self.layout.row as u32)),
                )
                .push(space::vertical().height(((count - end) * self.layout.row) as f32));
            let list_id = self.list_id.clone();
            scrollable(rows)
                .id(list_id.clone())
                .height((self.layout.page * self.layout.row) as f32)
                .direction(theme::scrollbar(6))
                .style(theme::scroller)
                .on_scroll(move |v| Message::Scroll(id, list_id.clone(), v.absolute_offset().y))
                .into()
        };
        column![header, list].height(self.layout.content()).into()
    }

    fn front(&self, id: window::Id, launching: bool, dir: Direction) -> Element<'_, Message> {
        let layout = self.layout;
        let all = self
            .entries
            .iter()
            .position(|item| item == &Entry::All)
            .expect("home has an applications list");
        let mut apps = column![]
            .width(Fill)
            .align_x(dir.start())
            .height(layout.body);
        if all == 0 {
            apps = apps
                .push(container(text("No shortcuts configured").size(13).color(MUTED)).padding(8));
        }
        apps = apps.extend(
            self.entries[..all]
                .iter()
                .map(|entry| self.item(id, entry, dir, layout.body / 3)),
        );

        let mut rest = &self.entries[all + 1..];
        let mut heading = vec![section(dir, "Desktop")];
        if let [lock @ Entry::Lock, rows @ ..] = rest {
            rest = rows;
            heading.push(container(self.item(id, lock, dir, 32)).width(82).into());
        }
        let (last, actions) = rest
            .split_last()
            .expect("home always ends with Power or Exit");
        let mut desktop = column![]
            .width(Fill)
            .align_x(dir.start())
            .height(layout.body);
        let action_height = layout.body / 4;
        if !self.standalone && self.desktop.is_none() {
            desktop = desktop.push(
                container(
                    flow![
                        dir,
                        container(symbols::graphic(Symbol::Desktop, 20).opacity(0.62_f32))
                            .center(24),
                        text("Show desktop")
                            .size(14)
                            .color(Color::from_rgb8(150, 150, 150)),
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .padding([0, 8])
                .center_y(action_height),
            );
        }
        desktop = desktop.extend(
            actions
                .iter()
                .map(|entry| self.item(id, entry, dir, action_height)),
        );

        // Both columns start and end on the same baseline even with missing
        // quick launches or no windows. Separate navigation from the shortcuts.
        let column = |heading, body, footer| {
            let gap = (layout.content() - layout.header - layout.body - layout.footer) / 2;
            column![
                container(heading).center_y(layout.header),
                body,
                space::vertical().height(gap),
                rule::horizontal(1).style(crate::divider),
                space::vertical().height(gap - 1),
                footer
            ]
            .width(Fill)
        };
        let apps = column(
            section(
                dir,
                if launching {
                    "Opening application…"
                } else {
                    "Applications"
                },
            ),
            apps,
            self.item(id, &self.entries[all], dir, layout.footer),
        );
        let desktop = column(
            dir.row(heading).width(Fill).align_y(Center).into(),
            desktop,
            self.item(id, last, dir, layout.footer),
        );
        flow![dir, apps, rule::vertical(1).style(crate::divider), desktop]
            .spacing(12)
            .height(layout.content())
            .into()
    }

    fn information(&self, id: window::Id, page: &Entry, dir: Direction) -> Element<'_, Message> {
        let mut body = column![header(id, page.label(), None, dir, self.layout.header)]
            .height(self.layout.content());
        if page == &Entry::Shortcuts {
            let windows = [
                ("Switch windows", "Alt+Tab"),
                ("Select a task", "Super+T"),
                ("Snap", "Super+Left / Right"),
                ("Maximize", "Super+Up"),
                ("Minimize", "Super+Down"),
                ("Move", "Super+drag"),
                ("Close", "Alt+F4"),
            ];
            let mut desktop = vec![
                ("Open this menu", "Alt+F1"),
                ("Quick launch", "Super+1, 2 or 3"),
                ("Show the desktop", "Super+D"),
                ("Workspace", "Super+PgUp / PgDn"),
                ("Tray and volume", "Super+B"),
                ("Notifications", "Super+N"),
            ];
            if self.lock {
                desktop.push(("Lock", "Super+L"));
            }
            if !self.standalone {
                desktop.push(("Sign out", "Ctrl+Super+Esc twice"));
            }
            let compact = self.layout == Layout::COMPACT;
            let (heading, row, note) = if compact { (18, 16, 14) } else { (28, 23, 28) };
            let group = |title, rows: &[(&'static str, &'static str)]| {
                column![container(section(dir, title)).center_y(heading)]
                    .extend(
                        rows.iter()
                            .map(|&(label, keys)| shortcut(dir, label, keys, row)),
                    )
                    .width(Fill)
            };
            body = body
                .push(
                    flow![
                        dir,
                        group("Windows", &windows),
                        rule::vertical(1).style(crate::divider),
                        group("Desktop", &desktop)
                    ]
                    .spacing(12)
                    .height(heading + 8 * row),
                )
                .push(
                    container(
                        text("Add Shift to send the window to a display or workspace instead.")
                            .size(if compact { 11 } else { 12 })
                            .color(MUTED),
                    )
                    .padding([0, 8])
                    .align_bottom(note),
                );
        } else if page == &Entry::Power {
            // The row that opened this page is the last one on the home page.
            // Keep every action above it, out of reach of a double click.
            let layout = self.layout;
            let row = (layout.content() - layout.header - layout.footer) / 4;
            body = body
                .push(
                    column(self.entries.iter().map(|e| self.item(id, e, dir, row))).height(4 * row),
                )
                .push(
                    container(
                        text("Apps can ask you to save your work first.")
                            .size(12)
                            .color(MUTED),
                    )
                    .padding([0, 8])
                    .center_y(layout.footer),
                );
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
        .padding(12)
        .width(Fill)
        .height(Fill)
        .style(crate::popup_style)
        .into()
    }
}

fn shortcut(
    dir: Direction,
    label: &'static str,
    keys: &'static str,
    height: u32,
) -> Element<'static, Message> {
    // One cap for each complete shortcut.
    let cap = crate::key_cap(keys);
    let cap = if height <= 20 {
        cap.padding([0, 5])
    } else {
        cap
    };
    container(
        flow![
            dir,
            text(label).size(13).wrapping(text::Wrapping::None),
            space::horizontal(),
            cap
        ]
        .align_y(Center),
    )
    .center_y(height)
    .padding([0, 8])
    .into()
}

fn header(
    id: window::Id,
    title: &str,
    count: Option<String>,
    dir: Direction,
    height: u32,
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
            border: Border::default().rounded(theme::RADIUS),
            ..Default::default()
        }
        .with_background(match status {
            button::Status::Hovered => HOVER,
            button::Status::Pressed => PRESSED,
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
    .height(height - 4);
    column![
        bar,
        rule::horizontal(1).style(crate::divider),
        space::vertical().height(3)
    ]
    .into()
}

fn section(dir: Direction, label: &'static str) -> Element<'static, Message> {
    container(text(label).size(15).font(crate::SEMIBOLD))
        .width(Fill)
        .align_x(dir.start())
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
        assert_eq!(launcher.choice(), Some(Entry::Power));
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
    fn power_offers_only_supervised_actions_and_never_preselects_one() {
        use SessionAction::*;
        let mut launcher = Launcher::default();
        let all = [Sleep, SignOut, Restart, ShutDown].map(Entry::Session);
        launcher.open(true, None, None, false);
        assert!(!launcher.entries.contains(&Entry::Power));
        let _ = launcher.edit("sign out".into());
        assert!(launcher.entries.is_empty());
        for (power, expected) in [(false, &all[1..2]), (true, &all[..])] {
            launcher.power = power;
            launcher.open(false, None, None, false);
            launcher.show_info(Entry::Power);
            assert_eq!(launcher.entries, expected);
            // A second Enter on the way in must not reach an action.
            assert_eq!(launcher.choice(), None);
            let _ = launcher.navigate(Named::ArrowUp);
            assert_eq!(launcher.choice().as_ref(), expected.last());
            launcher.home();
            assert_eq!(launcher.choice(), None);
            assert_eq!(launcher.entries.last(), Some(&Entry::Power));
        }
        let regular = Layout::REGULAR;
        let compact = Layout::COMPACT;
        for layout in [regular, compact] {
            let row = (layout.content() - layout.header - layout.footer) / 4;
            assert!(layout.header + 4 * row <= layout.content() - layout.footer);
            assert!(row >= 30);
        }
    }

    #[test]
    fn a_partial_search_shows_a_session_action_without_arming_it() {
        use SessionAction::*;
        let mut launcher = Launcher::new(true);
        launcher.open(false, None, None, false);
        for (part, full, action) in [
            ("slee", "sleep", Sleep),
            ("sign o", "Sign out", SignOut),
            ("rest", "restart", Restart),
            ("reb", " REBOOT ", Restart),
            ("shut", "shut down", ShutDown),
            ("power of", "power off", ShutDown),
            ("logo", "logout", SignOut),
        ] {
            let action = Entry::Session(action);
            let _ = launcher.edit(part.into());
            assert_eq!(launcher.entries, std::slice::from_ref(&action), "{part}");
            assert_eq!(launcher.choice(), None, "{part}");
            let _ = launcher.edit(full.into());
            assert_eq!(launcher.choice(), Some(action.clone()), "{full}");
            // Going back to part of the name takes it away again.
            let _ = launcher.edit(part.into());
            assert_eq!(launcher.choice(), None, "{part} after {full}");
            // Choosing the visible row is enough on its own.
            let _ = launcher.navigate(Named::ArrowDown);
            assert_eq!(launcher.choice(), Some(action));
            launcher.home();
        }
        // An application of the same name leaves the choice to the user.
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "sleep", "Sleep");
        let _ = launcher.refresh(read(dir.path()));
        let _ = launcher.edit("sleep".into());
        assert_eq!(launcher.entries.len(), 2);
        assert_eq!(launcher.choice(), None);
    }

    #[test]
    fn settings_takes_the_place_of_about_until_searched_or_removed() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "evergreen-settings", "Evergreen Settings");
        let mut launcher = Launcher::default();
        let _ = launcher.refresh(read(dir.path()));
        launcher.open(false, None, None, false);
        let settings = launcher.settings().unwrap();
        assert!(launcher.entries.contains(&settings));
        assert!(!launcher.entries.contains(&Entry::About));
        let _ = launcher.edit("about".into());
        assert_eq!(launcher.entries, [Entry::About]);
        // A search finds the application itself, once.
        let _ = launcher.edit("settings".into());
        assert!(matches!(&launcher.entries[..], [Entry::App(_)]));
        launcher.home();
        let _ = launcher.navigate(Named::ArrowUp);
        let _ = launcher.navigate(Named::ArrowUp);
        assert_eq!(launcher.choice(), Some(settings));
        let _ = launcher.refresh(Arc::default());
        assert_eq!(launcher.choice(), None);
        assert!(launcher.entries.contains(&Entry::About));
    }

    #[test]
    fn application_subtitles_skip_duplicate_names_and_never_use_search_keywords() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "browser", "Browser\nGenericName=browser");
        put(
            dir.path(),
            "editor",
            "Editor\nGenericName=Text Editor\nKeywords=Files;",
        );
        put(dir.path(), "viewer", "Viewer\nKeywords=Photos;");
        let catalog = read(dir.path());
        let roles: Vec<_> = catalog
            .apps
            .iter()
            .map(|app| app.generic_name.as_deref())
            .collect();
        assert_eq!(roles, [None, Some("Text Editor"), None]);
    }

    #[test]
    fn wallpaper_search_hands_off_to_an_application() {
        // A keyword can lead to Settings. Start owns neither the preference
        // nor a fallback editor when the application is unavailable.
        let mut panel = crate::Panel::new(crate::shell::channel().1, false, false);
        let _ = panel.launcher.refresh(Arc::default());
        let _ = panel.update(Message::OutputAdded(1, 720));
        let _ = panel.update(Message::Toggle);
        let id = panel.menu.popup.unwrap();
        let _ = panel.update(Message::Search(id, "wallpaper".into()));
        assert!(panel.launcher.entries.is_empty());
        let _ = panel.update(Message::Submit(id));
        assert_eq!(panel.menu.popup, Some(id));

        let dir = tempfile::tempdir().unwrap();
        put(
            dir.path(),
            "evergreen-settings",
            "Evergreen Settings\nKeywords=wallpaper;background;",
        );
        let catalog = read(dir.path());
        let settings = Entry::App(catalog.apps[0].clone());
        let _ = panel.launcher.refresh(catalog);
        // Installing an app must not arm a previous miss.
        assert_eq!(panel.launcher.choice(), None);
        let _ = panel.update(Message::Search(id, "background".into()));
        assert_eq!(panel.launcher.choice().as_ref(), Some(&settings));
        let _ = panel.update(Message::Search(id, "wallpaper".into()));
        assert_eq!(panel.launcher.entries, [settings]);
        // Leave the launch task unpolled. No external program runs here.
        let _launch = panel.update(Message::Submit(id));
        assert!(matches!(panel.launch, crate::Launch::Running));
        assert!(panel.menu.popup.is_none());
        assert!(!panel.launcher.in_subpage());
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
        let _ = panel.update(Message::OutputAdded(1, 720));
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
        let _ = menu.edit("keyboard".into());
        assert_eq!(menu.choice(), Some(Entry::Shortcuts));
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
    fn typing_before_the_first_list_still_selects_the_match() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "app", "Calendar");
        let mut menu = Launcher::default();
        let _ = menu.edit("calendar".into());
        assert_eq!(menu.choice(), None);
        let _ = menu.refresh(read(dir.path()));
        assert_eq!(menu.choice().unwrap().label(), "Calendar");
        // A later list must not select anything on its own.
        let _ = menu.edit("notes".into());
        put(dir.path(), "notes", "Notes");
        let _ = menu.refresh(read(dir.path()));
        assert_eq!(menu.entries.len(), 1);
        assert_eq!(menu.choice(), None);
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
        assert_eq!(menu.choice().unwrap().label(), "Editor 12");
        assert_eq!(menu.offset, (7 * menu.layout.row) as f32);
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
        assert_eq!(menu.offset, (26 * menu.layout.row) as f32);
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
