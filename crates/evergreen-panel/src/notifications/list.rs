// SPDX-License-Identifier: GPL-3.0-or-later
//! The list behind the bell. It holds whatever nobody acted on, newest first,
//! including cards that were still on screen when it opened.
use super::{Card, Reason, SETTLE, Stack, view};
use crate::Message;
use iced::{
    Task,
    keyboard::key::Named,
    widget::{Id, operation, scrollable},
};
use iced_exwlshell::reexport::LayerSize;
use std::{cmp::Reverse, time::Instant};

/// Rows for Page Up and Page Down.
const PAGE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body,
    Choice(usize),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Clear,
    Card(u32, Part),
    Quiet,
}

impl Focus {
    fn row(self) -> Self {
        match self {
            Self::Card(id, _) => Self::Card(id, Part::Body),
            other => other,
        }
    }
}

pub struct List {
    pub focus: Option<Focus>,
    pub offset: f32,
    /// A new one for each scroll, so that a late report cannot undo it.
    pub id: Id,
    height: u32,
    /// When an application last moved the rows.
    moved: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Stay,
    Close,
}

impl Stack {
    /// The cards have been seen then, and do not come back afterwards.
    pub fn open(&mut self, keyboard: bool) {
        self.hold = None;
        self.pointer = None;
        for card in &mut self.cards {
            card.shown = None;
            card.kept = true;
            card.unread = false;
        }
        let newest = self.listed().first().map(|card| card.id);
        let focus = newest.map_or(Focus::Quiet, |id| Focus::Card(id, Part::Body));
        self.list = Some(List {
            focus: keyboard.then_some(focus),
            offset: 0.,
            id: Id::unique(),
            height: view::list_height(&self.heights(), self.output),
            moved: None,
        });
    }

    pub fn leave(&mut self) {
        if self.list.take().is_some() {
            let passing: Vec<_> = self
                .cards
                .iter()
                .filter(|card| card.transient)
                .map(|card| card.id)
                .collect();
            for id in passing {
                self.close(id, Reason::Expired);
            }
        }
    }

    pub fn size(&self) -> LayerSize {
        let height = self.list.as_ref().map_or(0, |list| list.height);
        LayerSize::px(self.width + view::LIST_PADDING, height)
    }

    // An update can give a card on screen new content without moving it.
    pub(super) fn listed(&self) -> Vec<&Card> {
        let mut cards: Vec<_> = self.cards.iter().rev().collect();
        cards.sort_by_key(|card| Reverse(card.arrived));
        cards
    }

    pub(super) fn heights(&self) -> Vec<(u32, u32)> {
        let row = |card: &Card| (card.id, card.height(true));
        self.listed().into_iter().map(row).collect()
    }

    pub(super) fn settled(&self, now: Instant) -> bool {
        let moved = self.list.as_ref().and_then(|list| list.moved);
        moved.is_none_or(|since| since + SETTLE <= now)
    }

    /// The next Enter must not land on a different choice.
    pub(super) fn forget_choice(&mut self, changed: impl Fn(u32) -> bool) {
        if let Some(list) = &mut self.list
            && let Some(Focus::Card(id, Part::Choice(_))) = list.focus
            && changed(id)
        {
            list.focus = None;
        }
    }

    /// Applications can change the list while someone reads it. Keep the row
    /// at the top of the view where it is.
    pub(super) fn follow(&mut self, before: Vec<(u32, u32)>, now: Instant) {
        let after = self.heights();
        let Some(list) = self.list.as_mut().filter(|_| before != after) else {
            return;
        };
        list.moved = Some(now);
        if let Some(Focus::Card(id, _)) = list.focus
            && !after.iter().any(|row| row.0 == id)
        {
            list.focus = None;
        }
        if list.offset > 0. {
            let old = view::tops(&before);
            let new = view::tops(&after);
            let shift = old.iter().rev().find_map(|&(id, top)| {
                let kept = new.iter().find(|row| row.0 == id)?;
                (top as f32 <= list.offset).then_some(kept.1 as f32 - top as f32)
            });
            list.offset += shift.unwrap_or_default();
        }
    }

