// SPDX-License-Identifier: GPL-3.0-or-later
//! The text field of the desktop. The one of the library reads the clipboard
//! on the thread that draws and waits as long as the other application likes.
//! It also knows only Ctrl+C, Ctrl+X and Ctrl+V.
use crate::paste::{self, Kind};
use iced::{
    Element, Event, Length, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget, clipboard, input_method, layout, mouse, renderer, text,
        widget::{Operation, Tree, tree},
    },
    keyboard::{
        self, Key, Modifiers,
        key::{Code, Named, Physical},
    },
    widget::{TextInput, text_input},
    window,
};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

/// After this the application that copied is not going to answer.
const PATIENCE: Duration = Duration::from_secs(2);
/// Most answers take a few milliseconds.
const LOOK_AGAIN: Duration = Duration::from_millis(5);

type Input = text_input::State<<Renderer as text::Renderer>::Paragraph>;
type Read = fn(Kind, Instant) -> Option<String>;
type Later = Vec<(Event, mouse::Cursor)>;

pub struct Field<'a, M> {
    input: TextInput<'a, M>,
    read: Read,
}

impl<'a, M: Clone> Field<'a, M> {
    pub fn new(input: TextInput<'a, M>) -> Self {
        let read = paste::read;
        Self { input, read }
    }
}

#[derive(Default)]
struct State {
    waiting: Option<Waiting>,
    held: Modifiers,
    /// The text cursor before the press that may mark text.
    pressed: Option<text_input::Cursor>,
}

struct Waiting {
    text: Receiver<Option<String>>,
    until: Instant,
    /// What was typed or clicked since, and where the pointer was. It all
    /// belongs after the pasted text.
    later: Later,
}

impl State {
    /// The text once it is there or given up, and what came since.
    fn arrived(&mut self) -> Option<(Option<String>, Later)> {
        let waiting = self.waiting.as_mut()?;
        let text = match waiting.text.try_recv() {
            Ok(text) => text,
            Err(TryRecvError::Empty) if Instant::now() < waiting.until => return None,
            Err(_) => None,
        };
        Some((text, self.waiting.take()?.later))
    }

    fn paste(&mut self, kind: Kind, read: Read) {
        let (sender, text) = mpsc::channel();
        let until = Instant::now() + PATIENCE;
        let thread = std::thread::Builder::new().name("paste".into());
        // Without a thread the channel closes, and nothing is pasted.
        let _ = thread.spawn(move || sender.send(read(kind, until)));
        self.waiting = Some(Waiting {
            text,
            until,
            later: Vec::new(),
        });
    }
}

/// The state of the text input in the tree of a `Field`.
pub fn input(tree: &Tree) -> &Input {
    tree.children[0].state.downcast_ref()
}

/// The same, after giving up a paste that has not arrived.
pub fn reset(tree: &mut Tree) -> &mut Input {
    tree.state.downcast_mut::<State>().waiting = None;
    tree.children[0].state.downcast_mut()
}

#[derive(Clone, Copy)]
enum Edit {
    Copy,
    Cut,
    Paste,
}

/// The older keys of every other toolkit, and pasting. The library does the
/// rest, also Ctrl+C and Ctrl+X.
fn edit(event: &Event) -> Option<Edit> {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        physical_key,
        modifiers,
        ..
    }) = event
    else {
        return None;
    };
    match key {
        Key::Named(Named::Insert) if *modifiers == Modifiers::CTRL => Some(Edit::Copy),
        Key::Named(Named::Delete) if *modifiers == Modifiers::SHIFT => Some(Edit::Cut),
        Key::Named(Named::Insert) if *modifiers == Modifiers::SHIFT => Some(Edit::Paste),
        _ if modifiers.command() && !modifiers.alt() => {
            (key.to_latin(*physical_key) == Some('v')).then_some(Edit::Paste)
        }
        _ => None,
    }
}

fn escapes(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        })
    )
}

/// Ctrl+C or Ctrl+X, whatever is really held.
fn shortcut(edit: Edit, held: Modifiers) -> [Event; 3] {
    let (letter, code) = match edit {
        Edit::Cut => ("x", Code::KeyX),
        _ => ("c", Code::KeyC),
    };
    let key = Key::Character(letter.into());
    [
        keyboard::Event::ModifiersChanged(Modifiers::CTRL),
        keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: Physical::Code(code),
            location: keyboard::Location::Standard,
            modifiers: Modifiers::CTRL,
            text: None,
            repeat: false,
        },
        keyboard::Event::ModifiersChanged(held),
    ]
    .map(Event::Keyboard)
}

/// Catches what the text input copies. It tells its text to nobody else.
#[derive(Default)]
struct Caught(Option<String>);

