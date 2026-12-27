// SPDX-License-Identifier: GPL-3.0-or-later
//! One interactive operation per seat. All River requests that change
//! window management state are issued during manage_start.
use crate::{
    Client, Manager, Screen, Seat, State, Window,
    geometry::{Target, target},
    policy::Rect,
    protocol::{
        keys::{
            river_xkb_binding_v1::RiverXkbBindingV1 as Key,
            river_xkb_bindings_v1::RiverXkbBindingsV1 as Keys,
        },
        wm::{
            river_pointer_binding_v1::{Event, RiverPointerBindingV1 as Button},
            river_seat_v1::Modifiers,
            river_window_v1::Edges,
        },
    },
};
use evergreen_state::layout::Placement;
use wayland_client::{Connection, Dispatch, QueueHandle};

pub enum Action {
    Move,
    Resize(Edges),
    Corner,
}

#[derive(PartialEq)]
enum Phase {
    Active,
    Release,
    Cancel,
}

struct Drag {
    window: Window,
    start: Rect,
    before_pull: Option<(Placement, Rect)>,
    area: Rect,
    bounds: Rect,
    edges: Edges,
    delta: (i32, i32),
    last: Rect,
    preview: Option<Target>,
    phase: Phase,
}

// Enter on pointer contact. Allow three logical pixels of jitter after
// contact so releasing a touchpad button doesn't lose the chosen edge.
fn edge(work: Rect, (x, y): (i32, i32), previous: Option<Placement>) -> Option<Placement> {
    let x = x.saturating_sub(work.x);
    let y = y.saturating_sub(work.y);
    if !(0..work.width).contains(&x) || !(0..work.height).contains(&y) {
        return None;
    }
    let edges = [
        (y, Placement::Maximized),
        (x, Placement::Left),
        (work.width - 1 - x, Placement::Right),
    ];
    // Follow the current edge through a corner. On a direct corner
    // hit the top comes first.
    if edges
        .iter()
        .any(|&(distance, kind)| distance < 4 && previous == Some(kind))
    {
        return previous;
    }
    edges
        .into_iter()
        .find_map(|(distance, kind)| (distance == 0).then_some(kind))
}

impl Drag {
    fn moved(&self) -> bool {
        self.delta.0.unsigned_abs().max(self.delta.1.unsigned_abs()) >= 4
    }

    fn preview_at(
        &self,
        client: &Client,
        screens: &[Screen],
        position: (i32, i32),
        work: Rect,
    ) -> Option<Target> {
        let previous = self.preview.map(|p| p.kind);
        let kind = edge(work, position, previous)?;
        // Only snap where there is no further display under this part
        // of the edge. Allow transit along a partially shared boundary.
        let beyond = match kind {
            Placement::Left => (work.x.saturating_sub(1), position.1),
            Placement::Right => (work.x.saturating_add(work.width), position.1),
            Placement::Maximized => (position.0, work.y.saturating_sub(1)),
            Placement::Normal => return None,
        };
        if screens.iter().any(|s| s.contains(beyond)) {
            return None;
        }
        target(work, client.chrome.is_some(), kind, client.frame.limits)
    }

    fn apply(&mut self, client: &mut Client, work: Option<Rect>) {
        let frame = &mut client.frame;
        if self.phase == Phase::Release
            && let Some(target) = self.preview
        {
            // A move across the desktop must not replace the restore
            // point with the final pointer position at the screen edge.
            let normal = self.before_pull.map_or(self.start, |(_, normal)| normal);
            let content = frame.apply_target(target, normal);
            client.offer_placement(content);
            return;
        }
        if let Some((kind, normal)) = self.before_pull {
            if self.phase == Phase::Cancel {
                // Restore both the starting placement and the pre-drag restore
                // point, even if the client has already committed a new size.
                if !frame.placed() {
                    frame.restore(normal, normal);
                    frame.request = Some(kind);
                    if let Some(work) = work
                        && let Some(target) = frame.configure(work, client.chrome.is_some())
                    {
                        client.offer_placement(target);
                    }
                }
                return;
            }
            if frame.placed() {
                if !self.moved() {
                    return;
                }
                let target = self
                    .start
                    .dragged(self.edges, self.delta, frame.limits, self.bounds);
                self.last = target;
                let earlier = Rect {
                    x: target.x,
                    y: target.y,
                    width: normal.width.min(target.width),
                    height: normal.height.min(target.height),
                };
                frame.restore(target, earlier);
                frame.moved((target.x, target.y), Edges::empty());
                client.offer_placement(target);
                return;
            }
        }
        let target = if self.phase == Phase::Cancel {
            self.start
        } else {
            self.start
                .dragged(self.edges, self.delta, frame.limits, self.bounds)
        };
        if target == self.last {
            return;
        }
        self.last = target;
        frame.moved((target.x, target.y), self.edges);
        if self.edges.is_empty() {
            // A late size response must not undo a subsequent move.
            frame.proposal = frame
                .proposal
                .and_then(|(_, edges)| edges.is_empty().then_some((target, edges)));
            if let Some(current) = &mut frame.rect {
                current.x = target.x;
                current.y = target.y;
            }
        } else {
            frame.proposal = Some((target, self.edges));
            client
                .window
                .propose_dimensions(target.width, target.height);
        }
    }
}

