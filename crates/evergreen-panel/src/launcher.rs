// SPDX-License-Identifier: GPL-3.0-or-later
//! Start: favorites on a card, every application beside them, and a search
//! that only ever looks at entries already in this menu.
mod favorites;
mod rank;
mod search;
pub mod symbols;
mod view;
use crate::{
    Message,
    applications::{Application, Catalog},
};
use evergreen_state::{SessionAction, Workspace};
use favorites::Favorites;
use iced::{Task, keyboard::key::Named, widget::operation, widget::scrollable};
use iced_exwlshell::reexport::LayerSize;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const DOUBLE_CLICK: Duration = Duration::from_millis(400);
pub const ROW: u32 = 36;
const HEADING: u32 = 28;
/// Around everything in the menu, and between the card and its controls.
const EDGE: u32 = 8;
/// Around the rows of the card and of the power menu.
const INSET: u32 = 4;
/// Between the columns, and between an icon and its name.
const GAP: u32 = 12;

/// One design for every display. A short one only shows fewer rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub width: u32,
    rows: usize,
}

impl Layout {
    const WIDTH: u32 = 528;
    // The card's edges and heading, then the search field below.
    const FRAME: u32 = EDGE + 2 * INSET + HEADING + EDGE + ROW + EDGE;
    /// Free space between the menu and the edges of the usable area.
    const MARGIN: u32 = 12;

    /// Size against the area above the bar.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: Self::WIDTH.min(width.saturating_sub(Self::MARGIN)),
            rows: (height.saturating_sub(Self::MARGIN + Self::FRAME) / ROW).clamp(4, 10) as usize,
        }
    }

    pub fn height(self) -> u32 {
        Self::FRAME + self.list()
    }

    pub fn size(self) -> LayerSize {
        LayerSize::px(self.width, self.height())
    }

    fn list(self) -> u32 {
        self.rows as u32 * ROW
    }

    /// Settings takes the last row beside the list.
    fn card(self) -> usize {
        self.rows - 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A row in the list of applications or in the search results.
    App(Arc<Application>),
    /// The same application on the card. Its own identity keeps the pointer
    /// and the keyboard on one of the two rows.
    Favorite(Arc<Application>),
    /// The star at the end of either row.
    Star(Arc<Application>, bool),
    Settings(Arc<Application>),
    /// Opens the menu with the session actions.
    Power,
    Session(SessionAction),
    Lock,
    Desktop(bool),
    Workspaces(Workspace),
    Screenshot,
    Exit,
}

impl Entry {
    fn app(&self) -> Option<&Arc<Application>> {
        match self {
            Self::App(app) | Self::Favorite(app) => Some(app),
            _ => None,
        }
    }

