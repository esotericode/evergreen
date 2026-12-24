// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep Escape, navigation, Return and edits in the same input queue.
use super::symbols::{Symbol, icon};
use crate::{Message, QUERY, direction::Direction};
use evergreen_settings::theme;
use iced::{
    Element, Event, Length, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, renderer, text,
        widget::{Operation, Tree, tree},
    },
    keyboard,
    widget::{TextInput, container, stack, text_input},
    window,
};

pub fn field<'a>(
    id: window::Id,
    query: &str,
    dir: Direction,
    ring: bool,
    lost_focus: &'a std::cell::Cell<bool>,
) -> Element<'a, Message> {
    let field = Element::new(Search {
        lost_focus,
        id,
        dir,
        ring,
        input: input(id, query, dir, ring),
    });
    stack![
        field,
        container(icon(Symbol::Search, 18))
            .width(Length::Fill)
            .align_x(dir.start())
            .center_y(super::ROW)
            // Center it under the icons of the list and start the text where
            // their names start.
            .padding([0, 11])
    ]
    .into()
}

fn input(id: window::Id, query: &str, dir: Direction, ring: bool) -> TextInput<'static, Message> {
    text_input("Search menu", query)
        .id(QUERY)
        .size(14)
        .line_height(iced::Pixels(20.))
        .padding(dir.padding(8., 44.))
        .align_x(dir.start())
        // One ring in the menu shows where Enter goes. The field has it only
        // while no row does.
        .style(move |theme, status| {
            let mut style = theme::field(theme, status);
            style.border = if ring {
                style.border.width(1.5)
            } else {
                style.border.color(theme::EDGE)
            };
            style
        })
        .on_input(move |query| Message::Search(id, query))
        .on_submit(Message::Submit(id))
}

struct Search<'a> {
    lost_focus: &'a std::cell::Cell<bool>,
    dir: Direction,
    ring: bool,
    id: window::Id,
    input: TextInput<'static, Message>,
}

impl Widget<Message, Theme, Renderer> for Search<'_> {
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
        if matches!(event, Event::Window(window::Event::Unfocused)) {
            // Record this in the same input batch as the bar's button event.
            self.lost_focus.set(true);
        }
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            repeat,
            ..
        }) = event
        {
            // TextInput normally blurs on Escape. The next edit can arrive
            // before the panel processes any messages or rebuilds the view.
            // Reset the widget's local value now, preserving the input tree.
            if !repeat {
                self.input = input(self.id, "", self.dir, self.ring);
                tree.state
                    .downcast_mut::<text_input::State<<Renderer as text::Renderer>::Paragraph>>()
                    .focus();
                shell.publish(Message::Escape(self.id));
                shell.request_redraw();
            }
            shell.capture_event();
            return;
        }
        let focused = tree
            .state
            .downcast_ref::<text_input::State<<Renderer as text::Renderer>::Paragraph>>()
            .is_focused();
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            repeat: false,
            ..
        }) = event
            && focused
            && *modifiers == keyboard::Modifiers::CTRL
            // By position on keyboards without Latin letters.
            && key.to_latin(*physical_key) == Some('d')
        {
            shell.publish(Message::Star(self.id));
            shell.capture_event();
            return;
        }
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key),
            modifiers,
            ..
        }) = event
            && focused
        {
            use keyboard::key::Named::*;
            if *key == Tab {
                shell.publish(Message::MenuTab(self.id, modifiers.shift()));
                shell.capture_event();
                return;
            }
            // Return reaches the panel through this field. An arrow sent any
            // other way can fall behind it and leave the wrong row selected.
            let vertical = matches!(key, ArrowUp | ArrowDown | PageUp | PageDown);
            if vertical || matches!(key, ArrowLeft | ArrowRight | Home | End) {
                shell.publish(Message::MenuKey(self.id, *key));
                shell.capture_event();
            }
            if vertical {
                return;
            }
        }
        // A press on a row would take the focus, and with it any key that
        // arrives before the panel can give it back.
        let press = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(iced::touch::Event::FingerPressed { .. })
        );
        if press && !cursor.is_over(layout.bounds()) {
            return;
        }
        self.input.update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn tag(&self) -> tree::Tag {
        self.input.tag()
    }
    fn state(&self) -> tree::State {
        self.input.state()
    }
    fn diff(&self, tree: &mut Tree) {
        self.input.diff(tree);
    }
    fn size(&self) -> Size<Length> {
        Widget::size(&self.input)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        Widget::layout(&mut self.input, tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.input.operate(tree, layout, renderer, operation);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.input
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
            &self.input,
            tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}