    pub fn scrolled(&mut self, id: &Id, y: f32) {
        if let Some(list) = self.list.as_mut().filter(|list| list.id == *id) {
            list.offset = y;
        }
    }

    /// Fit the surface to the rows. Returns its size if that changed.
    pub fn fit(&mut self, reveal: bool) -> (Option<LayerSize>, Task<Message>) {
        let rows = self.heights();
        let output = self.output;
        let Some(list) = &mut self.list else {
            return (None, Task::none());
        };
        let height = view::list_height(&rows, output);
        let resized = std::mem::replace(&mut list.height, height) != height;
        let room = (height - view::FRAME) as f32;
        let tops = view::tops(&rows);
        if reveal && let Some(Focus::Card(id, _)) = list.focus {
            let row = tops.iter().zip(&rows).find(|(top, _)| top.0 == id);
            if let Some((&(_, top), &(_, height))) = row {
                // The top wins if the row is taller than the view.
                let below = (top + height) as f32 - room;
                list.offset = list.offset.max(below).min(top as f32);
            }
        }
        let total = view::stacked(rows.iter().map(|row| row.1)) as f32;
        list.offset = list.offset.min(total - room).max(0.);
        list.id = Id::unique();
        let scroll = operation::scroll_to(
            list.id.clone(),
            scrollable::AbsoluteOffset {
                x: None,
                y: Some(list.offset),
            },
        );
        (resized.then(|| self.size()), scroll)
    }

    pub fn key(&mut self, key: Named) -> Action {
        use Named::*;
        let Some(focus) = self.list.as_ref().map(|list| list.focus) else {
            return Action::Close;
        };
        let cards = self.listed();
        let mut stops: Vec<_> = cards
            .iter()
            .map(|card| Focus::Card(card.id, Part::Body))
            .collect();
        if !stops.is_empty() {
            stops.insert(0, Focus::Clear);
        }
        stops.push(Focus::Quiet);
        let count = stops.len();
        let (first, last) = (usize::from(count > 1), count - 1);
        let at = focus.and_then(|focus| stops.iter().position(|stop| *stop == focus.row()));
        let next = match key {
            ArrowDown => at.map_or(first, |i| (i + 1) % count),
            ArrowUp => at.map_or(last, |i| (i + last) % count),
            PageDown => at.map_or(first, |i| (i + PAGE).min(last)),
            PageUp => at.map_or(first, |i| i.saturating_sub(PAGE).max(first)),
            Home => first,
            End => last,
            ArrowLeft | ArrowRight => {
                if let Some(Focus::Card(id, part)) = focus
                    && let Some(card) = cards.iter().find(|card| card.id == id)
                {
                    let part = card.beside(part, key == ArrowRight);
                    self.focus(Focus::Card(id, part));
                }
                return Action::Stay;
            }
            Delete => {
                if let Some(Focus::Card(id, _)) = focus {
                    self.remove(id, Part::Body);
                }
                return Action::Stay;
            }
            Enter | Space => return self.act(focus),
            _ => return Action::Stay,
        };
        self.focus(stops[next]);
        Action::Stay
    }

    fn focus(&mut self, focus: Focus) {
        if let Some(list) = &mut self.list {
            list.focus = Some(focus);
        }
    }

    fn act(&mut self, focus: Option<Focus>) -> Action {
        let done = match focus {
            None => false,
            Some(Focus::Clear) => self.clear(),
            Some(Focus::Quiet) => {
                self.quiet = !self.quiet;
                false
            }
            Some(Focus::Card(id, Part::Body)) => self.choose(id, "default"),
            Some(Focus::Card(id, Part::Choice(index))) => {
                let card = self.cards.iter().find(|card| card.id == id);
                let key = card.and_then(|card| card.choices.get(index));
                key.map(|(key, _)| key.clone())
                    .is_some_and(|key| self.choose(id, &key))
            }
            // The next Enter closes the next one, as Delete does.
            Some(Focus::Card(id, Part::Close)) => {
                self.remove(id, Part::Close);
                false
            }
        };
        if done { Action::Close } else { Action::Stay }
    }

