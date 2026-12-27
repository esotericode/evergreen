// SPDX-License-Identifier: GPL-3.0-or-later
//! A panel only displays manager-confirmed windows. Each click captures the
//! handle and revision at button-down, before a later redraw can reuse a slot.
pub(crate) mod layout;
mod switcher;
mod workspaces;
use crate::{
    Message,
    direction::{Direction, flow},
    pointer,
};
use evergreen_settings::theme;
use evergreen_state::{
    self as wire, Event, SessionAction, TaskAccess, TaskAction, TaskRequest, View,
};
use iced::futures::SinkExt;
use iced::{
    Color, Element, Fill, Task, alignment, mouse,
    widget::{button, column, container, mouse_area, responsive, row, rule, selector, space, text},
    window,
};
use layout::{Layout, ROWS};
use std::{collections::HashMap, io, os::unix::net::UnixStream};
use tokio::sync::{broadcast, mpsc};

#[derive(Clone, Debug)]
pub enum Change {
    Connected(mpsc::Sender<TaskRequest>),
    View(View),
    Press(TaskRequest),
    Down(TaskRequest, f32),
    Release(u64, f32),
    CancelDrag,
    DesktopHover(bool),
    Hover(u64, bool),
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
                        if let Event::Special(press) = event {
                            output
                                .send(Message::SpecialKey(press))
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
                                "panel {kind} count={} focus={} revision={} workspace={:?}",
                                state.windows.len(),
                                focus,
                                state.revision,
                                state.workspace
                            ));
                        }
                        if trace && let Some(cycle) = &view.state.switcher {
                            wire::trace_line(format_args!(
                                "switcher choice={} total={}",
                                cycle.selected + 1,
                                cycle.order.len()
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

fn caption<'a>(
    window: &'a wire::Window,
    windows: &[wire::Window],
    app: Option<&'a crate::Application>,
) -> (&'a str, Option<&'a str>) {
    let title = window.title.trim();
    let Some(app) = app else {
        return (label(title, &window.app_id), None);
    };
    if title.is_empty() || title == app.name {
        return (&app.name, None);
    }
    let document = app.document_title(title);
    // Duplicate numbers use the original labels. Keep the suffix if removing
    // it would make two different windows of this app look identical.
    if document != title
        && windows.iter().any(|other| {
            other.app_id == window.app_id
                && other.title.trim() != title
                && other.title.trim().starts_with(document)
                && app.document_title(other.title.trim()) == document
        })
    {
        return (title, Some(&app.name));
    }
    (document, Some(&app.name))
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
#[derive(Clone, Copy, Debug)]
pub struct Strip {
    start: f32,
    width: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Start {
    Keys(wire::PanelShortcut),
    More(TaskRequest),
}

pub fn locate_strip(start: Start, dir: Direction, width: i32) -> Task<Message> {
    selector::find(selector::id(STRIP)).then(move |target| {
        match target.and_then(|t| t.visible_bounds()) {
            Some(rect) => Task::done(Message::TaskList(
                start,
                Strip {
                    start: dir.inset(width, rect),
                    width: rect.width,
                },
            )),
            None => Task::none(),
        }
    })
}

fn button_id(handle: u64) -> String {
    format!("task-{handle}")
}

// Query only on demand. Use the actual launcher width for this font and scale.
pub fn locate(request: TaskRequest, dir: Direction, width: i32) -> Task<Message> {
    selector::find(selector::id(button_id(request.handle))).then(move |target| {
        match target.and_then(|t| t.visible_bounds()) {
            Some(rect) => Task::done(Message::TaskMenuAt(
                request,
                dir.inset(width, rect).round() as i32,
            )),
            None => Task::none(),
        }
    })
}

#[derive(Clone, Copy, Debug)]
pub enum Pointer {
    Enter,
    Leave,
    Press,
    Release,
}

// Keep the opening view until River returns focus. Never infer a target
// from the current button position, title or focused application.
pub struct Menu {
    hover: Option<u64>,
    pressed: Option<u64>,
    origin: View,
    index: usize,
    strip: Option<Strip>,
    list: bool,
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
        matches_windows(&self.origin, view)
    }

    fn entries(&self) -> impl Iterator<Item = TaskAction> {
        let w = self.target();
        let state = &self.origin.state;
        let neighbor = |offset| {
            let i = self.index.checked_add_signed(offset)?;
            let target = state.windows.get(i)?;
            (!state.overflow).then_some(TaskAction::MoveTo(target.handle))
        };
        [
            (!w.focused).then_some(TaskAction::Press),
            (!w.minimized).then_some(TaskAction::Minimize),
            (!state.overflow).then_some(TaskAction::MoveWorkspace(state.workspace.other())),
            neighbor(-1),
            neighbor(1),
            Some(TaskAction::Close),
        ]
        .into_iter()
        .flatten()
    }

    fn command_name(&self, action: TaskAction, dir: Direction) -> &'static str {
        match action {
            TaskAction::Press if self.target().minimized => "Restore",
            TaskAction::Press => "Activate",
            TaskAction::Minimize => "Minimize",
            TaskAction::Close => "Close",
            TaskAction::MoveTo(handle) => {
                let next = self.origin.state.windows.get(self.index + 1);
                let forward = next.is_some_and(|w| w.handle == handle);
                if forward == (dir == Direction::Ltr) {
                    "Move right"
                } else {
                    "Move left"
                }
            }
            TaskAction::MoveWorkspace(wire::Workspace::One) => "Move to workspace 1",
            TaskAction::MoveWorkspace(wire::Workspace::Two) => "Move to workspace 2",
            TaskAction::Session(..) | TaskAction::ShowDesktop | TaskAction::SwitchWorkspace(_) => {
                unreachable!()
            }
        }
    }

    pub fn height(&self) -> u32 {
        if self.commands {
            42 + 32 * self.entries().count() as u32
        } else if self.list {
            104 + 32 * self.origin.state.windows.len().min(ROWS) as u32
        } else if self
            .origin
            .state
            .windows
            .iter()
            .any(|w| label(&w.title, &w.app_id).chars().count() > 18)
        {
            112
        } else {
            64
        }
    }

    pub fn width(&self) -> u32 {
        if self.strip.is_some() { 256 } else { 208 }
    }

    pub fn position(&self) -> i32 {
        let strip = self.strip.expect("task selector");
        let layout = Layout::new(strip.width, self.origin.state.windows.len(), self.index);
        let offset = if self.list {
            (strip.width - self.width() as f32).max(0.)
        } else {
            layout.x(self.index)
        };
        (strip.start + offset).round() as i32
    }

    // A page change or a drag off the pressed row cancels the gesture.
    pub fn pointer(&mut self, handle: u64, event: Pointer) -> bool {
        if self.commands || !self.list {
            return false;
        }
        match event {
            Pointer::Enter => self.hover = Some(handle),
            Pointer::Leave => {
                if self.hover == Some(handle) {
                    self.hover = None;
                }
                if self.pressed == Some(handle) {
                    self.pressed = None;
                }
            }
            Pointer::Press => self.pressed = Some(handle),
            Pointer::Release => {
                let windows = &self.origin.state.windows;
                if self.pressed.take() == Some(handle)
                    && let Some(index) = layout::page(windows.len(), self.index, ROWS)
                        .find(|&i| windows[i].handle == handle)
                {
                    self.index = index;
                    return true;
                }
            }
        }
        false
    }

    pub fn step(&mut self, key: iced::keyboard::key::Named) {
        use iced::keyboard::key::Named::*;
        self.hover = None;
        self.pressed = None;
        let count = self.origin.state.windows.len();
        self.index = match key {
            ArrowLeft | ArrowUp => (self.index + count - 1) % count,
            ArrowRight | ArrowDown => (self.index + 1) % count,
            PageUp if self.list => self.index.saturating_sub(ROWS),
            PageDown if self.list => (self.index + ROWS).min(count - 1),
            Home => 0,
            End => count - 1,
            _ => self.index,
        };
    }

    pub fn navigate(&mut self, down: bool) {
        let mut actions: Vec<_> = self.entries().collect();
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

pub fn desktop_enabled(view: &View) -> bool {
    !view.state.overflow
        && (view.state.showing_desktop || view.state.windows.iter().any(|w| !w.minimized))
}

fn matches_windows(origin: &View, view: &View) -> bool {
    view.generation == origin.generation && origin.state.same_windows(&view.state)
}

struct Pending {
    origin: View,
    handle: u64,
    action: TaskAction,
    chosen: std::time::Instant,
}

// A release can arrive over a different widget. Preserve the original
// request across title updates, never across a layout or access change.
struct Held {
    request: TaskRequest,
    width: f32,
    left_source: bool,
}

#[derive(Default)]
pub struct Tasks {
    held: Option<Held>,
    view: Option<View>,
    numbers: Vec<Option<usize>>,
    sender: Option<mpsc::Sender<TaskRequest>>,
    pending: Option<Pending>,
    desktop_hover: bool,
    hovered: Option<u64>,
    // Presentation only. Never use this to infer keyboard focus for an action.
    anchor: Option<u64>,
    openings: Option<broadcast::Sender<u32>>,
}

impl Tasks {
    /// Subscribe before spawn so a fast window can arrive before its child handle.
    pub fn openings(&mut self) -> broadcast::Receiver<u32> {
        self.openings
            .get_or_insert_with(|| broadcast::channel(wire::MAX_WINDOWS).0)
            .subscribe()
    }

    pub fn access(&self) -> Option<TaskAccess> {
        self.view.as_ref().map(|view| view.state.access)
    }

    pub fn accepts(&self, press: wire::PanelShortcut) -> bool {
        self.view.as_ref().is_some_and(|view| press.matches(view))
    }

    pub fn select(&self, start: Start, strip: Strip) -> Option<Menu> {
        let view = self.view.as_ref()?;
        let windows = &view.state.windows;
        if windows.is_empty() || strip.width <= 0. || view.state.access != TaskAccess::Available {
            return None;
        }
        let active = windows.iter().position(|w| w.focused).unwrap_or(0);
        let plan = Layout::new(strip.width, windows.len(), active);
        let index = match start {
            Start::Keys(press) if press.matches(view) => active,
            Start::More(request) if view.action(request.handle) == request => {
                let first = plan.first_hidden()?;
                if windows[first].handle != request.handle {
                    return None;
                }
                first
            }
            _ => return None,
        };
        Some(Menu {
            hover: None,
            pressed: None,
            origin: view.clone(),
            index,
            list: plan.hidden > 0,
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
            hover: None,
            pressed: None,
            origin: view.clone(),
            index,
            strip: None,
            list: false,
            commands: true,
            selected: None,
        })
    }

    pub fn choose(&mut self, menu: Menu, action: TaskAction) {
        if self
            .view
            .as_ref()
            .is_some_and(|v| v.state.access == TaskAccess::OnDemand && menu.matches(v))
            && menu.entries().any(|allowed| action == allowed)
        {
            self.pending = Some(Pending {
                handle: menu.target().handle,
                origin: menu.origin,
                action,
                chosen: std::time::Instant::now(),
            });
        }
    }

    pub fn unlocked(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|view| view.state.unlocked_since.is_some())
    }

    pub fn fullscreen(&self) -> bool {
        self.view.as_ref().is_some_and(|view| view.state.fullscreen)
    }

    pub fn lock_available(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|view| view.state.can_lock && view.state.unlocked_since.is_some())
    }

    pub fn request_session(&self, action: SessionAction) -> bool {
        let Some(request) = self.view.as_ref().and_then(|v| v.session_request(action)) else {
            return false;
        };
        self.sender
            .as_ref()
            .is_some_and(|sender| sender.try_send(request).is_ok())
    }

    pub fn desktop_target(&self) -> Option<View> {
        let view = self.view.as_ref()?;
        (view.state.access == TaskAccess::Available && !view.state.overflow).then(|| view.clone())
    }

    pub fn choose_desktop(&mut self, origin: View, action: TaskAction) {
        let valid = match action {
            TaskAction::ShowDesktop => desktop_enabled(&origin),
            TaskAction::SwitchWorkspace(w) => w == origin.state.workspace.other(),
            _ => false,
        };
        if valid
            && self.view.as_ref().is_some_and(|view| {
                view.state.access == TaskAccess::OnDemand && matches_windows(&origin, view)
            })
        {
            self.pending = Some(Pending {
                origin,
                handle: 0,
                action,
                chosen: std::time::Instant::now(),
            });
        }
    }

    pub fn cancel(&mut self) {
        self.held = None;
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
            || !matches_windows(&pending.origin, view)
        {
            return;
        }
        if view.state.access == TaskAccess::OnDemand {
            self.pending = Some(pending);
        } else if view.state.access == TaskAccess::Available
            && pending.origin.state.same_focus(&view.state)
        {
            self.send(view.action(pending.handle).with_action(pending.action));
        }
    }

    /// Whether a window is missing from this update.
    pub fn closes_window(&self, change: &Change) -> bool {
        let (Some(last), Change::View(next)) = (&self.view, change) else {
            return false;
        };
        let open = |handle| next.state.windows.iter().any(|w| w.handle == handle);
        // Another workspace shows other windows. None of them closed.
        last.state.workspace == next.state.workspace
            && !last.state.windows.iter().all(|w| open(w.handle))
    }

    pub fn update(&mut self, change: Change, menu: Option<&Menu>) -> bool {
        match change {
            Change::Connected(sender) => self.sender = Some(sender),
            Change::View(view) => {
                if let Some(sender) = &self.openings
                    && sender.receiver_count() > 0
                {
                    let before = self
                        .view
                        .as_ref()
                        .map_or(&[][..], |last| last.state.window_pids.as_slice());
                    if before != view.state.window_pids {
                        let mut seen: std::collections::HashSet<_> =
                            before.iter().copied().collect();
                        for &pid in &view.state.window_pids {
                            if seen.insert(pid) {
                                let _ = sender.send(pid);
                            }
                        }
                    }
                }
                // A coalesced snapshot can hide a lock or intervening focus change.
                let skipped = self.view.as_ref().is_some_and(|last| {
                    last.state.revision.checked_add(1) != Some(view.state.revision)
                });
                if self.held.is_some()
                    && (view.state.access != TaskAccess::Available
                        || self.view.as_ref().is_none_or(|old| {
                            !matches_windows(old, &view) || !old.state.same_focus(&view.state)
                        }))
                {
                    self.held = None;
                }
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
                if view.state.access != TaskAccess::Available
                    || self
                        .view
                        .as_ref()
                        .is_none_or(|prev| !matches_windows(prev, &view))
                {
                    self.hovered = None;
                }
                self.anchor = match view.state.access {
                    TaskAccess::Available => view
                        .state
                        .windows
                        .iter()
                        .find(|w| w.focused)
                        .map(|w| w.handle),
                    TaskAccess::OnDemand
                        if self
                            .view
                            .as_ref()
                            .is_some_and(|last| last.generation == view.generation) =>
                    {
                        self.anchor
                            .filter(|handle| view.state.windows.iter().any(|w| w.handle == *handle))
                    }
                    _ => None,
                };
                self.view = Some(view);
                return dismiss;
            }
            Change::Press(command) => self.send(command),
            Change::Down(request, width) => {
                self.held = self.view.as_ref().and_then(|v| {
                    (v.state.access == TaskAccess::Available && v.action(request.handle) == request)
                        .then_some(Held {
                            request,
                            width,
                            left_source: false,
                        })
                });
            }
            Change::Release(handle, width) => {
                if let Some(held) = self.held.take()
                    && held.width == width
                    && let Some(view) = &self.view
                    && view.state.access == TaskAccess::Available
                {
                    if held.request.handle != handle {
                        if !view.state.overflow {
                            self.send(held.request.with_action(TaskAction::MoveTo(handle)));
                        }
                    } else if !held.left_source {
                        self.send(held.request);
                    }
                }
            }
            Change::CancelDrag => self.held = None,
            Change::Hover(handle, true) => self.hovered = Some(handle),
            Change::Hover(handle, false) => {
                if let Some(held) = &mut self.held
                    && held.request.handle == handle
                {
                    held.left_source = true;
                }
                if self.hovered == Some(handle) {
                    self.hovered = None;
                }
            }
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

    fn window_list(&self, id: window::Id, menu: &Menu, dir: Direction) -> Element<'_, Message> {
        use iced::keyboard::key::Named;
        let windows = &self.view.as_ref().unwrap().state.windows;
        let count = windows.len();
        let page = layout::page(count, menu.index, ROWS);
        let control = |name: &'static str, key, enabled: bool| {
            button(text(name).size(12))
                .padding([4, 8])
                .style(button::secondary)
                .on_press_maybe(enabled.then_some(Message::MenuKey(id, key)))
        };
        let position = text(format!("{} of {count}", menu.index + 1)).size(13);
        let selected = &windows[menu.index];
        let header = if count <= ROWS {
            flow![
                dir,
                position,
                space::horizontal(),
                enter_hint(selected.minimized, dir),
            ]
        } else {
            flow![
                dir,
                control("Prev", Named::PageUp, page.start > 0),
                space::horizontal(),
                position,
                space::horizontal(),
                control("Next", Named::PageDown, page.end < count),
            ]
        }
        .align_y(alignment::Vertical::Center);
        let mut rows = column![container(header).center_y(32)];
        for i in page {
            let w = &windows[i];
            let selected = i == menu.index;
            let number = self.numbers[i];
            let width =
                if number.is_some() { 178. } else { 212. } - if w.minimized { 16. } else { 0. };
            let label = text(layout::compact(label(&w.title, &w.app_id), width))
                .size(13)
                .shaping(text::Shaping::Advanced)
                .wrapping(text::Wrapping::None);
            let content = flow![
                dir,
                w.minimized.then(minimized_mark),
                container(label).width(Fill).align_x(dir.start()).clip(true),
                number.map(badge),
            ]
            .spacing(6)
            .align_y(alignment::Vertical::Center);
            let hovered = menu.hover == Some(w.handle);
            let pressed = menu.pressed == Some(w.handle);
            let item = container(content)
                .width(Fill)
                .height(32)
                .padding([6, 8])
                .style(move |_| crate::row_style(selected, hovered, pressed));
            let event = |action| Message::TaskPointer(id, w.handle, action);
            let item = mouse_area(item)
                .interaction(mouse::Interaction::Pointer)
                .on_enter(event(Pointer::Enter))
                .on_exit(event(Pointer::Leave))
                .on_press(event(Pointer::Press))
                .on_release(event(Pointer::Release));
            rows = rows.push(item);
        }
        let detail = text(layout::readable(
            label(&selected.title, &selected.app_id).into(),
        ))
        .size(13)
        .shaping(text::Shaping::Advanced)
        .wrapping(text::Wrapping::WordOrGlyph);
        let body = rows.push(
            container(detail)
                .width(Fill)
                .align_x(dir.start())
                .center_y(54)
                .padding([0, 6])
                .clip(true),
        );
        popup(body.into())
    }

    pub fn menu(&self, id: window::Id, menu: &Menu, dir: Direction) -> Element<'_, Message> {
        if menu.list && !menu.commands {
            return self.window_list(id, menu, dir);
        }
        let w = &self.view.as_ref().unwrap().state.windows[menu.index];
        let tall = !menu.commands && menu.height() > 64;
        let height = if tall { 73 } else { 25 };
        let name = label(&w.title, &w.app_id);
        let title = text(if menu.commands {
            // Preserve both ends of a long name in the single-line heading.
            let badge = if self.numbers[menu.index].is_some() {
                34.
            } else {
                0.
            };
            layout::compact(name, menu.width() as f32 - 36. - badge)
        } else {
            layout::readable(name.into())
        })
        .shaping(text::Shaping::Advanced)
        .size(13)
        .wrapping(if tall {
            text::Wrapping::WordOrGlyph
        } else {
            text::Wrapping::None
        });
        let mut heading = vec![
            container(title)
                .width(Fill)
                .align_x(dir.start())
                .center_y(height)
                .clip(true)
                .into(),
        ];
        if menu.commands
            && let Some(number) = self.numbers[menu.index]
        {
            heading.push(badge(number));
        }
        if !menu.commands {
            let count = self.numbers.len();
            heading.push(
                text(format!("{} of {count}", menu.index + 1))
                    .size(12)
                    .color(theme::MUTED)
                    .into(),
            );
        }
        let heading = dir
            .row(heading)
            .width(Fill)
            .spacing(6)
            .align_y(alignment::Vertical::Center);
        let mut items = column![container(heading).padding([0, 10]).center_y(height)];
        if !menu.commands {
            items = items.push(
                container(flow![
                    dir,
                    enter_hint(w.minimized, dir),
                    space::horizontal(),
                    key_hint("Shift+F10", "Menu", dir),
                ])
                .padding([1, 10])
                .style(|_| container::Style {
                    text_color: Some(theme::MUTED),
                    ..Default::default()
                }),
            );
        }
        for action in menu.entries().filter(|_| menu.commands) {
            let name = menu.command_name(action, dir);
            if action == TaskAction::Close {
                items = items.push(rule::horizontal(1).style(crate::divider));
            }
            let selected = menu.selected == Some(action);
            let item = button(
                container(text(name).size(14))
                    .width(Fill)
                    .align_x(dir.start()),
            )
            .padding([6, 10])
            .width(Fill)
            .height(32)
            .style(move |_, status| {
                // Moving the pointer onto a row clears the keyboard selection.
                button::Style {
                    text_color: Color::WHITE,
                    border: theme::ring(selected),
                    ..Default::default()
                }
                .with_background(theme::fill(
                    Color::TRANSPARENT,
                    selected,
                    status == button::Status::Hovered,
                    status == button::Status::Pressed,
                ))
            })
            .on_press(Message::Choose(id, action));
            items = items.push(mouse_area(item).on_enter(Message::HoverEntry(id)));
        }
        popup(items.into())
    }

    // The full trailing edge is clickable, including the bottom corner.
    pub fn desktop(&self, dir: Direction) -> Option<Element<'_, Message>> {
        let view = self.view.as_ref()?;
        let enabled = view.state.access == TaskAccess::Available && desktop_enabled(view);
        let active = view.state.showing_desktop;
        let hover = self.desktop_hover && enabled;
        let edge = container(space::vertical()).width(1).style(move |_| {
            container::Style::default().background(if active { theme::ACCENT } else { theme::EDGE })
        });
        let strip = container(edge)
            .align_x(dir.start())
            .width(12)
            .height(crate::HEIGHT as f32)
            .style(move |_| {
                container::Style::default().background(theme::fill(
                    theme::SURFACE,
                    active,
                    hover,
                    false,
                ))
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

    pub fn buttons<'a>(
        &'a self,
        menu: Option<&'a Menu>,
        icons: &'a crate::quick::icons::Cache,
        dir: Direction,
    ) -> Element<'a, Message> {
        let Some(view) = &self.view else {
            return space::horizontal().into();
        };
        // The on-demand layer temporarily clears focus. Preserve the opening
        // button until the manager confirms keyboard input belongs to us.
        let keyboard =
            menu.filter(|m| m.strip.is_some() && view.state.access == TaskAccess::OnDemand);
        let active = keyboard.map(|m| m.index).unwrap_or_else(|| {
            view.state
                .windows
                .iter()
                .position(|w| Some(w.handle) == self.anchor)
                .unwrap_or(0)
        });
        let strip = responsive(move |size| {
            let plan = Layout::new(size.width, view.state.windows.len(), active);
            self.strip(view, plan, keyboard.map(|m| m.index), icons, dir)
        })
        .height(32);
        container(container(strip).id(STRIP).width(Fill))
            .padding([0, 8])
            .width(Fill)
            .into()
    }

    fn strip<'a>(
        &'a self,
        view: &'a View,
        plan: Layout,
        focus: Option<usize>,
        icons: &'a crate::quick::icons::Cache,
        dir: Direction,
    ) -> Element<'a, Message> {
        let held = self.held.as_ref().filter(|hold| hold.width == plan.button);
        let source = held.and_then(|hold| {
            view.state
                .windows
                .iter()
                .position(|w| w.handle == hold.request.handle)
        });
        let mut buttons = Vec::with_capacity(plan.visible.len() + 1);
        for index in plan.visible.clone() {
            let window = &view.state.windows[index];
            let number = self.numbers[index];
            let selected = focus == Some(index);
            let active = window.focused;
            let minimized = window.minimized;
            let hovered = self.hovered == Some(window.handle);
            let pressed = source == Some(index);
            let drop_here = !view.state.overflow && hovered && source.is_some() && !pressed;
            // On a crowded bar the icon names the application, which leaves
            // the whole label to the document. Reserving a slot before
            // decoding completes prevents a jump as the icon arrives.
            let icon = icons.window_icon(&window.app_id);
            let width = plan.button
                - if icon.is_some() { 24. } else { 0. }
                - 20.
                - if minimized { 16. } else { 0. }
                - if number.is_some() { 30. } else { 0. };
            let name = if matches!(icon, Some(Some(_))) {
                caption(
                    window,
                    &view.state.windows,
                    icons.window_app(&window.app_id),
                )
                .0
            } else {
                label(&window.title, &window.app_id)
            };
            let title = layout::title(name, width, 13., iced::Font::DEFAULT);
            // Reserve the number's space independently of title length and
            // text direction. The entire row remains one activation target.
            let mut content = Vec::with_capacity(4);
            if minimized {
                content.push(minimized_mark());
            }
            if let Some(icon) = icon {
                content.push(
                    row![icon.clone().map(|handle| {
                        iced::widget::image(handle)
                            .width(18)
                            .height(18)
                            .opacity(if minimized { 0.7_f32 } else { 1. })
                    })]
                    .width(18)
                    .into(),
                );
            }
            // Place the shaped label as a unit. Right-aligning a full-width
            // RTL paragraph can push its first word out of the clip.
            content.push(
                container(title)
                    .width(Fill)
                    .align_x(dir.start())
                    .clip(true)
                    .into(),
            );
            if let Some(number) = number {
                content.push(badge(number));
            }
            let item = container(
                dir.row(content)
                    .width(Fill)
                    .align_y(alignment::Vertical::Center)
                    .spacing(6),
            )
            .id(button_id(window.handle))
            .width(plan.button)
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
                    text_color: Some(if active || hovered {
                        Color::WHITE
                    } else if minimized {
                        theme::MUTED
                    } else {
                        Color::from_rgb8(222, 222, 222)
                    }),
                    border: iced::Border {
                        color: if selected {
                            theme::ACCENT
                        } else if hovered && active {
                            // Keep the active window recognizable.
                            Color::from_rgb8(179, 220, 255)
                        } else if hovered {
                            Color::from_rgb8(138, 146, 156)
                        } else if active {
                            theme::CURRENT_EDGE
                        } else {
                            Color::from_rgb8(69, 69, 69)
                        },
                        width: if selected { 2. } else { 1. },
                        radius: theme::RADIUS.into(),
                    },
                    ..Default::default()
                }
                .background(if pressed {
                    theme::PRESSED
                } else if drop_here {
                    theme::SELECTED
                } else {
                    Color::from_rgb8(tone, tone, tone)
                })
            });
            let mut layers = iced::widget::stack![item];
            if drop_here {
                // The insertion marker faces the edge where the moving
                // button will land, also in the mirrored layout.
                let edge = if source.unwrap() < index {
                    dir.opposite()
                } else {
                    dir
                };
                let mark = container(space::vertical())
                    .width(3)
                    .height(26)
                    .style(|_| container::Style::default().background(theme::ACCENT));
                layers = layers.push(
                    container(mark)
                        .width(Fill)
                        .center_y(Fill)
                        .align_x(edge.start()),
                );
            }
            let mut target = mouse_area(layers);
            if view.state.access == TaskAccess::Available {
                target = target
                    .interaction(if held.is_some() {
                        mouse::Interaction::Grabbing
                    } else {
                        mouse::Interaction::Pointer
                    })
                    .on_enter(Message::Tasks(Change::Hover(window.handle, true)))
                    .on_exit(Message::Tasks(Change::Hover(window.handle, false)))
                    .on_right_press(Message::TaskMenu(view.action(window.handle)))
                    .on_press(Message::Tasks(Change::Down(
                        view.action(window.handle),
                        plan.button,
                    )))
                    .on_release(Message::Tasks(Change::Release(window.handle, plan.button)));
            }
            buttons.push(target.into());
        }
        if let Some(first) = plan.first_hidden() {
            let suffix = if view.state.overflow { "+" } else { "" };
            let count = text(format!("+{}{suffix}", plan.hidden)).size(13);
            let more =
                button(container(count).center_x(layout::MORE).center_y(32))
                    .padding(0)
                    .style(|_, status| crate::raised(status, false))
                    .on_press_maybe((view.state.access == TaskAccess::Available).then(|| {
                        Message::TaskOverflow(view.action(view.state.windows[first].handle))
                    }));
            buttons.push(more.into());
        }
        // Child releases run first. A gap or leaving the strip cancels.
        let row = container(dir.row(buttons).spacing(plan.gap))
            .width(Fill)
            .align_x(dir.start());
        pointer::ordered(
            mouse_area(row)
                .on_exit(Message::Tasks(Change::CancelDrag))
                .on_release(Message::Tasks(Change::CancelDrag))
                .into(),
        )
    }
}

