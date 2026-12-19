// SPDX-License-Identifier: GPL-3.0-or-later
mod clock;
mod tasks;
use evergreen_state::{TaskAction, TaskRequest};
use iced::{
    Alignment, Border, Color, Element, Event, Fill, Font, Subscription, Task, Theme, event,
    keyboard,
    widget::{button, column, container, operation, row, rule, space, text, text_input},
    window,
};
use iced_exwlshell::reexport::core::input_method;
use iced_exwlshell::{
    daemon,
    reexport::{
        Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings,
        OutputOption,
    },
    settings::{ExWlSettings, LayerShellSettings, StartMode},
    shell::{self, ShellEvent, ShellReceiver},
    to_exwlshell_message,
};

const HEIGHT: u32 = 44;
const QUERY: &str = "menu-search";

fn main() -> Result<(), iced_exwlshell::Error> {
    let endpoint = tasks::endpoint();
    let (shell_broadcast, events) = shell::channel();
    daemon(
        move || (Panel::new(events.clone()), tasks::start(endpoint.as_ref())),
        || "evergreen-panel".to_owned(),
        Panel::update,
        Panel::view,
    )
    .theme(Theme::Dark)
    .style(|_, theme| iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: theme.palette().text,
    })
    .subscription(Panel::subscription)
    .wl_settings(ExWlSettings {
        shell_broadcast,
        layer_settings: LayerShellSettings {
            // Stay alive while outputs disappear, including the last one.
            start_mode: StartMode::Background,
            ..Default::default()
        },
        ..Default::default()
    })
    .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    About,
    Dismiss,
    Exit,
}

impl Entry {
    const ALL: [Self; 3] = [Self::About, Self::Dismiss, Self::Exit];

    fn label(self) -> &'static str {
        match self {
            Self::About => "About Evergreen",
            Self::Dismiss => "Close menu",
            Self::Exit => "Exit panel",
        }
    }

    fn matches(self, query: &str) -> bool {
        self.label()
            .to_lowercase()
            .contains(&query.trim().to_lowercase())
    }
}

