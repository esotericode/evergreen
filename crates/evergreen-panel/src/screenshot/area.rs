// SPDX-License-Identifier: GPL-3.0-or-later
//! A picture of the display to drag an area on. Moving the pointer only
//! redraws. The panel hears about the start and the outcome.
use evergreen_settings::theme;
use iced::{
    Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        image::{self, Handle, Renderer as _},
        layout, mouse, renderer,
        renderer::Renderer as _,
        widget::{Tree, tree},
    },
};

/// Dark enough to tell the picture from the live desktop. The GPU mixes colors
/// in linear light, so it needs more of the black for the same look.
fn shade(renderer: &Renderer) -> Color {
    Color::from_rgba(
        0.,
        0.,
        0.,
        if matches!(renderer, Renderer::Primary(_)) {
            0.7
        } else {
            0.42
        },
    )
}
/// A click moves less than this. It means the whole display.
const SLIP: f32 = 4.;

/// A part of a picture, in its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug)]
pub enum Choice {
    /// The pointer is over this display.
    Here,
    Started,
    /// Nothing means the whole display.
    Taken(Option<Area>),
}

pub struct Picker<M> {
    picture: Handle,
    /// In pixels.
    size: (u32, u32),
    tell: fn(iced::window::Id, Choice) -> M,
    window: iced::window::Id,
}

impl<M> Picker<M> {
    pub fn new(
        picture: Handle,
        size: (u32, u32),
        window: iced::window::Id,
        tell: fn(iced::window::Id, Choice) -> M,
    ) -> Self {
        Self {
            picture,
            size,
            tell,
            window,
        }
    }
}

#[derive(Default)]
struct Drag {
    pointer: Option<Point>,
    from: Option<Point>,
    loaded: Option<image::Allocation>,
}

impl Drag {
    fn area(&self) -> Option<Rectangle> {
        let (from, to) = (self.from?, self.pointer?);
        let corner = Point::new(from.x.min(to.x), from.y.min(to.y));
        let size = Size::new((to.x - from.x).abs(), (to.y - from.y).abs());
        (size.width.max(size.height) >= SLIP).then(|| Rectangle::new(corner, size))
    }
}

/// The pixels that an area on a surface of this size touches.
fn pixels(area: Rectangle, surface: Size, (width, height): (u32, u32)) -> Area {
    let along = |from: f32, length: f32, surface: f32, pixels: u32| {
        let scale = pixels as f32 / surface;
        let start = (from * scale).round().clamp(0., pixels as f32 - 1.) as u32;
        let end = ((from + length) * scale).round() as u32;
        (start, end.clamp(start + 1, pixels) - start)
    };
    let (x, width) = along(area.x, area.width, surface.width, width);
    let (y, height) = along(area.y, area.height, surface.height, height);
    Area {
        x,
        y,
        width,
        height,
    }
}

impl<M> Widget<M, Theme, Renderer> for Picker<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Drag>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Drag::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // Iced would load it in the background and show a first frame without.
        let loaded = &mut tree.state.downcast_mut::<Drag>().loaded;
        if loaded.is_none() {
            *loaded = renderer.load_image(&self.picture).ok();
        }
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let drag = tree.state.downcast_mut::<Drag>();
        let bounds = layout.bounds();
        // During a drag the pointer can leave for another display.
        let inside = |at: Point| {
            Point::new(
                at.x.clamp(bounds.x, bounds.x + bounds.width),
                at.y.clamp(bounds.y, bounds.y + bounds.height),
            )
        };
        match event {
            Event::Mouse(mouse::Event::CursorEntered) => {
                drag.pointer = cursor.position().map(inside).or(drag.pointer);
                shell.publish((self.tell)(self.window, Choice::Here));
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if drag.pointer.replace(inside(*position)).is_none() {
                    shell.publish((self.tell)(self.window, Choice::Here));
                }
                if drag.from.is_some() {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                drag.from = drag.pointer;
                shell.publish((self.tell)(self.window, Choice::Started));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if drag.from.is_some() =>
            {
                let area = drag.area().map(|area| {
                    let area = area - iced::Vector::new(bounds.x, bounds.y);
                    pixels(area, bounds.size(), self.size)
                });
                drag.from = None;
                shell.publish((self.tell)(self.window, Choice::Taken(area)));
                shell.capture_event();
            }
            _ => (),
        }
    }

    fn mouse_interaction(
        &self,
        _: &Tree,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        mouse::Interaction::Crosshair
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        // Its pixels are the pixels of the display.
        let picture = image::Image::new(self.picture.clone())
            .filter_method(image::FilterMethod::Nearest)
            .snap(true);
        renderer.draw_image(picture, bounds, *viewport);
        let area = tree.state.downcast_ref::<Drag>().area();
        let color = shade(renderer);
        renderer.with_layer(bounds, |renderer| {
            let mut shade = |bounds: Rectangle| {
                if bounds.width > 0. && bounds.height > 0. {
                    let quad = renderer::Quad {
                        bounds,
                        ..Default::default()
                    };
                    renderer.fill_quad(quad, color);
                }
            };
            let Some(area) = area else {
                return shade(bounds);
            };
            let (right, bottom) = (area.x + area.width, area.y + area.height);
            let (end, foot) = (bounds.x + bounds.width, bounds.y + bounds.height);
            let block = |x, y, right, bottom| Rectangle {
                x,
                y,
                width: right - x,
                height: bottom - y,
            };
            shade(block(bounds.x, bounds.y, end, area.y));
            shade(block(bounds.x, bottom, end, foot));
            shade(block(bounds.x, area.y, area.x, bottom));
            shade(block(right, area.y, end, bottom));
            renderer.fill_quad(
                renderer::Quad {
                    bounds: area.expand(1.),
                    border: Border::default().color(theme::ACCENT).width(1),
                    ..Default::default()
                },
                Color::TRANSPARENT,
            );
        });
    }
}

impl<'a, M: 'a> From<Picker<M>> for Element<'a, M> {
    fn from(picker: Picker<M>) -> Self {
        Self::new(picker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_covers_whole_pixels_at_fractional_scales() {
        let area = |x, y, width, height| Rectangle {
            x,
            y,
            width,
            height,
        };
        let surface = Size::new(1536., 960.);
        for (from, expected) in [
            (area(0., 0., 1536., 960.), (0, 0, 1920, 1200)),
            (area(10., 20., 100., 40.), (13, 25, 125, 50)),
            // Next to the far corner, and thinner than a pixel.
            (area(1535.9, 0., 0.1, 960.), (1919, 0, 1, 1200)),
            (area(4., 4., 0., 8.), (5, 5, 1, 10)),
        ] {
            let (x, y, width, height) = expected;
            let expected = Area {
                x,
                y,
                width,
                height,
            };
            assert_eq!(pixels(from, surface, (1920, 1200)), expected);
        }
    }

    #[test]
    fn a_drag_works_in_every_direction_and_a_click_is_no_area() {
        let drag = |from: (f32, f32), to: (f32, f32)| {
            Drag {
                from: Some(from.into()),
                pointer: Some(to.into()),
                loaded: None,
            }
            .area()
        };
        let area = Rectangle {
            x: 10.,
            y: 20.,
            width: 30.,
            height: 40.,
        };
        assert_eq!(drag((10., 20.), (40., 60.)), Some(area));
        assert_eq!(drag((40., 20.), (10., 60.)), Some(area));
        assert_eq!(drag((40., 60.), (10., 20.)), Some(area));
        assert_eq!(drag((10., 20.), (12., 23.)), None);
        assert!(drag((10., 20.), (10., 60.)).is_some());
    }
}
