// SPDX-License-Identifier: GPL-3.0-or-later
//! Messages from applications, stacked above the clock. The newest is at the
//! bottom. A card never takes the keyboard and never brings a window forward.
//! One nobody acted on stays in the list behind the bell, in memory only.
mod content;
mod list;
mod service;
mod view;
use crate::{Direction, Message, order::Order};
use iced::{Task, futures::SinkExt, widget::image::Handle, window};
use iced_exwlshell::reexport::{
    KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};
pub use list::Action;
use list::List;
use service::{Command, Reason};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

/// Numbers below this one belong to the desktop's own cards.
pub const OWN: u32 = 16;
/// The card about a program that did not open.
pub const FAILED: u32 = OWN - 1;
/// Everything still unanswered. The oldest makes room.
const MAX: usize = 50;
/// Beyond this many waiting cards the oldest go straight to the list.
const QUEUE: usize = 6;
/// With others waiting, a card has had its turn after this long.
const TURN: Duration = Duration::from_secs(3);
/// Moving the pointer over the cards keeps them still for this long.
const HOLD: Duration = Duration::from_secs(10);
/// Ignore a click that was meant for whatever the card just covered.
const SETTLE: Duration = Duration::from_millis(500);

#[derive(Clone, Debug)]
pub enum Change {
    Connected(UnboundedSender<Command>),
    Unavailable,
    Show(Box<Card>),
    /// The same card with newer text. Nothing happens if it is gone.
    Renew(Box<Card>),
    Withdraw(u32),
    FolderOpened(window::Id),
    /// The senders have left, so nobody can receive an answer.
    Orphaned(Vec<u32>),
    Choose(u32, String),
    Dismiss(u32),
    Clear,
    Quiet,
    /// The horizontal pointer position.
    Hover(f32),
    Leave,
    Due(u64),
}

#[derive(Clone)]
pub struct Card {
    id: u32,
    app: String,
    entry: Option<String>,
    icon: Option<Handle>,
    // Keep the bounded originals so that changing displays can undo a crop.
    original: (String, String),
    width: u32,
    title: (String, usize),
    body: (String, usize),
    /// What the list shows of a body that did not fit on the card.
    full: Option<(String, usize)>,
    urgent: bool,
    /// Clicking the card itself runs the application's default action.
    opens: bool,
    /// Match a successful folder launch only to the card that requested it.
    folder: Option<window::Id>,
    resident: bool,
    /// The application does not want it kept.
    transient: bool,
    choices: Vec<(String, String)>,
    /// Nothing means it stays until someone acts on it.
    stay: Option<Duration>,
    seen: Duration,
    shown: Option<Instant>,
    arrived: jiff::Timestamp,
    /// Only the list still shows it.
    kept: bool,
    unread: bool,
}

impl Change {
    /// A card from the desktop itself. No application waits for an answer.
    pub fn own(id: u32, title: &str, body: String, icon: Option<Handle>, opens: bool) -> Self {
        let stay = Some(Duration::from_secs(8));
        Self::Show(Box::new(Card {
            app: "Evergreen".into(),
            icon,
            folder: opens.then(window::Id::unique),
            ..Card::new(id, title.into(), body, false, stay)
        }))
    }

    /// Without a time to stay it is urgent, and only leaves when it is over.
    pub fn warning(
        id: u32,
        title: &str,
        body: String,
        icon: Option<Handle>,
        stay: Option<Duration>,
    ) -> Self {
        Self::Show(Box::new(Card {
            app: "Evergreen".into(),
            icon,
            ..Card::new(id, title.into(), body, stay.is_none(), stay)
        }))
    }
}

// The text is private to the application and its reader.
impl std::fmt::Debug for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Card({})", self.id)
    }
}

/// Which cards may be on screen right now. The rest wait their turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Hidden,
    Urgent,
    Open,
}

pub struct Stack {
    pub surface: Option<window::Id>,
    /// Do Not Disturb. It ends with the login, so nobody forgets it for days.
    quiet: bool,
    file_manager: bool,
    list: Option<List>,
    output: u32,
    width: u32,
    // In order of arrival.
    cards: Vec<Card>,
    commands: Option<UnboundedSender<Command>>,
    mode: Mode,
    slots: usize,
    last_size: (u32, u32),
    clock: Instant,
    hold: Option<Instant>,
    pointer: Option<f32>,
    token: u64,
    trace: bool,
}

