// SPDX-License-Identifier: GPL-3.0-or-later
//! The network button beside the speaker and the list of Wi-Fi networks.
mod service;
mod state;
mod view;
use crate::Message;
use iced::{
    Task,
    keyboard::key::Named,
    widget::{Id, operation, scrollable},
    window,
};
use iced_exwlshell::reexport::LayerSize;
pub use service::{Command, Failure, Secret, Update};
use state::{Access, Current, Key, Network, Phase, Radio, Snapshot};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

const PASSWORD: &str = "network-password";
/// Rows that have just moved do not take a click.
const SETTLE: Duration = Duration::from_millis(400);

#[derive(Clone, Debug)]
pub enum Event {
    Update(Update),
    Open,
    Press(window::Id, Part),
    /// The pointer is on a row, so the order stays from now on.
    Touch(window::Id),
    /// A click put the text cursor into the field.
    Edit(window::Id),
    Password(window::Id, Secret),
}

/// Everything in the list that can be pressed or selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Switch,
    Leave,
    Row(Key),
    Field,
    Show,
    Cancel,
    Join,
}

/// The password of a new network, in its row.
struct Form {
    key: Key,
    password: Secret,
    visible: bool,
}

struct List {
    rows: Vec<Network>,
    /// Every network since the list opened. One that returns gets its old
    /// place back.
    order: Vec<Key>,
    fixed: bool,
    focus: Option<Part>,
    /// The last choice was made with the keyboard, so show the selection.
    keyboard: bool,
    /// The text cursor is in the field.
    typing: bool,
    form: Option<Form>,
    offset: f32,
    id: Id,
    height: u32,
    moved: Option<Instant>,
}

#[derive(Default)]
pub struct Wifi {
    snapshot: Snapshot,
    commands: Option<UnboundedSender<Command>>,
    list: Option<List>,
    /// What was asked for, until the service reports the result.
    joining: Option<Network>,
    /// Given up here, while the service still reports the attempt.
    dropped: Option<Network>,
    power: Option<bool>,
    failure: Option<(Option<Key>, Failure)>,
    /// The height of the output.
    output: u32,
}

