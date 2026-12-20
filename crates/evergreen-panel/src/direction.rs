// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep application, window and tray identities in logical order. Only
//! layout, horizontal navigation and layer placement use physical edges.
use crate::Message;
use iced::{Element, Padding, Rectangle, alignment::Horizontal, keyboard::key::Named, widget::Row};
use iced_exwlshell::reexport::{Anchor, Margin};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Ltr,
    Rtl,
}

impl Direction {
    pub fn opposite(self) -> Self {
        match self {
            Self::Ltr => Self::Rtl,
            Self::Rtl => Self::Ltr,
        }
    }

    pub fn start(self) -> Horizontal {
        match self {
            Self::Ltr => Horizontal::Left,
            Self::Rtl => Horizontal::Right,
        }
    }

    pub fn padding(self, base: f32, start: f32) -> Padding {
        match self {
            Self::Ltr => Padding::new(base).left(start),
            Self::Rtl => Padding::new(base).right(start),
        }
    }

    pub fn anchor(self) -> Anchor {
        Anchor::Bottom
            | match self {
                Self::Ltr => Anchor::Left,
                Self::Rtl => Anchor::Right,
            }
    }

    pub fn margin(self, inset: i32) -> Margin {
        Margin {
            left: if self == Self::Ltr { inset } else { 0 },
            right: if self == Self::Rtl { inset } else { 0 },
            bottom: 6,
            ..Default::default()
        }
    }

    // Iced selectors always report physical x coordinates. Convert once,
    // before adding offsets within the strip or clamping a popup.
    pub fn inset(self, width: i32, rect: Rectangle) -> f32 {
        match self {
            Self::Ltr => rect.x,
            Self::Rtl => width as f32 - rect.x - rect.width,
        }
    }

    pub fn navigation(self, key: Named) -> Named {
        match (self, key) {
            (Self::Rtl, Named::ArrowLeft) => Named::ArrowRight,
            (Self::Rtl, Named::ArrowRight) => Named::ArrowLeft,
            _ => key,
        }
    }

    pub fn order<T>(self, children: &mut [T]) {
        if self == Self::Rtl {
            children.reverse();
        }
    }

    // Reuse the allocation for dynamic rows. Callers set Fill explicitly
    // since Row::from_vec does not infer sizing from the children.
    pub fn row<'a>(self, mut children: Vec<Element<'a, Message>>) -> Row<'a, Message> {
        self.order(&mut children);
        Row::from_vec(children)
    }
}

// Like iced::row!, with an explicit reading direction.
macro_rules! flow {
    ($dir:expr, $($child:expr),+ $(,)?) => {{
        let mut children = [$(iced::Element::from($child)),+];
        $dir.order(&mut children);
        iced::widget::Row::with_children(children)
    }};
}
pub(crate) use flow;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_offsets_use_the_near_edge_of_the_selected_button() {
        let rect = Rectangle {
            x: 782.25,
            y: 0.,
            width: 124.5,
            height: 32.,
        };
        assert_eq!(Direction::Ltr.inset(1024, rect), 782.25);
        let offset = Direction::Rtl.inset(1024, rect);
        assert_eq!(offset, 117.25);
        let margin = Direction::Rtl.margin(offset.round() as i32);
        assert_eq!((margin.left, margin.right, margin.bottom), (0, 117, 6));
        assert_eq!(Direction::Rtl.opposite().margin(12).left, 12);
    }
}
