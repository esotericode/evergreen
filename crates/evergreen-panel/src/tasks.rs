// SPDX-License-Identifier: GPL-3.0-or-later
//! A panel only displays manager-confirmed windows. Each click captures the
//! handle and revision at button-down, before a later redraw can reuse a slot.
use crate::Message;
use evergreen_state::{self as wire, Event, TaskPress, View};
use iced::futures::SinkExt;
use iced::{
    Color, Element, Fill, Task, alignment, mouse,
    widget::{container, mouse_area, row, scrollable, space, text},
};
use std::{collections::HashMap, io, os::unix::net::UnixStream};
use tokio::sync::mpsc;

#[derive(Clone, Debug)]
pub enum Change {
    Connected(mpsc::Sender<TaskPress>),
    View(View),
    TaskPress(TaskPress),
    Disconnected,
}

pub fn endpoint() -> Option<UnixStream> {
    std::env::args()
        .any(|arg| arg == "--panel-state")
        .then(|| UnixStream::from(wire::inherited().expect("missing private panel endpoint")))
}

pub fn start(endpoint: Option<&UnixStream>) -> Task<Message> {
    let Some(endpoint) = endpoint else {
        return Task::none();
    };
    let stream = endpoint.try_clone();
    let trace = std::env::args().any(|arg| arg == "--trace-state");
    Task::run(
        iced::stream::channel(2, async move |mut output| {
            let run = async {
                let stream = stream?;
                stream.set_nonblocking(true)?;
                let mut peer = tokio::net::UnixStream::from_std(stream)?;
                wire::handshake(&mut peer).await?;
                let (mut reader, mut writer) = peer.split();
                let (actions, mut requests) = mpsc::channel(4);
                output
                    .send(Change::Connected(actions))
                    .await
                    .map_err(|_| io::ErrorKind::BrokenPipe)?;
                let send = async {
                    while let Some(command) = requests.recv().await {
                        wire::send(&mut writer, &command).await?;
                    }
                    Ok::<(), io::Error>(())
                };
                let receive = async {
                    let mut last = None;
                    loop {
                        let event: Event = wire::read(&mut reader).await?;
                        if let Event::Result { accepted, .. } = event {
                            if trace {
                                wire::trace_line(format_args!("panel action accepted={accepted}"));
                            }
                            continue;
                        }
                        let kind = if matches!(event, Event::Snapshot { .. }) {
                            "snapshot"
                        } else {
                            "update"
                        };
                        let view = View::apply(last.as_ref(), event)?;
                        if trace {
                            let state = &view.state;
                            let focus = state
                                .windows
                                .iter()
                                .position(|w| w.focused)
                                .map_or(0, |i| i + 1);
                            wire::trace_line(format_args!(
                                "panel {kind} count={} focus={} revision={}",
                                state.windows.len(),
                                focus,
                                state.revision
                            ));
                        }
                        output
                            .send(Change::View(view.clone()))
                            .await
                            .map_err(|_| io::ErrorKind::BrokenPipe)?;
                        last = Some(view);
                    }
                };
                tokio::select! { result=send=>result,result=receive=>result }
            };
            if run.await.is_err() {
                let _ = output.send(Change::Disconnected).await;
            }
        }),
        Message::Tasks,
    )
}

fn label<'a>(title: &'a str, app_id: &'a str) -> &'a str {
    [title, app_id]
        .into_iter()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("Untitled")
}

// Display positions only. Recompute in manager order on every snapshot and
// update so a new panel gets the same numbers without storing document names.
fn duplicate_numbers<'a>(labels: impl ExactSizeIterator<Item = &'a str>) -> Vec<Option<usize>> {
    let mut numbers = vec![None; labels.len()];
    let mut groups = HashMap::new();
    for (index, label) in labels.enumerate() {
        let (first, count) = groups.entry(label).or_insert((index, 0));
        *count += 1;
        if *count > 1 {
            numbers[*first] = Some(1);
            numbers[index] = Some(*count);
        }
    }
    numbers
}

#[derive(Default)]
pub struct Tasks {
    view: Option<View>,
    numbers: Vec<Option<usize>>,
    sender: Option<mpsc::Sender<TaskPress>>,
}

