// SPDX-License-Identifier: GPL-3.0-or-later
mod decorations;
mod desktop;
mod geometry;
mod leave;
mod outputs;
mod panel;
mod pointer;
mod policy;
mod protocol;
mod recovery;
mod shortcuts;
mod stacking;
mod switcher;
mod workspaces;

use desktop::Visibility;
use evergreen_state::layout::Placement;
use geometry::{Floating, Limits};
use pointer::{Action, Pointer};
use policy::{Focus, LayerFocus, Rect};
use protocol::keys::river_xkb_bindings_v1::RiverXkbBindingsV1 as Bindings;
use protocol::{layer::*, wm::*};
use river_layer_shell_output_v1::RiverLayerShellOutputV1 as LayerOutput;
use river_layer_shell_seat_v1::RiverLayerShellSeatV1 as LayerSeat;
use river_layer_shell_v1::RiverLayerShellV1 as LayerShell;
use river_node_v1::RiverNodeV1 as Node;
use river_output_v1::RiverOutputV1 as Output;
use river_seat_v1::RiverSeatV1 as Seat;
use river_window_manager_v1::RiverWindowManagerV1 as Manager;
use river_window_v1::RiverWindowV1 as Window;
use shortcuts::Shortcuts;
use std::{
    error::Error,
    io::Write,
    sync::mpsc::{SyncSender, sync_channel},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry,
};

struct Screen {
    output: Output,
    global: Option<u32>,
    layer: LayerOutput,
    origin: (i32, i32),
    dimensions: Option<(i32, i32)>,
    area: Option<Rect>,
}
struct Input {
    seat: Seat,
    layer: LayerSeat,
    focus: Focus<Window>,
    shortcuts: Shortcuts,
    pointer: Pointer,
    frame_input: decorations::FrameInput,
}
struct Client {
    window: Window,
    node: Node,
    proposed: bool,
    awaiting_focus: bool,
    in_stack: bool,
    frame: Floating,
    location: Option<outputs::Location>,
    fullscreen: Option<Rect>,
    fullscreen_request: Option<bool>,
    minimize_requested: bool,
    handle: u64,
    identifier: Option<std::sync::Arc<str>>,
    parent: Option<u64>,
    pid: Option<u32>,
    app_id: std::sync::Arc<str>,
    title: std::sync::Arc<str>,
    wants_frame: bool,
    parked: bool,
    visibility: Visibility,
    chrome: Option<decorations::Frame>,
    clip: Option<(i32, i32)>,
    join: Option<decorations::Strip>,
}
struct State {
    layers: LayerShell,
    decorations: decorations::Resources,
    preview: Option<decorations::Preview>,
    keys: Bindings,
    private: bool,
    locked: bool,
    test_lock: bool,
    brightness_keys: bool,
    exit: Option<leave::Exit>,
    screens: Vec<Screen>,
    inputs: Vec<Input>,
    clients: Vec<Client>,
    workspaces: workspaces::Workspaces,
    links_changed: bool,
    panel: Option<panel::Panel>,
    next_handle: u64,
    press_since: u64,
    restore: Option<evergreen_state::layout::Layout>,
    finished: bool,
    unavailable: bool,
    trace: Option<SyncSender<String>>,
    reports: Option<SyncSender<String>>,
    last_area: Option<((i32, i32), Rect)>,
}

impl Client {
    fn task_ready(&self) -> bool {
        !self.parked && self.frame.rect.is_some() && !self.awaiting_focus
    }

    fn visible(&self) -> bool {
        !self.parked && self.visibility == Visibility::Visible
    }

    fn minimize(&mut self, input: &mut Input) {
        self.window.hide();
        self.visibility = Visibility::Minimized;
        if input.focus.remove(&self.window) {
            input.seat.clear_focus();
        }
    }

    fn offer_placement(&self, target: Rect) {
        let placement = self.frame.placement();
        let tiled = matches!(placement, Placement::Left | Placement::Right);
        self.window.set_tiled(if tiled {
            river_window_v1::Edges::all()
        } else {
            river_window_v1::Edges::empty()
        });
        if placement == Placement::Maximized {
            self.window.inform_maximized();
        } else {
            self.window.inform_unmaximized();
        }
        self.window.propose_dimensions(target.width, target.height);
    }

