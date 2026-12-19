// SPDX-License-Identifier: GPL-3.0-or-later
//! A panel only displays manager-confirmed windows. Each click captures the
//! handle and revision at button-down, before a later redraw can reuse a slot.
use crate::Message;
use evergreen_state::{self as wire, Event, TaskAccess, TaskAction, TaskRequest, View};
use iced::futures::SinkExt;
use iced::{
    Color, Element, Fill, Task, alignment, mouse,
    widget::{
        button, column, container, mouse_area, operation, row, rule, scrollable, selector, space,
        text,
    },
    window,
};
use std::{collections::HashMap, io, os::unix::net::UnixStream};
use tokio::sync::mpsc;

#[derive(Clone, Debug)]
pub enum Change {
    Connected(mpsc::Sender<TaskRequest>),
    View(View),
    Press(TaskRequest),
    DesktopHover(bool),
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
                    .send(Message::Tasks(Change::Connected(actions)))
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
                        if let Event::PanelShortcut(press) = event {
                            output
                                .send(Message::PanelShortcut(press))
                                .await
                                .map_err(|_| io::ErrorKind::BrokenPipe)?;
                            continue;
                        }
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
                            .send(Message::Tasks(Change::View(view.clone())))
                            .await
                            .map_err(|_| io::ErrorKind::BrokenPipe)?;
                        last = Some(view);
                    }
                };
                tokio::select! { result=send=>result,result=receive=>result }
            };
            if run.await.is_err() {
                let _ = output.send(Message::Tasks(Change::Disconnected)).await;
            }
        }),
        std::convert::identity,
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

const STRIP: &str = "task-list";
const BUTTON_WIDTH: f32 = 188.;
const GAP: f32 = 5.;

#[derive(Clone, Copy, Debug)]
pub struct Strip {
    left: f32,
    width: f32,
    offset: f32,
}

impl Strip {
    fn scroll(self) -> Task<Message> {
        operation::scroll_to(
            STRIP,
            scrollable::AbsoluteOffset {
                x: self.offset,
                y: 0.,
            },
        )
    }

    // Scroll only enough to reveal the whole selection. At very small
    // widths keep the start of the label and the focus ring in view.
    fn reveal(&mut self, index: usize) -> i32 {
        let start = index as f32 * (BUTTON_WIDTH + GAP);
        let end = start + BUTTON_WIDTH.min(self.width);
        self.offset = self.offset.clamp((end - self.width).max(0.), start);
        (self.left + start - self.offset).round() as i32
    }
}

pub fn locate_strip(press: wire::PanelShortcut) -> Task<Message> {
    selector::find(selector::id(STRIP)).then(move |target| {
        let Some(selector::Target::Scrollable {
            bounds,
            translation,
            ..
        }) = target
        else {
            return Task::none();
        };
        Task::done(Message::TaskList(
            press,
            Strip {
                left: bounds.x,
                width: bounds.width,
                offset: translation.x,
            },
        ))
    })
}

fn button_id(handle: u64) -> String {
    format!("task-{handle}")
}

// Query only on demand. The visible bounds include horizontal scrolling
// and the actual launcher width for this font and scale.
pub fn locate(request: TaskRequest) -> Task<Message> {
    selector::find(selector::id(button_id(request.handle))).then(move |target| {
        match target.and_then(|t| t.visible_bounds()) {
            Some(rect) => Task::done(Message::TaskMenuAt(request, rect.x.round() as i32)),
            None => Task::none(),
        }
    })
}

// Keep the opening view until River returns focus. Never infer a target
// from the current button position, title or focused application.
pub struct Menu {
    origin: View,
    index: usize,
    strip: Option<Strip>,
    commands: bool,
    pub selected: Option<TaskAction>,
}

impl Menu {
    pub fn showing_commands(&self) -> bool {
        self.commands
    }

    pub fn show_commands(&mut self) {
        self.commands = true;
    }

    pub fn activation(&self) -> Option<TaskAction> {
        if self.commands {
            self.selected
        } else {
            // Re-selecting the active window should never toggle minimize.
            (!self.target().focused).then_some(TaskAction::Press)
        }
    }

    fn target(&self) -> &wire::Window {
        &self.origin.state.windows[self.index]
    }

    fn matches(&self, view: &View) -> bool {
        view.generation == self.origin.generation && self.origin.state.same_windows(&view.state)
    }

    fn entries(&self) -> impl Iterator<Item = (&'static str, TaskAction)> {
        let w = self.target();
        [
            (!w.focused).then_some((
                if w.minimized { "Restore" } else { "Activate" },
                TaskAction::Press,
            )),
            (!w.minimized).then_some(("Minimize", TaskAction::Minimize)),
            Some(("Close", TaskAction::Close)),
        ]
        .into_iter()
        .flatten()
    }

