// SPDX-License-Identifier: GPL-3.0-or-later
//! The shell adapter passes one final cursor to an entire batch of events.
//! Replay positions in order so a quick drag or a click followed by
//! movement cannot activate the control under the final pointer position.
use crate::Message;
use iced::{
    Element, Event, Length, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, renderer,
        widget::{Operation, Tree, tree},
    },
};

pub fn ordered(content: Element<'_, Message>) -> Element<'_, Message> {
    Element::new(Ordered(content))
}

struct Ordered<'a>(Element<'a, Message>);

#[derive(Default)]
struct Position(Option<mouse::Cursor>);

impl Widget<Message, Theme, Renderer> for Ordered<'_> {
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let last = &mut tree.state.downcast_mut::<Position>().0;
        let at_event = match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                *last = Some(mouse::Cursor::Available(*position));
                mouse::Cursor::Available(*position)
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                *last = None;
                mouse::Cursor::Unavailable
            }
            Event::Mouse(mouse::Event::CursorEntered) => {
                *last = Some(cursor);
                cursor
            }
            Event::Mouse(_) => last.unwrap_or(cursor),
            _ => cursor,
        };
        self.0.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            at_event,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Position>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Position::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.0)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.0));
    }

    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.0
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.0
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.0
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.0.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}