    // Fullscreen is temporary. Keep the floating and snapped geometry out
    // of River's output-sized configure stream, including on a late redraw.
    fn enter_fullscreen(&mut self, output: &Output, bounds: Rect, work: Rect) {
        if self.fullscreen.replace(bounds).is_some() {
            return;
        }
        // A client can start fullscreen, even before committing its first
        // normal size. Use the same fallback as a first-map maximize.
        if self.frame.rect.is_none() {
            self.frame.rect = Some(self.frame.restore_target(self.content_area(work)));
            self.frame.guessed = true;
        }
        self.frame.configure(work, self.chrome.is_some());
        self.chrome = None;
        self.join = None;
        self.window.inform_fullscreen();
        self.window.fullscreen(output);
    }

    fn configure(
        &mut self,
        resources: &decorations::Resources,
        area: Option<Rect>,
        fullscreen: Option<&Screen>,
    ) {
        // Preserve an initial fullscreen request until we can give the
        // window focus. A proposed size alone is not a displayed frame.
        let requested = !self.awaiting_focus
            && self
                .fullscreen_request
                .take()
                .unwrap_or(self.fullscreen.is_some());
        if requested
            && self.visible()
            && let Some(screen) = fullscreen
            && let Some((width, height)) = screen.dimensions
            && let Some(work) = area
        {
            if self.fullscreen.is_none() {
                self.negotiate(resources);
            }
            let (x, y) = screen.origin;
            self.enter_fullscreen(
                &screen.output,
                Rect {
                    x,
                    y,
                    width,
                    height,
                },
                work,
            );
            self.proposed = true;
            return;
        }
        let exiting = self.fullscreen.take();
        if exiting.is_some() {
            self.window.exit_fullscreen();
            self.window.inform_not_fullscreen();
            if !self.wants_frame {
                self.window.use_csd();
            }
        }
        self.negotiate(resources);
        let content = area.map(|a| self.content_area(a));
        let bounds = content.map(|a| (a.width.max(0), a.height.max(0)));
        if let Some((width, height)) = bounds
            && self.frame.update_bounds((width, height))
            && self.window.version() >= 4
        {
            self.window.set_dimension_bounds(width, height);
        }
        let placement = area.and_then(|work| self.frame.configure(work, self.chrome.is_some()));
        if let Some(previous) = exiting {
            // If the last display disappeared, use the last output
            // until the next work area is available.
            let target = self
                .frame
                .resume(previous, content.unwrap_or(previous), placement);
            self.node.set_position(target.x, target.y);
            self.offer_placement(target);
        } else if let Some(target) = placement {
            self.offer_placement(target);
        } else if !self.proposed {
            // Offer the usual restore size when starting fullscreen so the
            // first, unfocused configure does not change the exit geometry.
            let initial = match (self.fullscreen_request, content) {
                (Some(true), Some(area)) => Some(self.frame.restore_target(area)),
                _ => self.frame.rect,
            };
            let (width, height) = initial.map_or((0, 0), |r| (r.width, r.height));
            self.window.propose_dimensions(width, height);
        } else if let Some((width, height)) = self.frame.take_fit_request() {
            self.window.propose_dimensions(width, height);
        }
        self.proposed = true;
    }

    fn show(&mut self) {
        self.visibility = Visibility::Visible;
        self.window.show();
    }

    fn floating_root(&self) -> bool {
        self.visible() && self.parent.is_none() && self.fullscreen.is_none() && !self.frame.placed()
    }

    fn visible_parent<'a>(&self, clients: &'a [Client]) -> Option<&'a Window> {
        let handle = self.parent?;
        clients
            .iter()
            .find(|c| c.handle == handle && c.visible() && c.frame.rect.is_some())
            .map(|c| &c.window)
    }
}

impl State {
    fn screen(&self) -> Option<&Screen> {
        Screen::primary(&self.screens)
    }

    fn manage_shell(&mut self) {
        self.manage_shortcuts();
        self.manage_panel();
        self.manage_exit();
        if let Some(screen) = self.screen() {
            screen.layer.set_default();
        }
    }

