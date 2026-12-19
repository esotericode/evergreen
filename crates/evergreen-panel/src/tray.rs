// SPDX-License-Identifier: GPL-3.0-or-later
//! A private StatusNotifierWatcher with a bounded asynchronous host.
mod host;
mod icon;
mod watcher;
use crate::Message;
use iced::{
    Alignment::Center,
    Border, Color, Element, Task,
    futures::SinkExt,
    mouse,
    widget::{container, image, mouse_area, row, text},
};
use icon::Icon;
use tokio::sync::mpsc;

const ITEM: &str = "org.kde.StatusNotifierItem";

#[derive(Debug, Clone)]
pub enum Change {
    Connected(mpsc::Sender<u64>),
    Icons(Vec<(u64, Icon)>),
    Unavailable,
    Enter(u64),
    Leave(u64),
    Press(u64),
    Release(u64),
}

#[derive(Default)]
pub struct Tray {
    items: Vec<(u64, Icon)>,
    commands: Option<mpsc::Sender<u64>>,
    failed: bool,
    hover: Option<u64>,
    pressed: Option<u64>,
}

impl Tray {
    pub fn update(&mut self, change: Change) {
        match change {
            Change::Connected(sender) => self.commands = Some(sender),
            Change::Icons(items) => {
                // Cancel a held press when registration changes move its target.
                if !self
                    .items
                    .iter()
                    .map(|(id, _)| id)
                    .eq(items.iter().map(|(id, _)| id))
                {
                    self.cancel();
                }
                self.items = items;
            }
            Change::Unavailable => {
                self.items.clear();
                self.commands = None;
                self.failed = true;
            }
            Change::Enter(id) => self.hover = Some(id),
            Change::Leave(id) => {
                if self.hover == Some(id) {
                    self.hover = None;
                }
                if self.pressed == Some(id) {
                    self.pressed = None;
                }
            }
            Change::Press(id) => self.pressed = Some(id),
            Change::Release(id) => {
                if self.pressed.take() == Some(id)
                    && self.items.iter().any(|(key, _)| *key == id)
                    && let Some(sender) = &self.commands
                {
                    let _ = sender.try_send(id);
                }
            }
        }
    }

    pub fn cancel(&mut self) {
        self.pressed = None;
        self.hover = None;
    }

    pub fn view(&self, compact: bool, enabled: bool) -> Option<Element<'_, Message>> {
        if self.failed {
            return Some(
                text("Tray unavailable")
                    .size(13)
                    .color(Color::from_rgb8(255, 176, 132))
                    .into(),
            );
        }
        if self.items.is_empty() {
            return None;
        }
        let mut items = row![].align_y(Center);
        let capacity = if compact { 2 } else { 5 };
        for (id, icon) in self.items.iter().take(capacity) {
            let id = *id;
            let tone = if self.pressed == Some(id) {
                72
            } else if self.hover == Some(id) {
                57
            } else {
                26
            };
            let content: Element<'_, Message> = if let Some(handle) = &icon.image {
                image(handle.clone()).width(20).height(20).into()
            } else if icon.unavailable {
                text("!")
                    .size(16)
                    .color(Color::from_rgb8(255, 176, 132))
                    .into()
            } else {
                text("·").size(18).into()
            };
            let attention = icon.attention;
            let icon = container(content)
                .center_x(28)
                .center_y(32)
                .style(move |_| {
                    container::Style {
                        border: Border::default()
                            .rounded(4)
                            .width(if attention { 1 } else { 0 })
                            .color(Color::from_rgb8(255, 196, 122)),
                        ..Default::default()
                    }
                    .background(Color::from_rgb8(tone, tone, tone))
                });
            // Let the enclosing dismissal surface handle clicks during a menu.
            if !enabled {
                items = items.push(icon);
                continue;
            }
            items = items.push(
                mouse_area(icon)
                    .interaction(mouse::Interaction::Pointer)
                    .on_enter(Message::Tray(Change::Enter(id)))
                    .on_exit(Message::Tray(Change::Leave(id)))
                    .on_press(Message::Tray(Change::Press(id)))
                    .on_release(Message::Tray(Change::Release(id))),
            );
        }
        if self.items.len() > capacity {
            items = items.push(text(format!("+{}", self.items.len() - capacity)).size(13));
        }
        Some(items.into())
    }
}

// Never claim a name on an inherited desktop bus in standalone panel probes.
pub fn start(supervised: bool) -> Task<Message> {
    if !supervised {
        return Task::none();
    }
    Task::run(
        iced::stream::channel(2, async |mut output| {
            if host::run(&mut output).await.is_err() {
                let _ = output.send(Change::Unavailable).await;
            }
        }),
        Message::Tray,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replacement_or_pointer_exit_cancels_activation() {
        let mut tray = Tray::default();
        let (sender, mut actions) = mpsc::channel(2);
        tray.update(Change::Connected(sender));
        tray.update(Change::Icons(vec![(1, Icon::default())]));
        tray.update(Change::Press(1));
        tray.update(Change::Icons(vec![(2, Icon::default())]));
        tray.update(Change::Release(2));
        tray.update(Change::Press(2));
        tray.update(Change::Leave(2));
        tray.update(Change::Release(2));
        assert!(actions.try_recv().is_err());
        tray.update(Change::Press(2));
        tray.update(Change::Icons(vec![(2, Icon::default())]));
        tray.update(Change::Release(2));
        assert_eq!(actions.try_recv().unwrap(), 2);
    }
}
