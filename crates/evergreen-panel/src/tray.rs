// SPDX-License-Identifier: GPL-3.0-or-later
//! A private StatusNotifierWatcher with a bounded asynchronous host.
pub mod app_menu;
mod dbusmenu;
mod host;
mod icon;
mod identity;
mod menu;
mod watcher;
use crate::{Message, applications::Catalog, direction::Direction, kept::Kept};
use app_menu::Pending;
pub use dbusmenu::Answer;
use evergreen_settings::{lists::HIDDEN_ICONS, theme};
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill, Task,
    futures::SinkExt,
    mouse,
    widget::{button, column, container, image, mouse_area, selector, space, text},
};
use icon::Icon;
pub use icon::installed;
pub use menu::{Action, Menu};
use menu::{Groups, Target};
use tokio::sync::mpsc;

const ITEM: &str = "org.kde.StatusNotifierItem";

#[derive(Debug)]
pub enum Command {
    Activate(u64),
    /// Read the menu of an icon until the other end of the channel is gone.
    Menu(u64, u64, mpsc::Receiver<dbusmenu::Request>),
}

#[derive(Debug, Clone)]
pub enum Change {
    Connected(mpsc::Sender<Command>),
    Icons(Vec<(u64, Icon)>),
    Unavailable,
    /// What the application says about the menu with this token.
    Menu(u64, Answer),
    ActionFailed,
    /// The icon has nothing to activate. Its menu opens instead.
    MenuOnly(u64),
    Enter(u64),
    Leave(u64),
    Press(u64),
    Release(u64),
}

/// A click may take time or make the program quit before it replies.
/// Only an explicit refusal tells us the action failed.
fn refused(error: &zbus::Error) -> bool {
    use zbus::DBusError;
    let definite = |name: &str| {
        !matches!(
            name,
            "org.freedesktop.DBus.Error.NoReply"
                | "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
                | "org.freedesktop.DBus.Error.Disconnected"
                | "org.freedesktop.DBus.Error.Timeout"
                | "org.freedesktop.DBus.Error.TimedOut"
        )
    };
    match error {
        zbus::Error::MethodError(name, ..) => definite(name.as_str()),
        zbus::Error::FDO(error) => definite(error.name().as_str()),
        _ => false,
    }
}

/// What a finished click on an icon did or asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Click {
    None,
    Activated,
    Failed,
    Menu(u64),
}

pub struct Tray {
    bell: bool,
    /// The network and volume buttons.
    system: bool,
    /// Its button is only there if the computer has an adapter.
    pub bluetooth: bool,
    /// Only there if the computer has one.
    pub battery: bool,
    items: Vec<(u64, Icon)>,
    /// The icons behind the arrow by the user's wish, oldest first.
    hidden: Vec<String>,
    kept: Kept,
    commands: Option<mpsc::Sender<Command>>,
    pending: Option<Pending>,
    /// This menu opens as soon as the taskbar takes clicks again.
    pub late: Option<u64>,
    token: u64,
    failed: bool,
    hover: Option<u64>,
    pressed: Option<u64>,
}

impl Default for Tray {
    fn default() -> Self {
        Self {
            bell: false,
            system: false,
            bluetooth: false,
            battery: false,
            items: Vec::new(),
            hidden: Vec::new(),
            kept: Kept::new(&HIDDEN_ICONS),
            commands: None,
            pending: None,
            late: None,
            token: 0,
            failed: false,
            hover: None,
            pressed: None,
        }
    }
}

impl Tray {
    pub fn new(bell: bool, system: bool) -> Self {
        Self {
            bell,
            system,
            ..Self::default()
        }
    }

    fn sort(&mut self) {
        for (_, icon) in &mut self.items {
            let name = icon.identity.as_ref();
            icon.tucked = name.is_some_and(|name| self.hidden.contains(name));
        }
    }

    pub fn read(&mut self, old: &Catalog, new: &Catalog, loaded: bool) {
        self.kept
            .read(old.hidden_icons.as_ref(), new.hidden_icons.as_ref(), loaded);
        if !self.kept.saving() {
            self.restore();
        }
    }

    fn restore(&mut self) {
        self.hidden = self.kept.stored().cloned().unwrap_or_default();
        self.sort();
    }

    /// Whether the user keeps an icon behind the arrow. No answer if the
    /// choice would change nothing or could not be kept.
    pub fn tucked(&self, id: u64, compact: bool) -> Option<bool> {
        let icon = self.icon(id)?;
        icon.identity.as_ref()?;
        let shown = || {
            let groups = Groups::new(&self.items, compact);
            groups.bar.contains(&Target::Item(id))
        };
        (icon.tucked || shown()).then_some(icon.tucked)
    }