/// WPA2 takes 8 to 63 characters or 64 hexadecimal digits. NetworkManager
/// knows the rest.
fn plausible(password: &str) -> bool {
    matches!(password.len(), 8..=63)
        || password.len() == 64 && password.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Wifi {
    fn send(&self, command: Command) -> bool {
        self.commands
            .as_ref()
            .is_some_and(|sender| sender.send(command).is_ok())
    }

    pub fn open(&mut self, keyboard: bool, output: u32) {
        self.output = output;
        self.send(Command::Watch(true));
        // A wrong password from before the list closed is worth another try.
        let form = match &self.failure {
            Some((Some(key), Failure::Password | Failure::Unsure))
                if key.access == Access::Password =>
            {
                Some(Form::new(key.clone()))
            }
            _ => None,
        };
        let mut list = List {
            rows: Vec::new(),
            order: Vec::new(),
            fixed: false,
            focus: None,
            keyboard,
            typing: false,
            form,
            offset: 0.,
            id: Id::unique(),
            height: 0,
            moved: None,
        };
        list.arrange(self.others());
        if list.form.is_some() {
            list.focus = Some(Part::Field);
        }
        self.list = Some(list);
        let height = self.fitting();
        if let Some(list) = &mut self.list {
            list.height = height;
        }
    }

    /// The password on screen is forgotten here.
    pub fn leave(&mut self) {
        if self.list.take().is_some() {
            self.send(Command::Watch(false));
            if self.joining.is_none() {
                self.failure = None;
            }
        }
    }

    pub fn size(&self) -> LayerSize {
        LayerSize::px(
            view::WIDTH,
            self.list.as_ref().map_or(0, |list| list.height),
        )
    }

    /// The network of an attempt that ended here a moment before it does in
    /// the service.
    fn ended(&self) -> Option<&Network> {
        let current = self.snapshot.current.as_ref()?;
        self.dropped
            .as_ref()
            .filter(|network| current.phase == Phase::Joining && current.network.key == network.key)
    }

    /// The network in use, or the one that was just asked for.
    fn current(&self) -> Option<Current> {
        match (&self.joining, &self.snapshot.current) {
            (Some(wanted), Some(current)) if current.network.key == wanted.key => {
                Some(current.clone())
            }
            (Some(wanted), _) => Some(Current {
                network: wanted.clone(),
                phase: Phase::Joining,
            }),
            (None, _) if self.ended().is_some() => None,
            (None, current) => current.clone(),
        }
    }

    /// Every network that is not the current one.
    fn others(&self) -> Vec<Network> {
        let used = self.joining.as_ref().map(|network| &network.key);
        let mut others: Vec<_> = self
            .snapshot
            .others
            .iter()
            .filter(|network| Some(&network.key) != used)
            .cloned()
            .collect();
        // The old network stays in reach while the next one is being joined.
        let old = match (used, &self.snapshot.current) {
            (Some(key), Some(old)) if old.network.key != *key => Some(&old.network),
            _ => None,
        };
        if let Some(network) = self.ended().or(old)
            && Some(&network.key) != used
            && !others.iter().any(|other| other.key == network.key)
        {
            others.push(network.clone());
            state::sort(&mut others);
        }
        others
    }

    fn on(&self) -> bool {
        self.power.unwrap_or(self.snapshot.radio == Radio::On)
    }

    pub fn update(&mut self, update: Update) {
        match update {
            Update::Ready(sender) => self.commands = Some(sender),
            Update::Snapshot(snapshot) => {
                if self.power == Some(snapshot.radio == Radio::On) {
                    self.power = None;
                }
                // Without the service nothing can still be on its way.
                if snapshot.link == state::Link::Unknown {
                    self.joining = None;
                    self.power = None;
                }
                self.snapshot = snapshot;
                if self.ended().is_none() {
                    self.dropped = None;
                }
            }
            Update::Joined(key) => {
                if self.joining.take_if(|wanted| wanted.key == key).is_some() {
                    self.failure = None;
                    if let Some(list) = &mut self.list {
                        list.form.take_if(|form| form.key == key);
                    }
                }
            }
            Update::Failed(key, failure) => {
                if let Some(wanted) = self.joining.take_if(|wanted| wanted.key == key) {
                    self.dropped = Some(wanted);
                    self.failure = Some((Some(key.clone()), failure));
                    let password = matches!(failure, Failure::Password | Failure::Unsure)
                        && key.access == Access::Password;
                    if let Some(list) = &mut self.list
                        // Leave a password for another network alone.
                        && list.form.as_ref().is_none_or(|form| form.key == key)
                    {
                        if password {
                            list.form.get_or_insert_with(|| Form::new(key));
                            list.focus = Some(Part::Field);
                        } else {
                            list.form = None;
                            list.select(Part::Row(key));
                        }
                    }
                }
            }
            Update::Refused(failure) => {
                if failure == Failure::Disconnect {
                    // The same snapshot may still be current, with no new
                    // signal to undo the optimistic cancellation.
                    self.dropped = None;
                } else {
                    self.power = None;
                }
                self.failure = Some((None, failure));
            }
        }
        let others = self.others();
        if let Some(list) = &mut self.list {
            list.arrange(others);
        }
        let parts = self.parts();
        if let Some(list) = &mut self.list {
            // The next Enter must not land on something else.
            list.focus.take_if(|part| !parts.contains(part));
        }
    }

    /// Top to bottom, as the arrows and Tab walk through it.
    fn parts(&self) -> Vec<Part> {
        let Some(list) = &self.list else {
            return Vec::new();
        };
        let mut parts = Vec::new();
        if matches!(self.snapshot.radio, Radio::On | Radio::Off) {
            parts.push(Part::Switch);
        }
        if !self.on() {
            return parts;
        }
        if self.current().is_some() {
            parts.push(Part::Leave);
        }
        for network in &list.rows {
            parts.push(Part::Row(network.key.clone()));
            if list.asks(&network.key) {
                parts.extend([Part::Field, Part::Show, Part::Cancel, Part::Join]);
            }
        }
        parts
    }

    pub fn touch(&mut self) {
        if let Some(list) = &mut self.list {
            list.fixed = true;
        }
    }

    pub fn password(&mut self, password: Secret) {
        if let Some(list) = &mut self.list
            && let Some(form) = &mut list.form
        {
            form.password = password;
        }
        self.edit();
    }

    /// The field took the keyboard by itself.
    pub fn edit(&mut self) {
        if let Some(list) = &mut self.list
            && list.form.is_some()
        {
            list.focus = Some(Part::Field);
            list.typing = true;
            list.fixed = true;
        }
    }

    pub fn scrolled(&mut self, id: &Id, y: f32) {
        if let Some(list) = self.list.as_mut().filter(|list| list.id == *id) {
            list.offset = y;
            list.fixed = true;
        }
    }

    pub fn press(&mut self, part: Part, now: Instant) {
        let Some(list) = &mut self.list else {
            return;
        };
        list.keyboard = false;
        list.focus.take_if(|part| *part != Part::Field);
        if matches!(part, Part::Row(_)) && list.moved.is_some_and(|at| now < at + SETTLE) {
            return;
        }
        self.act(part);
    }

    fn act(&mut self, part: Part) {
        if !self.parts().contains(&part) {
            return;
        }
        let Some(list) = &mut self.list else {
            return;
        };
        list.fixed = true;
        match part {
            Part::Switch => {
                let on = !self.on();
                if self.send(Command::Power(on)) {
                    self.power = Some(on);
                    self.failure = None;
                } else {
                    self.failure = Some((None, Failure::Unavailable));
                }
            }
            Part::Leave => {
                let current = self.current();
                if !self.send(Command::Leave) {
                    self.failure = Some((None, Failure::Unavailable));
                    return;
                }
                self.failure = None;
                self.dropped = current
                    .filter(|current| current.phase == Phase::Joining)
                    .map(|current| self.joining.take().unwrap_or(current.network));
                let others = self.others();
                if let Some(list) = &mut self.list {
                    list.arrange(others);
                    // Cancelling returns to the password, if there was one.
                    if let Some(network) = &self.dropped {
                        if list.asks(&network.key) {
                            list.focus = Some(Part::Field);
                        } else {
                            list.select(Part::Row(network.key.clone()));
                        }
                    }
                }
            }
            Part::Row(key) => {
                let Some(network) = list.rows.iter().find(|row| row.key == key).cloned() else {
                    return;
                };
                if network.saved || key.access == Access::Open {
                    self.join(network, None);
                } else if key.access == Access::Password {
                    if list.form.as_ref().is_some_and(|form| form.key == key) {
                        return self.act(Part::Cancel);
                    }
                    list.form = Some(Form::new(key));
                    list.focus = Some(Part::Field);
                    self.failure = None;
                }
            }
            Part::Field | Part::Join => {
                let Some(form) = &list.form else {
                    return;
                };
                if !plausible(&form.password.0) {
                    return;
                }
                let password = form.password.clone();
                if let Some(network) = list.rows.iter().find(|row| row.key == form.key).cloned() {
                    self.join(network, Some(password));
                }
            }
            Part::Show => {
                if let Some(form) = &mut list.form {
                    form.visible = !form.visible;
                }
            }
            Part::Cancel => {
                if let Some(form) = list.form.take() {
                    list.select(Part::Row(form.key));
                }
                self.failure = None;
            }
        }
    }

    fn join(&mut self, network: Network, password: Option<Secret>) {
        let known = password.is_some();
        if !self.send(Command::Join(network.key.clone(), password)) {
            self.failure = Some((Some(network.key), Failure::Other));
            return;
        }
        self.failure = None;
        self.dropped = None;
        self.joining = Some(network);
        if let Some(list) = &mut self.list {
            if !known {
                list.form = None;
            }
            // A second Enter must not cancel it again.
            list.focus = None;
        }
        let others = self.others();
        if let Some(list) = &mut self.list {
            list.arrange(others);
            // This is the answer to the click, not a surprise.
            list.moved = None;
        }
    }

    pub fn key(&mut self, key: Named) {
        use Named::*;
        let parts = self.parts();
        let Some(list) = &mut self.list else {
            return;
        };
        let typing = list.focus == Some(Part::Field);
        if key == Enter || key == Space && !typing {
            if let Some(part) = list.focus.clone() {
                list.keyboard = true;
                self.act(part);
            }
            return;
        }
        // The arrows pass a form by. Tab goes through it.
        let stops: Vec<_> = parts
            .iter()
            .filter(|part| matches!(part, Part::Switch | Part::Leave | Part::Row(_)))
            .collect();
        let Some(last) = stops.len().checked_sub(1) else {
            return;
        };
        let inside = |part: &Part| match part {
            Part::Field | Part::Show | Part::Cancel | Part::Join => {
                list.form.as_ref().map(|form| Part::Row(form.key.clone()))
            }
            part => Some(part.clone()),
        };
        let at = list
            .focus
            .as_ref()
            .and_then(inside)
            .and_then(|part| stops.iter().position(|stop| **stop == part));
        let next = match key {
            ArrowDown => at.map_or(0, |i| (i + 1).min(last)),
            ArrowUp => at.map_or(last, |i| i.saturating_sub(1)),
            PageDown => at.map_or(0, |i| (i + 5).min(last)),
            PageUp => at.map_or(0, |i| i.saturating_sub(5)),
            Home => 0,
            End => last,
            _ => return,
        };
        list.focus = Some(stops[next].clone());
        list.keyboard = true;
        list.fixed = true;
    }

    pub fn tab(&mut self, back: bool) {
        let parts = self.parts();
        let Some(list) = &mut self.list else {
            return;
        };
        let count = parts.len();
        if count == 0 {
            return;
        }
        let at = list
            .focus
            .as_ref()
            .and_then(|part| parts.iter().position(|other| other == part));
        let next = match (at, back) {
            (Some(i), false) => (i + 1) % count,
            (Some(i), true) => (i + count - 1) % count,
            (None, false) => 0,
            (None, true) => count - 1,
        };
        list.focus = Some(parts[next].clone());
        list.keyboard = true;
        list.fixed = true;
    }

    /// Escape gives up a password first. Returns whether the list may close.
    pub fn escape(&mut self) -> bool {
        let asks = self
            .list
            .as_ref()
            .is_some_and(|list| list.rows.iter().any(|row| list.asks(&row.key)));
        if asks {
            self.act(Part::Cancel);
        }
        !asks
    }

    /// Move the text cursor along with the selection. Doing so again would
    /// send it to the end of the password.
    fn focus(&mut self) -> Option<Task<Message>> {
        let list = self.list.as_mut()?;
        let typing = list.focus == Some(Part::Field);
        match (typing, std::mem::replace(&mut list.typing, typing)) {
            (true, false) => Some(operation::focus(PASSWORD)),
            // Nothing has this name, so the field lets go.
            (false, true) => Some(operation::focus(Id::unique())),
            _ => None,
        }
    }

    /// Fit the surface to the rows. Returns its size if that changed.
    pub fn fit(&mut self, id: window::Id) -> (Option<LayerSize>, Task<Message>) {
        let (size, scroll) = self.reveal();
        let tasks: Vec<_> = scroll.into_iter().chain(self.focus()).collect();
        if tasks.is_empty() {
            return (size, Task::none());
        }
        // An operation can land after the last scheduled frame, and the input
        // method is asked for while drawing.
        let redraw = Task::done(Message::RedrawWindow(id));
        (size, Task::batch(tasks).chain(redraw))
    }

    fn reveal(&mut self) -> (Option<LayerSize>, Option<Task<Message>>) {
        let height = self.fitting();
        let room = self.room();
        let Some(list) = &mut self.list else {
            return (None, None);
        };
        let resized = std::mem::replace(&mut list.height, height) != height;
        let tops = list.tops(self.failure.as_ref());
        let total = tops.last().map_or(0, |(_, top, height)| top + height);
        let wanted = match &list.focus {
            Some(Part::Row(key)) => Some(key.clone()),
            Some(Part::Field | Part::Show | Part::Cancel | Part::Join) => {
                list.form.as_ref().map(|form| form.key.clone())
            }
            _ => None,
        };
        let before = list.offset;
        if let Some((_, top, height)) =
            wanted.and_then(|key| tops.into_iter().find(|row| row.0 == key))
        {
            let below = (top + height) as f32 - room as f32;
            list.offset = list.offset.max(below).min(top as f32);
        }
        list.offset = list.offset.min(total.saturating_sub(room) as f32).max(0.);
        let scroll = (list.offset != before || resized).then(|| {
            list.id = Id::unique();
            operation::scroll_to(
                list.id.clone(),
                scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(list.offset),
                },
            )
        });
        (resized.then(|| self.size()), scroll)
    }
}