    fn manage(&mut self, manager: &Manager) {
        // The first manage sequence may still be inside an existing lock.
        // Keep servicing the panel and outputs, but save the one-shot match
        // for the current clients and outputs in the first unlocked batch.
        if self.locked && self.restore.is_some() {
            self.manage_shell();
            return;
        }
        let mut restored_order = None;
        if let Some(layout) = self.restore.take() {
            restored_order = Some(self.restore(layout));
        }
        self.locate_windows();
        if self.links_changed {
            self.workspaces
                .follow_parents(&mut self.clients, &mut self.inputs);
        }
        // River announces windows before they can display anything. Decide
        // focus once, in the first manage sequence after actual placement.
        let mut allow_focus = false;
        if restored_order.is_none()
            && !self.locked
            && let [input] = self.inputs.as_mut_slice()
            && !input.pointer.busy()
            && !input.focus.layer_active()
        {
            allow_focus = true;
            let new_windows = self
                .clients
                .iter()
                .filter(|c| c.awaiting_focus && c.visible() && c.frame.rect.is_some())
                .filter_map(|c| {
                    // A dialog of a minimized parent is still a dialog.
                    let parent = match c.parent {
                        Some(_) => Some(c.visible_parent(&self.clients)?),
                        None => None,
                    };
                    Some((c.window.clone(), parent))
                });
            input.focus.mapped(new_windows);
        }
        // Do not replay a launch suppressed by a layer, drag or recovery.
        for client in &mut self.clients {
            client.awaiting_focus &= allow_focus && client.visible() && client.frame.rect.is_none();
        }
        self.manage_shell();
        self.manage_frame_clicks();
        // Both frame clicks and client-drawn buttons use the same focus
        // and recovery checks. Never hide a task with no way to restore it.
        for client in &mut self.clients {
            if std::mem::take(&mut client.minimize_requested)
                && self.panel.is_some()
                && !self.locked
                && self.exit.is_none()
                && let [input] = self.inputs.as_mut_slice()
                && !input.pointer.busy()
                && client.visible()
                && input.focus.selected_window() == Some(&client.window)
            {
                client.minimize(input);
            }
        }
        // Focus can be decided before the first buffer (e.g. under Start).
        // Stack a family when its members actually join the visible set,
        // including on return to a workspace. Do not replay focus.
        let mut joined = false;
        for client in &mut self.clients {
            let ready = !self.locked && client.visible() && client.task_ready();
            joined |= ready && !client.in_stack;
            client.in_stack = ready;
            if !client.proposed {
                if self.private {
                    // Keep the recipient of typing visible. The focused
                    // window is raised below. Other tasks await selection.
                    client.node.place_bottom();
                } else {
                    // Bare integration probes have no taskbar to select an
                    // obscured newcomer. Expose it for an explicit click.
                    client.node.place_top();
                }
            }
        }
        let links_changed = std::mem::take(&mut self.links_changed)
            || (joined && self.clients.iter().any(|c| c.parent.is_some()));
        for input in &mut self.inputs {
            if self.locked {
                continue;
            }
            if let Some(target) = input.focus.take_request() {
                input.seat.focus_window(target);
            } else if !links_changed {
                continue;
            }
            stacking::arrange(&self.clients, &input.focus, links_changed);
        }

        // Resolve focus first. A new task or prompt must never receive
        // typing behind a different window covering the whole display.
        let focused = match self.inputs.as_slice() {
            [input] if !self.locked && !input.pointer.busy() => input.focus.focused_window(),
            _ => None,
        };
        for client in &mut self.clients {
            let screen = client.screen(&self.screens);
            let fullscreen = screen.filter(|_| focused == Some(&client.window));
            client.configure(&self.decorations, screen.and_then(|s| s.area), fullscreen);
        }
        self.manage_pointer(manager);
        if let Some(order) = restored_order {
            // Finish initial node placement in River's original order first.
            // Append any windows mapped during recovery in their arrival order.
            self.clients
                .sort_by_key(|c| order.get(&c.handle).copied().unwrap_or(usize::MAX));
        }
    }