pub struct Pointer {
    move_button: Button,
    resize_button: Button,
    cancel_keys: [Key; 2],
    enabled: bool,
    pub hovered: Option<Window>,
    pub position: Option<(i32, i32)>,
    pending: Option<(Window, Action)>,
    drag: Option<Drag>,
}

impl Pointer {
    pub fn new(seat: &Seat, keys: &Keys, qh: &QueueHandle<State>) -> Self {
        // Linux BTN_LEFT and BTN_RIGHT. Ordinary clicks still reach clients.
        Self {
            move_button: seat.get_pointer_binding(0x110, Modifiers::Mod4, qh, ()),
            resize_button: seat.get_pointer_binding(0x111, Modifiers::Mod4, qh, ()),
            // Accept Escape both before and after the user releases Super.
            cancel_keys: [Modifiers::empty(), Modifiers::Mod4]
                .map(|mods| keys.get_xkb_binding(seat, xkeysym::key::Escape, mods, qh, ())),
            enabled: false,
            hovered: None,
            position: None,
            pending: None,
            drag: None,
        }
    }

    pub fn destroy(self) {
        self.move_button.destroy();
        self.resize_button.destroy();
        for key in self.cancel_keys {
            key.destroy();
        }
    }

    pub fn operation_edges(&self) -> Option<Edges> {
        self.drag.as_ref().map(|drag| drag.edges)
    }

    pub fn preview(&self) -> Option<Rect> {
        self.drag.as_ref()?.preview.map(|p| p.outer)
    }

    pub fn dragging(&self, window: &Window) -> bool {
        self.drag.as_ref().is_some_and(|d| &d.window == window)
    }

    pub fn moving(&self, window: &Window) -> bool {
        self.drag
            .as_ref()
            .is_some_and(|d| &d.window == window && d.edges.is_empty())
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.drag.is_some()
    }

    pub fn request(&mut self, window: Window, action: Action) {
        if self.drag.is_none() && self.pending.is_none() {
            self.pending = Some((window, action));
        }
    }

    pub fn delta(&mut self, dx: i32, dy: i32) {
        if let Some(drag) = &mut self.drag
            && drag.phase == Phase::Active
        {
            drag.delta = (dx, dy);
        }
    }

    pub fn release(&mut self) {
        if let Some(drag) = &mut self.drag
            && drag.phase == Phase::Active
        {
            drag.phase = Phase::Release;
        }
    }

    pub fn cancel_pressed(&mut self, binding: &Key) -> bool {
        if !self.cancel_keys.contains(binding) {
            return false;
        }
        if let Some(drag) = &mut self.drag {
            drag.phase = Phase::Cancel;
        }
        true
    }

    fn enable(&mut self, enabled: bool) {
        if enabled != self.enabled {
            for button in [&self.move_button, &self.resize_button] {
                if enabled {
                    button.enable();
                } else {
                    button.disable();
                }
            }
            self.enabled = enabled;
        }
    }
}

