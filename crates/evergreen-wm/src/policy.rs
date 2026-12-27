// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn center(self, width: i32, height: i32) -> (i32, i32) {
        // River already subtracted layer reservations in global logical coordinates.
        (
            self.x
                .saturating_add(self.width.saturating_sub(width).max(0) / 2),
            self.y
                .saturating_add(self.height.saturating_sub(height).max(0) / 2),
        )
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum LayerFocus {
    #[default]
    None,
    OnDemand,
    Exclusive,
}

pub const CLOSE_GRACE: Duration = Duration::from_secs(3);

// One user action (task Close or confirmed exit) may bring one prompt
// forward. Only live, visible parents are supplied to mapped().
struct CloseRequest<T> {
    parents: Vec<T>,
    until: Instant,
}

// One history per seat, oldest first. Only a focus request issued during a
// manage sequence can put a window in the history. Mapping order is unrelated.
pub struct Focus<T> {
    recent: Vec<T>,
    pending: Option<T>,
    layer: LayerFocus,
    restore: bool,
    closing: Option<CloseRequest<T>>,
}

impl<T: PartialEq> Focus<T> {
    pub fn new(initial: Option<T>) -> Self {
        Self {
            recent: Vec::new(),
            pending: initial,
            layer: LayerFocus::None,
            restore: false,
            closing: None,
        }
    }

    // River withdraws keyboard focus on lock. Reassert the surviving
    // target once on unlock, unless an active layer owns the keyboard.
    pub fn lock_changed(&mut self, locked: bool) {
        self.cancel_close_request();
        self.pending = None;
        self.restore = !locked && !self.layer_active();
    }

    pub fn layer_changed(&mut self, next: LayerFocus) {
        self.cancel_close_request();
        self.layer = next;
        self.restore = next == LayerFocus::None;
        if !self.restore {
            // River may report a new window before the layer in the same batch.
            self.pending = None;
        }
    }

    pub fn expect_close_prompt(&mut self, parents: Vec<T>, until: Instant) {
        self.closing = Some(CloseRequest { parents, until });
    }

    pub fn cancel_close_request(&mut self) {
        self.closing = None;
    }

