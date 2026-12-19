// SPDX-License-Identifier: GPL-3.0-or-later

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
            self.x + (self.width - width).max(0) / 2,
            self.y + (self.height - height).max(0) / 2,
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

// One history per seat, oldest first. Only a focus request issued during a
// manage sequence can put a window in the history. Mapping order is unrelated.
pub struct Focus<T> {
    recent: Vec<T>,
    pending: Option<T>,
    layer: LayerFocus,
    restore: bool,
}

impl<T: PartialEq> Focus<T> {
    pub fn new(initial: Option<T>) -> Self {
        Self {
            recent: Vec::new(),
            pending: initial,
            layer: LayerFocus::None,
            restore: false,
        }
    }

    pub fn layer_changed(&mut self, next: LayerFocus) {
        self.layer = next;
        self.restore = next == LayerFocus::None;
        if !self.restore {
            // River may report a new window before the layer in the same batch.
            self.pending = None;
        }
    }

    pub fn select(&mut self, target: T, interaction: bool) {
        if self.layer == LayerFocus::None || (interaction && self.layer == LayerFocus::OnDemand) {
            self.pending = Some(target);
        }
    }

    pub fn closed(&mut self, target: &T) {
        if self.pending.as_ref() == Some(target) {
            self.pending = None;
        }
        if self.recent.last() == Some(target) && self.layer == LayerFocus::None {
            self.restore = true;
        }
        self.recent.retain(|window| window != target);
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

#[cfg(test)]
mod tests {
    use super::*;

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
        focus.closed(&2);
        assert_eq!(focus.take_request(), None);
        focus.closed(&1);
        assert_eq!(focus.take_request(), Some(&3));
        assert_eq!(focus.take_request(), None);
        focus.closed(&3);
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
        focus.closed(&2);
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
        focus.closed(&1);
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
        focus.closed(&2);
        assert_eq!(focus.take_request(), None);
        focus.select(3, false);
        assert_eq!(focus.take_request(), Some(&3));
        focus.closed(&3);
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