impl Default for Stack {
    fn default() -> Self {
        Self {
            surface: None,
            quiet: false,
            file_manager: false,
            list: None,
            output: 0,
            width: view::WIDTH,
            cards: Vec::new(),
            commands: None,
            mode: Mode::Hidden,
            slots: 3,
            last_size: (0, 0),
            clock: Instant::now(),
            hold: None,
            pointer: None,
            token: 0,
            trace: std::env::args().any(|arg| arg == "--trace-state"),
        }
    }
}

impl Stack {
    pub fn file_manager(&mut self, available: bool) {
        self.file_manager = available;
        for card in &mut self.cards {
            if card.folder.is_some() {
                card.opens = available;
            }
        }
    }

    pub fn folder_request(&self) -> Option<window::Id> {
        self.cards
            .iter()
            .find_map(|card| card.folder.filter(|_| card.opens))
    }

    /// Returns whether the cards need another look.
    pub fn place(&mut self, mode: Mode, output_height: u32, bar_width: i32) -> bool {
        let width = view::card_width(bar_width);
        let resized = width != self.width;
        if resized {
            self.width = width;
            for card in &mut self.cards {
                card.reflow(width);
            }
        }
        self.output = output_height;
        let slots = if output_height >= 620 { 3 } else { 2 };
        let changed = (mode, slots) != (self.mode, self.slots);
        (self.mode, self.slots) = (mode, slots);
        changed || resized
    }

    /// Returns whether anything came of it.
    pub fn update(&mut self, change: Change, now: Instant) -> bool {
        self.settle(now);
        let before = self.list.as_ref().map(|_| self.heights());
        match change {
            Change::Connected(commands) => self.commands = Some(commands),
            Change::Unavailable => {
                self.commands = None;
                // Applications get an error from now on. Say so once.
                self.forget_choice(|_| true);
                self.orphan(|_| true);
                self.add(Card {
                    app: "Evergreen".into(),
                    ..Card::new(
                        0,
                        "Notifications have stopped".into(),
                        "Messages from apps will not appear until you sign in again.".into(),
                        false,
                        Some(Duration::from_secs(12)),
                    )
                });
            }
            Change::FolderOpened(request) => {
                self.cards.retain(|card| card.folder != Some(request));
            }
            Change::Show(mut card) => {
                if card.folder.is_some() {
                    card.opens = self.file_manager;
                }
                self.forget_choice(|id| id == card.id);
                let live = |old: &&mut Card| old.id == card.id && !old.kept;
                if let Some(old) = self.cards.iter_mut().find(live) {
                    card.reflow(self.width);
                    // Keep its place, and give the new content its own time.
                    let shown = old.shown.map(|_| now);
                    let id = card.id;
                    *old = Card { shown, ..*card };
                    self.route(id);
                } else {
                    self.cards.retain(|old| old.id != card.id);
                    self.add(*card);
                }
            }
            Change::Renew(mut new) => {
                let Some(old) = self.cards.iter_mut().find(|old| old.id == new.id) else {
                    return false;
                };
                new.reflow(self.width);
                old.original = new.original;
                (old.title, old.body, old.full) = (new.title, new.body, new.full);
                old.icon = new.icon;
            }
            Change::Withdraw(id) => self.cards.retain(|card| card.id != id),
            Change::Orphaned(ids) => {
                self.forget_choice(|id| ids.contains(&id));
                self.orphan(|id| ids.contains(&id));
            }
            Change::Choose(id, key) => return self.pressed(id, now) && self.choose(id, &key),
            Change::Dismiss(id) => {
                if !self.pressed(id, now) {
                    return false;
                }
                self.close(id, Reason::Dismissed);
                return true;
            }
            Change::Clear => return self.settled(now) && self.clear(),
            Change::Quiet => self.quiet = !self.quiet,
            Change::Hover(x) => {
                // A card can appear or grow under a pointer that merely rests
                // in the corner. Growing changes the height above it, so only
                // a sideways difference proves that a hand is on it.
                if self.pointer.replace(x).is_none_or(|last| last == x) {
                    return false;
                }
                // Motion arrives far more often than the timer needs moving.
                if self.hold.is_some_and(|until| until > now + HOLD * 9 / 10) {
                    return false;
                }
                self.hold = Some(now + HOLD);
            }
            Change::Leave => {
                self.pointer = None;
                self.hold = None;
                for card in &mut self.cards {
                    if let Some(stay) = card.stay {
                        card.seen = card.seen.min(stay - Duration::from_secs(2));
                    }
                }
            }
            Change::Due(token) => return token == self.token,
        }
        if let Some(before) = before {
            self.follow(before, now);
        }
        true
    }

