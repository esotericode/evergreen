// SPDX-License-Identifier: GPL-3.0-or-later
//! A private StatusNotifierWatcher with a bounded asynchronous host.
mod host;
mod icon;
mod menu;
mod watcher;
use crate::{Message, direction::Direction};
use evergreen_settings::theme;
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill, Task,
    futures::SinkExt,
    mouse,
    widget::{button, column, container, image, mouse_area, space, text},
};
use icon::Icon;
pub use icon::installed;
pub use menu::{Action, Menu};
use menu::{Groups, Target};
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
    bell: bool,
    /// The network and volume buttons.
    system: bool,
    /// Its button is only there if the computer has an adapter.
    pub bluetooth: bool,
    /// Only there if the computer has one.
    pub battery: bool,
    items: Vec<(u64, Icon)>,
    commands: Option<mpsc::Sender<u64>>,
    failed: bool,
    hover: Option<u64>,
    pressed: Option<u64>,
}

impl Tray {
    pub fn new(bell: bool, system: bool) -> Self {
        Self {
            bell,
            system,
            ..Self::default()
        }
    }

    pub fn update(&mut self, change: Change) -> bool {
        match change {
            Change::Connected(sender) => self.commands = Some(sender),
            Change::Icons(items) => {
                // Cancel a held press when registration changes move its target.
                if !self
                    .items
                    .iter()
                    .map(|(id, icon)| (id, icon.passive))
                    .eq(items.iter().map(|(id, icon)| (id, icon.passive)))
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
                if self.pressed.take() == Some(id) {
                    self.activate(id);
                    return true;
                }
            }
        }
        false
    }

    pub fn cancel(&mut self) {
        self.pressed = None;
        self.hover = None;
    }

    pub fn activate(&self, id: u64) {
        if self.items.iter().any(|(key, _)| *key == id)
            && let Some(sender) = &self.commands
        {
            let _ = sender.try_send(id);
        }
    }