impl Form {
    fn new(key: Key) -> Self {
        Self {
            key,
            password: Secret(String::new()),
            visible: false,
        }
    }
}

impl List {
    /// A ring only appears for someone who uses the keyboard.
    fn select(&mut self, part: Part) {
        self.focus = self.keyboard.then_some(part);
    }

    fn asks(&self, key: &Key) -> bool {
        self.form.as_ref().is_some_and(|form| form.key == *key)
    }

    /// Take the networks in range. Once someone is choosing, the rows keep
    /// their order and new ones go to the end.
    fn arrange(&mut self, networks: Vec<Network>) {
        let before: Vec<_> = self.rows.iter().map(|row| row.key.clone()).collect();
        if !self.fixed {
            self.order.clear();
        }
        for network in &networks {
            if !self.order.contains(&network.key) {
                self.order.push(network.key.clone());
            }
        }
        self.rows = networks;
        let place = |row: &Network| self.order.iter().position(|key| *key == row.key);
        self.rows.sort_by_key(place);
        // They arrive a moment after the list opened.
        if before.is_empty()
            && !self.fixed
            && let Some(first) = self.rows.first()
        {
            self.select(Part::Row(first.key.clone()));
        }
        let after = self.rows.iter().map(|row| &row.key);
        // New rows at the end move nothing.
        if !before.iter().eq(after.take(before.len())) {
            self.moved = Some(Instant::now());
        }
    }
}

pub fn start(enabled: bool) -> Task<Message> {
    if !enabled {
        return Task::none();
    }
    Task::run(service::listen(), |update| {
        Message::Network(Event::Update(update))
    })
}

#[cfg(test)]
mod tests;