    fn label(&self) -> &str {
        match self {
            Self::App(app) | Self::Favorite(app) | Self::Star(app, _) => &app.name,
            Self::Lock => "Lock screen",
            Self::Desktop(false) => "Show desktop",
            Self::Desktop(true) => "Restore windows",
            Self::Workspaces(Workspace::One) => "Switch to workspace 2",
            Self::Workspaces(Workspace::Two) => "Switch to workspace 1",
            Self::Screenshot => "Take a screenshot",
            Self::Settings(_) => "Settings",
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
            Self::Lock => &["lock"],
            Self::Desktop(_) => &["desktop"],
            Self::Workspaces(_) => &["workspace", "workspaces"],
            Self::Screenshot => &["screenshot", "print screen", "snipping tool"],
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

    /// Part of a session action's name comes after every application, so that
    /// "res" cannot put Restart one key away from Enter.
    fn rank(&self, query: &str) -> Option<u8> {
        let rank = rank::command(self.names(), query)?;
        Some(match self {
            Self::Session(_) if rank > 0 => rank.max(rank::LAST),
            _ => rank,
        })
    }
}

/// A scrolled column. Each keeps its own position.
struct Region {
    id: iced::widget::Id,
    offset: f32,
}

impl Region {
    fn new() -> Self {
        Self {
            id: iced::widget::Id::unique(),
            offset: 0.,
        }
    }

    /// The first row that is completely in view.
    fn top(&self) -> usize {
        (self.offset / ROW as f32).ceil() as usize
    }

    fn shows(&self, index: usize, rows: usize) -> bool {
        let top = index as f32 * ROW as f32;
        top + ROW as f32 > self.offset && top < self.offset + rows as f32 * ROW as f32
    }

    fn reveal(&mut self, index: Option<usize>, rows: usize, count: usize) -> Task<Message> {
        let row = ROW as f32;
        if let Some(i) = index {
            self.offset = self
                .offset
                .clamp((i + 1).saturating_sub(rows) as f32 * row, i as f32 * row);
        }
        self.offset = self.offset.min(count.saturating_sub(rows) as f32 * row);
        // Several keys can be delivered together. Iced runs their operations
        // asynchronously, so only the newest one may move the current list.
        self.id = iced::widget::Id::unique();
        operation::scroll_to(
            self.id.clone(),
            scrollable::AbsoluteOffset {
                x: 0.,
                y: self.offset,
            },
        )
    }
}

pub struct Launcher {
    pub layout: Layout,
    pub icons: crate::quick::icons::Cache,
    pub catalog: Arc<Catalog>,
    /// The first application list has arrived.
    pub loaded: bool,
    shown: bool,
    pub query: String,
    /// The list beside the card: every application, or the search results.
    entries: Vec<Entry>,
    favorites: Favorites,
    selected: Option<Entry>,
    hover: Option<Entry>,
    /// The star under the pointer, inside the row under the pointer.
    star: Option<Entry>,
    pressed: Option<Entry>,
    /// When the rows of the card last moved up.
    removed: Option<Instant>,
    list: Region,
    card: Region,
    /// The session actions above the Power button.
    pub power_open: bool,
    opened: Option<Instant>,
    standalone: bool,
    lock: bool,
    /// The supervisor can reach the login service.
    power: bool,
    desktop: Option<bool>,
    workspace: Option<Workspace>,
}

impl Default for Launcher {
    fn default() -> Self {
        Self {
            layout: Layout::new(1280, 720),
            icons: Default::default(),
            catalog: Arc::default(),
            loaded: false,
            shown: false,
            query: String::new(),
            entries: Vec::new(),
            favorites: Favorites::default(),
            selected: None,
            hover: None,
            star: None,
            pressed: None,
            removed: None,
            list: Region::new(),
            card: Region::new(),
            power_open: false,
            opened: None,
            standalone: true,
            lock: false,
            power: false,
            desktop: None,
            workspace: None,
        }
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
        self.shown = true;
        self.home();
    }

    pub fn close(&mut self) {
        // A message that nobody has seen yet waits for the next opening.
        if std::mem::take(&mut self.shown) {
            self.favorites.error = None;
        }
        self.favorites.settle(&self.catalog);
        self.home();
    }

    fn home(&mut self) {
        self.card.offset = 0.;
        let _ = self.search(String::new());
    }

    fn settings(&self) -> Option<Entry> {
        self.catalog
            .apps
            .iter()
            .find(|app| app.id == crate::applications::SETTINGS)
            .cloned()
            .map(Entry::Settings)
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

    fn starred(&self) -> Vec<Entry> {
        let find = |id: &String| {
            let mut apps = self.catalog.apps.iter();
            apps.find(|app| &app.id == id && can_star(app))
        };
        self.favorites
            .ids()
            .iter()
            .filter_map(find)
            .cloned()
            .map(Entry::Favorite)
            .collect()
    }

    fn leave(&self) -> Entry {
        if self.standalone {
            Entry::Exit
        } else {
            Entry::Power
        }
    }

    /// Top to bottom at the left. Lock sits beside the last one.
    fn side(&self) -> Vec<Entry> {
        let mut side = self.starred();
        side.extend(self.settings());
        side.push(self.leave());
        side
    }

    /// Everything the pointer or the keyboard can reach right now.
    pub fn offers(&self, entry: &Entry) -> bool {
        if self.power_open && matches!(entry, Entry::Session(_)) {
            return self.session().contains(entry);
        }
        match entry {
            Entry::Lock if self.lock => true,
            Entry::Star(app, true) => self.starred().contains(&Entry::Favorite(app.clone())),
            Entry::Star(app, false) => self.entries.contains(&Entry::App(app.clone())),
            _ => self.entries.contains(entry) || self.side().contains(entry),
        }
    }

    fn rebuild(&mut self) {
        self.pressed = None;
        self.hover = None;
        self.star = None;
        self.entries.clear();
        if self.query.is_empty() {
            self.entries
                .extend(self.catalog.apps.iter().cloned().map(Entry::App));
            return;
        }
        let query = self.query.trim().to_lowercase();
        if query.is_empty() {
            return;
        }
        let quick = crate::quick::targets(&self.catalog);
        let known = |app: &Arc<Application>| {
            self.favorites.has(&app.id)
                || self.catalog.terminal.as_ref() == Some(app)
                || quick.iter().flatten().any(|target| target == app)
        };
        let mut found: Vec<(u8, u8, Entry)> = Vec::new();
        for app in self.catalog.apps.iter().chain(&self.catalog.pages) {
            let known = known(app);
            if let Some(rank) = rank::application(app, &query, known) {
                found.push((rank, if known { 1 } else { 2 }, Entry::App(app.clone())));
            }
        }
        let commands = self
            .lock
            .then_some(Entry::Lock)
            .into_iter()
            .chain(self.desktop.map(Entry::Desktop))
            .chain(self.workspace.map(Entry::Workspaces))
            .chain((!self.standalone).then_some(Entry::Screenshot))
            .chain((!self.standalone).then_some(Entry::Power))
            .chain(self.session())
            .chain(self.standalone.then_some(Entry::Exit));
        for command in commands {
            if let Some(rank) = command.rank(&query) {
                // "lock" is the supervised command even beside an application
                // with that very name. Nothing else may take its place.
                let first = rank == 0 && command == Entry::Lock;
                found.push((rank, if first { 0 } else { 2 }, command));
            }
        }
        if found.iter().any(|(rank, ..)| *rank < rank::INSIDE) {
            found.retain(|(rank, ..)| *rank < rank::INSIDE);
        }
        // Stable, so equal matches stay in alphabetical order.
        found.sort_by_key(|(rank, order, _)| (*rank, *order));
        self.entries
            .extend(found.into_iter().map(|(.., entry)| entry));
    }

    pub fn refresh(&mut self, catalog: Arc<Catalog>) -> Task<Message> {
        self.favorites
            .read(&self.catalog, &catalog, self.loaded, self.shown);
        let same = self.catalog.apps == catalog.apps
            && self.catalog.pages == catalog.pages
            && self.catalog.terminal == catalog.terminal
            && self.catalog.quick_launch == catalog.quick_launch;
        self.catalog = catalog;
        let icons = self.icons.refresh(&self.catalog);
        if !std::mem::replace(&mut self.loaded, true) && !self.query.is_empty() {
            // Typing can start before the list is ready. Search again as if
            // it had been there, or Enter would ignore the match on screen.
            let query = std::mem::take(&mut self.query);
            return Task::batch([icons, self.search(query)]);
        }
        if same {
            // Saving a star ends up here. The rows stay where they are, or
            // the next click would reach another one.
            return icons;
        }
        self.rebuild();
        // A replacement or removal must never arm the remaining match.
        self.selected = self.selected.take().filter(|item| self.offers(item));
        Task::batch([icons, self.reveal()])
    }

    pub fn edit(&mut self, query: String) -> Task<Message> {
        // The field also reports Backspace when it is empty.
        if query == self.query {
            return Task::none();
        }
        self.search(query)
    }

    fn search(&mut self, query: String) -> Task<Message> {
        self.query = query;
        self.power_open = false;
        self.opened = None;
        self.list.offset = 0.;
        self.rebuild();
        // The best match is always the first one, and Enter opens it. Part of
        // a name must not arm a restart, and going back from its full name
        // has to take it away again.
        let name = self.query.trim().to_lowercase();
        self.selected = self
            .entries
            .first()
            .filter(|_| !name.is_empty())
            .filter(|item| {
                !matches!(item, Entry::Session(_)) || item.names().any(|full| full == name)
            })
            .cloned();
        self.reveal()
    }

    pub fn choice(&self) -> Option<Entry> {
        let item = self.selected.as_ref()?;
        // Wheel scrolling must not activate an off-screen row. A redraw
        // between two keyboard scroll operations may report an intermediate
        // offset, so keep the selection itself tied to the application.
        let visible = match item {
            Entry::Favorite(_) => index(&self.starred(), Some(item))
                .is_some_and(|i| self.card.shows(i, self.layout.card())),
            _ => index(&self.entries, Some(item))
                .is_none_or(|i| self.list.shows(i, self.layout.rows)),
        };
        (visible && self.offers(item)).then(|| item.clone())
    }

    fn listed(&self) -> Option<usize> {
        index(&self.entries, self.selected.as_ref())
    }

    /// Move to the entry at the same height in the other column.
    fn cross(&mut self) {
        let last = self.layout.rows - 1;
        let starred = self.starred();
        let top = self.list.top();
        if let Some(i) = self.listed() {
            let height = i.saturating_sub(top);
            let side = if height >= last || starred.is_empty() {
                self.settings()
            } else {
                starred
                    .get((self.card.top() + height).min(starred.len() - 1))
                    .cloned()
            };
            self.selected = side.or_else(|| Some(self.leave()));
            return;
        }
        let height = match &self.selected {
            Some(item @ Entry::Favorite(_)) => {
                index(&starred, Some(item)).map_or(0, |i| i.saturating_sub(self.card.top()))
            }
            None => 0,
            _ => last,
        };
        self.selected = self
            .entries
            .get(top + height)
            .or(self.entries.last())
            .cloned();
    }

    /// One row on. The ends hold, so that no single key can jump from the
    /// best match to Shut down at the far end of the results.
    fn step(&mut self, down: bool) {
        let typed = !self.query.is_empty();
        let next = |items: &[Entry], current: Option<usize>| -> Option<Entry> {
            let i = match (current, down) {
                (None, true) => 0,
                (None, false) => return None,
                (Some(i), true) => (i + 1).min(items.len().checked_sub(1)?),
                (Some(i), false) => i.saturating_sub(1),
            };
            items.get(i).cloned()
        };
        let listed = self.listed();
        let to = if self.power_open {
            let items = self.session();
            let current = index(&items, self.selected.as_ref());
            next(&items, current).or_else(|| items.last().cloned())
        } else if listed.is_some() || self.selected.is_none() && typed {
            next(&self.entries, listed)
        } else {
            let side = self.side();
            match &self.selected {
                None if !down => side.last().cloned(),
                // Without favorites the list is what Down should reach.
                None if self.starred().is_empty() => self.entries.first().cloned(),
                // Lock is beside the last entry, not under it.
                Some(Entry::Lock) if down => Some(Entry::Lock),
                Some(Entry::Lock) => next(&side, Some(side.len() - 1)),
                item => next(&side, index(&side, item.as_ref())),
            }
        };
        if to.is_some() {
            self.selected = to;
        }
    }

    /// Tab moves to the other column, or through what a search found.
    pub fn tab(&mut self, back: bool) -> Task<Message> {
        self.pressed = None;
        if self.power_open || !self.query.is_empty() {
            self.step(!back);
        } else {
            self.cross();
        }
        self.reveal()
    }

    pub fn navigate(&mut self, key: Named) -> Task<Message> {
        use Named::*;
        self.pressed = None;
        let current = self.listed();
        match key {
            ArrowDown | ArrowUp => self.step(key == ArrowDown),
            _ if self.power_open => return Task::none(),
            PageDown | PageUp => {
                let page = self.layout.rows - 1;
                // Stop before the session actions at the end of the results.
                let last = self
                    .entries
                    .iter()
                    .rposition(|item| !matches!(item, Entry::Session(_)));
                let Some(last) = last else {
                    return Task::none();
                };
                let next = match (key, current) {
                    (PageDown, Some(i)) => (i + page).min(last.max(i)),
                    (PageDown, None) => (self.list.top() + page).min(last),
                    (_, Some(i)) => i.saturating_sub(page),
                    (_, None) => return Task::none(),
                };
                self.selected = self.entries.get(next).cloned();
            }
            // These belong to the search field while it has text.
            _ if !self.query.is_empty() => return Task::none(),
            ArrowRight if self.selected == Some(Entry::Power) && self.lock => {
                self.selected = Some(Entry::Lock);
            }
            ArrowLeft if self.selected == Some(Entry::Lock) => {
                self.selected = Some(Entry::Power);
            }
            ArrowRight if current.is_none() => self.cross(),
            ArrowLeft if current.is_some() => self.cross(),
            ArrowLeft if self.selected.is_none() => {
                self.selected = self.side().into_iter().next();
            }
            Home | End => {
                let side = self.side();
                let items = if self.selected.is_none() || current.is_some() {
                    &self.entries
                } else {
                    &side
                };
                let end = if key == Home {
                    items.first()
                } else {
                    items.last()
                };
                self.selected = end.cloned();
            }
            _ => return Task::none(),
        }
        self.reveal()
    }

    fn reveal(&mut self) -> Task<Message> {
        if let Some(Entry::Favorite(_)) = self.selected {
            let starred = self.starred();
            let i = index(&starred, self.selected.as_ref());
            return self.card.reveal(i, self.layout.card(), starred.len());
        }
        self.list
            .reveal(self.listed(), self.layout.rows, self.entries.len())
    }

    pub fn scrolled(&mut self, id: iced::widget::Id, y: f32) {
        for region in [&mut self.list, &mut self.card] {
            if id == region.id && region.offset != y {
                region.offset = y;
                self.pressed = None;
            }
        }
    }

    pub fn point(&mut self, entry: Entry, over: bool) {
        if !over && self.pressed.as_ref() == Some(&entry) {
            self.pressed = None;
        }
        let at = if matches!(entry, Entry::Star(..)) {
            &mut self.star
        } else {
            &mut self.hover
        };
        if over {
            *at = Some(entry);
        } else if at.as_ref() == Some(&entry) {
            *at = None;
        }
    }

    pub fn press(&mut self, entry: Entry) {
        // The second click of a slipped double click on Power, or on a star
        // whose row has just made way for the next favorite.
        let since = match entry {
            Entry::Session(_) => self.opened,
            Entry::Favorite(_) | Entry::Star(_, true) => self.removed,
            _ => None,
        };
        let early = since.is_some_and(|at| at.elapsed() < DOUBLE_CLICK);
        self.pressed = (!early).then_some(entry);
    }

    /// Whether the button came up over the entry where it went down.
    pub fn release(&mut self, entry: &Entry) -> bool {
        self.pressed.take().as_ref() == Some(entry)
    }

    pub fn toggle_power(&mut self) {
        self.power_open = !self.power_open;
        self.opened = self.power_open.then(Instant::now);
        self.pressed = None;
        self.hover = None;
        // Nothing is chosen on the way in. Leaving returns to the button.
        self.selected = (!self.power_open).then_some(Entry::Power);
    }

    /// Add or remove the selected application.
    pub fn star_selected(&mut self) -> Task<Message> {
        match self.choice().as_ref().and_then(Entry::app) {
            Some(app) => self.star(&app.clone()),
            None => Task::none(),
        }
    }

    pub fn star(&mut self, app: &Application) -> Task<Message> {
        if !can_star(app) {
            return Task::none();
        }
        // Its row on the card, or the star at the end of that row.
        let named = |entry: &Entry| matches!(entry, Entry::Favorite(other) | Entry::Star(other, true) if other.id == app.id);
        let before = self.starred().iter().position(named);
        self.favorites.toggle(&app.id);
        let starred = self.starred();
        let after = starred.iter().position(named);
        if let (Some(at), None) = (before, after) {
            self.removed = Some(Instant::now());
            // The rows below move up. The one that arrives under the pointer
            // reports itself.
            self.hover.take_if(|item| named(item));
            self.star.take_if(|item| named(item));
            if self.selected.as_ref().is_some_and(named) {
                self.selected = starred.get(at).or(starred.last()).cloned();
            }
        }
        let show = self.card.reveal(after, self.layout.card(), starred.len());
        Task::batch([show, self.favorites.save()])
    }

    pub fn favorites_saved(&mut self, result: Result<(), &'static str>) -> Task<Message> {
        self.favorites.saved(result, &self.catalog)
    }
}

#[cfg(test)]
pub fn finds(app: &Application, query: &str) -> bool {
    rank::application(app, query, false).is_some()
}

/// Settings and its pages have a place of their own, and folders are not
/// applications.
fn can_star(app: &Application) -> bool {
    !app.builtin()
        && app.id != crate::applications::SETTINGS
        && evergreen_settings::desktop_id(&app.id)
}

fn index(items: &[Entry], item: Option<&Entry>) -> Option<usize> {
    items.iter().position(|other| Some(other) == item)
}

#[cfg(test)]
mod tests;
