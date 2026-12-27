// SPDX-License-Identifier: GPL-3.0-or-later
//! A password field. Escape and Tab belong to the controls around it, and a
//! press on another control does not take the text cursor away.
use evergreen_settings::field;
use iced::{
    Element, Event, Length, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, renderer,
        widget::{Operation, Tree, tree},
    },
    keyboard::{self, key::Named},
    widget::TextInput,
};

/// `pressed` tells that a click put the text cursor into the field.
pub fn watch<'a, M: Clone + 'a>(pressed: M, input: TextInput<'a, M>) -> Element<'a, M> {
    Element::new(Field(pressed, field::Field::new(input)))
}

struct Field<'a, M: Clone>(M, field::Field<'a, M>);

impl<M: Clone> Widget<M, Theme, Renderer> for Field<'_, M> {
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        // The surface reads them with Enter and the arrows, in the same order.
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
            shell.publish(self.0.clone());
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
    fn children(&self) -> Vec<Tree> {
        self.1.children()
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
