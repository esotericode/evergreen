// SPDX-License-Identifier: GPL-3.0-or-later
//! The Bluetooth button beside the network button and the list of devices.
mod agent;
mod radio;
mod service;
mod state;
mod view;
use crate::Message;
pub use agent::Question;
use iced::{
    Task,
    keyboard::key::Named,
    widget::{Id, operation, scrollable},
    window,
};
use iced_exwlshell::reexport::LayerSize;
pub use service::{Command, Failure, Update};
use state::{Device, Radio, Snapshot};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;
use zbus::OwnedObjectPath;

/// Rows that have just moved do not take a click.
const SETTLE: Duration = Duration::from_millis(400);

#[derive(Clone, Debug)]
pub enum Event {
    Update(Update),
    Open,
    Press(window::Id, Part),
}

/// Everything in the list that can be pressed or selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Switch,
    Search,
    /// The whole row. Connects the device, and sets up a new one.
    Device(OwnedObjectPath),
    /// Disconnect, or stop connecting.
    Leave(OwnedObjectPath),
    /// Ask whether to forget it.
    Remove(OwnedObjectPath),
    Keep(OwnedObjectPath),
    Forget(OwnedObjectPath),
    /// Both sides show the same number.
    Agree(OwnedObjectPath),
}

impl Part {
    fn device(&self) -> Option<&OwnedObjectPath> {
        match self {
            Self::Switch | Self::Search => None,
            Self::Device(path)
            | Self::Leave(path)
            | Self::Remove(path)
            | Self::Keep(path)
            | Self::Forget(path)
            | Self::Agree(path) => Some(path),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Pairing,
    Connecting,
    Leaving,
    Forgetting,
}

/// What was asked for, until the service reports the result.
struct Doing {
    device: Device,
    step: Step,
    question: Option<Question>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Search {
    #[default]
    Idle,
    Running,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Idle,
    Connected,
    /// Something is under way.
    Busy,
    Asking,
    Forgetting,
}

struct List {
    /// Every device since the list opened. Each keeps its place.
    order: Vec<OwnedObjectPath>,
    search: Search,
    /// Asks whether to forget this one.
    forgetting: Option<OwnedObjectPath>,
    focus: Option<Part>,
    /// The last choice was made with the keyboard, so show the selection.
    keyboard: bool,
    offset: f32,
    id: Id,
    height: u32,
    tops: Vec<(view::Row, u32, u32)>,
    moved: Option<Instant>,
}

#[derive(Default)]
pub struct Bluetooth {
    snapshot: Snapshot,
    commands: Option<UnboundedSender<Command>>,
    list: Option<List>,
    doing: Vec<Doing>,
    power: Option<bool>,
    failure: Option<(Option<OwnedObjectPath>, Failure)>,
    /// The height of the output.
    output: u32,
}

impl Bluetooth {
    fn send(&self, command: Command) -> bool {
        self.commands
            .as_ref()
            .is_some_and(|sender| sender.send(command).is_ok())
    }

    /// Whether there is anything to control.
    pub fn present(&self) -> bool {
        self.snapshot.radio != Radio::Missing
    }

    fn on(&self) -> bool {
        self.power.unwrap_or(self.snapshot.radio == Radio::On)
    }

    pub fn open(&mut self, keyboard: bool, output: u32) {
        self.output = output;
        self.send(Command::Watch(true));
        let mut known: Vec<_> = self.snapshot.known.iter().collect();
        known.sort_by_key(|device| !device.connected);
        self.list = Some(List {
            order: known
                .into_iter()
                .map(|device| device.path.clone())
                .collect(),
            search: Search::Idle,
            forgetting: None,
            focus: None,
            keyboard,
            offset: 0.,
            id: Id::unique(),
            height: 0,
            tops: Vec::new(),
            moved: None,
        });
        self.look_around();
        self.arrange();
        let first = self.stops().into_iter().nth(1);
        let height = self.fitting();
        if let Some(list) = &mut self.list {
            list.height = height;
            list.moved = None;
            list.focus = first.filter(|_| keyboard);
        }
    }

    pub fn leave(&mut self) {
        if self.list.take().is_some() {
            self.send(Command::Watch(false));
            self.failure = None;
        }
    }

    pub fn size(&self) -> LayerSize {
        LayerSize::px(
            view::WIDTH,
            self.list.as_ref().map_or(0, |list| list.height),
        )
    }

    fn doing(&self, path: &OwnedObjectPath) -> Option<&Doing> {
        self.doing.iter().find(|doing| doing.device.path == *path)
    }

    fn look(&self, device: &Device) -> Look {
        let forgetting = self
            .list
            .as_ref()
            .is_some_and(|list| list.forgetting.as_ref() == Some(&device.path));
        match self.doing(&device.path) {
            Some(doing) if doing.question.is_some() => Look::Asking,
            Some(_) => Look::Busy,
            None if device.connected => Look::Connected,
            None if forgetting => Look::Forgetting,
            None => Look::Idle,
        }
    }

    /// The devices that were set up before and the new ones, each in place.
    fn devices(&self) -> (Vec<&Device>, Vec<&Device>) {
        let mut known: Vec<_> = self.snapshot.known.iter().collect();
        let mut nearby: Vec<_> = self.snapshot.nearby.iter().collect();
        // BlueZ may drop a new device before it reports the result.
        for doing in &self.doing {
            let path = &doing.device.path;
            if doing.step == Step::Pairing
                && !known
                    .iter()
                    .chain(&nearby)
                    .any(|device| device.path == *path)
            {
                nearby.push(&doing.device);
            }
        }
        if let Some(list) = &self.list {
            let place = |device: &&Device| list.order.iter().position(|path| *path == device.path);
            known.sort_by_key(place);
            nearby.sort_by_key(place);
        }
        (known, nearby)
    }

    /// Give new devices a place at the end, and look whether rows moved.
    fn arrange(&mut self) {
        let snapshot = &self.snapshot;
        if let Some(list) = &mut self.list {
            for device in snapshot.known.iter().chain(&snapshot.nearby) {
                if !list.order.contains(&device.path) {
                    list.order.push(device.path.clone());
                }
            }
        }
        let tops = self.tops();
        let parts = self.parts();
        if let Some(list) = &mut self.list {
            let old = std::mem::replace(&mut list.tops, tops);
            let moved = old.iter().any(|(row, top, height)| {
                let now = list.tops.iter().find(|(now, ..)| now == row);
                now.is_none_or(|(_, new, tall)| (new, tall) != (top, height))
            });
            if moved {
                list.moved = Some(Instant::now());
            }
            // The next Enter must not land on something else.
            list.focus.take_if(|part| !parts.contains(part));
        }
    }

    pub fn update(&mut self, update: Update) {
        match update {
            Update::Ready(sender) => self.commands = Some(sender),
            Update::Snapshot(snapshot) => {
                if self.power == Some(snapshot.radio == Radio::On) {
                    self.power = None;
                }
                // Without an adapter nothing can still be on its way.
                if snapshot.radio == Radio::Missing {
                    self.doing.clear();
                }
                let on = snapshot.radio == Radio::On;
                if let Some(list) = &mut self.list {
                    match (snapshot.searching, list.search) {
                        (true, _) => list.search = Search::Running,
                        (false, Search::Running) => list.search = Search::Over,
                        _ => {}
                    }
                    if !on {
                        list.search = Search::Idle;
                    }
                }
                self.snapshot = snapshot;
                self.paired();
                self.look_around();
            }
            Update::Question(path, question) => {
                if let Some(doing) = self
                    .doing
                    .iter_mut()
                    .find(|doing| doing.device.path == path)
                {
                    let new = doing.question.is_none();
                    let part = match question {
                        Question::Same(_) => Part::Agree(path),
                        Question::Type { .. } => Part::Leave(path),
                    };
                    doing.question = Some(question);
                    if let Some(list) = self.list.as_mut().filter(|_| new) {
                        list.select(part);
                    }
                }
            }
            Update::Done(path, result) => {
                self.doing.retain(|doing| doing.device.path != path);
                self.failure
                    .take_if(|(failed, _)| failed.as_ref() == Some(&path));
                if let Err(failure) = result
                    && failure != Failure::Cancelled
                {
                    self.failure = Some((Some(path), failure));
                }
            }
            Update::Stuck => {
                self.power = None;
                self.failure = Some((None, Failure::Other));
            }
        }
        self.arrange();
    }

    /// Once a device is paired, only the connection is left. That can take
    /// seconds, and Escape must not undo the pairing in the meantime.
    fn paired(&mut self) {
        for doing in &mut self.doing {
            let path = &doing.device.path;
            let mut known = self.snapshot.known.iter();
            if doing.step != Step::Pairing || !known.any(|device| device.path == *path) {
                continue;
            }
            doing.step = Step::Connecting;
            doing.question = None;
            if let Some(list) = &mut self.list
                && list.focus.as_ref().and_then(Part::device) == Some(path)
            {
                // Nor may an Enter that ends the code.
                list.focus = Some(Part::Device(path.clone()));
            }
        }
    }

    /// Start the first search by itself if there is nothing else to show.
    fn look_around(&mut self) {
        let idle = |list: &List| list.search == Search::Idle;
        let nothing = self.snapshot.known.is_empty() && self.snapshot.radio == Radio::On;
        if nothing && self.list.as_ref().is_some_and(idle) {
            self.search();
        }
    }

    fn search(&mut self) {
        if let Some(list) = &mut self.list {
            list.search = Search::Running;
            self.send(Command::Search);
        }
    }

    /// Top to bottom, as Tab walks through it.
    fn parts(&self) -> Vec<Part> {
        let mut parts = Vec::new();
        if matches!(self.snapshot.radio, Radio::On | Radio::Off) {
            parts.push(Part::Switch);
        }
        if !self.on() {
            return parts;
        }
        let (known, nearby) = self.devices();
        let new = known.len();
        for (i, device) in known.into_iter().chain(nearby).enumerate() {
            if i == new {
                parts.push(Part::Search);
            }
            let path = || device.path.clone();
            // The row stays selected while it has nothing to press.
            parts.push(Part::Device(path()));
            match self.look(device) {
                Look::Idle if i < new => parts.push(Part::Remove(path())),
                Look::Idle => {}
                Look::Connected | Look::Busy => parts.push(Part::Leave(path())),
                Look::Forgetting => parts.extend([Part::Keep(path()), Part::Forget(path())]),
                Look::Asking => {
                    parts.push(Part::Leave(path()));
                    let question = self
                        .doing(&device.path)
                        .and_then(|doing| doing.question.as_ref());
                    if matches!(question, Some(Question::Same(_))) {
                        parts.push(Part::Agree(path()));
                    }
                }
            }
        }
        if !parts.contains(&Part::Search) {
            parts.push(Part::Search);
        }
        parts
    }

    fn usable(&self, part: &Part) -> bool {
        match part {
            Part::Search => self
                .list
                .as_ref()
                .is_some_and(|list| list.search != Search::Running),
            Part::Device(path) => {
                self.doing(path).is_none()
                    && self
                        .device(path)
                        .is_some_and(|device| self.look(device) == Look::Idle)
            }
            Part::Leave(path) => self
                .doing(path)
                .is_none_or(|doing| matches!(doing.step, Step::Pairing | Step::Connecting)),
            _ => true,
        }
    }

    fn device(&self, path: &OwnedObjectPath) -> Option<&Device> {
        let (known, nearby) = self.devices();
        known
            .into_iter()
            .chain(nearby)
            .find(|device| device.path == *path)
    }

    /// The arrows stop once in each row, even if it has nothing to press now.
    /// Tab goes through it.
    fn stops(&self) -> Vec<Part> {
        let mut stops: Vec<Part> = Vec::new();
        for part in self.parts() {
            match stops.last_mut() {
                Some(last) if last.device().is_some() && last.device() == part.device() => {
                    if !self.usable(last) {
                        *last = part;
                    }
                }
                _ => stops.push(part),
            }
        }
        stops
    }

    pub fn scrolled(&mut self, id: &Id, y: f32) {
        if let Some(list) = self.list.as_mut().filter(|list| list.id == *id) {
            list.offset = y;
        }
    }

    pub fn press(&mut self, part: Part, now: Instant) {
        let Some(list) = &mut self.list else {
            return;
        };
        list.keyboard = false;
        list.focus = None;
        if part != Part::Switch && list.moved.is_some_and(|at| now < at + SETTLE) {
            return;
        }
        self.act(part);
    }

    fn act(&mut self, part: Part) {
        if !self.parts().contains(&part) || !self.usable(&part) {
            return;
        }
        let known = |path: &OwnedObjectPath| {
            self.snapshot
                .known
                .iter()
                .any(|device| device.path == *path)
        };
        match part {
            Part::Switch => {
                let on = !self.on();
                if self.send(Command::Power(on)) {
                    self.power = Some(on);
                    self.failure = None;
                }
            }
            Part::Search => self.search(),
            Part::Device(path) if known(&path) => {
                self.start(path.clone(), Step::Connecting, Command::Connect(path));
            }
            Part::Device(path) => self.start(path.clone(), Step::Pairing, Command::Pair(path)),
            Part::Leave(path) => {
                if self.doing(&path).is_some() {
                    // The result follows when the attempt has ended.
                    self.send(Command::Cancel(path));
                } else {
                    self.start(path.clone(), Step::Leaving, Command::Disconnect(path));
                }
            }
            Part::Remove(path) => {
                if let Some(list) = &mut self.list {
                    list.forgetting = Some(path.clone());
                    list.select(Part::Keep(path));
                }
            }
            Part::Keep(path) => {
                if let Some(list) = &mut self.list {
                    list.forgetting = None;
                    list.select(Part::Device(path));
                }
            }
            Part::Forget(path) => {
                if let Some(list) = &mut self.list {
                    list.forgetting = None;
                }
                self.start(path.clone(), Step::Forgetting, Command::Forget(path));
            }
            Part::Agree(path) => {
                self.send(Command::Agree(path.clone()));
                for doing in &mut self.doing {
                    if doing.device.path == path {
                        doing.question = None;
                    }
                }
                if let Some(list) = &mut self.list {
                    list.select(Part::Device(path));
                }
            }
        }
        self.arrange();
    }

    fn start(&mut self, path: OwnedObjectPath, step: Step, command: Command) {
        let Some(device) = self.device(&path).cloned() else {
            return;
        };
        self.failure = None;
        if !self.send(command) {
            self.failure = Some((Some(path), Failure::Other));
            return;
        }
        self.doing.push(Doing {
            device,
            step,
            question: None,
        });
        if let Some(list) = &mut self.list {
            // A second Enter must not cancel it again.
            list.select(Part::Device(path));
        }
    }

    pub fn key(&mut self, key: Named, now: Instant) {
        use Named::*;
        let stops = self.stops();
        let Some(list) = &mut self.list else {
            return;
        };
        list.keyboard = true;
        let focus = list.focus.clone();
        match key {
            Enter | Space => {
                // A second Enter for the row above must not agree to a number
                // that nobody has compared yet.
                let early = list.moved.is_some_and(|at| now < at + SETTLE);
                if let Some(part) = focus
                    && !(early && matches!(part, Part::Agree(_)))
                {
                    self.act(part);
                }
                return;
            }
            Delete => {
                if let Some(Part::Device(path)) = focus {
                    self.act(Part::Remove(path));
                }
                return;
            }
            _ => {}
        }
        let Some(last) = stops.len().checked_sub(1) else {
            return;
        };
        let at = focus.and_then(|focus| {
            stops.iter().position(|stop| match focus.device() {
                Some(path) => stop.device() == Some(path),
                None => *stop == focus,
            })
        });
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
    }

    pub fn tab(&mut self, back: bool) {
        let parts = self.parts();
        let count = parts.len();
        let focus = self.list.as_ref().and_then(|list| list.focus.as_ref());
        let at = focus.and_then(|focus| parts.iter().position(|part| part == focus));
        let step = |i: usize| (i + if back { count - 1 } else { 1 }) % count;
        let first = if back { 0 } else { count.wrapping_sub(1) };
        let mut next = at.unwrap_or(first);
        for _ in 0..count {
            next = step(next);
            if self.usable(&parts[next]) {
                if let Some(list) = &mut self.list {
                    list.focus = Some(parts[next].clone());
                    list.keyboard = true;
                }
                return;
            }
        }
    }

    /// Escape answers a question with no first. Returns whether the list may
    /// close.
    pub fn escape(&mut self) -> bool {
        let forgetting = self.list.as_ref().and_then(|list| list.forgetting.clone());
        let asking = self.doing.iter().find(|doing| doing.question.is_some());
        let part = match (forgetting, asking) {
            (Some(path), _) => Part::Keep(path),
            (None, Some(doing)) => Part::Leave(doing.device.path.clone()),
            (None, None) => return true,
        };
        self.act(part);
        false
    }

    /// Fit the surface to the rows. Returns its size if that changed.
    pub fn fit(&mut self, id: window::Id) -> (Option<LayerSize>, Task<Message>) {
        let height = self.fitting();
        let room = self.room();
        let Some(list) = &mut self.list else {
            return (None, Task::none());
        };
        let resized = std::mem::replace(&mut list.height, height) != height;
        let total = list.tops.last().map_or(0, |(_, top, height)| top + height);
        let before = list.offset;
        let wanted = list.focus.as_ref().map(|part| match part.device() {
            Some(path) => view::Row::Device(path.clone()),
            None => view::Row::Search,
        });
        if list.focus != Some(Part::Switch)
            && let Some((_, top, height)) = list
                .tops
                .iter()
                .find(|(row, ..)| Some(row) == wanted.as_ref())
        {
            let below = (top + height) as f32 - room as f32;
            list.offset = list.offset.max(below).min(*top as f32);
        }
        list.offset = list.offset.min(total.saturating_sub(room) as f32).max(0.);
        let task = if list.offset != before || resized {
            list.id = Id::unique();
            let offset = scrollable::AbsoluteOffset {
                x: None,
                y: Some(list.offset),
            };
            operation::scroll_to(list.id.clone(), offset)
                .chain(Task::done(Message::RedrawWindow(id)))
        } else {
            Task::none()
        };
        (resized.then(|| self.size()), task)
    }
}

impl List {
    /// A ring only appears for someone who uses the keyboard.
    fn select(&mut self, part: Part) {
        self.focus = self.keyboard.then_some(part);
    }
}

pub fn start(enabled: bool) -> Task<Message> {
    if !enabled {
        return Task::none();
    }
    Task::run(service::listen(), |update| {
        Message::Bluetooth(Event::Update(update))
    })
}

#[cfg(test)]
mod tests;