    fn icon(&self, id: u64) -> Option<&Icon> {
        self.items
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, icon)| icon)
    }

    fn cell(&self, id: u64, selected: bool, enabled: bool, large: bool) -> Element<'_, Message> {
        let Some(icon) = self.icon(id) else {
            return space::horizontal().into();
        };
        let content: Element<'_, Message> = if let Some(handle) = &icon.image {
            image(handle.clone()).width(20).height(20).into()
        } else if icon.unavailable {
            text("!").size(16).color(AMBER).into()
        } else {
            text("·").size(18).into()
        };
        let color = theme::fill(
            if large { theme::SURFACE } else { theme::BAR },
            selected,
            self.hover == Some(id),
            self.pressed == Some(id),
        );
        let attention = icon.attention;
        let cell = container(content)
            .center_x(if large { 36 } else { 28 })
            .center_y(32)
            .style(move |_| {
                container::Style {
                    border: outline(selected, attention),
                    ..Default::default()
                }
                .background(color)
            });
        if !enabled {
            return cell.into();
        }
        mouse_area(cell)
            .interaction(mouse::Interaction::Pointer)
            .on_enter(Message::Tray(Change::Enter(id)))
            .on_exit(Message::Tray(Change::Leave(id)))
            .on_press(Message::Tray(Change::Press(id)))
            .on_release(Message::Tray(Change::Release(id)))
            .into()
    }

    pub fn view(
        &self,
        compact: bool,
        enabled: bool,
        menu: Option<&Menu>,
        dir: Direction,
    ) -> Option<Element<'_, Message>> {
        if self.failed {
            return Some(text("Tray unavailable").size(13).color(AMBER).into());
        }
        if self.items.is_empty() {
            return None;
        }
        let groups = Groups::new(&self.items, compact);
        let mut items = Vec::with_capacity(groups.bar.len());
        for target in groups.bar {
            let focus = menu.is_some_and(|m| !m.expanded && m.selected == target);
            match target {
                Target::More => {
                    let expanded = menu.is_some_and(|m| m.expanded);
                    let attention = groups.attention;
                    let arrow = image(chevron(expanded)).width(14).height(9);
                    let more = button(container(arrow).center_x(28).center_y(32))
                        .padding(0)
                        .on_press_maybe(enabled.then_some(Message::TrayMore))
                        .style(move |_, state| {
                            button::Style {
                                border: outline(focus, attention),
                                ..Default::default()
                            }
                            .with_background(theme::fill(
                                theme::BAR,
                                expanded || focus,
                                state == button::Status::Hovered,
                                state == button::Status::Pressed,
                            ))
                        });
                    items.push(more.into());
                }
                Target::Volume
                | Target::Network
                | Target::Bluetooth
                | Target::Battery
                | Target::Notifications => {
                    unreachable!("system controls are separate from app registrations")
                }
                Target::Item(id) => items.push(self.cell(id, focus, enabled, false)),
            }
        }
        Some(dir.row(items).align_y(Center).into())
    }

    pub fn popup<'a>(&'a self, menu: &Menu, dir: Direction) -> Element<'a, Message> {
        let hidden = &menu.groups.hidden;
        let hovered = self.hover.filter(|id| menu.expanded && hidden.contains(id));
        let target = hovered.map(Target::Item).unwrap_or(menu.selected);
        let label = match target {
            Target::Volume => "Volume".to_owned(),
            Target::Network => "Network".to_owned(),
            Target::Bluetooth => "Bluetooth".to_owned(),
            Target::Battery => "Battery".to_owned(),
            Target::Notifications => "Notifications".to_owned(),
            Target::More => format!("Hidden icons ({})", hidden.len()),
            Target::Item(id) => self
                .icon(id)
                .filter(|icon| !icon.title.is_empty())
                .map(|icon| icon.title.clone())
                .unwrap_or_else(|| format!("Status item {id}")),
        };
        let caption = container(
            text(label)
                .size(14)
                .shaping(text::Shaping::Advanced)
                .wrapping(text::Wrapping::None),
        )
        .width(Fill)
        .align_x(dir.start())
        .center_y(24)
        .clip(true);
        let mut body = column![caption].align_x(dir.start());
        if menu.expanded {
            body = body.push(space::vertical().height(4));
            for chunk in hidden.chunks(menu::COLUMNS) {
                let cells = chunk
                    .iter()
                    .map(|&id| self.cell(id, menu.selected == Target::Item(id), true, true))
                    .collect::<Vec<_>>();
                body = body.push(
                    dir.row(cells)
                        .height(menu::CELL as f32)
                        .align_y(Center)
                        .spacing(5),
                );
            }
        }
        container(body)
            .padding([10, 12])
            .width(Fill)
            .height(Fill)
            .style(crate::popup_style)
            .into()
    }
}

// Keep the same shallow chevron across fonts and output scales.
fn chevron(expanded: bool) -> image::Handle {
    use resvg::tiny_skia::{LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};
    use std::sync::LazyLock;
    static GLYPHS: LazyLock<[image::Handle; 2]> = LazyLock::new(|| {
        [(28., 8.), (8., 28.)].map(|(edge, tip)| {
            let mut path = PathBuilder::new();
            path.move_to(8., edge);
            path.line_to(28., tip);
            path.line_to(48., edge);
            let mut pixmap = Pixmap::new(56, 36).unwrap();
            let stroke = Stroke {
                width: 6.,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(
                &path.finish().unwrap(),
                &Paint::default(),
                &stroke,
                Transform::identity(),
                None,
            );
            let rgba: Vec<_> = pixmap
                .pixels()
                .iter()
                .flat_map(|p| [240, 240, 240, p.alpha()])
                .collect();
            image::Handle::from_rgba(56, 36, rgba)
        })
    });
    GLYPHS[usize::from(expanded)].clone()
}

const AMBER: Color = Color::from_rgb8(255, 196, 122);

fn outline(focus: bool, attention: bool) -> Border {
    if attention && !focus {
        return theme::ring(false).width(1).color(AMBER);
    }
    theme::ring(focus)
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