    fn remove(&mut self, id: u32, part: Part) {
        let rows = self.heights();
        let Some(at) = rows.iter().position(|row| row.0 == id) else {
            return;
        };
        self.close(id, Reason::Dismissed);
        let next = rows.get(at + 1).or_else(|| rows[..at].last());
        self.focus(next.map_or(Focus::Quiet, |row| Focus::Card(row.0, part)));
    }

    pub(super) fn clear(&mut self) -> bool {
        for (id, _) in self.heights() {
            self.close(id, Reason::Dismissed);
        }
        true
    }
}

impl Card {
    fn beside(&self, part: Part, forward: bool) -> Part {
        let count = self.offered();
        let index = match part {
            Part::Body => 0,
            Part::Choice(index) => index + 1,
            Part::Close => count + 1,
        };
        let index = if forward {
            (index + 1).min(count + 1)
        } else {
            index.saturating_sub(1)
        };
        match index {
            0 => Part::Body,
            index if index > count => Part::Close,
            index => Part::Choice(index - 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Change, Command, Mode};
    use super::*;
    use iced::keyboard::key::Named::*;
    use std::time::Duration;
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    fn card(id: u32) -> Box<Card> {
        let mut card = Card::new(
            id,
            "Title".into(),
            "Text".into(),
            false,
            Some(Duration::from_secs(6)),
        );
        card.opens = true;
        Box::new(card)
    }

    fn list(count: u32, keyboard: bool) -> (Stack, UnboundedReceiver<Command>, Instant) {
        let (send, commands) = unbounded_channel();
        let now = Instant::now();
        let mut stack = Stack::default();
        stack.place(Mode::Open, 720, 1280);
        stack.update(Change::Connected(send), now);
        for id in 1..=count {
            stack.update(Change::Show(card(id)), now);
        }
        stack.open(keyboard);
        (stack, commands, now)
    }

    fn at(stack: &Stack) -> Option<Focus> {
        stack.list.as_ref().unwrap().focus
    }

    #[test]
    fn arrows_walk_the_rows_and_their_choices() {
        let (mut stack, mut commands, now) = list(3, true);
        let mut offer = card(3);
        offer.choices = vec![("a".into(), "Yes".into()), ("b".into(), "No".into())];
        stack.update(Change::Show(offer), now);
        assert_eq!(at(&stack), Some(Focus::Card(3, Part::Body)));
        for (key, expected) in [
            (ArrowDown, Focus::Card(2, Part::Body)),
            (ArrowUp, Focus::Card(3, Part::Body)),
            (ArrowLeft, Focus::Card(3, Part::Body)),
            (ArrowRight, Focus::Card(3, Part::Choice(0))),
            (ArrowRight, Focus::Card(3, Part::Choice(1))),
            (ArrowRight, Focus::Card(3, Part::Close)),
            (ArrowRight, Focus::Card(3, Part::Close)),
            (ArrowUp, Focus::Clear),
            (ArrowUp, Focus::Quiet),
            (ArrowRight, Focus::Quiet),
            (Home, Focus::Card(3, Part::Body)),
            (PageDown, Focus::Quiet),
            (PageUp, Focus::Card(3, Part::Body)),
            (End, Focus::Quiet),
        ] {
            assert_eq!(stack.key(key), Action::Stay);
            assert_eq!(at(&stack), Some(expected), "after {key:?}");
        }
        assert_eq!(stack.key(Space), Action::Stay);
        assert!(stack.quiet);
        for key in [Home, ArrowRight, ArrowRight] {
            stack.key(key);
        }
        assert_eq!(stack.key(Enter), Action::Close);
        assert!(matches!(commands.try_recv(), Ok(Command::Chosen(3, key, false)) if key == "b"));
        assert_eq!(stack.cards.len(), 2);
    }

    #[test]
    fn deleting_moves_on_but_a_withdrawn_message_takes_the_selection_with_it() {
        let (mut stack, _commands, now) = list(4, true);
        stack.key(ArrowDown);
        stack.key(Delete);
        assert_eq!(at(&stack), Some(Focus::Card(2, Part::Body)));
        stack.update(Change::Withdraw(2), now);
        assert_eq!(at(&stack), None);
        assert_eq!(stack.key(Enter), Action::Stay);
        stack.key(ArrowDown);
        for _ in 0..3 {
            stack.key(ArrowRight);
        }
        assert_eq!(at(&stack), Some(Focus::Card(4, Part::Close)));
        stack.key(Enter);
        assert_eq!(at(&stack), Some(Focus::Card(1, Part::Close)));
        stack.key(Enter);
        assert_eq!((at(&stack), stack.cards.len()), (Some(Focus::Quiet), 0));
        assert_eq!(stack.key(ArrowUp), Action::Stay);
        assert_eq!(at(&stack), Some(Focus::Quiet));

        // A choice can disappear or change its meaning under the selection.
        let (mut stack, _commands, now) = list(1, true);
        let mut offer = card(1);
        offer.choices = vec![("a".into(), "Yes".into())];
        stack.update(Change::Show(offer.clone()), now);
        stack.key(ArrowRight);
        stack.update(Change::Show(offer), now);
        assert_eq!(at(&stack), None);
        for change in [Change::Orphaned(vec![1]), Change::Unavailable] {
            stack.update(change, now);
            assert_eq!(stack.key(Enter), Action::Stay);
        }
    }

    #[test]
    fn a_click_waits_until_the_rows_have_settled() {
        let (mut stack, _commands, now) = list(2, false);
        assert_eq!(at(&stack), None);
        let later = |ms| now + Duration::from_millis(ms);
        assert!(stack.update(Change::Dismiss(1), later(0)));
        stack.update(Change::Show(card(3)), later(100));
        assert!(!stack.update(Change::Dismiss(3), later(500)));
        assert!(!stack.update(Change::Clear, later(500)));
        // The same rows again move nothing.
        stack.update(Change::Show(card(3)), later(550));
        assert!(stack.update(Change::Dismiss(3), later(600)));
        assert!(stack.update(Change::Clear, later(601)));
        assert!(stack.cards.is_empty());
    }

    #[test]
    fn the_surface_fits_its_rows_and_scrolling_follows_the_reader() {
        let (mut stack, _commands, now) = list(0, true);
        let empty = stack.size();
        stack.update(Change::Show(card(1)), now);
        let (grown, _) = stack.fit(false);
        assert_ne!(grown, Some(empty));
        assert_eq!(grown, Some(stack.size()));
        for id in 2..=12 {
            stack.update(Change::Show(card(id)), now);
        }
        let _ = stack.fit(false);
        // 720 pixels without the taskbar and a gap at either end.
        assert_eq!(stack.size(), LayerSize::px(384, 664));
        assert!(stack.fit(false).0.is_none());

        let offset = |stack: &Stack| stack.list.as_ref().unwrap().offset;
        stack.key(End);
        stack.key(ArrowUp);
        let _ = stack.fit(true);
        let end = offset(&stack);
        assert_eq!(end, (12 * 96 - 8 - (664 - view::FRAME)) as f32);
        let report = stack.list.as_ref().unwrap().id.clone();
        // Something new arrives above without moving what is being read.
        stack.update(Change::Show(card(13)), now);
        let _ = stack.fit(false);
        assert_eq!(offset(&stack), end + 96.);
        stack.scrolled(&report, 0.);
        assert_eq!(offset(&stack), end + 96., "a late report");
        stack.key(Home);
        let _ = stack.fit(true);
        assert_eq!(offset(&stack), 0.);
        // A small output still shows most of a card.
        stack.place(Mode::Open, 0, 1280);
        assert!(stack.fit(false).0.is_some());
    }
}