    /// Move an icon behind the arrow or back to the taskbar.
    pub fn tuck(&mut self, id: u64) -> Task<Message> {
        let Some(name) = self.icon(id).and_then(|icon| icon.identity.clone()) else {
            return Task::none();
        };
        if let Some(at) = self.hidden.iter().position(|other| *other == name) {
            self.hidden.remove(at);
        } else {
            // Applications that are long gone make room first.
            let extra = (self.hidden.len() + 1).saturating_sub(self.kept.most());
            self.hidden.drain(..extra);
            self.hidden.push(name);
        }
        self.sort();
        self.kept.save(&self.hidden, Message::TraySaved)
    }

    pub fn saved(&mut self, worked: bool, catalog: &Catalog) -> Task<Message> {
        self.kept.saved(worked, catalog.hidden_icons.as_ref());
        if !worked {
            self.restore();
            return Task::none();
        }
        self.kept.save(&self.hidden, Message::TraySaved)
    }

    pub fn update(&mut self, change: Change) -> Click {
        match change {
            Change::Connected(sender) => self.commands = Some(sender),
            Change::Icons(items) => {
                let old = std::mem::replace(&mut self.items, items);
                self.sort();
                // Cancel a held press when registration changes move its target.
                let place = |(id, icon): &(u64, Icon)| (*id, icon.passive, icon.tucked);
                if !old.iter().map(place).eq(self.items.iter().map(place)) {
                    self.cancel();
                }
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
            // The panel opens these.
            Change::Menu(..) => {}
            Change::ActionFailed => return Click::Failed,
            Change::MenuOnly(id) => return Click::Menu(id),
            Change::Press(id) => self.pressed = Some(id),
            Change::Release(id) => {
                if self.pressed.take() == Some(id) {
                    if self.menu_only(id) {
                        return Click::Menu(id);
                    }
                    return if self.activate(id) {
                        Click::Activated
                    } else {
                        Click::Failed
                    };
                }
            }
        }
        Click::None
    }

    pub fn cancel(&mut self) {
        self.pressed = None;
        self.hover = None;
    }

    pub fn activate(&self, id: u64) -> bool {
        self.icon(id).is_some()
            && self
                .commands
                .as_ref()
                .is_some_and(|sender| sender.try_send(Command::Activate(id)).is_ok())
    }

    pub fn menu_only(&self, id: u64) -> bool {
        self.icon(id).is_some_and(|icon| icon.menu_only)
    }

    /// Ask for the menu of an icon. It opens with the first answer.
    pub fn ask(&mut self, id: u64, inset: i32, keyboard: bool) -> bool {
        let (requests, receiver) = mpsc::channel(4);
        self.token += 1;
        self.pending = None;
        if self.icon(id).is_some()
            && let Some(sender) = &self.commands
            && sender
                .try_send(Command::Menu(id, self.token, receiver))
                .is_ok()
        {
            self.pending = Some(Pending {
                item: id,
                token: self.token,
                inset,
                keyboard,
                requests,
            });
        }
        self.pending.is_some()
    }

    /// Nothing may open late, over something else.
    pub fn forget(&mut self) {
        self.pending = None;
        self.late = None;
    }

    pub fn answered(&mut self, token: u64) -> Option<Pending> {
        self.pending.take_if(|pending| pending.token == token)
    }

    pub fn title(&self, id: u64) -> Option<&str> {
        self.icon(id).map(|icon| icon.title.as_str())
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
            .id(cell_id(id, large))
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
            .on_right_press(Message::TrayMenu(id))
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

fn cell_id(id: u64, large: bool) -> String {
    format!("tray-{}{id}", if large { "hidden-" } else { "" })
}

/// Find an icon on the taskbar, as the distance from its end.
pub fn locate(id: u64, dir: Direction, width: i32) -> Task<Message> {
    selector::find(selector::id(cell_id(id, false))).then(move |target| {
        let rect = target.and_then(|target| target.visible_bounds());
        let inset = rect.map(|rect| dir.opposite().inset(width, rect).round() as i32);
        Task::done(Message::TrayMenuAt(id, inset.unwrap_or(12)))
    })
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
    fn a_busy_tray_does_not_claim_to_have_sent_a_click() {
        let mut tray = Tray::default();
        let (sender, _actions) = mpsc::channel(1);
        tray.update(Change::Connected(sender));
        tray.update(Change::Icons(vec![(1, Icon::default())]));
        assert!(tray.ask(1, 12, true));
        assert!(!tray.ask(1, 12, true));
        tray.update(Change::Press(1));
        assert_eq!(tray.update(Change::Release(1)), Click::Failed);
    }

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
        assert!(matches!(actions.try_recv().unwrap(), Command::Activate(2)));
    }
}