    // Apply one focus decision after River has supplied the whole batch.
    // Mapping a new toplevel is independent of activating an existing one.
    pub fn mapped<'a>(&mut self, windows: impl IntoIterator<Item = (T, Option<&'a T>)>)
    where
        T: 'a,
    {
        if self.layer_active() || self.pending.is_some() {
            return;
        }
        for (target, parent) in windows {
            let prompt = self.closing.as_ref().is_some_and(|request| {
                Instant::now() < request.until
                    && parent.is_some_and(|p| request.parents.contains(p))
            });
            if prompt {
                self.pending = Some(target);
                break;
            }
            // Keep a pending focus restoration, unless the last window
            // closed and there is no longer a survivor to restore.
            if self.restore && !self.recent.is_empty() {
                continue;
            }
            // A dialog may follow its parent even if both arrived together.
            // An unrelated background dialog must not interrupt typing.
            let active = self.pending.as_ref().or_else(|| self.recent.last());
            if parent.is_none() || parent == active {
                self.pending = Some(target);
            }
        }
        if self.pending.is_some() {
            self.cancel_close_request();
        }
    }

    pub fn select(&mut self, target: T, interaction: bool) {
        if interaction {
            self.cancel_close_request();
        }
        if self.layer == LayerFocus::None || (interaction && self.layer == LayerFocus::OnDemand) {
            self.pending = Some(target);
        }
    }

    // An explicit task activation resumes its previously focused child.
    // Keep the selected owner directly behind it for focus return, even
    // when the user switched through an unrelated application in between.
    pub fn select_path(&mut self, mut path: Vec<T>)
    where
        T: Eq + std::hash::Hash,
    {
        if self.available()
            && let Some(target) = path.pop()
        {
            let owners: std::collections::HashSet<_> = path.iter().collect();
            self.recent.retain(|w| !owners.contains(w));
            self.recent.extend(path);
            self.select(target, true);
        }
    }

    // Both closing and minimizing remove a window from focus fallback.
    // Return true if the seat has no previous window to focus.
    pub fn remove(&mut self, target: &T) -> bool {
        if let Some(request) = &mut self.closing {
            request.parents.retain(|p| p != target);
            if request.parents.is_empty() {
                self.cancel_close_request();
            }
        }
        if self.pending.as_ref() == Some(target) {
            self.pending = None;
        }
        if self.recent.last() == Some(target) && self.layer == LayerFocus::None {
            self.restore = true;
        }
        self.recent.retain(|window| window != target);
        self.recent.is_empty() && self.pending.is_none()
    }

    // Exit can restore a minimized document behind a different active task.
    // If that task exits first, only the save dialog enters focus history.
    pub fn closed(&mut self, target: &T, visible_parent: Option<&T>)
    where
        T: Clone,
    {
        let focused = self.focused_window() == Some(target);
        if self.remove(target)
            && focused
            && let Some(parent) = visible_parent
        {
            self.select(parent.clone(), false);
        }
    }

    pub fn history(&self) -> &[T] {
        if self.available() { &self.recent } else { &[] }
    }

    // Replacing the manager also closes the panel's menu. Keep the same
    // return path as dismissing it, without making a live task actionable.
    pub fn checkpoint_history(&self) -> &[T] {
        if self.on_demand() {
            &self.recent
        } else {
            self.history()
        }
    }

    pub fn recover(&mut self, mut recent: Vec<T>) {
        self.cancel_close_request();
        if self.layer_active() {
            recent.clear();
        }
        self.pending = recent.pop();
        self.recent = recent;
        self.restore = false;
    }

    pub fn available(&self) -> bool {
        self.layer == LayerFocus::None && !self.restore && self.pending.is_none()
    }

    pub fn layer_active(&self) -> bool {
        self.layer != LayerFocus::None
    }

    pub fn on_demand(&self) -> bool {
        self.layer == LayerFocus::OnDemand && self.pending.is_none()
    }

    // Never fall through to a window under a layer, or to the next
    // survivor while the focus change is still pending in River.
    pub fn focused_window(&self) -> Option<&T> {
        if !self.available() {
            return None;
        }
        self.recent.last()
    }

    // A frame press and its release may share one manage sequence.
    // Match the window that will actually get focus in this transaction.
    pub fn selected_window(&self) -> Option<&T> {
        if self.layer_active() {
            return None;
        }
        self.pending.as_ref().or_else(|| self.focused_window())
    }

    pub fn take_request(&mut self) -> Option<&T> {
        let restore = std::mem::take(&mut self.restore);
        if let Some(next) = self.pending.take() {
            self.recent.retain(|window| *window != next);
            self.recent.push(next);
        } else if !restore {
            return None;
        }
        self.recent.last()
    }
}

#[derive(Default)]
pub struct ExitGuard {
    down: bool,
    armed_until: Option<Instant>,
}

#[derive(PartialEq, Debug)]
pub enum ExitPress {
    Repeated,
    Arm,
    Confirm,
}

impl ExitGuard {
    pub fn press(&mut self, now: Instant) -> ExitPress {
        if std::mem::replace(&mut self.down, true) {
            return ExitPress::Repeated;
        }
        if self.armed_until.take().is_some_and(|until| now < until) {
            ExitPress::Confirm
        } else {
            self.armed_until = Some(now + Duration::from_secs(3));
            ExitPress::Arm
        }
    }