    // The launcher waits for a seat and the bar output’s usable
    // area. Publish only changes, off the compositor transaction path.
    fn report_area(&mut self) {
        let Some(reports) = &self.reports else {
            return;
        };
        let Some(screen) = self.screen() else {
            return;
        };
        let (Some(size), Some(area)) = (screen.dimensions, screen.area) else {
            return;
        };
        if self.inputs.is_empty() || self.last_area == Some((size, area)) {
            return;
        }
        // Pair the two sizes from this transaction. A change in usable
        // height alone cannot distinguish a resize from a panel exit.
        let line = if self.private {
            format!(
                "area-v2 {} {} {} {}",
                size.0, size.1, area.width, area.height
            )
        } else {
            format!("area-v1 {} {}", area.width, area.height)
        };
        if reports.try_send(line).is_ok() {
            self.last_area = Some((size, area));
        }
    }

    fn render(&mut self) {
        if self.locked && self.restore.is_some() {
            return;
        }
        if let Some(preview) = &mut self.preview {
            let rect = self.inputs.iter().find_map(|i| i.pointer.preview());
            preview.render(&self.decorations, rect);
        }
        self.decorations.receive(&mut self.clients);
        for index in 0..self.clients.len() {
            let (before, rest) = self.clients.split_at_mut(index);
            let (client, after) = rest.split_first_mut().unwrap();
            if client.fullscreen.is_some() {
                continue;
            }
            let Some(screen) = client.screen(&self.screens) else {
                continue;
            };
            let Some(area) = screen.area else { continue };
            let origin = screen.origin;
            let moving = self.inputs.iter().any(|i| i.pointer.moving(&client.window));
            let content = client.content_area(area);
            let opening = client.frame.rect.is_none() && client.frame.proposal.is_none();
            if let Some(mut rect) = client.frame.place(content, moving) {
                // Only the first real floating buffer participates. Already
                // placed peers include windows mapped earlier in this batch.
                if opening && !moving && client.floating_root() && !client.app_id.is_empty() {
                    let peers = before
                        .iter()
                        .chain(after.iter())
                        .filter(|c| {
                            c.floating_root()
                                && c.app_id == client.app_id
                                && c.screen(&self.screens)
                                    .is_some_and(|s| s.output == screen.output)
                        })
                        .filter_map(|c| c.frame.rect);
                    rect = rect.cascade(content, peers);
                    client.frame.rect = Some(rect);
                }
                if opening
                    && !moving
                    && !client.frame.placed()
                    && let Some(owner) = before.iter().chain(after.iter()).find(|c| {
                        client.parent == Some(c.handle)
                            && c.parked == client.parked
                            && c.visibility == Visibility::Visible
                            && c.fullscreen.is_none()
                            && c.screen(&self.screens)
                                .is_some_and(|s| s.output == screen.output)
                    })
                    && let Some(owner) = owner.frame.rect
                {
                    rect = rect.over(owner).fit(content);
                    client.frame.rect = Some(rect);
                }
                let buttons = client.buttons(area, self.panel.is_some() && self.inputs.len() == 1);
                if let Some(frame) = &mut client.chrome {
                    let active = self
                        .inputs
                        .iter()
                        .any(|i| i.focus.focused_window() == Some(&client.window));
                    let feedback = self
                        .inputs
                        .iter()
                        .find_map(|i| i.frame_input.feedback(frame));
                    let local = Rect {
                        x: rect.x.saturating_sub(origin.0),
                        y: rect.y.saturating_sub(origin.1),
                        ..rect
                    };
                    if frame.render(
                        &self.decorations,
                        local,
                        client.title.clone(),
                        active,
                        buttons,
                        feedback,
                    ) && let Some(trace) = &self.trace
                    {
                        let _ = trace.try_send(format!(
                            "decoration {} {} {}",
                            client.window.id().protocol_id(),
                            rect.width,
                            frame.scale()
                        ));
                    }
                }
                client.render_join(&self.decorations, rect);
                client.node.set_position(rect.x, rect.y);
                if let Some(trace) = &self.trace {
                    let _ = trace.try_send(format!(
                        "frame {} {} {} {} {}",
                        client.window.id().protocol_id(),
                        rect.x,
                        rect.y,
                        rect.width,
                        rect.height
                    ));
                }
            }
        }
    }
}

