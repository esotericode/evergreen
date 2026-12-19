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

// Retain the actual proxy for focus return, even if a new client arrives under a menu.
pub struct Focus<T> {
    previous: Option<T>,
    layer: LayerFocus,
    dirty: bool,
}

impl<T: PartialEq> Focus<T> {
    pub fn new(initial: Option<T>) -> Self {
        Self {
            previous: initial,
            layer: LayerFocus::None,
            dirty: true,
        }
    }

    pub fn layer_changed(&mut self, next: LayerFocus) {
        self.layer = next;
        self.dirty = next == LayerFocus::None;
    }

    pub fn select(&mut self, target: T, interaction: bool) {
        if self.layer == LayerFocus::None || (interaction && self.layer == LayerFocus::OnDemand) {
            self.previous = Some(target);
            self.dirty = true;
        }
    }

    pub fn closed(&mut self, target: &T, fallback: Option<T>) {
        if self.previous.as_ref() == Some(target) {
            self.previous = fallback;
            self.dirty = self.layer == LayerFocus::None;
        }
    }

    pub fn take_request(&mut self) -> Option<&T> {
        if std::mem::take(&mut self.dirty) {
            self.previous.as_ref()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclusive_menu_restores_original_window_once() {
        let mut focus = Focus::new(Some(3));
        focus.layer_changed(LayerFocus::Exclusive);
        focus.select(4, false);
        focus.select(5, true);
        assert_eq!(focus.take_request(), None);
        focus.layer_changed(LayerFocus::None);
        assert_eq!(focus.take_request(), Some(&3));
        assert_eq!(focus.take_request(), None);
    }

    #[test]
    fn stale_target_is_forgotten() {
        let mut focus = Focus::new(Some(1));
        focus.layer_changed(LayerFocus::Exclusive);
        focus.closed(&1, Some(2));
        assert_eq!(focus.take_request(), None);
        focus.closed(&2, None);
        focus.layer_changed(LayerFocus::None);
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