    pub fn release(&mut self) {
        self.down = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resuming_a_nested_dialog_returns_through_its_owners_before_other_tasks() {
        let mut focus = Focus::new(None);
        focus.recover(vec![1, 2, 3, 4]);
        focus.take_request();
        focus.select_path(vec![1, 2, 3]);
        assert_eq!(focus.take_request(), Some(&3));
        assert_eq!(focus.history(), &[4, 1, 2, 3]);
        for (closed, next) in [(3, 2), (2, 1), (1, 4)] {
            focus.closed(&closed, None);
            assert_eq!(focus.take_request(), Some(&next));
        }
    }

    #[test]
    fn independent_windows_come_forward_and_close_in_focus_order() {
        let mut focus = Focus::new(Some(1));
        focus.take_request();
        focus.mapped([(2, None)]);
        assert_eq!(focus.take_request(), Some(&2));
        focus.mapped([(3, None), (4, None)]);
        assert_eq!(focus.take_request(), Some(&4));
        assert_eq!(focus.history(), &[1, 2, 4]);
        focus.closed(&4, None);
        assert_eq!(focus.take_request(), Some(&2));
        focus.closed(&2, None);
        assert_eq!(focus.take_request(), Some(&1));
    }

    #[test]
    fn dialogs_follow_the_active_parent_including_a_newly_mapped_parent() {
        let mut focus = Focus::new(Some(1));
        focus.take_request();
        focus.mapped([(2, None), (3, Some(&2)), (4, Some(&1))]);
        assert_eq!(focus.take_request(), Some(&3));
        focus.mapped([(5, Some(&1))]);
        assert_eq!(focus.take_request(), None);
        focus.mapped([(6, Some(&3))]);
        assert_eq!(focus.take_request(), Some(&6));
    }

    #[test]
    fn unlock_restores_once_without_leaking_focus_through_a_layer() {
        let mut focus = Focus::new(Some(1));
        focus.take_request();
        focus.select(2, true);
        focus.lock_changed(true);
        assert_eq!(focus.take_request(), None);
        focus.lock_changed(false);
        focus.mapped([(3, None)]);
        assert_eq!(focus.take_request(), Some(&1));
        assert_eq!(focus.take_request(), None);
        focus.lock_changed(true);
        focus.layer_changed(LayerFocus::Exclusive);
        focus.lock_changed(false);
        assert_eq!(focus.take_request(), None);
        focus.layer_changed(LayerFocus::None);
        assert_eq!(focus.take_request(), Some(&1));
        focus.lock_changed(true);
        focus.remove(&1);
        focus.lock_changed(false);
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn new_windows_respect_layers_restoration_and_explicit_selection() {
        let mut focus = Focus::new(Some(1));
        focus.take_request();
        focus.layer_changed(LayerFocus::OnDemand);
        focus.mapped([(2, None), (3, Some(&1))]);
        assert_eq!(focus.take_request(), None);
        focus.layer_changed(LayerFocus::None);
        focus.mapped([(4, None)]);
        assert_eq!(focus.take_request(), Some(&1));
        focus.select(2, true);
        focus.mapped([(5, None), (6, Some(&1))]);
        assert_eq!(focus.take_request(), Some(&2));
    }

    #[test]
    fn newcomer_in_the_same_batch_as_the_last_close_takes_focus() {
        let mut focus = Focus::new(None);
        focus.mapped([(1, None)]);
        assert_eq!(focus.take_request(), Some(&1));
        focus.closed(&1, None);
        focus.mapped([(2, None)]);
        assert_eq!(focus.take_request(), Some(&2));
        // With history left, the restore still wins over an unrelated newcomer.
        focus.select(3, true);
        focus.take_request();
        focus.closed(&3, None);
        focus.mapped([(4, None)]);
        assert_eq!(focus.take_request(), Some(&2));
    }

    #[test]
    fn only_the_first_prompt_from_a_close_target_can_interrupt() {
        let mut focus = Focus::new(Some(1));
        focus.take_request();
        focus.expect_close_prompt(vec![2, 3], Instant::now() + CLOSE_GRACE);
        focus.mapped([(4, Some(&5))]);
        assert_eq!(focus.take_request(), None);
        focus.mapped([(5, None), (6, Some(&2)), (8, None)]);
        assert_eq!(focus.take_request(), Some(&6));
        focus.mapped([(7, Some(&3))]);
        assert_eq!(focus.take_request(), None);
        focus.closed(&6, Some(&2));
        assert_eq!(focus.take_request(), Some(&1));
    }

    #[test]
    fn old_close_requests_cannot_override_a_new_focus_choice() {
        let mut focus = Focus::new(Some(1));
        focus.take_request();
        focus.expect_close_prompt(vec![2], Instant::now());
        focus.mapped([(3, Some(&2))]);
        assert_eq!(focus.take_request(), None);
        focus.expect_close_prompt(vec![2], Instant::now() + CLOSE_GRACE);
        focus.select(4, true);
        focus.mapped([(5, Some(&2))]);
        assert_eq!(focus.take_request(), Some(&4));
        focus.mapped([(6, Some(&2))]);
        assert_eq!(focus.take_request(), None);
        focus.expect_close_prompt(vec![2], Instant::now() + CLOSE_GRACE);
        focus.layer_changed(LayerFocus::OnDemand);
        focus.mapped([(7, Some(&2))]);
        assert_eq!(focus.take_request(), None);
        focus.layer_changed(LayerFocus::None);
        assert_eq!(focus.take_request(), Some(&4));
        focus.mapped([(8, Some(&2))]);
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn exclusive_menu_restores_original_window_once() {
        let mut focus = Focus::new(Some(3));
        assert_eq!(focus.take_request(), Some(&3));
        focus.layer_changed(LayerFocus::Exclusive);
        focus.select(4, false);
        focus.select(5, true);
        assert_eq!(focus.take_request(), None);
        focus.layer_changed(LayerFocus::None);
        assert_eq!(focus.take_request(), Some(&3));
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn closing_a_target_restores_by_focus_order_once() {
        let mut focus = Focus::new(None);
        for id in [1, 2, 3, 1] {
            focus.select(id, true);
            assert_eq!(focus.take_request(), Some(&id));
        }
        assert!(!focus.remove(&2));
        assert_eq!(focus.take_request(), None);
        assert!(!focus.remove(&1));
        assert_eq!(focus.take_request(), Some(&3));
        assert_eq!(focus.take_request(), None);
        assert!(focus.remove(&3));
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn closing_the_focused_window_prefers_history_then_the_visible_parent() {
        let mut focus = Focus::new(Some(1));
        focus.take_request();
        focus.closed(&2, Some(&3));
        assert_eq!(focus.take_request(), None);
        focus.select(4, true);
        focus.take_request();
        focus.closed(&4, Some(&3));
        assert_eq!(focus.take_request(), Some(&1));
        focus.closed(&1, Some(&3));
        assert_eq!(focus.take_request(), Some(&3));
        focus.closed(&3, None);
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn menu_skips_newcomers_and_closed_windows() {
        let mut focus = Focus::new(Some(1));
        assert_eq!(focus.take_request(), Some(&1));
        focus.select(2, false);
        assert_eq!(focus.take_request(), Some(&2));
        focus.select(3, false);
        focus.layer_changed(LayerFocus::Exclusive);
        focus.select(4, false);
        focus.remove(&2);
        assert_eq!(focus.take_request(), None);
        focus.layer_changed(LayerFocus::None);
        assert_eq!(focus.take_request(), Some(&1));
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn no_survivor_waits_for_a_fresh_selection() {
        let mut focus = Focus::new(Some(1));
        assert_eq!(focus.take_request(), Some(&1));
        focus.layer_changed(LayerFocus::Exclusive);
        focus.remove(&1);
        focus.select(2, false);
        focus.layer_changed(LayerFocus::None);
        assert_eq!(focus.take_request(), None);
        focus.select(2, true);
        assert_eq!(focus.take_request(), Some(&2));
    }

    #[test]
    fn closed_or_superseded_pending_requests_never_enter_history() {
        let mut focus = Focus::new(Some(1));
        focus.select(2, false);
        focus.remove(&2);
        assert_eq!(focus.take_request(), None);
        focus.select(3, false);
        assert_eq!(focus.take_request(), Some(&3));
        focus.remove(&3);
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn ordinary_click_can_leave_on_demand_surface() {
        let mut focus = Focus::new(Some(2));
        focus.layer_changed(LayerFocus::OnDemand);
        assert_eq!(focus.take_request(), None);
        focus.select(7, true);
        assert_eq!(focus.take_request(), Some(&7));
    }

    #[test]
    fn a_menu_preserves_only_the_return_path_for_recovery() {
        let mut focus = Focus::new(Some(1));
        focus.take_request();
        focus.select(2, true);
        focus.take_request();
        focus.layer_changed(LayerFocus::OnDemand);
        assert!(focus.history().is_empty());
        assert_eq!(focus.focused_window(), None);
        assert_eq!(focus.checkpoint_history(), &[1, 2]);
        focus.remove(&2);
        assert_eq!(focus.checkpoint_history(), &[1]);
        focus.layer_changed(LayerFocus::Exclusive);
        assert!(focus.checkpoint_history().is_empty());
    }

    #[test]
    fn replacement_restores_focus_after_dismissing_a_prompt() {
        let mut focus = Focus::new(Some("enumerated last"));
        focus.recover(vec!["editor", "prompt"]);
        assert_eq!(focus.take_request(), Some(&"prompt"));
        focus.remove(&"prompt");
        assert_eq!(focus.take_request(), Some(&"editor"));
        focus.layer_changed(LayerFocus::Exclusive);
        assert!(focus.history().is_empty());
        focus.recover(vec!["editor"]);
        assert_eq!(focus.take_request(), None);
        focus.layer_changed(LayerFocus::None);
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn close_requires_stable_application_focus() {
        let mut focus = Focus::new(Some(1));
        assert_eq!(focus.focused_window(), None);
        focus.take_request();
        assert_eq!(focus.focused_window(), Some(&1));
        for layer in [LayerFocus::OnDemand, LayerFocus::Exclusive] {
            focus.layer_changed(layer);
            assert_eq!(focus.focused_window(), None);
            focus.layer_changed(LayerFocus::None);
            assert_eq!(focus.focused_window(), None);
            focus.take_request();
        }
        focus.select(2, true);
        assert_eq!(focus.focused_window(), None);
        focus.take_request();
        assert_eq!(focus.focused_window(), Some(&2));
        focus.remove(&2);
        assert_eq!(focus.focused_window(), None);
        focus.take_request();
        assert_eq!(focus.focused_window(), Some(&1));
        focus.remove(&1);
        assert_eq!(focus.focused_window(), None);
    }

    #[test]
    fn exit_requires_two_distinct_presses_on_one_seat_before_expiry() {
        let mut first = ExitGuard::default();
        let mut second = ExitGuard::default();
        let now = Instant::now();
        assert_eq!(first.press(now), ExitPress::Arm);
        assert_eq!(first.press(now), ExitPress::Repeated);
        first.release();
        assert_eq!(second.press(now), ExitPress::Arm);
        let later = now + Duration::from_secs(3);
        assert_eq!(first.press(later), ExitPress::Arm);
        first.release();
        assert_eq!(first.press(later), ExitPress::Confirm);
        first.release();
        assert_eq!(first.press(later), ExitPress::Arm);
    }

    #[test]
    fn placement_uses_reported_area_only_once() {
        let area = Rect {
            x: -1024,
            y: 40,
            width: 1024,
            height: 532,
        };
        assert_eq!(area.center(800, 400), (-912, 106));
        assert_eq!(area.center(1200, 800), (-1024, 40));
    }
}