impl Dispatch<Manager, ()> for State {
    event_created_child!(State, Manager, [
        river_window_manager_v1::EVT_WINDOW_OPCODE => (Window,()),
        river_window_manager_v1::EVT_OUTPUT_OPCODE => (Output,()),
        river_window_manager_v1::EVT_SEAT_OPCODE => (Seat,()),
    ]);

    fn event(
        state: &mut Self,
        manager: &Manager,
        event: river_window_manager_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use river_window_manager_v1::Event;
        match event {
            Event::Output { id } => state.screens.push(Screen {
                layer: state.layers.get_output(&id, qh, ()),
                output: id,
                global: None,
                origin: (0, 0),
                dimensions: None,
                area: None,
            }),
            Event::Seat { id } => state.inputs.push(Input {
                layer: state.layers.get_seat(&id, qh, ()),
                frame_input: Default::default(),
                pointer: Pointer::new(&id, &state.keys, qh),
                shortcuts: Shortcuts::new(
                    &state.keys,
                    &id,
                    state.private,
                    state.panel.is_some(),
                    state.test_lock,
                    state.brightness_keys,
                    qh,
                ),
                seat: id,
                focus: Focus::new(None),
            }),
            Event::Window { id } => {
                // The new window could be an unsaved-document prompt.
                state.reset_shortcuts();
                state.next_handle += 1;
                state.clients.push(Client {
                    handle: state.next_handle,
                    identifier: None,
                    pid: None,
                    app_id: "".into(),
                    parent: None,
                    node: id.get_node(qh, ()),
                    window: id,
                    proposed: false,
                    awaiting_focus: true,
                    in_stack: false,
                    frame: Floating::default(),
                    location: None,
                    fullscreen: None,
                    fullscreen_request: None,
                    minimize_requested: false,
                    wants_frame: false,
                    parked: false,
                    visibility: Visibility::Visible,
                    title: "".into(),
                    chrome: None,
                    clip: None,
                    join: None,
                });
            }
            Event::SessionLocked | Event::SessionUnlocked => {
                state.locked = matches!(event, Event::SessionLocked);
                for input in &mut state.inputs {
                    input.frame_input.reset();
                    input.focus.lock_changed(state.locked);
                }
                if state.test_lock {
                    state.report(if state.locked {
                        "locked-v1"
                    } else {
                        "unlocked-v1"
                    });
                }
                if state.locked {
                    state.freeze_checkpoint();
                }
                state.reset_shortcuts();
            }
            Event::ManageStart => {
                state.manage(manager);
                manager.manage_finish();
            }
            Event::RenderStart => {
                state.render();
                manager.render_finish();
                state.publish();
                // The launcher may attach a new panel as soon as it sees
                // the area report. Publish the recovered view first.
                state.report_area();
                // The first visible buffer can complete a family even
                // when a layer or a drag already ruled out focus.
                if state.clients.iter().any(|c| {
                    (c.awaiting_focus && c.frame.rect.is_some())
                        || (!state.locked && !c.in_stack && c.visible() && c.task_ready())
                        || (c.fullscreen.is_none() && c.frame.fit_request().is_some())
                }) {
                    manager.manage_dirty();
                }
            }
            Event::Unavailable | Event::Finished => {
                state.unavailable = matches!(event, Event::Unavailable);
                state.finished = true;
                manager.destroy();
            }
        }
    }
}