#[to_exwlshell_message]
#[derive(Clone, Debug)]
enum Message {
    OutputAdded(u32),
    OutputRemoved(u32),
    Toggle,
    Trace(&'static str),
    Dismiss(window::Id),
    Focused(window::Id),
    Closed(window::Id),
    Search(String),
    Activate(Entry),
    Escape,
    Tick(String),
    Tasks(tasks::Change),
    FocusTasks(evergreen_state::FocusTasks),
    TaskList(evergreen_state::FocusTasks, tasks::Strip),
    TaskMenuAt(TaskRequest, i32),
    SurfaceWidth(window::Id, i32),
    TaskMenu(TaskRequest),
    HoverEntry(window::Id),
    Choose(window::Id, TaskAction),
    MenuKey(window::Id, keyboard::key::Named),
}

#[derive(Default)]
struct Menu {
    popup: Option<window::Id>,
    show: Option<Task<Message>>,
    backgrounds: Vec<window::Id>,
    query: String,
    about: bool,
    task: Option<tasks::Menu>,
}

struct Panel {
    events: ShellReceiver,
    // Keep the current bar on the first connected output until it goes away.
    outputs: Vec<u32>,
    bar: Option<window::Id>,
    bar_width: i32,
    menu: Menu,
    clock: String,
    trace: bool,
    tasks: tasks::Tasks,
}

impl Panel {
    fn new(events: ShellReceiver) -> Self {
        Self {
            events,
            outputs: Vec::new(),
            bar: None,
            bar_width: 0,
            menu: Menu::default(),
            clock: clock::display(),
            tasks: tasks::Tasks::default(),
            trace: std::env::args().any(|arg| arg == "--trace"),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(clock::ticks).map(Message::Tick),
            self.events.listen().filter_map(|event| match event {
                ShellEvent::OutputAdded(output) => Some(Message::OutputAdded(output.id)),
                ShellEvent::OutputRemoved(output) => Some(Message::OutputRemoved(output.id)),
                _ => None,
            }),
            window::close_events().map(Message::Closed),
            event::listen_with(|event, _, id| match event {
                Event::Window(
                    window::Event::Opened { size, .. } | window::Event::Resized(size),
                ) => Some(Message::SurfaceWidth(id, size.width as i32)),
                Event::Window(window::Event::Focused) => Some(Message::Focused(id)),
                Event::Window(window::Event::Unfocused) => Some(Message::Dismiss(id)),
                Event::Mouse(iced::mouse::Event::CursorEntered) => {
                    Some(Message::Trace("pointer entered"))
                }
                // Trace only event types. Never put preedit or committed text in the log.
                Event::InputMethod(input_method::Event::Preedit(text, _)) => {
                    Some(Message::Trace(if text.is_empty() {
                        "preedit cleared"
                    } else {
                        "preedit updated"
                    }))
                }
                Event::InputMethod(input_method::Event::Commit(text)) if !text.is_empty() => {
                    Some(Message::Trace("composition committed"))
                }
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    repeat: false,
                    ..
                }) => Some(Message::Escape),
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key),
                    modifiers,
                    repeat,
                    ..
                }) => {
                    use keyboard::key::Named::*;
                    match key {
                        F10 if !repeat && modifiers == keyboard::Modifiers::SHIFT => {
                            Some(Message::MenuKey(id, ContextMenu))
                        }
                        ContextMenu | Enter if !repeat => Some(Message::MenuKey(id, key)),
                        ArrowLeft | ArrowRight | ArrowUp | ArrowDown | Home | End => {
                            Some(Message::MenuKey(id, key))
                        }
                        _ => None,
                    }
                }
                _ => None,
            }),
        ])
    }

    fn open_bar(&mut self, output: u32) -> Task<Message> {
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            anchor: Anchor::Left | Anchor::Right | Anchor::Bottom,
            layer: Layer::Top,
            size: LayerSize::fill_width(HEIGHT),
            exclusive_zone: Some(HEIGHT as i32),
            keyboard_interactivity: KeyboardInteractivity::None,
            output_option: OutputOption::GlobalName(output),
            namespace: Some("evergreen-panel".into()),
            ..Default::default()
        });
        self.bar = Some(id);
        task
    }

    // Empty desktop space has no client to take focus on click. Keep a
    // transparent surface below applications only while the menu is open.
    fn open_background(&mut self, output: u32) -> Task<Message> {
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::FILL,
            layer: Layer::Background,
            anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
            exclusive_zone: Some(0),
            keyboard_interactivity: KeyboardInteractivity::None,
            output_option: OutputOption::GlobalName(output),
            namespace: Some("evergreen-menu-background".into()),
            ..Default::default()
        });
        self.menu.backgrounds.push(id);
        task
    }

    fn focus_search(&self) -> Task<Message> {
        let Some(id) = self.menu.popup else {
            return Task::none();
        };
        // Iced requests the input method during redraw. A focus operation
        // alone can land after the popup's last scheduled frame.
        operation::focus(QUERY).chain(Task::done(Message::RedrawWindow(id)))
    }

    fn dismiss(&mut self) -> Task<Message> {
        let old = std::mem::take(&mut self.menu);
        let restore = old
            .task
            .as_ref()
            .map(|menu| self.tasks.restore_scroll(menu));
        Task::batch(
            old.popup
                .filter(|_| old.show.is_none())
                .into_iter()
                .chain(old.backgrounds)
                .map(window::close)
                .chain(restore),
        )
    }

    fn open_menu(&mut self, menu: Option<tasks::Menu>, x: i32) -> Task<Message> {
        let Some(&output) = self.outputs.first() else {
            return Task::none();
        };
        self.tasks.cancel();
        let (size, left, namespace) = if let Some(context) = &menu {
            let max = (self.bar_width - context.width() as i32 - 6).max(6);
            (
                LayerSize::px(context.width(), context.height()),
                x.clamp(6, max),
                "evergreen-task-menu",
            )
        } else {
            (LayerSize::px(386, 178), 6, "evergreen-menu")
        };
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size,
            layer: Layer::Top,
            anchor: Anchor::Bottom | Anchor::Left,
            margin: Some(Margin {
                left,
                bottom: 6,
                ..Default::default()
            }),
            exclusive_zone: Some(0),
            keyboard_interactivity: KeyboardInteractivity::OnDemand,
            output_option: OutputOption::GlobalName(output),
            namespace: Some(namespace.into()),
            ..Default::default()
        });
        self.menu.popup = Some(id);
        self.menu.task = menu;
        // The desktop must accept outside clicks as soon as the menu
        // appears. Wait for the bar output's background to open first.
        self.menu.show = Some(task);
        let outputs = self.outputs.clone();
        Task::batch(
            outputs
                .into_iter()
                .map(|output| self.open_background(output)),
        )
    }

    fn task_key(&mut self, id: window::Id, key: keyboard::key::Named) -> Task<Message> {
        use keyboard::key::Named::*;
        let Some(menu) = self.menu.task.as_mut() else {
            return Task::none();
        };
        if key == Enter {
            if let Some(action) = menu.activation() {
                return self.update(Message::Choose(id, action));
            }
            if !menu.showing_commands() {
                return self.dismiss();
            }
        } else if menu.showing_commands() {
            if matches!(key, ArrowUp | ArrowDown) {
                menu.navigate(key == ArrowDown);
            }
        } else if key == ContextMenu {
            // Keep the same focused layer and window identity throughout.
            menu.show_commands();
            return Task::done(Message::LayoutChange {
                id,
                anchor: Anchor::Bottom | Anchor::Left,
                size: LayerSize::px(menu.width(), menu.height()),
            });
        } else {
            menu.step(key);
            let (x, scroll) = menu.reveal();
            let left = x.clamp(6, (self.bar_width - menu.width() as i32 - 6).max(6));
            return Task::batch([
                scroll,
                Task::done(Message::MarginChange {
                    id,
                    margin: Margin {
                        left,
                        bottom: 6,
                        ..Default::default()
                    },
                }),
            ]);
        }
        Task::none()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::FocusTasks(press) if self.menu.popup.is_none() => {
                return tasks::locate_strip(press);
            }
            Message::TaskList(press, strip) if self.menu.popup.is_none() => {
                if let Some(mut menu) = self.tasks.keyboard(press, strip) {
                    let (x, scroll) = menu.reveal();
                    return Task::batch([scroll, self.open_menu(Some(menu), x)]);
                }
            }
            Message::OutputAdded(id) if !self.outputs.contains(&id) => {
                self.outputs.push(id);
                if self.outputs.len() == 1 {
                    return self.open_bar(id);
                }
                if self.menu.popup.is_some() {
                    return self.open_background(id);
                }
            }
            Message::OutputRemoved(id) => {
                let lost_bar = self.outputs.first() == Some(&id);
                self.outputs.retain(|&output| output != id);
                if lost_bar {
                    self.tasks.cancel();
                    // River removes surfaces on this output. Close the other backgrounds too.
                    self.bar = None;
                    self.menu.popup = None;
                    let cleanup = self.dismiss();
                    if let Some(&next) = self.outputs.first() {
                        return Task::batch([cleanup, self.open_bar(next)]);
                    }
                    return cleanup;
                }
            }
            Message::Toggle if self.menu.popup.is_some() => return self.dismiss(),
            Message::Toggle => return self.open_menu(None, 6),
            Message::TaskMenu(request) if self.menu.popup.is_none() => {
                return tasks::locate(request);
            }
            Message::TaskMenuAt(request, x) if self.menu.popup.is_none() => {
                if let Some(menu) = self.tasks.open(request) {
                    return self.open_menu(Some(menu), x);
                }
            }
            Message::MenuKey(id, key) if self.menu.popup == Some(id) => {
                return self.task_key(id, key);
            }
            Message::HoverEntry(id) if self.menu.popup == Some(id) => {
                if let Some(menu) = &mut self.menu.task {
                    menu.selected = None;
                }
            }
            Message::Choose(id, action) if self.menu.popup == Some(id) => {
                if let Some(menu) = self.menu.task.take() {
                    self.tasks.choose(menu, action);
                    return self.dismiss();
                }
            }
            // An open event can precede the search widget and keyboard enter.
            Message::Focused(id) if Some(id) == self.menu.popup && self.menu.task.is_none() => {
                return self.focus_search();
            }
            Message::Dismiss(id) if Some(id) == self.menu.popup => return self.dismiss(),
            Message::Closed(id) if Some(id) == self.menu.popup => {
                self.menu.popup = None;
                return self.dismiss();
            }
            Message::Closed(id) => self.menu.backgrounds.retain(|&bg| bg != id),
            Message::Search(value) if self.menu.popup.is_some() => {
                if self.trace && self.menu.query.is_empty() && !value.is_empty() {
                    println!("menu input accepted");
                }
                self.menu.query = value;
                self.menu.about = false;
            }
            Message::Activate(Entry::Exit) => return iced::exit(),
            Message::Activate(Entry::Dismiss) => return self.dismiss(),
            Message::Activate(Entry::About) => {
                self.menu.query.clear();
                self.menu.about = !self.menu.about;
            }
            Message::Escape if !self.menu.query.is_empty() => {
                self.menu.query.clear();
                if self.trace {
                    println!("menu filter cleared");
                }
                // Iced blurs a text input on Escape. Keep the menu ready for another query.
                return self.focus_search();
            }
            Message::Escape => return self.dismiss(),
            Message::Trace(event) if self.trace => println!("{event}"),
            Message::SurfaceWidth(id, _) if self.menu.backgrounds.first() == Some(&id) => {
                if let Some(show) = self.menu.show.take() {
                    return show;
                }
            }
            Message::SurfaceWidth(id, width) if Some(id) == self.bar && width != self.bar_width => {
                self.bar_width = width;
                if self.menu.task.is_some() {
                    return self.dismiss();
                }
            }
            Message::Tasks(change) => {
                if self.tasks.update(change, self.menu.task.as_ref()) {
                    return self.dismiss();
                }
            }
            Message::Tick(value) => self.clock = value,
            _ => {}
        }
        Task::none()
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        if self.menu.popup == Some(id) {
            if let Some(menu) = &self.menu.task {
                return self.tasks.menu(id, menu);
            }
            return self.menu_view();
        }
        if Some(id) != self.bar {
            return self.outside(iced::widget::Space::new().width(Fill).height(Fill).into());
        }
        let mark = column![stripe(16), stripe(12), stripe(8)].spacing(3);
        let launcher = button(
            row![
                mark,
                text("Evergreen").size(15).font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..Font::DEFAULT
                })
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        )
        .padding([7, 12])
        .on_press(Message::Toggle)
        .style(|_, status| {
            let tone = match status {
                button::Status::Pressed => 43,
                button::Status::Hovered => 72,
                _ if self.menu.popup.is_some() && self.menu.task.is_none() => 63,
                _ => 48,
            };
            button::Style {
                text_color: Color::WHITE,
                border: Border {
                    radius: 5.into(),
                    width: 1.,
                    color: Color::from_rgb8(88, 88, 88),
                },
                ..Default::default()
            }
            .with_background(Color::from_rgb8(tone, tone, tone))
        });

        let bar = container(
            row![
                launcher,
                self.tasks.buttons(self.menu.task.as_ref()),
                container(text(&self.clock).size(14)).padding([0, 10])
            ]
            .align_y(Alignment::Center),
        )
        .padding([0, 6])
        .center_y(Fill)
        .width(Fill)
        .style(|_| container::Style::default().background(Color::from_rgb8(26, 26, 26)));
        self.outside(bar.into())
    }

    // Children get first refusal so the launcher button still toggles once.
    fn outside<'a>(&self, content: Element<'a, Message>) -> Element<'a, Message> {
        let Some(popup) = self.menu.popup else {
            return content;
        };
        iced::widget::mouse_area(content)
            .on_press(Message::Dismiss(popup))
            .on_middle_press(Message::Dismiss(popup))
            .on_right_press(Message::Dismiss(popup))
            .into()
    }

    fn menu_view(&self) -> Element<'_, Message> {
        let entry = |item: Entry| {
            button(text(item.label()).size(14))
                .width(Fill)
                .style(button::text)
                .padding([7, 8])
                .on_press(Message::Activate(item))
        };
        let query = &self.menu.query;
        let matches: Vec<_> = Entry::ALL
            .into_iter()
            .filter(|item| item.matches(query))
            .collect();
        let content: Element<'_, Message> = if query.is_empty() {
            row![
                column![
                    section("EVERGREEN"),
                    entry(Entry::About),
                    text(if self.menu.about {
                        concat!("Version ", env!("CARGO_PKG_VERSION"))
                    } else {
                        ""
                    })
                    .size(13)
                ],
                rule::vertical(1),
                column![section("PANEL"), entry(Entry::Dismiss), entry(Entry::Exit)]
            ]
            .height(94)
            .spacing(12)
            .into()
        } else {
            if matches.is_empty() {
                text("No matches").size(14).into()
            } else {
                column(matches.iter().map(|&item| entry(item).into())).into()
            }
        };
        let mut search = text_input("Search menu", query)
            .id(QUERY)
            .size(15)
            .padding(9)
            .style(|theme, status| {
                let mut style = text_input::default(theme, status);
                style.background = Color::from_rgb8(25, 25, 25).into();
                style.border.color = if matches!(status, text_input::Status::Focused { .. }) {
                    Color::from_rgb8(191, 213, 242)
                } else {
                    Color::from_rgb8(92, 92, 92)
                };
                style
            })
            .on_input(Message::Search);
        // Enter only dispatches an unambiguous entry. Never submit queries to providers.
        if let [only] = matches.as_slice() {
            search = search.on_submit(Message::Activate(*only));
        }
        container(column![content, space::vertical(), search])
            .padding(14)
            .width(Fill)
            .height(Fill)
            .style(|_| container::Style::default().background(Color::from_rgb8(35, 35, 35)))
            .into()
    }
}

