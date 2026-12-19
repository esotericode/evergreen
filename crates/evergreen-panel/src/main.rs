// SPDX-License-Identifier: GPL-3.0-or-later
use chrono::Local;
use iced::{
    Alignment, Border, Color, Element, Event, Fill, Font, Subscription, Task, Theme, event,
    keyboard,
    widget::{button, column, container, operation, row, rule, space, text, text_input},
    window,
};
use iced_exwlshell::reexport::core::input_method;
use iced_exwlshell::{
    daemon,
    reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings},
    settings::{ExWlSettings, LayerShellSettings},
    to_exwlshell_message,
};
use std::time::Duration;

const HEIGHT: u32 = 44;
const QUERY: &str = "menu-search";

fn main() -> Result<(), iced_exwlshell::Error> {
    daemon(
        Panel::new,
        || "evergreen-panel".to_owned(),
        Panel::update,
        Panel::view,
    )
    .theme(Theme::Dark)
    .subscription(Panel::subscription)
    .wl_settings(ExWlSettings {
        layer_settings: LayerShellSettings {
            anchor: Anchor::Left | Anchor::Right | Anchor::Bottom,
            layer: Layer::Top,
            size: LayerSize::fill_width(HEIGHT),
            exclusive_zone: HEIGHT as i32,
            keyboard_interactivity: KeyboardInteractivity::None,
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
    Toggle,
    Trace(&'static str),
    Opened(window::Id),
    Closed(window::Id),
    Search(String),
    Activate(Entry),
    Escape,
    Tick(String),
}

#[derive(Default)]
struct Menu {
    popup: Option<window::Id>,
    query: String,
    about: bool,
}

struct Panel {
    menu: Menu,
    clock: String,
    trace: bool,
}

fn clock() -> String {
    Local::now().format("%H:%M").to_string()
}

impl Panel {
    fn new() -> Self {
        Self {
            menu: Menu::default(),
            clock: clock(),
            trace: std::env::args().any(|arg| arg == "--trace"),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(|| {
                iced::futures::stream::unfold((), |()| async {
                    // Sleep until the minute changes. Recompute after each wake to avoid drift.
                    let now = Local::now().timestamp_millis();
                    let remaining = 60_000 - now.rem_euclid(60_000);
                    tokio::time::sleep(Duration::from_millis(remaining as u64)).await;
                    Some((Message::Tick(clock()), ()))
                })
            }),
            window::open_events().map(Message::Opened),
            window::close_events().map(Message::Closed),
            event::listen_with(|event, _, _| match event {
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
                _ => None,
            }),
        ])
    }

    fn dismiss(&mut self) -> Task<Message> {
        let old = std::mem::take(&mut self.menu);
        old.popup.map_or_else(Task::none, window::close)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Toggle if self.menu.popup.is_some() => return self.dismiss(),
            Message::Toggle => {
                // A transient layer above the reserved work area takes focus only while open.
                let (id, task) = Message::layershell_open(NewLayerShellSettings {
                    size: LayerSize::px(386, 178),
                    layer: Layer::Top,
                    anchor: Anchor::Bottom | Anchor::Left,
                    margin: Some(Margin {
                        left: 6,
                        bottom: 6,
                        ..Default::default()
                    }),
                    exclusive_zone: Some(0),
                    keyboard_interactivity: KeyboardInteractivity::Exclusive,
                    namespace: Some("evergreen-menu".into()),
                    ..Default::default()
                });
                self.menu.popup = Some(id);
                return task;
            }
            Message::Opened(id) if Some(id) == self.menu.popup => return operation::focus(QUERY),
            Message::Closed(id) if Some(id) == self.menu.popup => self.menu = Menu::default(),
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
                return operation::focus(QUERY);
            }
            Message::Escape => return self.dismiss(),
            Message::Trace(event) if self.trace => println!("{event}"),
            Message::Tick(value) => self.clock = value,
            _ => {}
        }
        Task::none()
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        if self.menu.popup == Some(id) {
            return self.menu_view();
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
                _ if self.menu.popup.is_some() => 63,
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

        container(
            row![
                launcher,
                space::horizontal(),
                container(text(&self.clock).size(14)).padding([0, 10])
            ]
            .align_y(Alignment::Center),
        )
        .padding([0, 6])
        .center_y(Fill)
        .width(Fill)
        .style(|_| container::Style::default().background(Color::from_rgb8(26, 26, 26)))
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
    fn escape_clears_before_closing() {
        let mut panel = Panel {
            menu: Menu::default(),
            clock: String::new(),
            trace: false,
        };
        let _ = panel.update(Message::Toggle);
        let _ = panel.update(Message::Search("close".into()));
        let _ = panel.update(Message::Escape);
        assert!(panel.menu.query.is_empty());
        assert!(panel.menu.popup.is_some());
        let _ = panel.update(Message::Escape);
        assert!(panel.menu.popup.is_none());
    }
}