impl Dispatch<Window, ()> for State {
    fn event(
        state: &mut Self,
        window: &Window,
        event: river_window_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use river_window_v1::Event;
        let Some(i) = state.clients.iter().position(|c| c.window == *window) else {
            return;
        };
        match event {
            Event::DecorationHint { hint } => {
                state.clients[i].wants_frame = decorations::server_frame(hint);
                if let Some(trace) = &state.trace {
                    let _ = trace.try_send(format!(
                        "decoration-hint {} {hint:?}",
                        window.id().protocol_id()
                    ));
                }
            }
            Event::Identifier { identifier } => {
                state.clients[i].identifier = Some(identifier.into());
            }
            Event::Parent { parent } => {
                state.links_changed = true;
                state.clients[i].parent = state
                    .clients
                    .iter()
                    .find(|c| parent.as_ref() == Some(&c.window))
                    .map(|c| c.handle);
            }
            Event::UnreliablePid { unreliable_pid } => {
                state.clients[i].pid = u32::try_from(unreliable_pid).ok().filter(|pid| *pid > 0);
            }
            Event::AppId { app_id } => {
                state.clients[i].app_id = app_id
                    .unwrap_or_default()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(128)
                    .collect::<String>()
                    .into();
            }
            Event::Title { title } => {
                state.clients[i].title = title
                    .unwrap_or_default()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(256)
                    .collect::<String>()
                    .into();
            }
            Event::Dimensions { width, height } if state.clients[i].fullscreen.is_none() => {
                state.clients[i].frame.dimensions = Some((width, height))
            }
            Event::FullscreenRequested { .. } | Event::ExitFullscreenRequested => {
                state.clients[i].fullscreen_request =
                    Some(matches!(event, Event::FullscreenRequested { .. }));
            }
            Event::MinimizeRequested => state.clients[i].minimize_requested = true,
            Event::MaximizeRequested | Event::UnmaximizeRequested => {
                if !state
                    .inputs
                    .iter()
                    .any(|input| input.pointer.dragging(window))
                {
                    let frame = &mut state.clients[i].frame;
                    if matches!(event, Event::MaximizeRequested) {
                        frame.request = Some(Placement::Maximized);
                    } else if frame.placement() == Placement::Maximized
                        || frame.request == Some(Placement::Maximized)
                    {
                        frame.request = Some(Placement::Normal);
                    }
                }
            }
            Event::DimensionsHint {
                min_width,
                min_height,
                max_width,
                max_height,
            } => {
                state.clients[i].frame.limits = Limits {
                    min: (min_width, min_height),
                    max: (max_width, max_height),
                };
            }
            Event::PointerMoveRequested { seat } if state.clients[i].fullscreen.is_none() => {
                state.request_drag(seat, window, Action::Move)
            }
            Event::PointerResizeRequested {
                seat,
                edges: wayland_client::WEnum::Value(edges),
            } if !edges.is_empty() && state.clients[i].fullscreen.is_none() => {
                state.request_drag(seat, window, Action::Resize(edges));
            }
            Event::Closed => {
                let client = state.clients.remove(i);
                state.workspaces.other_recent.retain(|w| w != window);
                for child in &mut state.clients {
                    if child.parent == Some(client.handle) {
                        child.parent = None;
                    }
                }
                let parent = client.visible_parent(&state.clients);
                for input in &mut state.inputs {
                    input.shortcuts.cancel_switch();
                    input.focus.closed(window, parent);
                    if input.pointer.hovered.as_ref() == Some(window) {
                        input.pointer.hovered = None;
                    }
                }
                if let Some(trace) = &state.trace {
                    let _ = trace.try_send("window closed".into());
                }
                drop(client.chrome);
                drop(client.join);
                client.node.destroy();
                window.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<Output, ()> for State {
    fn event(
        state: &mut Self,
        output: &Output,
        event: river_output_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use river_output_v1::Event;
        let Some(i) = state.screens.iter().position(|s| s.output == *output) else {
            return;
        };
        match event {
            Event::WlOutput { name } => state.screens[i].global = Some(name),
            Event::Position { x, y } => state.screens[i].origin = (x, y),
            Event::Dimensions { width, height } => {
                state.screens[i].dimensions = Some((width, height))
            }
            Event::Removed => {
                let removed = state.screens.remove(i);
                if let Some(area) = removed.area {
                    for client in &mut state.clients {
                        client.frame.output_removed(area);
                    }
                }
                removed.layer.destroy();
                output.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<LayerOutput, ()> for State {
    fn event(
        state: &mut Self,
        layer: &LayerOutput,
        event: river_layer_shell_output_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let river_layer_shell_output_v1::Event::NonExclusiveArea {
            x,
            y,
            width,
            height,
        } = event;
        if let Some(s) = state.screens.iter_mut().find(|s| s.layer == *layer) {
            s.area = Some(Rect {
                x,
                y,
                width,
                height,
            });
            if let Some(trace) = &state.trace {
                let _ = trace.try_send(format!(
                    "area {} {x} {y} {width} {height}",
                    s.output.id().protocol_id()
                ));
            }
        }
    }
}

impl Dispatch<Seat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &Seat,
        event: river_seat_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use river_seat_v1::Event;
        let Some(i) = state.inputs.iter().position(|s| s.seat == *seat) else {
            return;
        };
        match event {
            Event::Removed => {
                let input = state.inputs.remove(i);
                input.pointer.destroy();
                if state.brightness_keys {
                    state.report("brightness-stop-v1");
                }
                state.press_special(None);
                input.shortcuts.destroy();
                input.layer.destroy();
                state.reset_shortcuts();
                seat.destroy();
            }
            Event::WlSeat { name } => state.inputs[i].frame_input.bind(name, &state.decorations),
            Event::PointerEnter { window } => state.inputs[i].pointer.hovered = Some(window),
            Event::PointerLeave => state.inputs[i].pointer.hovered = None,
            Event::PointerPosition { x, y } => state.inputs[i].pointer.position = Some((x, y)),
            Event::OpDelta { dx, dy } => state.inputs[i].pointer.delta(dx, dy),
            Event::OpRelease => state.inputs[i].pointer.release(),
            Event::WindowInteraction { window }
                if state
                    .clients
                    .iter()
                    .any(|c| c.visible() && c.window == window) =>
            {
                state.inputs[i].focus.select(window, true)
            }
            _ => {}
        }
    }
}

impl Dispatch<LayerSeat, ()> for State {
    fn event(
        state: &mut Self,
        layer: &LayerSeat,
        event: river_layer_shell_seat_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use river_layer_shell_seat_v1::Event;
        let focus = match event {
            Event::FocusExclusive => LayerFocus::Exclusive,
            Event::FocusNonExclusive => LayerFocus::OnDemand,
            Event::FocusNone => LayerFocus::None,
        };
        if let Some(input) = state.inputs.iter_mut().find(|s| s.layer == *layer) {
            input.focus.layer_changed(focus);
            if let Some(trace) = &state.trace {
                let _ = trace.try_send(format!("layer-focus {focus:?}"));
            }
        }
    }
}

delegate_noop!(State: ignore Node);
delegate_noop!(State: ignore LayerShell);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    evergreen_state::explain("Arranges the windows. Started by evergreen-session.");
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let qh = queue.handle();
    let manager: Manager = globals.bind(&qh, 1..=6, ())?;
    let layers = globals.bind(&qh, 1..=1, ())?;
    let keys: Bindings = globals.bind(&qh, 1..=3, ())?;
    // Keep the launcher pipe separate from optional human-readable traces.
    let private = std::env::args().any(|arg| arg == "--private-session");
    let report = private || std::env::args().any(|arg| arg == "--report-area");
    let writer = || {
        let (tx, rx) = sync_channel::<String>(64);
        std::thread::spawn(move || {
            let mut output = std::io::stdout().lock();
            for line in rx {
                if writeln!(output, "{line}").is_err() {
                    break;
                }
            }
        });
        tx
    };
    let mut restore = None;
    let panel = std::env::args()
        .any(|arg| arg == "--panel-state")
        .then(|| panel::Panel::start(manager.clone(), connection.clone(), &mut restore))
        .transpose()?;
    let decorations = decorations::Resources::new(&globals, &qh, manager, &connection)?;
    let mut state = State {
        // River 0.5.2 did not replay session_locked on a replacement bind.
        // Only an explicit session_unlocked may clear an inherited lock.
        locked: restore.as_ref().is_some_and(|layout| layout.locked),
        brightness_keys: private && std::env::args().any(|arg| arg == "--brightness-keys"),
        test_lock: private && std::env::args().any(|arg| arg == "--test-lock"),
        restore,
        panel,
        next_handle: 0,
        press_since: 0,
        links_changed: false,
        preview: decorations::Preview::new(&decorations)?,
        decorations,
        layers,
        keys,
        private,
        exit: None,
        screens: vec![],
        inputs: vec![],
        clients: vec![],
        workspaces: Default::default(),
        finished: false,
        unavailable: false,
        trace: (!report && std::env::args().any(|arg| arg == "--trace")).then(writer),
        reports: report.then(writer),
        last_area: None,
    };
    while !state.finished {
        queue.blocking_dispatch(&mut state)?;
    }
    connection.flush()?;
    if state.unavailable {
        return Err("River window management unavailable. Is another manager running?".into());
    }
    Ok(())
}
