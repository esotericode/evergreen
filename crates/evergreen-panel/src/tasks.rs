// SPDX-License-Identifier: GPL-3.0-or-later
//! A panel only displays manager-confirmed windows. Each click captures the
//! handle and revision at button-down, before a later redraw can reuse a slot.
use crate::Message;
use evergreen_state::{self as wire, Activate, Event, View};
use iced::futures::SinkExt;
use iced::{
    Color, Element, Fill, Task, alignment, mouse,
    widget::{container, mouse_area, row, scrollable, space, text},
};
use std::{io, os::unix::net::UnixStream};
use tokio::sync::mpsc;

#[derive(Clone, Debug)]
pub enum Change {
    Connected(mpsc::Sender<Activate>),
    View(View),
    Activate(Activate),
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

#[derive(Default)]
pub struct Tasks {
    view: Option<View>,
    sender: Option<mpsc::Sender<Activate>>,
}

impl Tasks {
    pub fn update(&mut self, change: Change) {
        match change {
            Change::Connected(sender) => self.sender = Some(sender),
            Change::View(view) => self.view = Some(view),
            Change::Activate(command) => {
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
        for window in &view.state.windows {
            let label = if !window.title.trim().is_empty() {
                &*window.title
            } else if !window.app_id.is_empty() {
                &*window.app_id
            } else {
                "Untitled"
            };
            let active = window.focused;
            let label = text(label)
                .size(13)
                .wrapping(text::Wrapping::None)
                .width(Fill);
            let item = container(container(label).width(Fill).clip(true))
                .width(188)
                .height(32)
                .align_y(alignment::Vertical::Center)
                .clip(true)
                .padding([0, 10])
                .style(move |_| {
                    let tone = if active { 62 } else { 43 };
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
            if view.state.can_activate {
                target = target
                    .interaction(mouse::Interaction::Pointer)
                    .on_press(Message::Tasks(Change::Activate(view.action(window.handle))));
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