    fn add(&mut self, mut card: Card) {
        card.reflow(self.width);
        let id = card.id;
        self.cards.push(card);
        self.route(id);
        self.shed();
    }

    // Decide whether new content may become a card at all.
    fn route(&mut self, id: u32) {
        let hush = |card: &Card| card.id == id && self.quiet && !card.urgent;
        if self.list.is_some() || self.cards.iter().any(hush) {
            self.keep(id);
        }
    }

    /// Its time on screen is over. The list has it from now on.
    fn keep(&mut self, id: u32) {
        let listed = self.list.is_some();
        if let Some(card) = self.cards.iter_mut().find(|card| card.id == id) {
            if card.transient && !listed {
                return self.close(id, Reason::Expired);
            }
            card.shown = None;
            card.kept = true;
            card.unread = !listed;
        }
    }

    fn orphan(&mut self, gone: impl Fn(u32) -> bool) {
        for card in self.cards.iter_mut().filter(|card| gone(card.id)) {
            card.opens = false;
            card.choices.clear();
        }
    }

    // Ignore a click that was meant for whatever was there a moment ago.
    fn pressed(&self, id: u32, now: Instant) -> bool {
        self.settled(now)
            && self.cards.iter().any(|card| {
                let visible = card.shown.is_some_and(|since| since + SETTLE <= now);
                card.id == id && (visible || self.list.is_some())
            })
    }

    fn choose(&mut self, id: u32, key: &str) -> bool {
        let Some(card) = self.cards.iter().find(|card| card.id == id) else {
            return false;
        };
        let known = match key {
            "default" => card.opens,
            key => card.choices.iter().any(|(known, _)| known == key),
        };
        if !known {
            return false;
        }
        if card.folder.is_some() {
            // A missing handler, busy launcher or failed start leaves it here.
            return true;
        }
        let keep = card.resident;
        self.send(Command::Chosen(id, key.to_owned(), keep));
        if !keep {
            self.cards.retain(|card| card.id != id);
        }
        true
    }