    pub fn height(&self) -> u32 {
        if self.commands {
            42 + 32 * self.entries().count() as u32
        } else {
            64
        }
    }

    pub fn width(&self) -> u32 {
        if self.strip.is_some() { 256 } else { 208 }
    }

    pub fn reveal(&mut self) -> (i32, Task<Message>) {
        let strip = self.strip.as_mut().expect("keyboard task list");
        let x = strip.reveal(self.index);
        (x, strip.scroll())
    }

    pub fn step(&mut self, key: iced::keyboard::key::Named) {
        use iced::keyboard::key::Named::*;
        let count = self.origin.state.windows.len();
        self.index = match key {
            ArrowLeft | ArrowUp => (self.index + count - 1) % count,
            ArrowRight | ArrowDown => (self.index + 1) % count,
            Home => 0,
            End => count - 1,
            _ => self.index,
        };
    }

    pub fn navigate(&mut self, down: bool) {
        let mut actions: Vec<_> = self.entries().map(|(_, action)| action).collect();
        if !down {
            actions.reverse();
        }
        let next = actions
            .iter()
            .position(|&a| Some(a) == self.selected)
            .map_or(0, |index| (index + 1) % actions.len());
        self.selected = Some(actions[next]);
    }
}

struct Pending {
    menu: Menu,
    action: TaskAction,
    chosen: std::time::Instant,
}

#[derive(Default)]
pub struct Tasks {
    view: Option<View>,
    numbers: Vec<Option<usize>>,
    sender: Option<mpsc::Sender<TaskRequest>>,
    pending: Option<Pending>,
    desktop_hover: bool,
}

impl Tasks {
    pub fn access(&self) -> Option<TaskAccess> {
        self.view.as_ref().map(|view| view.state.access)
    }

    pub fn accepts(&self, press: wire::PanelShortcut) -> bool {
        self.view.as_ref().is_some_and(|view| press.matches(view))
    }

    // A cancelled traversal may have scrolled the original window out
    // of view. Resolve its current position by handle in case a task left.
    pub fn restore_scroll(&self, menu: &Menu) -> Task<Message> {
        if let Some(mut strip) = menu.strip
            && let Some(view) = &self.view
            && view.generation == menu.origin.generation
            && let Some(original) = menu.origin.state.windows.iter().find(|w| w.focused)
            && let Some(index) = view
                .state
                .windows
                .iter()
                .position(|w| w.handle == original.handle)
        {
            strip.reveal(index);
            return strip.scroll();
        }
        Task::none()
    }

    pub fn keyboard(&self, press: wire::PanelShortcut, strip: Strip) -> Option<Menu> {
        let view = self.view.as_ref()?;
        if !press.matches(view) || view.state.windows.is_empty() || strip.width <= 0. {
            return None;
        }
        Some(Menu {
            origin: view.clone(),
            index: view
                .state
                .windows
                .iter()
                .position(|w| w.focused)
                .unwrap_or(0),
            strip: Some(strip),
            commands: false,
            selected: None,
        })
    }

    fn send(&self, command: TaskRequest) {
        if let Some(sender) = &self.sender {
            let _ = sender.try_send(command);
        }
    }

    pub fn open(&self, request: TaskRequest) -> Option<Menu> {
        let view = self.view.as_ref()?;
        if view.state.access != TaskAccess::Available || request != view.action(request.handle) {
            return None;
        }
        let index = view
            .state
            .windows
            .iter()
            .position(|w| w.handle == request.handle)?;
        Some(Menu {
            origin: view.clone(),
            index,
            strip: None,
            commands: true,
            selected: None,
        })
    }

    pub fn choose(&mut self, menu: Menu, action: TaskAction) {
        if self
            .view
            .as_ref()
            .is_some_and(|v| v.state.access == TaskAccess::OnDemand && menu.matches(v))
            && menu.entries().any(|(_, allowed)| action == allowed)
        {
            self.pending = Some(Pending {
                menu,
                action,
                chosen: std::time::Instant::now(),
            });
        }
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    // An on-demand menu temporarily takes keyboard focus. The manager
    // still rejects every action while a layer has it. Send exactly once,
    // on the first matching return to the original application state.
    fn resume(&mut self, view: &View) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        if pending.chosen.elapsed() > std::time::Duration::from_secs(1)
            || !pending.menu.matches(view)
        {
            return;
        }
        if view.state.access == TaskAccess::OnDemand {
            self.pending = Some(pending);
        } else if view.state.access == TaskAccess::Available
            && pending.menu.origin.state.same_focus(&view.state)
        {
            self.send(
                view.action(pending.menu.target().handle)
                    .with_action(pending.action),
            );
        }
    }

