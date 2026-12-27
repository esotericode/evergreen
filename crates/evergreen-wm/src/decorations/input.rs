// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Button, EDGE, Frame, HEIGHT, Resources, Surface, buttons};
use crate::{Action, State, river_window_v1::Edges};
use evergreen_state::layout::Placement;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop,
    globals::GlobalListContents,
    protocol::{
        wl_keyboard::{self, KeymapFormat, WlKeyboard},
        wl_pointer::{ButtonState, Event, WlPointer},
        wl_seat::{self, Capability, WlSeat},
    },
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1 as Cursor,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Title,
    Button(Button),
    Edge(Edges),
}

impl Hit {
    fn cursor(self) -> Shape {
        match self {
            Self::Title => Shape::Default,
            Self::Button(_) => Shape::Pointer,
            Self::Edge(edges) if edges == Edges::Top || edges == Edges::Bottom => Shape::NsResize,
            Self::Edge(edges) if edges == Edges::Left || edges == Edges::Right => Shape::EwResize,
            Self::Edge(edges) if edges.contains(Edges::Top) == edges.contains(Edges::Left) => {
                Shape::NwseResize
            }
            Self::Edge(_) => Shape::NeswResize,
        }
    }
}

fn horizontal(x: i32, width: i32) -> Edges {
    if x < 10 {
        Edges::Left
    } else if x >= width - 10 {
        Edges::Right
    } else {
        Edges::empty()
    }
}

fn title_hit(x: i32, y: i32, width: i32, button: Option<Button>) -> Hit {
    if y < EDGE {
        Hit::Edge(Edges::Top | horizontal(x, width))
    } else if let Some(button) = button {
        Hit::Button(button)
    } else if x < EDGE {
        Hit::Edge(Edges::Left)
    } else {
        Hit::Title
    }
}

impl Frame {
    fn button(&self, surface: &Surface) -> Option<Button> {
        self.buttons
            .iter()
            .zip(self.slots)
            .find(|(strip, _)| strip.surface == *surface)
            .and_then(|(_, button)| button)
    }

    fn hit(&self, surface: &Surface, (x, y): (i32, i32), placed: bool) -> Option<Hit> {
        let strip = [
            &self.label,
            &self.gap,
            &self.bottom,
            &self.left,
            &self.right,
        ]
        .into_iter()
        .chain(&self.buttons)
        .find(|s| s.surface == *surface)?;
        let rect = strip.rect?;
        // An implicit pointer grab can deliver motion outside the surface.
        if !(0..rect.width).contains(&x) || !(0..rect.height).contains(&y) {
            return None;
        }
        if placed {
            // A maximized control reaches the very top of the display.
            return (rect.y == -HEIGHT)
                .then(|| self.button(surface).map_or(Hit::Title, Hit::Button));
        }
        if rect.y == -HEIGHT {
            // Preserve the continuous top resize edge across all strips.
            return Some(title_hit(
                x + rect.x + EDGE,
                y,
                self.bottom.rect?.width,
                self.button(surface),
            ));
        }
        if self.bottom.surface == *surface {
            return Some(Hit::Edge(Edges::Bottom | horizontal(x, rect.width)));
        }
        let side = if self.left.surface == *surface {
            Edges::Left
        } else {
            Edges::Right
        };
        Some(Hit::Edge(if y >= rect.height - 6 {
            side | Edges::Bottom
        } else {
            side
        }))
    }
}

struct Press {
    surface: Surface,
    button: Button,
}

struct TitlePress {
    surface: Surface,
    position: (i32, i32),
    time: u32,
}

#[derive(Default)]
pub struct FrameInput {
    seat: Option<WlSeat>,
    keyboard: Option<WlKeyboard>,
    pub keymap: crate::keymap::Map,
    pointer: Option<WlPointer>,
    cursor: Option<Cursor>,
    surface: Option<Surface>,
    serial: u32,
    position: (i32, i32),
    hit: Option<Hit>,
    pressed: Option<Press>,
    click: Option<Press>,
    title_press: Option<TitlePress>,
}

impl FrameInput {
    pub fn bind(&mut self, name: u32, res: &Resources) {
        let Some(globals) = res.registry.data::<GlobalListContents>() else {
            return;
        };
        let version = globals.with_list(|list| {
            list.iter()
                .find(|g| g.name == name && g.interface == "wl_seat")
                .map(|g| g.version)
        });
        if let Some(version) = version {
            self.seat = Some(res.registry.bind(name, version.min(7), &res.qh, ()));
        }
    }

    fn drop_keyboard(&mut self) {
        if let Some(keyboard) = self.keyboard.take()
            && keyboard.version() >= 3
        {
            keyboard.release();
        }
        self.keymap = Default::default();
    }