impl Dispatch<Button, ()> for State {
    fn event(
        state: &mut Self,
        button: &Button,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.locked || !matches!(event, Event::Pressed) {
            return;
        }
        for input in &mut state.inputs {
            let pointer = &mut input.pointer;
            let action = if pointer.move_button == *button {
                Action::Move
            } else if pointer.resize_button == *button {
                Action::Corner
            } else {
                continue;
            };
            input.shortcuts.cancel_tap();
            if let Some(window) = pointer.hovered.clone()
                && pointer.enabled
                && pointer.drag.is_none()
                && state
                    .clients
                    .iter()
                    .any(|c| c.visible() && c.fullscreen.is_none() && c.window == window)
            {
                input.focus.select(window.clone(), true);
                pointer.request(window, action);
            }
            break;
        }
    }
}

impl State {
    pub fn request_drag(&mut self, seat: Seat, window: &Window, action: Action) {
        if let Some(input) = self.inputs.iter_mut().find(|input| input.seat == seat) {
            input.pointer.request(window.clone(), action);
        }
    }

    pub fn manage_pointer(&mut self, manager: &Manager) {
        // Leave shared edges open for transit. Resize stays on the source.
        let span = Screen::span(&self.screens);
        let preview = self.inputs.len() == 1 && self.preview.is_some();
        for index in 0..self.inputs.len() {
            let input = &self.inputs[index];
            let pending = input.pointer.pending.as_ref().map(|(w, _)| w);
            let busy = pending.is_some_and(|window| {
                self.inputs
                    .iter()
                    .any(|other| other.pointer.dragging(window))
            });
            let input = &mut self.inputs[index];
            let pointer = &mut input.pointer;
            let focus = input.focus.focused_window();
            pointer
                .enable(!self.locked && pointer.hovered.is_some() && !input.focus.layer_active());
            if let Some(mut drag) = pointer.drag.take() {
                if let Some(client) = self.clients.iter_mut().find(|c| c.window == drag.window) {
                    let work = client.screen(&self.screens).and_then(|s| s.area);
                    let area = work.map(|a| client.content_area(a));
                    let bounds = if drag.edges.is_empty() {
                        span.map(|a| client.content_area(a))
                    } else {
                        area
                    };
                    if let Some(current) = area
                        && current != drag.area
                    {
                        // A display move can cancel an in-flight drag. Roll
                        // back in the same coordinate space as the client.
                        let from = (drag.area.x, drag.area.y);
                        let to = (current.x, current.y);
                        drag.start.translate(from, to);
                        if let Some((_, normal)) = &mut drag.before_pull {
                            normal.translate(from, to);
                        }
                    }
                    if self.locked
                        || area != Some(drag.area)
                        || bounds != Some(drag.bounds)
                        || focus != Some(&drag.window)
                    {
                        drag.phase = Phase::Cancel;
                    }
                    if drag.moved() || drag.phase == Phase::Cancel {
                        input.frame_input.forget_title_press();
                    }
                    let destination = pointer.position.and_then(|pos| {
                        let screen = self
                            .screens
                            .iter()
                            .find(|s| s.area.is_some() && s.contains(pos))?;
                        Some((pos, screen))
                    });
                    if drag.edges.is_empty() && drag.moved() && drag.phase != Phase::Cancel {
                        drag.preview = destination.filter(|_| preview).and_then(|(pos, screen)| {
                            drag.preview_at(client, &self.screens, pos, screen.area?)
                        });
                    } else {
                        drag.preview = None;
                    }
                    drag.apply(client, work);
                    if drag.phase == Phase::Release
                        && drag.edges.is_empty()
                        && drag.delta != (0, 0)
                        && (drag.preview.is_some() || !client.frame.placed())
                        && let Some((_, destination)) = destination
                    {
                        let crossing = client
                            .screen(&self.screens)
                            .is_some_and(|s| s.output != destination.output);
                        if drag.preview.is_none() {
                            client.dropped_on(destination);
                        }
                        if crossing {
                            let handle = client.handle;
                            crate::outputs::move_family(
                                &mut self.clients,
                                handle,
                                destination,
                                crate::outputs::Transfer::Drag,
                            );
                            // Refresh size hints and linked placements on the new output.
                            manager.manage_dirty();
                        }
                    }
                } else {
                    drag.phase = Phase::Cancel;
                }
                if drag.phase == Phase::Active {
                    pointer.drag = Some(drag);
                } else {
                    input.seat.op_end();
                    input.frame_input.update_cursor(None);
                    for key in &pointer.cancel_keys {
                        key.disable();
                    }
                    if let Some(trace) = &self.trace {
                        let result = if drag.phase == Phase::Cancel {
                            "cancel"
                        } else {
                            "commit"
                        };
                        let _ = trace.try_send(format!("drag {result}"));
                    }
                }
            }

            let Some((window, action)) = pointer.pending.take() else {
                continue;
            };
            if busy || self.locked || focus != Some(&window) {
                continue;
            }
            let Some(client) = self
                .clients
                .iter()
                .find(|c| c.visible() && c.window == window)
            else {
                continue;
            };
            let work = client.screen(&self.screens).and_then(|s| s.area);
            let (Some(start), Some(area)) =
                (client.frame.rect, work.map(|a| client.content_area(a)))
            else {
                continue;
            };
            let edges = match action {
                Action::Move => Edges::empty(),
                Action::Resize(edges) => edges,
                Action::Corner => start.corner(pointer.position.unwrap_or((i32::MAX, i32::MAX))),
            };
            let (start, before_pull) = if client.frame.placed() {
                if !edges.is_empty() {
                    continue;
                }
                let normal = client.frame.restore_target(area);
                let grip = pointer
                    .position
                    .unwrap_or((start.x.saturating_add(start.width / 2), start.y));
                (
                    normal.under_pointer(start, grip),
                    client.frame.normal().map(|r| (client.frame.placement(), r)),
                )
            } else {
                (start, None)
            };
            input.frame_input.update_cursor(Some(edges));
            input.seat.op_start_pointer();
            for key in &pointer.cancel_keys {
                key.enable();
            }
            pointer.drag = Some(Drag {
                window,
                start,
                before_pull,
                area,
                bounds: if edges.is_empty() {
                    span.map(|a| client.content_area(a)).unwrap_or(area)
                } else {
                    area
                },
                edges,
                delta: (0, 0),
                last: start,
                preview: None,
                phase: Phase::Active,
            });
            if let Some(trace) = &self.trace {
                let kind = if edges.is_empty() { "move" } else { "resize" };
                let _ = trace.try_send(format!("drag begin {kind}"));
            }
        }

        // Reconcile even if a seat disappeared before it could release.
        for client in &mut self.clients {
            let resizing = self.inputs.iter().any(|i| {
                i.pointer
                    .drag
                    .as_ref()
                    .is_some_and(|drag| drag.window == client.window && !drag.edges.is_empty())
            });
            if client.frame.resizing != resizing {
                if resizing {
                    client.window.inform_resize_start();
                } else {
                    client.window.inform_resize_end();
                }
                client.frame.resizing = resizing;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect {
        x: -800,
        y: 30,
        width: 801,
        height: 556,
    };

    #[test]
    fn edge_zones_use_global_work_coordinates_and_exclude_the_panel() {
        assert_eq!(edge(WORK, (-800, 250), None), Some(Placement::Left));
        assert_eq!(edge(WORK, (0, 585), None), Some(Placement::Right));
        assert_eq!(edge(WORK, (-400, 30), None), Some(Placement::Maximized));
        assert_eq!(edge(WORK, (-400, 585), None), None);
        assert_eq!(edge(WORK, (0, 586), Some(Placement::Right)), None);
        assert_eq!(edge(WORK, (-801, 130), None), None);
        assert_eq!(edge(WORK, (1, 130), None), None);
    }

    #[test]
    fn jitter_and_corners_retain_the_selected_edge_until_dragging_away() {
        let left = Some(Placement::Left);
        let top = Some(Placement::Maximized);
        assert_eq!(edge(WORK, (-799, 200), None), None);
        assert_eq!(edge(WORK, (-1, 200), None), None);
        assert_eq!(edge(WORK, (-400, 31), None), None);
        assert_eq!(edge(WORK, (-800, 200), None), left);
        assert_eq!(edge(WORK, (-797, 200), left), left);
        assert_eq!(edge(WORK, (-796, 200), left), None);
        assert_eq!(edge(WORK, (-800, 30), None), top);
        assert_eq!(edge(WORK, (-800, 30), left), left);
        assert_eq!(edge(WORK, (-796, 30), left), top);
    }
}