    pub fn update(&mut self, change: Change, menu: Option<&Menu>) -> bool {
        match change {
            Change::Connected(sender) => self.sender = Some(sender),
            Change::View(view) => {
                // A coalesced snapshot can hide a lock or intervening focus change.
                let skipped = self.view.as_ref().is_some_and(|last| {
                    last.state.revision.checked_add(1) != Some(view.state.revision)
                });
                if skipped {
                    self.cancel();
                } else {
                    self.resume(&view);
                }
                let dismiss = menu.is_some_and(|m| {
                    // A label update can arrive before the layer gets focus.
                    let opening = view.state.access == TaskAccess::Available
                        && self
                            .view
                            .as_ref()
                            .is_some_and(|v| v.state.access == TaskAccess::Available)
                        && m.origin.state.same_focus(&view.state);
                    skipped
                        || !m.matches(&view)
                        || (!opening && view.state.access != TaskAccess::OnDemand)
                });
                self.numbers = duplicate_numbers(
                    view.state
                        .windows
                        .iter()
                        .map(|w| label(&w.title, &w.app_id)),
                );
                self.view = Some(view);
                return dismiss;
            }
            Change::Press(command) => self.send(command),
            Change::DesktopHover(hover) => self.desktop_hover = hover,
            Change::Disconnected => {
                // Standalone panels never subscribe. In a supervised session
                // a nonzero exit asks the launcher for a fresh connection.
                eprintln!("Lost private manager connection");
                std::process::exit(1);
            }
        }
        false
    }