    fn detach(&mut self) {
        self.reset();
        if let Some(cursor) = self.cursor.take() {
            cursor.destroy();
        }
        if let Some(pointer) = self.pointer.take()
            && pointer.version() >= 3
        {
            pointer.release();
        }
    }

    pub fn reset(&mut self) {
        self.surface = None;
        if self.hit.take().is_some() {
            self.update_cursor(None);
        }
        self.pressed = None;
        self.click = None;
        self.title_press = None;
    }

    // River remembers the manager's last shape for every gap between
    // surfaces. A pointer operation also clears client focus, so keep the
    // chosen resize cursor through that leave until release or cancellation.
    pub fn update_cursor(&self, operation: Option<Edges>) {
        if let Some(cursor) = &self.cursor {
            let hit = match operation {
                Some(edges) => (!edges.is_empty()).then_some(Hit::Edge(edges)),
                None => self.hit,
            };
            cursor.set_shape(self.serial, hit.map_or(Shape::Default, Hit::cursor));
        }
    }

    pub fn forget_title_press(&mut self) {
        self.title_press = None;
    }

    // Recompute against the current surface size on button events too.
    // A resize can move a button without any pointer motion.
    fn target<'a>(&self, clients: &'a [crate::Client]) -> Option<(&'a crate::Window, Hit)> {
        let surface = self.surface.as_ref()?;
        clients
            .iter()
            .filter(|c| c.visible() && c.fullscreen.is_none() && c.wants_frame)
            .find_map(|c| {
                let hit = c
                    .chrome
                    .as_ref()?
                    .hit(surface, self.position, c.frame.placed())?;
                Some((&c.window, hit))
            })
    }

    pub fn feedback(&self, frame: &Frame) -> Option<(Button, buttons::State)> {
        let Hit::Button(button) = self.hit? else {
            return None;
        };
        let surface = self.surface.as_ref()?;
        if frame.button(surface) != Some(button) {
            return None;
        }
        let state = match &self.pressed {
            Some(p) if p.surface == *surface && p.button == button => buttons::State::Pressed,
            Some(_) => return None,
            None => buttons::State::Hover,
        };
        Some((button, state))
    }
}

impl Drop for FrameInput {
    fn drop(&mut self) {
        self.drop_keyboard();
        self.detach();
        if let Some(seat) = &self.seat
            && seat.version() >= 5
        {
            seat.release();
        }
    }
}

delegate_noop!(State: ignore Cursor);

impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        else {
            return;
        };
        let Some(input) = state
            .inputs
            .iter_mut()
            .map(|i| &mut i.frame_input)
            .find(|i| i.seat.as_ref() == Some(seat))
        else {
            return;
        };
        if !caps.contains(Capability::Keyboard) {
            if input.keyboard.is_some() {
                input.drop_keyboard();
                state.decorations.manager.manage_dirty();
            }
        } else if input.keyboard.is_none() {
            input.keyboard = Some(seat.get_keyboard(qh, ()));
        }
        if !caps.contains(Capability::Pointer) {
            input.detach();
        } else if input.pointer.is_none() {
            let pointer = seat.get_pointer(qh, ());
            input.cursor = state
                .decorations
                .cursors
                .as_ref()
                .map(|m| m.get_pointer(&pointer, qh, ()));
            input.pointer = Some(pointer);
        }
    }
}