fn stripe(width: u32) -> Element<'static, Message> {
    container(space::horizontal())
        .width(width)
        .height(3)
        .style(|_| container::Style::default().background(Color::WHITE))
        .into()
}

fn section(label: &'static str) -> Element<'static, Message> {
    container(text(label).size(12).color(Color::from_rgb8(190, 190, 190)))
        .padding([6, 8])
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_stays_within_menu_entries() {
        assert!(Entry::About.matches("EVER"));
        for miss in ["notes.txt", "https://example.org", "; exit"] {
            assert!(!Entry::ALL.iter().any(|entry| entry.matches(miss)));
        }
    }

    #[test]
    fn output_changes_keep_one_bar_and_discard_a_lost_menu() {
        let mut panel = Panel::new(shell::channel().1);
        let _ = panel.update(Message::OutputAdded(7));
        let _ = panel.update(Message::Toggle);
        let _ = panel.update(Message::Search("close".into()));
        for id in [9, 7, 9] {
            let _ = panel.update(Message::OutputAdded(id));
        }
        assert_eq!(panel.outputs, [7, 9]);
        let _ = panel.update(Message::OutputRemoved(9));
        assert_eq!(panel.menu.query, "close");
        let _ = panel.update(Message::OutputRemoved(7));
        assert!(panel.menu.popup.is_none() && panel.menu.query.is_empty());
        let _ = panel.update(Message::Toggle);
        assert!(panel.menu.popup.is_none());
        let _ = panel.update(Message::OutputAdded(11));
        let _ = panel.update(Message::Toggle);
        assert_eq!(panel.outputs, [11]);
        assert!(panel.menu.popup.is_some());
    }

    #[test]
    fn escape_clears_before_closing() {
        let mut panel = Panel::new(shell::channel().1);
        let _ = panel.update(Message::OutputAdded(1));
        let _ = panel.update(Message::Toggle);
        let _ = panel.update(Message::Search("close".into()));
        let _ = panel.update(Message::Escape);
        assert!(panel.menu.query.is_empty());
        assert!(panel.menu.popup.is_some());
        let _ = panel.update(Message::Escape);
        assert!(panel.menu.popup.is_none());
    }
}
