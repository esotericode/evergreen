// SPDX-License-Identifier: GPL-3.0-or-later
//! Messages from applications, stacked above the clock. The newest is at the
//! bottom. A card never takes the keyboard and never brings a window forward.
mod content;
mod service;
mod view;
use crate::{Direction, Message};
use iced::{Task, futures::SinkExt, widget::image::Handle, window};
use iced_exwlshell::reexport::{
    KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};
use service::{Command, Reason};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

const MAX: usize = 32;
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
    Withdraw(u32),
    /// The senders have left, so nobody can receive an answer.
    Orphaned(Vec<u32>),
    Choose(u32, String),
    Dismiss(u32),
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
    title: (String, usize),
    body: (String, usize),
    urgent: bool,
    /// Clicking the card itself runs the application's default action.
    opens: bool,
    resident: bool,
    choices: Vec<(String, String)>,
    /// Nothing means it stays until someone acts on it.
    stay: Option<Duration>,
    seen: Duration,
    shown: Option<Instant>,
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
    // In order of arrival.
    cards: Vec<Card>,
    commands: Option<UnboundedSender<Command>>,
    mode: Mode,
    slots: usize,
    height: u32,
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
            cards: Vec::new(),
            commands: None,
            mode: Mode::Hidden,
            slots: 3,
            height: 0,
            clock: Instant::now(),
            hold: None,
            pointer: None,
            token: 0,
            trace: std::env::args().any(|arg| arg == "--trace-state"),
        }
    }
}

impl Stack {
    /// Returns whether the cards need another look.
    pub fn place(&mut self, mode: Mode, output_height: u32) -> bool {
        let slots = if output_height >= 620 { 3 } else { 2 };
        let changed = (mode, slots) != (self.mode, self.slots);
        (self.mode, self.slots) = (mode, slots);
        changed
    }

    pub fn update(&mut self, change: Change, now: Instant) -> bool {
        self.settle(now);
        match change {
            Change::Connected(commands) => self.commands = Some(commands),
            Change::Unavailable => {
                self.commands = None;
                // Applications get an error from now on. Say so once.
                self.cards = vec![Card {
                    app: "Evergreen".into(),
                    ..Card::new(
                        0,
                        "Notifications have stopped".into(),
                        "Messages from apps will not appear until you sign in again.".into(),
                        false,
                        Some(Duration::from_secs(12)),
                    )
                }];
            }
            Change::Show(card) => {
                if let Some(old) = self.cards.iter_mut().find(|old| old.id == card.id) {
                    // Keep its place, and give the new content its own time.
                    let shown = old.shown.map(|_| now);
                    *old = Card { shown, ..*card };
                } else {
                    self.cards.push(*card);
                    self.shed();
                }
            }
            Change::Withdraw(id) => self.cards.retain(|card| card.id != id),
            Change::Orphaned(ids) => {
                for card in self.cards.iter_mut().filter(|c| ids.contains(&c.id)) {
                    card.opens = false;
                    card.choices.clear();
                }
            }
            Change::Choose(id, key) => {
                let Some(card) = self.pressed(id, now) else {
                    return false;
                };
                let known = match key.as_str() {
                    "default" => card.opens,
                    key => card.choices.iter().any(|(known, _)| known == key),
                };
                if !known {
                    return false;
                }
                let keep = card.resident;
                self.send(Command::Chosen(id, key, keep));
                if keep {
                    return false;
                }
                self.cards.retain(|card| card.id != id);
            }
            Change::Dismiss(id) => {
                if self.pressed(id, now).is_none() {
                    return false;
                }
                self.close(id, Reason::Dismissed);
            }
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
        true
    }

    fn pressed(&self, id: u32, now: Instant) -> Option<&Card> {
        self.cards
            .iter()
            .find(|card| card.id == id && card.shown.is_some_and(|since| since + SETTLE <= now))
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

    // Give up the oldest one nobody asked to keep, before anything on screen.
    fn shed(&mut self) {
        if self.cards.len() > MAX {
            let rank = |card: &Card| (card.shown.is_some(), card.stay.is_none());
            if let Some(id) = self.cards.iter().min_by_key(|c| rank(c)).map(|c| c.id) {
                self.close(id, Reason::Dropped);
            }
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
            self.close(id, Reason::Expired);
        }
        while let Some(i) = self.next() {
            if self.shown().count() >= self.slots {
                let turn = |c: &&Card| c.stay.is_some() && c.seen >= TURN;
                let Some(id) = self.shown().find(turn).map(|c| c.id) else {
                    break;
                };
                self.close(id, Reason::Expired);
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

    pub fn sync(&mut self, now: Instant, output: Option<u32>, dir: Direction) -> Task<Message> {
        self.arrange(now);
        let height = view::height(self.shown());
        self.token += 1;
        let token = self.token;
        if self.trace {
            evergreen_state::trace_line(format_args!(
                "notifications live={} shown={} height={height}",
                self.cards.len(),
                self.shown().count()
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
        let size = LayerSize::px(view::WIDTH, height);
        let last = std::mem::replace(&mut self.height, height);
        let draw = match self.surface {
            Some(_) if last == height => Task::none(),
            Some(id) => Task::done(Message::LayoutChange {
                id,
                anchor: edge.anchor(),
                size,
            }),
            None => {
                let (id, open) = Message::layershell_open(NewLayerShellSettings {
                    size,
                    anchor: edge.anchor(),
                    margin: Some(edge.margin(12)),
                    layer: Layer::Overlay,
                    exclusive_zone: Some(0),
                    keyboard_interactivity: KeyboardInteractivity::None,
                    output_option: OutputOption::GlobalName(output),
                    namespace: Some("evergreen-notifications".into()),
                    ..Default::default()
                });
                self.surface = Some(id);
                open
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
            stack.place(Mode::Open, 720);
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
            self.0.place(mode, 720);
            self.look()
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
        assert_eq!(desk.closed(), [(1, 1), (2, 1), (3, 1), (4, 1), (5, 1)]);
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
        assert_eq!(desk.closed(), [(4, 1), (1, 2)]);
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
        assert_eq!(desk.closed(), [(1, 1)]);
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
    fn a_flood_drops_waiting_cards_before_visible_or_lasting_ones() {
        let mut desk = Desk::new();
        desk.after(0., Change::Show(Card::sample(1, Some(6))));
        desk.mode(Mode::Hidden);
        desk.after(0., Change::Show(Card::sample(2, None)));
        for id in 3..=34 {
            desk.after(0., Change::Show(Card::sample(id, Some(6))));
        }
        assert_eq!(desk.0.cards.len(), MAX);
        assert_eq!(desk.closed(), [(1, 4), (3, 4)]);
        desk.after(0., Change::Withdraw(2));
        assert_eq!(desk.0.cards.len(), MAX - 1);
        assert_eq!(desk.closed(), []);
        // A lost service leaves one explanation in place of the stale cards.
        desk.mode(Mode::Open);
        assert_eq!(desk.after(0., Change::Unavailable), [0]);
        assert_eq!(desk.after(1., Change::Dismiss(0)), [0u32; 0]);
    }
}