fn popup(items: Element<'_, Message>) -> Element<'_, Message> {
    container(items)
        .padding(8)
        .height(Fill)
        .width(Fill)
        .style(crate::popup_style)
        .into()
}

fn minimized_mark() -> Element<'static, Message> {
    container(space::horizontal())
        .width(10)
        .height(2)
        .style(|_| container::Style::default().background(Color::from_rgb8(190, 190, 190)))
        .into()
}

fn enter_hint(minimized: bool, dir: Direction) -> Element<'static, Message> {
    key_hint("Enter", if minimized { "Restore" } else { "Activate" }, dir)
}

fn key_hint(key: &'static str, action: &'static str, dir: Direction) -> Element<'static, Message> {
    flow![dir, crate::key_cap(key), text(action).size(12)]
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
            border: iced::Border::default().rounded(theme::MARK_RADIUS),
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
                unlocked_since: None,
                can_lock: false,
                window_pids: Vec::new(),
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
                workspace: wire::Workspace::One,
                showing_desktop: false,
                fullscreen: false,
                switcher: None,
            }
            .into(),
        }
    }

    #[test]
    fn launch_hints_include_parked_windows_but_do_not_repeat_on_a_switch() {
        let mut tasks = Tasks::default();
        let mut opened = tasks.openings();
        let mut current = view(7, TaskAccess::Available);
        let state = Arc::make_mut(&mut current.state);
        state.windows.clear();
        state.window_pids = vec![42];
        tasks.update(Change::View(current.clone()), None);
        assert_eq!(opened.try_recv().unwrap(), 42);
        let state = Arc::make_mut(&mut current.state);
        state.workspace = wire::Workspace::Two;
        state.revision += 1;
        tasks.update(Change::View(current), None);
        assert!(opened.try_recv().is_err());
    }

    #[test]
    fn menu_lock_needs_a_live_channel_but_no_window_or_focus_target() {
        let mut tasks = Tasks::default();
        let (send, mut requests) = mpsc::channel(1);
        tasks.update(Change::Connected(send), None);
        let mut current = view(7, TaskAccess::OnDemand);
        tasks.update(Change::View(current.clone()), None);
        assert!(!tasks.request_session(SessionAction::Lock));
        let state = Arc::make_mut(&mut current.state);
        state.windows.clear();
        state.unlocked_since = Some(8);
        state.can_lock = true;
        state.revision = 8;
        tasks.update(Change::View(current), None);
        assert!(tasks.request_session(SessionAction::Lock));
        assert!(!tasks.request_session(SessionAction::Lock));
        let request = requests.try_recv().unwrap();
        assert_eq!(request.handle, 0);
        assert!(matches!(
            request.action,
            TaskAction::Session(SessionAction::Lock, _)
        ));
        drop(requests);
        assert!(!tasks.request_session(SessionAction::Lock));
    }

    #[test]
    fn captions_keep_distinct_titles_and_only_remove_known_suffixes() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("editor.desktop"),
            "[Desktop Entry]\nType=Application\nName=Writer\nX-GNOME-FullName=Garden Writer\nExec=/bin/true\n",
        ).unwrap();
        let catalog = crate::Catalog::read(std::iter::once(dir.path().to_owned()), None);
        let app = Some(catalog.apps[0].as_ref());
        let mut view = pair();
        let windows = &mut Arc::make_mut(&mut view.state).windows;
        for (title, shown) in [
            ("Day - 2.txt  — Writer", "Day - 2.txt"),
            ("Day – Garden Writer", "Day"),
            ("Map – West", "Map – West"),
            ("Draft - Writer", "Draft - Writer"),
        ] {
            windows[0].title = title.into();
            assert_eq!(caption(&windows[0], windows, app), (shown, Some("Writer")));
            assert_eq!(caption(&windows[0], windows, None), (title, None));
        }
        windows[1].title = windows[0].title.clone();
        assert_eq!(
            caption(&windows[0], windows, app),
            ("Draft", Some("Writer"))
        );
        for title in ["", "Writer"] {
            windows[0].title = title.into();
            assert_eq!(caption(&windows[0], windows, app), ("Writer", None));
        }
    }

    #[test]
    fn switcher_identifies_dialogs_even_if_the_owner_closes() {
        let mut view = pair();
        let windows = &mut Arc::make_mut(&mut view.state).windows;
        windows[1].parent = Some(windows[0].handle);
        windows[1].title = "Save changes?".into();
        let detail = |windows: &[wire::Window]| {
            switcher::detail(windows.last().unwrap(), windows, Some("Writer"), 300.)
                .unwrap()
                .into_owned()
        };
        assert_eq!(detail(windows), "Dialog for Draft");
        windows.remove(0);
        assert_eq!(detail(windows), "Writer");
    }

    fn pair() -> View {
        let mut view = view(1, TaskAccess::Available);
        let windows = &mut Arc::make_mut(&mut view.state).windows;
        windows.push(wire::Window {
            handle: 8,
            focused: false,
            ..windows[0].clone()
        });
        view
    }

    #[test]
    fn drag_tracks_renames_but_cancels_if_the_target_or_focus_changes() {
        let (tx, mut rx) = mpsc::channel(4);
        let mut tasks = Tasks::default();
        tasks.update(Change::Connected(tx), None);
        let original = pair();
        for case in 0..8 {
            tasks.update(Change::View(original.clone()), None);
            tasks.update(Change::Down(original.action(7), 180.), None);
            let mut next = original.clone();
            let state = Arc::make_mut(&mut next.state);
            state.revision += 1;
            match case {
                0 => state.windows[0].title = "Saved".into(),
                1 => state.windows[1].handle = 9,
                2 => state.windows[0].focused = false,
                3 => state.windows[1].minimized = true,
                4 => next.generation += 1,
                5 => state.revision += 1,
                6 => state.windows.swap(0, 1),
                _ => state.access = TaskAccess::Blocked,
            }
            tasks.update(Change::View(next), None);
            tasks.update(Change::Release(8, 180.), None);
            if case == 0 {
                assert_eq!(
                    rx.try_recv().unwrap(),
                    original.action(7).with_action(TaskAction::MoveTo(8))
                );
            }
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn cancelled_drag_never_becomes_a_click_and_moves_use_visual_direction() {
        let (tx, mut rx) = mpsc::channel(4);
        let mut tasks = Tasks::default();
        tasks.update(Change::Connected(tx), None);
        let original = pair();
        tasks.update(Change::View(original.clone()), None);
        let press = Change::Down(original.action(7), 180.);
        tasks.update(press.clone(), None);
        tasks.update(Change::Hover(7, false), None);
        tasks.update(Change::Release(7, 180.), None);
        tasks.update(press.clone(), None);
        tasks.update(Change::Release(8, 100.), None);
        tasks.update(press, None);
        tasks.update(Change::CancelDrag, None);
        tasks.update(Change::Release(8, 180.), None);
        assert!(rx.try_recv().is_err());
        let menu = tasks.open(original.action(7)).unwrap();
        let action = TaskAction::MoveTo(8);
        assert!(menu.entries().any(|a| a == action));
        assert_eq!(menu.command_name(action, Direction::Ltr), "Move right");
        assert_eq!(menu.command_name(action, Direction::Rtl), "Move left");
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
    fn launcher_and_tray_keep_the_visible_task_but_never_reuse_an_old_handle() {
        let mut tasks = Tasks::default();
        tasks.update(Change::View(view(1, TaskAccess::Available)), None);
        assert_eq!(tasks.anchor, Some(7));
        tasks.update(Change::View(view(2, TaskAccess::OnDemand)), None);
        tasks.update(Change::View(view(3, TaskAccess::OnDemand)), None);
        assert_eq!(tasks.anchor, Some(7));
        let mut changed = view(4, TaskAccess::OnDemand);
        Arc::make_mut(&mut changed.state).windows[0].handle = 8;
        tasks.update(Change::View(changed), None);
        assert!(tasks.anchor.is_none());
        tasks.update(Change::View(view(5, TaskAccess::Available)), None);
        tasks.update(Change::View(view(6, TaskAccess::Blocked)), None);
        assert!(tasks.anchor.is_none());
    }

    #[test]
    fn empty_workspaces_remain_distinct_during_menu_dismissal() {
        let empty = |revision, access, workspace| {
            let mut v = view(revision, access);
            let state = Arc::make_mut(&mut v.state);
            state.workspace = workspace;
            state.windows.clear();
            v
        };
        use wire::Workspace::{One, Two};
        let mut tasks = Tasks::default();
        let (tx, mut rx) = mpsc::channel(2);
        tasks.update(Change::Connected(tx), None);
        tasks.update(Change::View(empty(1, TaskAccess::Available, One)), None);
        let origin = tasks.desktop_target().unwrap();
        assert!(!desktop_enabled(&origin));
        tasks.update(Change::View(empty(2, TaskAccess::OnDemand, One)), None);
        tasks.choose_desktop(origin, TaskAction::SwitchWorkspace(Two));
        assert!(tasks.pending.is_some());
        tasks.update(Change::View(empty(3, TaskAccess::Available, Two)), None);
        assert!(tasks.pending.is_none() && rx.try_recv().is_err());
    }

    #[test]
    fn desktop_from_menu_waits_for_focus_and_cancels_when_the_window_set_changes() {
        for changed in [false, true] {
            let mut tasks = Tasks::default();
            let (tx, mut rx) = mpsc::channel(2);
            tasks.update(Change::Connected(tx), None);
            tasks.update(Change::View(view(1, TaskAccess::Available)), None);
            let origin = tasks.desktop_target().unwrap();
            tasks.update(Change::View(view(2, TaskAccess::OnDemand)), None);
            tasks.choose_desktop(origin, TaskAction::ShowDesktop);
            assert!(rx.try_recv().is_err());
            let mut restored = view(3, TaskAccess::Available);
            if changed {
                Arc::make_mut(&mut restored.state).windows[0].handle = 8;
            }
            tasks.update(Change::View(restored.clone()), None);
            assert_eq!(
                rx.try_recv().ok(),
                (!changed).then(|| restored.desktop_request())
            );
        }
    }

    #[test]
    fn overflow_uses_current_count_and_cancels_an_unfinished_click() {
        use iced::keyboard::key::Named;
        let mut tasks = Tasks::default();
        let mut current = view(1, TaskAccess::Available);
        let state = Arc::make_mut(&mut current.state);
        let first = state.windows[0].clone();
        for handle in 8..15 {
            state.windows.push(wire::Window {
                handle,
                focused: false,
                ..first.clone()
            });
        }
        tasks.update(Change::View(current.clone()), None);
        let strip = Strip {
            start: 120.,
            width: 300.,
        };
        let press = Start::More(current.action(9));
        assert!(
            tasks
                .select(Start::More(current.action(8)), strip)
                .is_none()
        );
        assert!(
            tasks
                .select(
                    press,
                    Strip {
                        width: 1000.,
                        ..strip
                    }
                )
                .is_none()
        );
        let mut menu = tasks.select(press, strip).unwrap();
        assert_eq!(menu.target().handle, 9);
        assert!(!menu.pointer(9, Pointer::Press));
        menu.step(Named::PageDown);
        assert_eq!(menu.target().handle, 14);
        assert!(!menu.pointer(12, Pointer::Release));
        assert!(!menu.pointer(12, Pointer::Press));
        assert!(!menu.pointer(12, Pointer::Leave));
        assert!(!menu.pointer(12, Pointer::Release));
        assert!(!menu.pointer(12, Pointer::Press));
        assert!(menu.pointer(12, Pointer::Release));
        assert_eq!(menu.target().handle, 12);
    }

    #[test]
    fn keyboard_tasks_require_a_current_view_and_never_toggle_the_active_window() {
        let mut tasks = Tasks::default();
        let strip = Strip {
            start: 137.,
            width: 440.,
        };
        let press = wire::PanelShortcut::new(wire::PanelTarget::Tasks, 1, 1);
        assert!(tasks.select(Start::Keys(press), strip).is_none());
        let active = view(1, TaskAccess::Available);
        tasks.update(Change::View(active.clone()), None);
        let mut menu = tasks.select(Start::Keys(press), strip).unwrap();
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
            assert!(tasks.select(Start::Keys(stale), strip).is_none());
        }
        tasks.update(Change::View(view(2, TaskAccess::Blocked)), None);
        assert!(
            tasks
                .select(
                    Start::Keys(wire::PanelShortcut::new(wire::PanelTarget::Tasks, 1, 2)),
                    strip
                )
                .is_none()
        );
        let mut empty = view(3, TaskAccess::Available);
        Arc::make_mut(&mut empty.state).windows.clear();
        tasks.update(Change::View(empty), None);
        assert!(
            tasks
                .select(
                    Start::Keys(wire::PanelShortcut::new(wire::PanelTarget::Tasks, 1, 3)),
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
