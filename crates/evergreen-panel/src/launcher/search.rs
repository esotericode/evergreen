// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep Escape and subsequent edits in the same input queue.
use super::symbols::{Symbol, icon};
use crate::{Message, QUERY, direction::Direction};
use iced::{
    Color, Element, Event, Length, Rectangle, Renderer, Size, Theme,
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
    lost_focus: &'a std::cell::Cell<bool>,
) -> Element<'a, Message> {
    let field = Element::new(Search {
        lost_focus,
        id,
        dir,
        input: input(id, query, dir),
    });
    stack![
        field,
        container(icon(Symbol::Search, 18))
            .width(Length::Fill)
            .align_x(dir.start())
            .center_y(38)
            .padding([0, 11])
    ]
    .into()
}

fn input(id: window::Id, query: &str, dir: Direction) -> TextInput<'static, Message> {
    text_input("Search menu", query)
        .id(QUERY)
        .size(15)
        // Start the text where the names in the list start.
        .padding(dir.padding(9., 42.))
        .align_x(dir.start())
        .style(|theme, status| {
            let mut style = text_input::default(theme, status);
            style.background = Color::from_rgb8(25, 25, 25).into();
            style.placeholder = Color::from_rgb8(174, 179, 186);
            style.border.radius = 6.into();
            style.border.color = if matches!(status, text_input::Status::Focused { .. }) {
                Color::from_rgb8(126, 181, 228)
            } else {
                Color::from_rgb8(92, 92, 92)
            };
            style
        })
        .on_input(move |query| Message::Search(id, query))
        .on_submit(Message::Submit(id))
}

struct Search<'a> {
    lost_focus: &'a std::cell::Cell<bool>,
    dir: Direction,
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
                self.input = input(self.id, "", self.dir);
                tree.state
                    .downcast_mut::<text_input::State<<Renderer as text::Renderer>::Paragraph>>()
                    .focus();
                shell.publish(Message::Escape(self.id));
                shell.request_redraw();
            }
            shell.capture_event();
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