    fn send(&self, command: Command) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(command);
        }
    }

    fn close(&mut self, id: u32, reason: Reason) {
        self.cards.retain(|card| card.id != id);
        self.send(Command::Closed(id, reason));
    }

    fn shed(&mut self) {
        let waits = |c: &&Card| !c.kept && c.shown.is_none() && c.stay.is_some();
        while self.cards.iter().filter(waits).count() > QUEUE {
            let id = self.cards.iter().find(waits).expect("one waits").id;
            self.keep(id);
        }
        // Give up the oldest one in the list before anything still to come.
        while self.cards.len() > MAX {
            let rank = |card: &Card| (card.shown.is_some(), !card.kept, card.stay.is_none());
            let oldest = self.cards.iter().min_by_key(|c| rank(c));
            let id = oldest.expect("the stack is full").id;
            self.close(id, Reason::Dropped);
        }
    }

    fn held(&self, now: Instant) -> bool {
        self.hold.is_some_and(|until| until > now)
    }

    fn settle(&mut self, now: Instant) {
        let from = self.hold.map_or(self.clock, |until| until.max(self.clock));
        let ran = now.saturating_duration_since(from);
        for card in self.cards.iter_mut().filter(|c| c.shown.is_some()) {
            card.seen += ran;
        }
        self.clock = now;
        self.hold = self.hold.filter(|&until| until > now);
    }

    fn shown(&self) -> impl Iterator<Item = &Card> {
        self.cards.iter().filter(|card| card.shown.is_some())
    }

    fn allowed(&self, card: &Card) -> bool {
        match self.mode {
            Mode::Hidden => false,
            Mode::Urgent => card.urgent,
            Mode::Open => true,
        }
    }

    // Cards that stay until dismissed leave one place for the others.
    fn next(&self) -> Option<usize> {
        let fixed = self.shown().filter(|c| c.stay.is_none()).count();
        self.cards.iter().position(|card| {
            card.shown.is_none()
                && !card.kept
                && self.allowed(card)
                && (card.stay.is_some() || fixed < self.slots - 1)
        })
    }

    fn arrange(&mut self, now: Instant) {
        self.settle(now);
        for i in 0..self.cards.len() {
            if !self.allowed(&self.cards[i]) {
                self.cards[i].shown = None;
            }
        }
        if self.held(now) {
            return;
        }
        let over: Vec<_> = self
            .shown()
            .filter(|c| c.stay.is_some_and(|stay| c.seen >= stay))
            .map(|c| c.id)
            .collect();
        for id in over {
            self.keep(id);
        }
        while let Some(i) = self.next() {
            if self.shown().count() >= self.slots {
                let turn = |c: &&Card| c.stay.is_some() && c.seen >= TURN;
                let Some(id) = self.shown().find(turn).map(|c| c.id) else {
                    break;
                };
                self.keep(id);
                continue;
            }
            self.cards[i].shown = Some(now);
        }
    }

    fn wait(&self, now: Instant) -> Option<Duration> {
        if let Some(until) = self.hold {
            return Some(until.saturating_duration_since(now));
        }
        let crowded = self.next().is_some();
        self.shown()
            .filter_map(|card| {
                let stay = card.stay?;
                let limit = if crowded { stay.min(TURN) } else { stay };
                Some(limit.saturating_sub(card.seen))
            })
            .min()
    }

    pub fn sync(
        &mut self,
        now: Instant,
        output: Option<u32>,
        dir: Direction,
        order: &mut Order,
    ) -> Task<Message> {
        self.arrange(now);
        let height = view::height(self.shown());
        self.token += 1;
        let token = self.token;
        if self.trace {
            let count = |which: fn(&&Card) -> bool| self.cards.iter().filter(which).count();
            evergreen_state::trace_line(format_args!(
                "notifications live={} shown={} height={height} kept={} unread={} quiet={}",
                count(|c| !c.kept),
                count(|c| c.shown.is_some()),
                count(|c| c.kept),
                count(|c| c.unread),
                self.quiet
            ));
        }
        let Some(output) = output.filter(|_| height > 0) else {
            self.hold = None;
            self.pointer = None;
            return self.surface.take().map_or_else(Task::none, window::close);
        };
        let timer = self.wait(now).map_or_else(Task::none, |wait| {
            Task::perform(tokio::time::sleep(wait), move |()| {
                Message::Notifications(Change::Due(token))
            })
        });
        let edge = dir.opposite();
        let size = LayerSize::px(self.width, height);
        let last = std::mem::replace(&mut self.last_size, (self.width, height));
        let draw = match self.surface {
            Some(_) if last == self.last_size => Task::none(),
            Some(id) => {
                let anchor = edge.anchor();
                order.send(id, Message::LayoutChange { id, anchor, size })
            }
            None => {
                let id = window::Id::unique();
                let settings = NewLayerShellSettings {
                    size,
                    anchor: edge.anchor(),
                    margin: Some(edge.margin(12)),
                    layer: Layer::Overlay,
                    exclusive_zone: Some(0),
                    keyboard_interactivity: KeyboardInteractivity::None,
                    output_option: OutputOption::GlobalName(output),
                    namespace: Some("evergreen-notifications".into()),
                    ..Default::default()
                };
                self.surface = Some(id);
                order.send(id, Message::NewLayerShell { settings, id })
            }
        };
        Task::batch([draw, timer])
    }
}

