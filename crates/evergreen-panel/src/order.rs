// SPDX-License-Identifier: GPL-3.0-or-later
//! Changes to the panel's own windows, one after the other.

use crate::Message;
use iced::{Task, window};
use std::mem::discriminant;

/// Iced runs the tasks of two updates side by side. Two sizes for the same
/// list could swap places on their way, and the older one would stay.
#[derive(Default)]
pub struct Order {
    busy: bool,
    waiting: Vec<(window::Id, Message)>,
}

impl Order {
    /// The change replaces an older one of its kind that is still waiting.
    pub fn send(&mut self, id: window::Id, change: Message) -> Task<Message> {
        let kind = discriminant(&change);
        self.waiting
            .retain(|(other, old)| *other != id || discriminant(old) != kind);
        self.waiting.push((id, change));
        self.next()
    }

    pub fn sent(&mut self) -> Task<Message> {
        self.busy = false;
        self.next()
    }

    fn next(&mut self) -> Task<Message> {
        // Both are in one task, so the second message follows the first.
        self.take().map_or_else(Task::none, |change| {
            Task::done(change).chain(Task::done(Message::Sent))
        })
    }

    fn take(&mut self) -> Option<Message> {
        if self.busy || self.waiting.is_empty() {
            return None;
        }
        self.busy = true;
        Some(self.waiting.remove(0).1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_exwlshell::reexport::{Anchor, LayerSize};

    #[test]
    fn the_last_size_stays() {
        let mut order = Order::default();
        let (list, cards) = (window::Id::unique(), window::Id::unique());
        let size = |id, height| Message::LayoutChange {
            id,
            anchor: Anchor::Bottom,
            size: LayerSize::px(336, height),
        };
        let height = |change: Option<Message>| match change {
            Some(Message::LayoutChange { size, .. }) => Some(size.to_set().1),
            _ => None,
        };
        order.waiting.push((list, size(list, 156)));
        assert_eq!(height(order.take()), Some(156));
        // These wait for the first one. Only the newest of each window counts.
        let _ = order.send(list, size(list, 174));
        let _ = order.send(cards, size(cards, 88));
        let _ = order.send(list, size(list, 242));
        assert!(order.take().is_none());
        order.busy = false;
        assert_eq!(height(order.take()), Some(88));
        order.busy = false;
        assert_eq!(height(order.take()), Some(242));
        order.busy = false;
        assert!(order.take().is_none());
        assert!(!order.busy);
    }
}
