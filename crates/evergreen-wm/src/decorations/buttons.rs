// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed-size title controls. The same slots drive painting and input.
use super::{HEIGHT, Image, paint::argb8888};
use crate::{Client, Rect, geometry};
use evergreen_state::layout::Placement;
use std::io;
use tiny_skia::{Paint, PathBuilder, Pixmap, Stroke, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
    Minimize,
    Maximize,
    Restore,
    Close,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum State {
    Inactive,
    Active,
    Hover,
    Pressed,
}

pub(crate) type Slots = [Option<Button>; 3];

// Right to left. A small utility window needs a grip more than a full
// set of controls. With two slots, double-click can stand in for Maximize.
fn slots(width: i32, minimize: bool, zoom: Option<Button>) -> Slots {
    use Button::{Close, Minimize, Restore};
    if width < HEIGHT + 24 {
        return [None; 3];
    }
    if width < 2 * HEIGHT + 72 {
        return [Some(Close), None, None];
    }
    let min = minimize.then_some(Minimize);
    if width < 3 * HEIGHT + 72 && minimize {
        return if zoom == Some(Restore) {
            [Some(Close), zoom, None]
        } else {
            [Some(Close), None, min]
        };
    }
    [Some(Close), zoom, min]
}

impl Client {
    pub(crate) fn buttons(&self, area: Rect, panel: bool) -> Slots {
        let Some(rect) = self.frame.rect.filter(|_| self.chrome.is_some()) else {
            return [None; 3];
        };
        let width = rect.width.saturating_add(2 * super::EDGE);
        let zoom = if self.frame.placement() == Placement::Maximized {
            Some(Button::Restore)
        } else {
            geometry::target(area, true, Placement::Maximized, self.frame.limits)
                .map(|_| Button::Maximize)
        };
        slots(width, panel && self.parent.is_none(), zoom)
    }
}

// One shared, immutable row of sprites per common scale. Moving the pointer
// changes a viewport source, even if the title painter is still busy.
const BUTTONS: [Button; 4] = [
    Button::Minimize,
    Button::Maximize,
    Button::Restore,
    Button::Close,
];
const STATES: [State; 4] = [State::Inactive, State::Active, State::Hover, State::Pressed];
pub(super) const SCALES: [u32; 5] = [120, 150, 180, 210, 240];

impl Button {
    pub(super) fn offset(self, state: State, size: i32) -> i32 {
        (self as i32 * STATES.len() as i32 + state as i32) * size
    }

    fn draw(self, pixels: &mut Pixmap, state: State, size: i32) {
        let start = self.offset(state, size);
        let background = match (self, state) {
            (Self::Close, State::Hover) => [183, 68, 61],
            (Self::Close, State::Pressed) => [150, 51, 46],
            (_, State::Pressed) => [82; 3],
            (_, State::Hover) => [60; 3],
            (_, State::Active) => [26; 3],
            (_, State::Inactive) => [38; 3],
        };
        let [b, g, r, a] = argb8888(background);
        let mut paint = Paint::default();
        paint.set_color_rgba8(b, g, r, a);
        let side = size as f32;
        pixels.fill_rect(
            tiny_skia::Rect::from_xywh(start as f32, 0., side, side).unwrap(),
            &paint,
            Transform::identity(),
            None,
        );
        let scale = side / HEIGHT as f32;
        let mut path = PathBuilder::new();
        match self {
            Self::Minimize => {
                path.move_to(-5.5, 0.);
                path.line_to(5.5, 0.);
            }
            Self::Maximize => {
                path.push_rect(tiny_skia::Rect::from_xywh(-4.5, -4.5, 9., 9.).unwrap());
            }
            Self::Restore => {
                // Only the exposed edges of the rear window are visible.
                path.push_rect(tiny_skia::Rect::from_xywh(-5., -2., 7., 7.).unwrap());
                path.move_to(-2., -2.);
                path.line_to(-2., -5.);
                path.line_to(5., -5.);
                path.line_to(5., 2.);
                path.line_to(2., 2.);
            }
            Self::Close => {
                for sign in [-1., 1.] {
                    path.move_to(-4.5, -4.5 * sign);
                    path.line_to(4.5, 4.5 * sign);
                }
            }
        }
        let ink = if state == State::Inactive { 190 } else { 255 };
        paint.set_color_rgba8(ink, ink, ink, 255);
        let stroke = Stroke {
            width: if self == Self::Close { 1.5 } else { 1.3 },
            ..Default::default()
        };
        pixels.stroke_path(
            &path.finish().unwrap(),
            &paint,
            &stroke,
            Transform::from_row(scale, 0., 0., scale, start as f32 + side / 2., side / 2.),
            None,
        );
    }
}

pub(super) fn sprites(units: u32) -> io::Result<Image> {
    let size = HEIGHT * units as i32 / 120;
    let width = size * (BUTTONS.len() * STATES.len()) as i32;
    let mut pixels = Pixmap::new(width as u32, size as u32).unwrap();
    for button in BUTTONS {
        for state in STATES {
            button.draw(&mut pixels, state, size);
        }
    }
    Image::new(pixels.data(), width, size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::*;

    #[test]
    fn controls_yield_to_a_grip_and_unavailable_actions_are_absent() {
        let visible = |width, min, zoom| {
            slots(width, min, zoom)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
        };
        assert_eq!(
            visible(320, true, Some(Maximize)),
            [Close, Maximize, Minimize]
        );
        assert_eq!(visible(320, true, None), [Close, Minimize]);
        assert_eq!(visible(320, false, Some(Maximize)), [Close, Maximize]);
        assert_eq!(visible(320, false, None), [Close]);
        assert_eq!(visible(150, true, Some(Maximize)), [Close, Minimize]);
        assert_eq!(visible(150, true, Some(Restore)), [Close, Restore]);
        assert_eq!(visible(100, true, Some(Maximize)), [Close]);
        assert!(visible(40, true, Some(Maximize)).is_empty());
        for width in 9..=320 {
            let grip = width - visible(width, true, Some(Maximize)).len() as i32 * HEIGHT;
            assert!(grip >= width.min(24));
        }
    }
}
