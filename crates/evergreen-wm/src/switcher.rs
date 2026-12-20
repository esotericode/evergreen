// SPDX-License-Identifier: GPL-3.0-or-later
//! Alt+Tab runs on the manager thread even if the panel goes away.
use crate::{
    Client, Seat, State, Window,
    policy::Focus,
    protocol::{
        keys::{
            river_xkb_binding_v1::RiverXkbBindingV1 as Binding,
            river_xkb_bindings_seat_v1::{Event, RiverXkbBindingsSeatV1 as KeySeat},
            river_xkb_bindings_v1::RiverXkbBindingsV1 as Bindings,
        },
        wm::river_seat_v1::Modifiers,
    },
    stacking,
};
use evergreen_state::{MAX_WINDOWS, Switcher};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
use xkeysym::key;

pub struct Switch {
    seat: KeySeat,
    forward: Binding,
    reverse: Binding,
    enabled: bool,
    watching: bool,
    step: Option<bool>,
    released: bool,
    pub preview: Option<Switcher>,
}

impl Switch {
    pub fn new(keys: &Bindings, seat: &Seat, qh: &QueueHandle<State>) -> Option<Self> {
        // Older bindings report Tab release but cannot tell us when Alt comes up.
        (keys.version() >= 3).then(|| Self {
            seat: keys.get_seat(seat, qh, ()),
            forward: keys.get_xkb_binding(seat, key::Tab, Modifiers::Mod1, qh, ()),
            reverse: keys.get_xkb_binding(
                seat,
                key::Tab,
                Modifiers::Mod1 | Modifiers::Shift,
                qh,
                (),
            ),
            enabled: false,
            watching: false,
            step: None,
            released: false,
            preview: None,
        })
    }

    pub fn destroy(self) {
        self.forward.destroy();
        self.reverse.destroy();
        self.seat.destroy();
    }

    pub fn cancel(&mut self) {
        self.preview = None;
        self.step = None;
        self.released = false;
    }

    pub fn pressed(&mut self, key: &Binding) -> bool {
        if *key == self.forward || *key == self.reverse {
            self.step = Some(*key == self.reverse);
            true
        } else if self.preview.is_some() {
            // Never apply a concurrent close, exit or placement to a preview.
            self.cancel();
            true
        } else {
            false
        }
    }

    pub fn manage(
        &mut self,
        available: bool,
        interrupted: bool,
        clients: &mut [Client],
        focus: &mut Focus<Window>,
    ) {
        let enabled = available
            && !focus.layer_active()
            && clients.iter().filter(|c| !c.parked).count() <= MAX_WINDOWS;
        if self.enabled != enabled {
            for binding in [&self.forward, &self.reverse] {
                if enabled {
                    binding.enable();
                } else {
                    binding.disable();
                }
            }
            self.enabled = enabled;
        }
        if !enabled || interrupted || !focus.available() {
            self.cancel();
        } else if let Some(reverse) = self.step.take() {
            // The panel only receives placed windows. Never publish a
            // selection that its matching task snapshot cannot represent.
            if clients.iter().any(|c| !c.parked && c.frame.rect.is_none()) {
                self.cancel();
            } else if let Some(cycle) = &mut self.preview {
                cycle.selected = next(cycle.order.len(), Some(cycle.selected), reverse);
            } else {
                let order = stacking::switch_order(clients, focus);
                let active = focus.focused_window().map(|_| 0);
                if order.len() > usize::from(active.is_some()) {
                    let selected = next(order.len(), active, reverse);
                    self.preview = Some(Switcher { order, selected });
                    focus.cancel_close_request();
                }
            }
        }
        if std::mem::take(&mut self.released)
            && let Some(cycle) = self.preview.take()
        {
            stacking::activate_choice(clients, cycle.order[cycle.selected], focus);
        }
        if self.preview.is_some() {
            if !self.watching {
                self.seat.modifiers_watch(Modifiers::Mod1);
            }
            // A further Tab still triggers a binding. Escape (with or
            // without Shift) and other unbound keys cancel without leaking.
            self.seat.ensure_next_key_eaten();
            self.watching = true;
        } else if self.watching {
            self.seat.cancel_ensure_next_key_eaten();
            self.seat.modifiers_watch(Modifiers::empty());
            self.watching = false;
        }
    }
}

fn next(len: usize, current: Option<usize>, reverse: bool) -> usize {
    match (current, reverse) {
        (None, false) => 0,
        (None | Some(0), true) => len - 1,
        (Some(i), true) => i - 1,
        (Some(i), false) => (i + 1) % len,
    }
}

impl Dispatch<KeySeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &KeySeat,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(switch) = state
            .inputs
            .iter_mut()
            .filter_map(|input| input.shortcuts.switch.as_mut())
            .find(|s| s.seat == *seat)
        else {
            return;
        };
        if switch.preview.is_none() {
            return;
        }
        match event {
            Event::ModifiersUpdate {
                new: WEnum::Value(mods),
                ..
            } if !mods.contains(Modifiers::Mod1) => switch.released = true,
            Event::AteUnboundKey => switch.cancel(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_wraps_in_both_directions_and_starts_at_an_end_without_focus() {
        assert_eq!(next(3, Some(0), false), 1);
        assert_eq!(next(3, Some(0), true), 2);
        assert_eq!(next(3, Some(2), false), 0);
        assert_eq!(next(3, None, false), 0);
        assert_eq!(next(3, None, true), 2);
        assert_eq!(next(1, None, true), 0);
    }
}