impl Clipboard for Caught {
    fn read(&self, _: clipboard::Kind) -> Option<String> {
        None
    }
    fn write(&mut self, _: clipboard::Kind, text: String) {
        self.0 = Some(text);
    }
}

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
        macro_rules! send {
            ($event:expr, $clipboard:expr, $shell:expr) => {
                send!($event, $clipboard, $shell, cursor)
            };
            ($event:expr, $clipboard:expr, $shell:expr, $cursor:expr) => {
                self.input.update(
                    &mut tree.children[0],
                    $event,
                    layout,
                    $cursor,
                    renderer,
                    $clipboard,
                    $shell,
                    viewport,
                )
            };
        }

        // Somebody who went to another control does not want it any more.
        if escapes(event) || !input(tree).is_focused() {
            reset(tree);
        }
        if let Some((text, later)) = tree.state.downcast_mut::<State>().arrived() {
            if let Some(text) = text {
                let text = Event::InputMethod(input_method::Event::Commit(text));
                send!(&text, clipboard, shell);
            }
            // One of them can paste again. Then the rest waits once more.
            for (event, cursor) in later {
                self.update(
                    tree, &event, layout, cursor, renderer, clipboard, shell, viewport,
                );
            }
        }

        if let Some(waiting) = &mut tree.state.downcast_mut::<State>().waiting {
            let later = &mut waiting.later;
            let here = match event {
                Event::Keyboard(_) | Event::InputMethod(_) => true,
                // A drag that began here can end anywhere.
                Event::Mouse(_) => {
                    cursor.is_over(layout.bounds())
                        || later
                            .iter()
                            .any(|(event, _)| matches!(event, Event::Mouse(_)))
                }
                _ => false,
            };
            if here {
                later.push((event.clone(), cursor));
                shell.capture_event();
                return;
            }
            if let Event::Window(window::Event::RedrawRequested(_)) = event {
                shell.request_redraw_at(Instant::now() + LOOK_AGAIN);
            }
        }

        let text_cursor = |tree: &Tree| input(tree).cursor();
        let mut before = None;
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(held)) => {
                tree.state.downcast_mut::<State>().held = *held;
            }
            Event::Keyboard(keyboard::Event::KeyPressed { .. }) if input(tree).is_focused() => {
                match edit(event) {
                    Some(Edit::Paste) => {
                        let state = tree.state.downcast_mut::<State>();
                        state.paste(Kind::Copied, self.read);
                        shell.request_redraw_at(Instant::now() + LOOK_AGAIN);
                        shell.capture_event();
                        return;
                    }
                    Some(edit) => {
                        let held = tree.state.downcast_ref::<State>().held;
                        for event in shortcut(edit, held) {
                            send!(&event, clipboard, shell);
                        }
                        shell.capture_event();
                        return;
                    }
                    None => before = Some(text_cursor(tree)),
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle))
                if let Some(at) = cursor.position_over(layout.bounds()) =>
            {
                // It goes where the pointer is, not where the text cursor was.
                // Two presses far apart, because one could make a double click
                // with the press before or after it, and that marks a word.
                use mouse::{Button::Left, Event::*};
                let field = layout.bounds();
                for y in [field.y + 1., field.y + field.height - 1.] {
                    let edge = mouse::Cursor::Available(iced::Point::new(at.x, y));
                    send!(&Event::Mouse(ButtonPressed(Left)), clipboard, shell, edge);
                    send!(&Event::Mouse(ButtonReleased(Left)), clipboard, shell, edge);
                }
                let state = tree.state.downcast_mut::<State>();
                state.paste(Kind::Marked, self.read);
                shell.request_redraw_at(Instant::now() + LOOK_AGAIN);
                return;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let now = text_cursor(tree);
                tree.state.downcast_mut::<State>().pressed = Some(now);
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                before = tree.state.downcast_mut::<State>().pressed.take();
            }
            _ => (),
        }
        send!(event, clipboard, shell);

        // Marked text is for the middle button, here and in other programs.
        if before.is_some_and(|before| before != text_cursor(tree)) {
            let held = tree.state.downcast_ref::<State>().held;
            let (mut caught, mut messages) = (Caught::default(), Vec::new());
            let mut nobody = Shell::new(&mut messages);
            for event in shortcut(Edit::Copy, held) {
                send!(&event, &mut caught, &mut nobody);
            }
            if let Some(text) = caught.0 {
                clipboard.write(clipboard::Kind::Primary, text);
            }
        }
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.input as &dyn Widget<M, Theme, Renderer>)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.input as &dyn Widget<M, Theme, Renderer>]);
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
        Widget::layout(&mut self.input, &mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.input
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
        self.input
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
        Widget::draw(
            &self.input,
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

impl<'a, M: Clone + 'a> From<Field<'a, M>> for Element<'a, M> {
    fn from(field: Field<'a, M>) -> Self {
        Element::new(field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::renderer::Headless;

    #[derive(Default)]
    struct Board {
        copied: Option<String>,
        marked: Option<String>,
    }

    impl Clipboard for Board {
        fn read(&self, _: clipboard::Kind) -> Option<String> {
            panic!("this waits for the other application");
        }
        fn write(&mut self, kind: clipboard::Kind, text: String) {
            match kind {
                clipboard::Kind::Standard => self.copied = Some(text),
                clipboard::Kind::Primary => self.marked = Some(text),
            }
        }
    }

    struct Bench {
        field: Field<'static, String>,
        tree: Tree,
        layout: layout::Node,
        renderer: Renderer,
        board: Board,
        text: String,
    }

    const PLACE: Rectangle = Rectangle {
        x: 0.,
        y: 0.,
        width: 300.,
        height: 40.,
    };

    impl Bench {
        fn new(secure: bool, read: Read) -> Self {
            let input = text_input("", "").on_input(|text| text).secure(secure);
            let mut field = Field { input, read };
            let element: &dyn Widget<String, Theme, Renderer> = &field;
            let mut tree = Tree::new(element);
            let new = Renderer::new(iced::Font::DEFAULT, 14.into(), Some("tiny-skia"));
            let mut context = std::task::Context::from_waker(std::task::Waker::noop());
            let std::task::Poll::Ready(renderer) = std::pin::pin!(new).poll(&mut context) else {
                unreachable!("drawing in software needs no device");
            };
            let renderer = renderer.unwrap();
            let limits = layout::Limits::new(Size::ZERO, PLACE.size());
            let layout = Widget::layout(&mut field, &mut tree, &renderer, &limits);
            reset(&mut tree).focus();
            let (board, text) = (Board::default(), String::new());
            Self {
                field,
                tree,
                layout,
                renderer,
                board,
                text,
            }
        }

        fn send(&mut self, event: Event) {
            let mut messages = Vec::new();
            self.field.update(
                &mut self.tree,
                &event,
                Layout::new(&self.layout),
                mouse::Cursor::Available(iced::Point::new(280., 15.)),
                &self.renderer,
                &mut self.board,
                &mut Shell::new(&mut messages),
                &PLACE,
            );
            if let Some(text) = messages.pop() {
                self.text = text;
            }
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            let text = match &key {
                Key::Character(letter) if modifiers.is_empty() => Some(letter.clone()),
                _ => None,
            };
            let held = |held| Event::Keyboard(keyboard::Event::ModifiersChanged(held));
            self.send(held(modifiers));
            self.send(Event::Keyboard(keyboard::Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key: Physical::Code(Code::F35),
                location: keyboard::Location::Standard,
                modifiers,
                text,
                repeat: false,
            }));
            self.send(held(Modifiers::empty()));
        }

        fn letters(&mut self, letters: &str) {
            for letter in letters.chars() {
                self.key(
                    Key::Character(letter.to_string().into()),
                    Modifiers::empty(),
                );
            }
        }

        fn arrive(&mut self) {
            let start = Instant::now();
            while self.tree.state.downcast_ref::<State>().waiting.is_some() {
                assert!(start.elapsed() < PATIENCE * 2);
                std::thread::sleep(LOOK_AGAIN);
                self.send(Event::Window(
                    window::Event::RedrawRequested(Instant::now()),
                ));
            }
        }
    }

    fn reset_focus(tree: &mut Tree) {
        tree.children[0].state.downcast_mut::<Input>().unfocus();
    }

    fn slow(kind: Kind, _: Instant) -> Option<String> {
        std::thread::sleep(Duration::from_millis(60));
        Some(if kind == Kind::Marked { "[m]" } else { "[c]" }.into())
    }

    fn silent(_: Kind, _: Instant) -> Option<String> {
        None
    }

    fn ctrl_v() -> (Key, Modifiers) {
        (Key::Character("v".into()), Modifiers::CTRL)
    }

    #[test]
    fn a_slow_application_does_not_hold_up_the_field_or_the_keys() {
        let mut bench = Bench::new(false, slow);
        bench.letters("a");
        let start = Instant::now();
        let (v, ctrl) = ctrl_v();
        bench.key(v.clone(), ctrl);
        bench.letters("b");
        bench.key(v, ctrl);
        bench.letters("c");
        assert!(start.elapsed() < Duration::from_millis(50));
        assert_eq!(bench.text, "a");
        bench.arrive();
        assert_eq!(bench.text, "a[c]b[c]c");
    }

    #[test]
    fn whatever_follows_a_slow_paste_stays_behind_it() {
        let commit = |text: &str| Event::InputMethod(input_method::Event::Commit(text.into()));
        let press = |button| Event::Mouse(mouse::Event::ButtonPressed(button));
        let release = |button| Event::Mouse(mouse::Event::ButtonReleased(button));
        let mut bench = Bench::new(false, slow);
        let (v, ctrl) = ctrl_v();
        bench.key(v.clone(), ctrl);
        bench.send(commit("한"));
        bench.letters("b");
        bench.send(press(mouse::Button::Middle));
        bench.send(release(mouse::Button::Middle));
        bench.letters("c");
        bench.arrive();
        assert_eq!(bench.text, "[c]한b[m]c");
        // Its own text cursor has not moved before the text is there.
        bench.key(Key::Named(Named::Home), Modifiers::empty());
        bench.key(v, ctrl);
        bench.send(press(mouse::Button::Left));
        bench.send(release(mouse::Button::Left));
        bench.letters("d");
        bench.arrive();
        assert_eq!(bench.text, "[c][c]한b[m]cd");
        // Twice in a row is not a double click, which marks a word.
        for _ in 0..2 {
            bench.send(press(mouse::Button::Middle));
            bench.send(release(mouse::Button::Middle));
        }
        bench.arrive();
        assert_eq!(bench.text, "[c][c]한b[m]cd[m][m]");
    }

    #[test]
    fn a_paste_does_not_follow_to_another_control() {
        let mut bench = Bench::new(false, slow);
        let (v, ctrl) = ctrl_v();
        bench.key(v, ctrl);
        reset_focus(&mut bench.tree);
        bench.letters("b");
        assert!(bench.tree.state.downcast_ref::<State>().waiting.is_none());
        assert_eq!(bench.text, "");
    }

    #[test]
    fn nothing_to_paste_changes_nothing() {
        let mut bench = Bench::new(false, silent);
        bench.letters("ab");
        reset(&mut bench.tree).select_all();
        let (v, ctrl) = ctrl_v();
        bench.key(v, ctrl);
        bench.arrive();
        assert_eq!(bench.text, "ab");
        bench.letters("c");
        assert_eq!(bench.text, "c", "the text is still selected");
    }

    #[test]
    fn escape_gives_up_waiting() {
        let mut bench = Bench::new(false, slow);
        let (v, ctrl) = ctrl_v();
        bench.key(v, ctrl);
        bench.key(Key::Named(Named::Escape), Modifiers::empty());
        assert!(bench.tree.state.downcast_ref::<State>().waiting.is_none());
    }

    #[test]
    fn the_older_keys_copy_cut_and_paste() {
        let (insert, delete) = (Key::Named(Named::Insert), Key::Named(Named::Delete));
        let mut bench = Bench::new(false, slow);
        bench.letters("ab");
        bench.key(insert.clone(), Modifiers::SHIFT);
        bench.arrive();
        assert_eq!(bench.text, "ab[c]");
        reset(&mut bench.tree).select_all();
        bench.key(insert, Modifiers::CTRL);
        assert_eq!(bench.board.copied.take().unwrap(), "ab[c]");
        bench.key(delete, Modifiers::SHIFT);
        assert_eq!(bench.board.copied.take().unwrap(), "ab[c]");
        assert_eq!(bench.text, "");
        // The keys did not leave Ctrl held.
        bench.letters("v");
        assert_eq!(bench.text, "v");
    }

    #[test]
    fn the_middle_button_pastes_marked_text() {
        let mut bench = Bench::new(false, slow);
        bench.letters("ab");
        bench.key(Key::Named(Named::Home), Modifiers::SHIFT);
        assert_eq!(bench.board.marked.take().unwrap(), "ab");
        let middle = mouse::Event::ButtonPressed(mouse::Button::Middle);
        bench.send(Event::Mouse(middle));
        bench.arrive();
        assert_eq!(bench.text, "ab[m]", "at the pointer, behind the text");
        assert_eq!(bench.board.copied, None);
    }

    #[test]
    fn a_password_never_leaves_its_field() {
        let mut bench = Bench::new(true, slow);
        bench.letters("ab");
        bench.key(Key::Named(Named::Home), Modifiers::SHIFT);
        reset(&mut bench.tree).select_all();
        bench.key(Key::Named(Named::Insert), Modifiers::CTRL);
        bench.key(Key::Named(Named::Delete), Modifiers::SHIFT);
        assert_eq!((bench.board.copied, bench.board.marked), (None, None));
        assert_eq!(bench.text, "ab");
    }
}