/// Never claim the name on an inherited desktop bus in standalone probes.
pub fn start(supervised: bool) -> Task<Message> {
    let Some(address) = supervised
        .then(|| std::env::var("DBUS_SESSION_BUS_ADDRESS").ok())
        .flatten()
    else {
        return Task::none();
    };
    Task::run(
        iced::stream::channel(4, async move |mut output| {
            if let Err(error) = service::run(&address, &mut output).await {
                eprintln!("Notifications stopped: {error}");
                let _ = output.send(Change::Unavailable).await;
            }
        }),
        Message::Notifications,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    const SECOND: Duration = Duration::from_secs(1);

    impl Card {
        fn sample(id: u32, stay: Option<u64>) -> Box<Self> {
            let stay = stay.map(Duration::from_secs);
            Box::new(Self::new(
                id,
                "Title".into(),
                "Text".into(),
                stay.is_none(),
                stay,
            ))
        }
    }

    struct Desk(Stack, Instant, UnboundedReceiver<Command>);

    impl Desk {
        fn new() -> Self {
            let (send, commands) = unbounded_channel();
            let now = Instant::now();
            let mut stack = Stack {
                clock: now,
                ..Stack::default()
            };
            stack.place(Mode::Open, 720, 1280);
            stack.update(Change::Connected(send), now);
            Self(stack, now, commands)
        }

        fn after(&mut self, secs: f64, change: Change) -> Vec<u32> {
            self.1 += Duration::from_secs_f64(secs);
            self.0.update(change, self.1);
            self.look()
        }

        fn look(&mut self) -> Vec<u32> {
            self.0.arrange(self.1);
            self.0.shown().map(|c| c.id).collect()
        }

        fn pass(&mut self, secs: f64) -> Vec<u32> {
            self.1 += Duration::from_secs_f64(secs);
            self.look()
        }

        fn mode(&mut self, mode: Mode) -> Vec<u32> {
            self.0.place(mode, 720, 1280);
            self.look()
        }

        fn kept(&self) -> Vec<u32> {
            let kept = |card: &&Card| card.kept;
            self.0
                .listed()
                .into_iter()
                .filter(kept)
                .map(|c| c.id)
                .collect()
        }

        fn unread(&self) -> bool {
            self.0.cards.iter().any(|card| card.unread)
        }

        fn closed(&mut self) -> Vec<(u32, u32)> {
            std::iter::from_fn(|| self.2.try_recv().ok())
                .map(|command| match command {
                    Command::Closed(id, reason) => (id, reason as u32),
                    Command::Chosen(id, ..) => (id, 0),
                })
                .collect()
        }
    }

    #[test]
    fn a_screenshot_without_a_file_manager_has_no_action() {
        let mut desk = Desk::new();
        let id = crate::screenshot::CARD;
        desk.after(0., Change::own(id, "Saved", String::new(), None, true));
        desk.pass(1.);
        assert!(!desk.0.update(Change::Choose(id, "default".into()), desk.1));
        assert_eq!(desk.look(), [id]);
    }

    #[test]
    fn only_a_successful_open_of_this_screenshot_removes_the_card() {
        let mut desk = Desk::new();
        let id = crate::screenshot::CARD;
        let shot = || Change::own(id, "Saved", String::new(), None, true);
        desk.after(0., shot());
        desk.0.file_manager(true);
        desk.pass(1.);
        let click = || Change::Choose(id, "default".into());
        assert!(desk.0.update(click(), desk.1));
        let first = desk.0.folder_request().unwrap();
        assert_eq!(desk.look(), [id]);
        desk.0.file_manager(false);
        assert!(!desk.0.update(click(), desk.1));
        desk.0.file_manager(true);
        desk.after(0., shot());
        assert_eq!(desk.after(1., Change::FolderOpened(first)), [id]);
        assert!(desk.0.update(click(), desk.1));
        let second = desk.0.folder_request().unwrap();
        assert!(desk.after(0., Change::FolderOpened(second)).is_empty());
    }

    #[test]
    fn a_crowd_takes_turns_and_a_lone_card_gets_its_full_time() {
        let mut desk = Desk::new();
        for id in 1..=5 {
            desk.after(0.5, Change::Show(Card::sample(id, Some(6))));
        }
        assert_eq!(desk.look(), [1, 2, 3]);
        assert_eq!(desk.0.wait(desk.1), Some(SECOND));
        assert_eq!(desk.pass(1.), [2, 3, 4]);
        assert_eq!(desk.pass(0.5), [3, 4, 5]);
        // Nobody waits now, so the rest keep their six seconds.
        assert_eq!(desk.pass(3.4), [3, 4, 5]);
        assert_eq!(desk.pass(0.1), [4, 5]);
        assert_eq!(desk.pass(9.), [0u32; 0]);
        // The senders may still get an answer from the list.
        assert_eq!(desk.closed(), []);
        assert_eq!(desk.kept(), [5, 4, 3, 2, 1]);
    }

    #[test]
    fn urgent_cards_stay_but_leave_room() {
        let mut desk = Desk::new();
        for id in 1..=3 {
            desk.after(0., Change::Show(Card::sample(id, None)));
        }
        assert_eq!(desk.look(), [1, 2]);
        assert_eq!(desk.0.wait(desk.1), None);
        assert_eq!(
            desk.after(60., Change::Show(Card::sample(4, Some(6)))),
            [1, 2, 4]
        );
        assert_eq!(desk.pass(6.), [1, 2]);
        assert_eq!(desk.after(1., Change::Dismiss(1)), [2, 3]);
        assert_eq!(desk.closed(), [(1, 2)]);
        assert_eq!(desk.kept(), [4]);
    }

    #[test]
    fn time_stops_while_a_card_is_out_of_sight() {
        let mut desk = Desk::new();
        desk.after(0., Change::Show(Card::sample(1, Some(6))));
        assert_eq!(desk.pass(2.), [1]);
        assert_eq!(desk.mode(Mode::Hidden), [0u32; 0]);
        desk.after(3600., Change::Show(Card::sample(2, None)));
        assert_eq!(desk.mode(Mode::Urgent), [2]);
        assert_eq!(desk.pass(3600.), [2]);
        assert_eq!(desk.mode(Mode::Open), [1, 2]);
        assert_eq!(desk.pass(3.9), [1, 2]);
        assert_eq!(desk.pass(0.1), [2]);
        assert_eq!(desk.kept(), [1]);
    }

    #[test]
    fn a_moving_pointer_holds_the_cards_for_a_while() {
        let mut desk = Desk::new();
        desk.after(0., Change::Show(Card::sample(1, Some(6))));
        desk.after(0., Change::Hover(40.));
        assert_eq!(desk.0.wait(desk.1), Some(6 * SECOND), "it only rests there");
        desk.after(1., Change::Hover(41.));
        // Newcomers must not move the card under the pointer.
        assert_eq!(desk.after(8., Change::Show(Card::sample(2, Some(6)))), [1]);
        assert_eq!(desk.after(0., Change::Hover(42.)), [1]);
        assert_eq!(desk.pass(9.9), [1]);
        assert_eq!(desk.pass(0.1), [1, 2]);
        assert_eq!(desk.pass(4.9), [1, 2]);
        assert_eq!(desk.pass(0.1), [2]);
        // Leaving always allows two more seconds.
        desk.after(0.5, Change::Hover(43.));
        assert_eq!(desk.after(5., Change::Leave), [2]);
        assert_eq!(desk.pass(1.9), [2]);
    }

    #[test]
    fn clicks_reach_only_a_settled_card_with_a_live_sender() {
        let mut desk = Desk::new();
        let mut card = Card::sample(1, Some(6));
        card.opens = true;
        card.choices = vec![("reply".into(), "Reply".into())];
        desk.after(0., Change::Show(card.clone()));
        let choose = |key: &str| Change::Choose(1, key.into());
        assert_eq!(desk.after(0.4, choose("default")), [1]);
        assert_eq!(desk.after(0.2, choose("unknown")), [1]);
        assert_eq!(desk.after(0., choose("reply")), [0u32; 0]);
        assert_eq!(desk.closed(), [(1, 0)]);
        card.resident = true;
        desk.after(0., Change::Show(card.clone()));
        assert_eq!(desk.after(1., choose("default")), [1]);
        assert_eq!(desk.closed(), [(1, 0)]);
        // A replacement appears under the pointer like a new card.
        desk.after(0., Change::Show(card));
        assert_eq!(desk.after(0.1, Change::Dismiss(1)), [1]);
        desk.after(1., Change::Orphaned(vec![1]));
        assert_eq!(desk.after(1., choose("default")), [1]);
        assert_eq!(desk.closed(), []);
        assert_eq!(desk.after(0., Change::Dismiss(1)), [0u32; 0]);
        assert_eq!(desk.closed(), [(1, 2)]);
    }

    #[test]
    fn a_flood_moves_on_to_the_list_and_the_oldest_makes_room() {
        let mut desk = Desk::new();
        desk.after(0., Change::Show(Card::sample(1, Some(6))));
        desk.mode(Mode::Hidden);
        desk.after(0., Change::Show(Card::sample(2, None)));
        for id in 3..=60 {
            desk.after(0., Change::Show(Card::sample(id, Some(6))));
        }
        assert_eq!(desk.0.cards.len(), MAX);
        let dropped: Vec<_> = [1].into_iter().chain(3..=11).map(|id| (id, 4)).collect();
        assert_eq!(desk.closed(), dropped);
        // After unlocking, a few recent ones still get their turn.
        assert_eq!(desk.kept(), (12..=54).rev().collect::<Vec<_>>());
        assert_eq!(desk.mode(Mode::Open), [2, 55, 56]);
        desk.after(0., Change::Withdraw(2));
        assert_eq!(desk.closed(), []);
        // Losing the service leaves the text and one explanation.
        desk.after(0., Change::Unavailable);
        assert!(desk.0.cards.iter().all(|card| !card.opens));
        assert_eq!(desk.0.cards.last().unwrap().id, 0);
    }

    #[test]
    fn a_missed_message_marks_the_bell_and_still_opens_from_the_list() {
        let mut desk = Desk::new();
        let mut card = Card::sample(1, Some(6));
        card.opens = true;
        desk.after(0., Change::Show(card.clone()));
        assert!(!desk.unread(), "it is still on screen");
        desk.pass(6.);
        assert!(desk.unread());
        // Opening the list also takes the cards off the screen for good.
        desk.after(0., Change::Show(Card::sample(2, None)));
        assert_eq!(desk.look(), [2]);
        desk.0.open(false);
        assert!(!desk.unread());
        desk.0.leave();
        assert_eq!(desk.look(), [0u32; 0]);
        assert_eq!(desk.kept(), [2, 1]);
        // New content for a missed message counts as a new one.
        desk.after(1., Change::Show(card));
        assert_eq!((desk.look(), desk.kept()), (vec![1], vec![2]));
        desk.pass(6.);
        desk.0.open(false);
        assert!(!desk.0.update(Change::Choose(2, "default".into()), desk.1));
        assert!(desk.0.update(Change::Choose(1, "default".into()), desk.1));
        assert_eq!(desk.closed(), [(1, 0)]);
        assert_eq!(desk.kept(), [2]);
    }

    #[test]
    fn do_not_disturb_lets_only_urgent_cards_through() {
        let mut desk = Desk::new();
        desk.0.open(false);
        desk.after(0., Change::Quiet);
        desk.0.leave();
        desk.after(0., Change::Show(Card::sample(1, Some(6))));
        desk.after(0., Change::Show(Card::sample(2, None)));
        assert_eq!((desk.look(), desk.kept()), (vec![2], vec![1]));
        assert!(desk.unread());
        // An urgent card can turn into an ordinary one.
        desk.after(0., Change::Show(Card::sample(2, Some(6))));
        assert_eq!((desk.look(), desk.kept()), (vec![], vec![2, 1]));
        // One that must not be kept has nowhere to go.
        let mut passing = Card::sample(3, Some(6));
        passing.transient = true;
        desk.after(0., Change::Show(passing.clone()));
        assert_eq!(desk.closed(), [(3, 1)]);
        // Turning it off brings nothing back.
        desk.after(0., Change::Quiet);
        assert_eq!(desk.look(), [0u32; 0]);
        // While the list is open such a card is only there.
        desk.0.open(false);
        desk.after(0., Change::Show(passing));
        assert_eq!(desk.kept(), [3, 2, 1]);
        desk.0.leave();
        assert_eq!(desk.closed(), [(3, 1)]);
    }
}