impl Dispatch<WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        keyboard: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Keymap { format, fd, size } = event
            && let Some(input) = state
                .inputs
                .iter_mut()
                .map(|i| &mut i.frame_input)
                .find(|i| i.keyboard.as_ref() == Some(keyboard))
        {
            let map = match format {
                WEnum::Value(KeymapFormat::XkbV1) => crate::keymap::Map::read(fd, size),
                _ => None,
            }
            .unwrap_or_default();
            if map != input.keymap {
                input.keymap = map;
                state.decorations.manager.manage_dirty();
            }
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        pointer: &WlPointer,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.locked {
            return;
        }
        let Some(input) = state
            .inputs
            .iter_mut()
            .find(|i| i.frame_input.pointer.as_ref() == Some(pointer))
        else {
            return;
        };
        let device = &mut input.frame_input;
        let previous_hit = device.hit;
        let coords = match event {
            Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                device.surface = Some(surface);
                device.serial = serial;
                Some((surface_x, surface_y))
            }
            Event::Motion {
                surface_x,
                surface_y,
                ..
            } => Some((surface_x, surface_y)),
            Event::Leave { .. } => {
                device.surface = None;
                device.pressed = None;
                device.hit = None;
                None
            }
            Event::Button {
                button: 0x110,
                time,
                state: WEnum::Value(button),
                ..
            } => {
                let Some(surface) = &device.surface else {
                    return;
                };
                let target = device.target(&state.clients);
                if button == ButtonState::Released {
                    if let Some(press) = device.pressed.take() {
                        if press.surface == *surface
                            && matches!(target, Some((_, Hit::Button(b))) if b == press.button)
                        {
                            device.click = Some(press);
                        }
                        state.decorations.manager.manage_dirty();
                    }
                    return;
                }
                let previous = device.title_press.take();
                let Some((target, hit)) = target else {
                    return;
                };
                input.focus.select(target.clone(), true);
                match hit {
                    Hit::Title => {
                        let double = previous.is_some_and(|last| {
                            last.surface == *surface
                                && time.wrapping_sub(last.time) <= 400
                                && last.position.0.abs_diff(device.position.0) < 4
                                && last.position.1.abs_diff(device.position.1) < 4
                        });
                        if double {
                            let window = target.clone();
                            if let Some(client) =
                                state.clients.iter_mut().find(|c| c.window == window)
                            {
                                client.frame.request =
                                    Some(if client.frame.placement() == Placement::Maximized {
                                        Placement::Normal
                                    } else {
                                        Placement::Maximized
                                    });
                            }
                        } else {
                            device.title_press = Some(TitlePress {
                                surface: surface.clone(),
                                position: device.position,
                                time,
                            });
                            input.pointer.request(target.clone(), Action::Move);
                        }
                    }
                    Hit::Edge(edges) => {
                        input.pointer.request(target.clone(), Action::Resize(edges))
                    }
                    Hit::Button(button) => {
                        device.pressed = Some(Press {
                            surface: surface.clone(),
                            button,
                        })
                    }
                }
                state.decorations.manager.manage_dirty();
                return;
            }
            _ => return,
        };
        if let Some((x, y)) = coords {
            device.position = (x.floor() as i32, y.floor() as i32);
            device.hit = device.target(&state.clients).map(|(_, hit)| hit);
        }
        if previous_hit != device.hit {
            device.update_cursor(input.pointer.operation_edges());
            if matches!(previous_hit, Some(Hit::Button(_)))
                || matches!(device.hit, Some(Hit::Button(_)))
            {
                state.decorations.manager.manage_dirty();
            }
        }
    }
}

impl State {
    pub fn manage_frame_clicks(&mut self) {
        let panel = self.panel.is_some() && self.inputs.len() == 1;
        for input in &mut self.inputs {
            let Some(press) = input.frame_input.click.take() else {
                continue;
            };
            if self.locked || input.pointer.busy() || self.exit.is_some() {
                continue;
            }
            let Some(client) = self.clients.iter_mut().find(|c| {
                c.visible()
                    && c.wants_frame
                    && c.fullscreen.is_none()
                    && input.focus.selected_window() == Some(&c.window)
                    && c.chrome
                        .as_ref()
                        .is_some_and(|f| f.button(&press.surface) == Some(press.button))
            }) else {
                continue;
            };
            // New limits, parentage or placement can invalidate a button
            // between the pointer release and this manage sequence.
            let Some(area) = client.screen(&self.screens).and_then(|s| s.area) else {
                continue;
            };
            if !client.buttons(area, panel).contains(&Some(press.button)) {
                continue;
            }
            match press.button {
                Button::Close => client.window.close(),
                Button::Minimize => client.minimize_requested = true,
                Button::Maximize => client.frame.request = Some(Placement::Maximized),
                Button::Restore => client.frame.request = Some(Placement::Normal),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_edge_and_corner_take_precedence_over_controls() {
        let title_hit =
            |x, y, width| title_hit(x, y, width, (x >= width - HEIGHT).then_some(Button::Close));
        assert_eq!(title_hit(319, 3, 320), Hit::Edge(Edges::Top | Edges::Right));
        assert_eq!(title_hit(0, 0, 320), Hit::Edge(Edges::Top | Edges::Left));
        assert_eq!(title_hit(160, 3, 320), Hit::Edge(Edges::Top));
        assert_eq!(title_hit(3, 12, 320), Hit::Edge(Edges::Left));
        assert_eq!(title_hit(283, 4, 320), Hit::Title);
        assert_eq!(title_hit(284, 4, 320), Hit::Button(Button::Close));
    }

    #[test]
    fn opposite_corners_show_the_same_resize_cursor() {
        assert_eq!(
            Hit::Edge(Edges::Top | Edges::Left).cursor(),
            Shape::NwseResize
        );
        assert_eq!(
            Hit::Edge(Edges::Bottom | Edges::Right).cursor(),
            Shape::NwseResize
        );
        assert_eq!(
            Hit::Edge(Edges::Top | Edges::Right).cursor(),
            Shape::NeswResize
        );
        assert_eq!(
            Hit::Edge(Edges::Bottom | Edges::Left).cursor(),
            Shape::NeswResize
        );
    }
}