    pub fn menu(&self, id: window::Id, menu: &Menu) -> Element<'_, Message> {
        let w = &self.view.as_ref().unwrap().state.windows[menu.index];
        let title = text(label(&w.title, &w.app_id))
            .size(13)
            .wrapping(text::Wrapping::None);
        let mut heading = row![container(title).width(Fill).clip(true)]
            .spacing(6)
            .align_y(alignment::Vertical::Center);
        if menu.commands
            && let Some(number) = self.numbers[menu.index]
        {
            heading = heading.push(badge(number));
        }
        if !menu.commands {
            let count = self.numbers.len();
            heading = heading.push(
                text(format!("{} of {count}", menu.index + 1))
                    .size(12)
                    .color(Color::from_rgb8(182, 196, 210)),
            );
        }
        let mut items = column![container(heading).padding([0, 10]).center_y(25)];
        if !menu.commands {
            let hint = if w.minimized { "Restore" } else { "Activate" };
            items = items.push(
                container(row![
                    key_hint("Enter", hint),
                    space::horizontal(),
                    key_hint("Shift+F10", "Menu"),
                ])
                .padding([1, 10])
                .style(|_| container::Style {
                    text_color: Some(Color::from_rgb8(192, 202, 213)),
                    ..Default::default()
                }),
            );
        }
        for (name, action) in menu.entries().filter(|_| menu.commands) {
            if action == TaskAction::Close {
                items = items.push(rule::horizontal(1));
            }
            let selected = menu.selected == Some(action);
            let pointer = menu.selected.is_none();
            let item = button(text(name).size(14))
                .padding([6, 10])
                .width(Fill)
                .height(32)
                .style(move |_, status| {
                    let style = button::Style {
                        text_color: Color::WHITE,
                        border: iced::Border::default().rounded(4),
                        ..Default::default()
                    };
                    if selected
                        || pointer
                            && matches!(status, button::Status::Hovered | button::Status::Pressed)
                    {
                        style.with_background(Color::from_rgb8(65, 76, 90))
                    } else {
                        style
                    }
                })
                .on_press(Message::Choose(id, action));
            items = items.push(mouse_area(item).on_enter(Message::HoverEntry(id)));
        }
        container(items)
            .padding(8)
            .height(Fill)
            .width(Fill)
            .style(|_| {
                container::Style {
                    border: iced::Border {
                        color: Color::from_rgb8(88, 88, 88),
                        width: 1.,
                        radius: 6.into(),
                    },
                    ..Default::default()
                }
                .background(Color::from_rgb8(35, 35, 35))
            })
            .into()
    }

    // The full right edge is clickable, including the bottom corner.
    pub fn desktop(&self) -> Option<Element<'_, Message>> {
        let view = self.view.as_ref()?;
        let enabled = view.state.access == TaskAccess::Available
            && !view.state.overflow
            && (view.state.showing_desktop || view.state.windows.iter().any(|w| !w.minimized));
        let active = view.state.showing_desktop;
        let hover = self.desktop_hover && enabled;
        let edge = container(space::vertical()).width(1).style(move |_| {
            container::Style::default().background(if active {
                Color::from_rgb8(136, 202, 255)
            } else {
                Color::from_rgb8(81, 81, 81)
            })
        });
        let strip = container(edge)
            .width(12)
            .height(crate::HEIGHT as f32)
            .style(move |_| {
                let tone = if hover {
                    72
                } else if active {
                    52
                } else {
                    34
                };
                container::Style::default().background(Color::from_rgb8(tone, tone, tone))
            });
        let mut target = mouse_area(strip)
            .on_enter(Message::Tasks(Change::DesktopHover(true)))
            .on_exit(Message::Tasks(Change::DesktopHover(false)));
        if enabled {
            target = target
                .interaction(mouse::Interaction::Pointer)
                .on_press(Message::Tasks(Change::Press(view.desktop_request())));
        }
        Some(target.into())
    }

    pub fn buttons(&self, menu: Option<&Menu>) -> Element<'_, Message> {
        let Some(view) = &self.view else {
            return space::horizontal().into();
        };
        let mut buttons = row![].spacing(GAP);
        // The background and keyboard layer open asynchronously. Drawing
        // the ring early would invite an arrow key in the application.
        let keyboard =
            menu.filter(|m| m.strip.is_some() && view.state.access == TaskAccess::OnDemand);
        for (window, number) in view.state.windows.iter().zip(&self.numbers) {
            let selected = keyboard.is_some_and(|m| m.target().handle == window.handle);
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
                content = content.push(badge(*number));
            }
            let item = container(content)
                .id(button_id(window.handle))
                .width(BUTTON_WIDTH)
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
                            color: if selected {
                                Color::from_rgb8(136, 202, 255)
                            } else if active {
                                Color::from_rgb8(168, 194, 222)
                            } else {
                                Color::from_rgb8(69, 69, 69)
                            },
                            width: if selected { 2. } else { 1. },
                            radius: 5.into(),
                        },
                        ..Default::default()
                    }
                    .background(Color::from_rgb8(tone, tone, tone))
                });
            let mut target = mouse_area(item);
            if view.state.access == TaskAccess::Available {
                target = target
                    .interaction(mouse::Interaction::Pointer)
                    .on_right_press(Message::TaskMenu(view.action(window.handle)))
                    .on_press(Message::Tasks(Change::Press(view.action(window.handle))));
            }
            buttons = buttons.push(target);
        }
        if view.state.overflow {
            buttons = buttons.push(text("More windows").size(13));
        }
        container(
            scrollable(buttons)
                .id(STRIP)
                .direction(scrollable::Direction::Horizontal(Default::default()))
                .width(Fill),
        )
        .padding([0, 8])
        .width(Fill)
        .into()
    }
}

fn key_hint(key: &'static str, action: &'static str) -> Element<'static, Message> {
    let cap = container(text(key).size(11).color(Color::WHITE))
        .padding([2, 5])
        .style(|_| container::Style {
            background: Some(Color::from_rgb8(62, 62, 62).into()),
            border: iced::Border::default().rounded(4),
            ..Default::default()
        });
    row![cap, text(action).size(12)]
        .spacing(5)
        .align_y(alignment::Vertical::Center)
        .into()
}