impl Tasks {
    pub fn update(&mut self, change: Change) {
        match change {
            Change::Connected(sender) => self.sender = Some(sender),
            Change::View(view) => {
                self.numbers = duplicate_numbers(
                    view.state
                        .windows
                        .iter()
                        .map(|w| label(&w.title, &w.app_id)),
                );
                self.view = Some(view);
            }
            Change::TaskPress(command) => {
                if let Some(sender) = &self.sender {
                    let _ = sender.try_send(command);
                }
            }
            Change::Disconnected => {
                // Standalone panels never subscribe. In a supervised session
                // a nonzero exit asks the launcher for a fresh connection.
                eprintln!("Lost private manager connection");
                std::process::exit(1);
            }
        }
    }

    pub fn buttons(&self) -> Element<'_, Message> {
        let Some(view) = &self.view else {
            return space::horizontal().into();
        };
        let mut buttons = row![].spacing(5);
        for (window, number) in view.state.windows.iter().zip(&self.numbers) {
            let active = window.focused;
            let minimized = window.minimized;
            let title = text(label(&window.title, &window.app_id))
                .size(13)
                .wrapping(text::Wrapping::None)
                .width(Fill);
            // Reserve the number's space independently of title length and
            // text direction. The entire row remains one activation target.
            let mut content = row![].align_y(alignment::Vertical::Center).spacing(6);
            if minimized {
                let dash = container(space::horizontal())
                    .width(10)
                    .height(2)
                    .style(|_| {
                        container::Style::default().background(Color::from_rgb8(190, 190, 190))
                    });
                content = content.push(dash);
            }
            content = content.push(container(title).width(Fill).clip(true));
            if let Some(number) = number {
                let badge = container(text(number.to_string()).size(12).color(Color::WHITE))
                    .height(18)
                    .padding([0, 6])
                    .align_y(alignment::Vertical::Center)
                    .style(|_| container::Style {
                        background: Some(Color::from_rgb8(83, 83, 83).into()),
                        border: iced::Border::default().rounded(5),
                        ..Default::default()
                    });
                content = content.push(badge);
            }
            let item = container(content)
                .width(188)
                .height(32)
                .align_y(alignment::Vertical::Center)
                .clip(true)
                .padding([0, 10])
                .style(move |_| {
                    let tone = if active {
                        62
                    } else if minimized {
                        34
                    } else {
                        43
                    };
                    container::Style {
                        text_color: Some(if active {
                            Color::WHITE
                        } else {
                            Color::from_rgb8(222, 222, 222)
                        }),
                        border: iced::Border {
                            color: if active {
                                Color::from_rgb8(168, 194, 222)
                            } else {
                                Color::from_rgb8(69, 69, 69)
                            },
                            width: 1.,
                            radius: 5.into(),
                        },
                        ..Default::default()
                    }
                    .background(Color::from_rgb8(tone, tone, tone))
                });
            let mut target = mouse_area(item);
            if view.state.can_press {
                target = target
                    .interaction(mouse::Interaction::Pointer)
                    .on_press(Message::Tasks(Change::TaskPress(
                        view.action(window.handle),
                    )));
            }
            buttons = buttons.push(target);
        }
        if view.state.overflow {
            buttons = buttons.push(text("More windows").size(13));
        }
        container(
            scrollable(buttons)
                .direction(scrollable::Direction::Horizontal(Default::default()))
                .width(Fill),
        )
        .padding([0, 8])
        .width(Fill)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_button_order_within_each_matching_label() {
        let labels = ["Draft", "Notes", "Draft", "Plan", "Notes", "Draft"];
        assert_eq!(
            duplicate_numbers(labels.into_iter()),
            [Some(1), Some(1), Some(2), None, Some(2), Some(3)]
        );
        let mut renamed = labels;
        renamed[1] = "Summary";
        assert_eq!(
            duplicate_numbers(renamed.into_iter()),
            [Some(1), None, Some(2), None, None, Some(3)]
        );
    }

    #[test]
    fn matching_uses_the_visible_label_including_fallbacks() {
        let labels = [
            label(" Draft ", "editor"),
            label("Draft", "viewer"),
            label(" ", " editor "),
            label("editor", "viewer"),
            label("", " "),
            label("", ""),
        ];
        assert_eq!(
            labels,
            ["Draft", "Draft", "editor", "editor", "Untitled", "Untitled"]
        );
        assert_eq!(
            duplicate_numbers(labels.into_iter()),
            [Some(1), Some(2), Some(1), Some(2), Some(1), Some(2)]
        );
    }
}
