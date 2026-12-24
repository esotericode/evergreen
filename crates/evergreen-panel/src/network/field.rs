// SPDX-License-Identifier: GPL-3.0-or-later
//! The password field. Escape and Tab belong to the list around it, and a
//! press on another control does not take the text cursor away.
use super::Event as Change;
use crate::Message;
use iced::{
    Element, Event, Length, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, renderer,
        widget::{Operation, Tree, tree},
    },
    keyboard::{self, key::Named},
    widget::TextInput,
    window,
};

pub fn watch<'a>(id: window::Id, input: TextInput<'a, Message>) -> Element<'a, Message> {
    Element::new(Field(id, input))
}

struct Field<'a>(window::Id, TextInput<'a, Message>);

impl Widget<Message, Theme, Renderer> for Field<'_> {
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
        // The panel reads them with Enter and the arrows, in the same order.
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(Named::Escape | Named::Tab),
            ..
        }) = event
        {
            return;
        }
        let press = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(iced::touch::Event::FingerPressed { .. })
        );
        if press {
            if !cursor.is_over(layout.bounds()) {
                return;
            }
            shell.publish(Message::Network(Change::Edit(self.0)));
        }
        self.1.update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn tag(&self) -> tree::Tag {
        self.1.tag()
    }
    fn state(&self) -> tree::State {
        self.1.state()
    }
    fn diff(&self, tree: &mut Tree) {
        self.1.diff(tree);
    }
    fn size(&self) -> Size<Length> {
        Widget::size(&self.1)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        Widget::layout(&mut self.1, tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.1.operate(tree, layout, renderer, operation);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.1
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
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
        Widget::draw(
            &self.1, tree, renderer, theme, style, layout, cursor, viewport,
        );
    }
}