fn badge(number: usize) -> Element<'static, Message> {
    container(text(number.to_string()).size(12).color(Color::WHITE))
        .height(18)
        .padding([0, 6])
        .align_y(alignment::Vertical::Center)
        .style(|_| container::Style {
            background: Some(Color::from_rgb8(83, 83, 83).into()),
            border: iced::Border::default().rounded(5),
            ..Default::default()
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn view(revision: u64, access: TaskAccess) -> View {
        View {
            generation: 1,
            state: wire::State {
                revision,
                access,
                windows: vec![wire::Window {
                    handle: 7,
                    title: "Draft".into(),
                    app_id: "editor".into(),
                    parent: None,
                    rect: [20, 30, 640, 480],
                    focused: access == TaskAccess::Available,
                    minimized: false,
                }],
                overflow: false,
                showing_desktop: false,
            }
            .into(),
        }
    }

    fn choose_close() -> (Tasks, mpsc::Receiver<TaskRequest>) {
        let mut tasks = Tasks::default();
        let (tx, rx) = mpsc::channel(4);
        tasks.update(Change::Connected(tx), None);
        let original = view(1, TaskAccess::Available);
        tasks.update(Change::View(original.clone()), None);
        let menu = tasks.open(original.action(7)).unwrap();
        assert_eq!(menu.selected, None);
        assert!(!tasks.update(Change::View(view(2, TaskAccess::OnDemand)), Some(&menu)));
        tasks.choose(menu, TaskAction::Close);
        (tasks, rx)
    }

    #[test]
    fn reveal_scrolls_only_far_enough_for_the_whole_button() {
        let mut strip = Strip {
            left: 137.,
            width: 440.,
            offset: 0.,
        };
        assert_eq!(strip.reveal(1), 330);
        assert_eq!(strip.offset, 0.);
        assert_eq!(strip.reveal(4), 389);
        let last = strip.offset;
        assert_eq!(strip.reveal(3), 196);
        assert_eq!(strip.offset, last);
        assert_eq!(strip.reveal(0), 137);
        assert_eq!(strip.offset, 0.);
        strip.width = 100.;
        assert_eq!(strip.reveal(3), 137);
    }

    #[test]
    fn keyboard_tasks_require_a_current_view_and_never_toggle_the_active_window() {
        let mut tasks = Tasks::default();
        let strip = Strip {
            left: 137.,
            width: 440.,
            offset: 0.,
        };
        let press = wire::PanelShortcut::new(wire::PanelTarget::Tasks, 1, 1);
        assert!(tasks.keyboard(press, strip).is_none());
        let active = view(1, TaskAccess::Available);
        tasks.update(Change::View(active.clone()), None);
        let mut menu = tasks.keyboard(press, strip).unwrap();
        menu.step(iced::keyboard::key::Named::ArrowLeft);
        assert_eq!(menu.activation(), None);
        menu.show_commands();
        assert_eq!(menu.activation(), None);
        menu.navigate(true);
        assert_eq!(menu.activation(), Some(TaskAction::Minimize));
        for stale in [
            wire::PanelShortcut::new(wire::PanelTarget::Tasks, 2, 1),
            wire::PanelShortcut::new(wire::PanelTarget::Tasks, 1, 0),
        ] {
            assert!(tasks.keyboard(stale, strip).is_none());
        }
        tasks.update(Change::View(view(2, TaskAccess::Blocked)), None);
        assert!(
            tasks
                .keyboard(
                    wire::PanelShortcut::new(wire::PanelTarget::Tasks, 1, 2),
                    strip
                )
                .is_none()
        );
        let mut empty = view(3, TaskAccess::Available);
        Arc::make_mut(&mut empty.state).windows.clear();
        tasks.update(Change::View(empty), None);
        assert!(
            tasks
                .keyboard(
                    wire::PanelShortcut::new(wire::PanelTarget::Tasks, 1, 3),
                    strip
                )
                .is_none()
        );
    }

    #[test]
    fn menu_waits_for_focus_and_sends_once_across_label_changes() {
        let (mut tasks, mut rx) = choose_close();
        let mut renamed = view(3, TaskAccess::OnDemand);
        Arc::make_mut(&mut renamed.state).windows[0].title = "Edited".into();
        tasks.update(Change::View(renamed), None);
        assert!(rx.try_recv().is_err());
        let restored = view(4, TaskAccess::Available);
        tasks.update(Change::View(restored.clone()), None);
        tasks.update(Change::View(view(5, TaskAccess::Available)), None);
        assert_eq!(
            rx.try_recv().unwrap(),
            restored.action(7).with_action(TaskAction::Close)
        );
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn menu_never_replays_close_after_disruption() {
        let mut replacement = view(3, TaskAccess::Available);
        Arc::make_mut(&mut replacement.state).windows[0].handle = 8;
        let mut unfocused = view(3, TaskAccess::Available);
        Arc::make_mut(&mut unfocused.state).windows[0].focused = false;
        let mut reconnect = view(3, TaskAccess::Available);
        reconnect.generation += 1;
        for interrupted in [
            replacement,
            unfocused,
            reconnect,
            view(3, TaskAccess::Blocked),
            view(4, TaskAccess::Available),
        ] {
            let (mut tasks, mut rx) = choose_close();
            tasks.update(Change::View(interrupted), None);
            tasks.update(Change::View(view(4, TaskAccess::Available)), None);
            assert!(rx.try_recv().is_err());
        }
        let (mut tasks, mut rx) = choose_close();
        tasks.pending.as_mut().unwrap().chosen -= std::time::Duration::from_secs(2);
        tasks.update(Change::View(view(3, TaskAccess::Available)), None);
        assert!(rx.try_recv().is_err());
    }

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
