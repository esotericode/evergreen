// SPDX-License-Identifier: GPL-3.0-or-later
//! A slow or lost panel cannot hold up River. Publish the most recent complete
//! view after render_finish. Only the manager thread can act on a live window.
use crate::{Manager, State, desktop, recovery};
use evergreen_state::{
    self as wire, Control, Event, SessionAction, TaskAction, TaskRequest, layout::Layout,
};
use std::{
    io::{self, Read},
    os::unix::net::{UnixDatagram, UnixStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::{
    io::Interest,
    sync::{mpsc, oneshot, watch},
};
use wayland_client::Connection;

struct Request {
    command: TaskRequest,
    reply: oneshot::Sender<bool>,
}

pub struct Panel {
    layouts: Option<watch::Sender<Option<Arc<Layout>>>>,
    views: watch::Sender<Arc<wire::State>>,
    actions: mpsc::Receiver<Request>,
    shortcuts: mpsc::Sender<wire::PanelShortcut>,
    special: mpsc::Sender<(u64, wire::SpecialPress)>,
    exits: mpsc::Receiver<SessionAction>,
    wakes: watch::Sender<Option<std::time::Instant>>,
    generation: Arc<AtomicU64>,
}

struct Presses {
    shortcuts: mpsc::Receiver<wire::PanelShortcut>,
    special: mpsc::Receiver<(u64, wire::SpecialPress)>,
}

impl Panel {
    pub fn start(
        manager: Manager,
        connection: Connection,
        restore: &mut Option<Layout>,
    ) -> io::Result<Self> {
        let control = UnixDatagram::from(wire::inherited()?);
        control.set_nonblocking(true)?;
        if std::env::args().any(|a| a == "--restore") {
            *restore = Some(recovery::receive(&control)?);
        }
        let (layouts, updates) = watch::channel(None);
        let save = std::env::args().any(|a| a == "--checkpoint");
        // A replacement may stay locked longer than the restart window.
        // Carry only its frozen snapshot forward until River reports unlock.
        if save && let Some(layout) = restore.as_ref().filter(|l| l.locked) {
            layouts.send_replace(Some(Arc::new(layout.clone())));
        }
        let (views, rx) = watch::channel(Arc::new(wire::State::default()));
        let (tx, actions) = mpsc::channel(4);
        let (shortcuts, pending) = mpsc::channel(1);
        let (special, keys) = mpsc::channel(8);
        let mut presses = Presses {
            shortcuts: pending,
            special: keys,
        };
        let (approved, exits) = mpsc::channel(1);
        let (wakes, mut deadlines) = watch::channel(None::<std::time::Instant>);
        let generation = Arc::new(AtomicU64::new(0));
        let active = generation.clone();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        std::thread::Builder::new()
            .name("panel-state".into())
            .spawn(move || {
                let result: io::Result<()> = runtime.block_on(async {
                    if save {
                        let return_path = control.try_clone()?;
                        tokio::spawn(async move {
                            if recovery::send(return_path, updates).await.is_err() {
                                eprintln!("Manager layout channel failed");
                            }
                        });
                    }
                    let wake = (manager.clone(), connection.clone());
                    tokio::spawn(async move {
                        while deadlines.changed().await.is_ok() {
                            loop {
                                let latest = *deadlines.borrow_and_update();
                                let Some(at) = latest else { break };
                                // A newer deadline replaces this one.
                                match tokio::time::timeout_at(at.into(), deadlines.changed()).await
                                {
                                    Ok(Ok(())) => {}
                                    Ok(Err(_)) => return,
                                    Err(_) => {
                                        wake.0.manage_dirty();
                                        let _ = wake.1.flush();
                                        break;
                                    }
                                }
                            }
                        }
                    });
                    let control = tokio::net::UnixDatagram::from_std(control)?;
                    // Handle an approved exit without dropping the panel.
                    let next = || async {
                        loop {
                            let read = || wire::receive_control(&control);
                            match control.async_io(Interest::READABLE, read).await? {
                                Control::Panel(peer) => return io::Result::Ok(peer),
                                Control::Close(action) => {
                                    let _ = approved.try_send(action);
                                    manager.manage_dirty();
                                    let _ = connection.flush();
                                }
                            }
                        }
                    };
                    let mut peer = next().await?;
                    loop {
                        let mut bytes = [0; 8];
                        std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
                        let id = u64::from_ne_bytes(bytes).max(1);
                        active.store(id, Ordering::Release);
                        let replacement = tokio::select! {
                            biased;
                            result=next()=>Some(result),
                            _=serve(peer,id,rx.clone(),&tx,&mut presses,&manager,&connection)=>None,
                        };
                        active.store(0, Ordering::Release);
                        peer = match replacement {
                            Some(result) => result?,
                            None => next().await?,
                        };
                    }
                });
                if result.is_err() {
                    eprintln!("Panel state supervisor disconnected");
                }
            })?;
        Ok(Self {
            layouts: save.then_some(layouts),
            views,
            actions,
            shortcuts,
            special,
            exits,
            wakes,
            generation,
        })
    }

    /// Run a manage sequence then, even if no window changes before it.
    pub fn wake_at(&self, at: std::time::Instant) {
        self.wakes.send_replace(Some(at));
    }
}

async fn serve(
    peer: UnixStream,
    generation: u64,
    mut views: watch::Receiver<Arc<wire::State>>,
    actions: &mpsc::Sender<Request>,
    presses: &mut Presses,
    manager: &Manager,
    connection: &Connection,
) -> io::Result<()> {
    peer.set_nonblocking(true)?;
    let mut stream = tokio::net::UnixStream::from_std(peer)?;
    wire::handshake(&mut stream).await?;
    let (mut reader, mut writer) = stream.split();
    let first = views.borrow_and_update().clone();
    let first_revision = first.revision;
    let mut revision = first_revision;
    wire::send(&mut writer, &Event::change(generation, None, first)).await?;
    let (results, mut replies) = mpsc::channel(1);

    // A read may be partway through a packet when a view changes. Keep it
    // alive until the whole connection ends, independently of the writer.
    let requests = async {
        loop {
            let command: TaskRequest = wire::read(&mut reader).await?;
            let (reply, response) = oneshot::channel();
            let accepted = if command.generation == generation && command.revision >= first_revision
            {
                actions
                    .send(Request { command, reply })
                    .await
                    .map_err(|_| io::ErrorKind::BrokenPipe)?;
                manager.manage_dirty();
                let _ = connection.flush();
                response.await.unwrap_or(false)
            } else {
                false
            };
            results
                .send(Event::Result {
                    handle: command.handle,
                    accepted,
                })
                .await
                .map_err(|_| io::ErrorKind::BrokenPipe)?;
        }
    };
    let updates = async {
        loop {
            let packet = tokio::select! {
                // The newest view first. A shortcut refers to it.
                biased;
                result=views.changed()=>{
                    result.map_err(|_|io::ErrorKind::BrokenPipe)?;
                    let state=views.borrow_and_update().clone();
                    let previous=revision;
                    revision=state.revision;
                    Event::change(generation,Some(previous),state)
                }
                reply=replies.recv()=>reply.ok_or(io::ErrorKind::BrokenPipe)?,
                press=presses.special.recv()=>{
                    let (target,press)=press.ok_or(io::ErrorKind::BrokenPipe)?;
                    if target != generation {
                        continue;
                    }
                    Event::Special(press)
                }
                press=presses.shortcuts.recv()=>{
                    let press=press.ok_or(io::ErrorKind::BrokenPipe)?;
                    if press.generation != generation {
                        continue;
                    }
                    Event::PanelShortcut(press)
                }
            };
            wire::send(&mut writer, &packet).await?;
        }
    };
    tokio::select! { result=requests=>result, result=updates=>result }
}

impl State {
    pub fn focus_panel(&self, target: wire::PanelTarget) {
        let access = self.task_access();
        if let Some(panel) = &self.panel
            && target.reachable(access)
        {
            let generation = panel.generation.load(Ordering::Acquire);
            let view = panel.views.borrow();
            if generation != 0
                && view.access == access
                && (target != wire::PanelTarget::Tasks || !view.windows.is_empty())
            {
                let _ = panel.shortcuts.try_send(wire::PanelShortcut::new(
                    target,
                    generation,
                    view.revision,
                ));
            }
        }
    }

    /// The panel owns the audio connection. Losing the panel also ends a held key.
    pub fn press_special(&self, key: Option<wire::SpecialKey>) {
        if let Some(panel) = &self.panel {
            let generation = panel.generation.load(Ordering::Acquire);
            let _ = panel
                .special
                .try_send((generation, wire::SpecialPress::new(key)));
        }
    }

    fn task_access(&self) -> wire::TaskAccess {
        use wire::TaskAccess::*;
        if self.locked
            || self.inputs.len() != 1
            || self.inputs[0].pointer.busy()
            || self.inputs[0].shortcuts.preview().is_some()
        {
            return Blocked;
        }
        let focus = &self.inputs[0].focus;
        if focus.available() {
            Available
        } else if focus.on_demand() {
            OnDemand
        } else {
            Blocked
        }
    }

    // A lock hides tasks, but it isn't an empty desktop. Mark the last
    // complete checkpoint immediately, before publishing the empty view.
    // Never turn a missing or invalid checkpoint into a usable one.
    pub fn freeze_checkpoint(&self) {
        if let Some(layouts) = self.panel.as_ref().and_then(|p| p.layouts.as_ref()) {
            layouts.send_if_modified(|last| {
                let Some(layout) = last else { return false };
                if layout.locked {
                    return false;
                }
                Arc::make_mut(layout).locked = true;
                true
            });
        }
    }

    pub fn publish(&mut self) {
        let Some(panel) = &self.panel else {
            return;
        };
        let focused = self.inputs.first().and_then(|i| i.focus.focused_window());
        let visible = if self.locked {
            &[][..]
        } else {
            &self.clients[..]
        };
        // Publish a new task together with its first focus decision.
        let mut windows = visible.iter().filter(|c| c.task_ready()).filter_map(|c| {
            let rect = c.fullscreen.or(c.frame.rect)?;
            Some(wire::Window {
                handle: c.handle,
                title: c.title.clone(),
                app_id: c.app_id.clone(),
                parent: c.parent,
                rect: [rect.x, rect.y, rect.width, rect.height],
                focused: focused == Some(&c.window),
                minimized: !c.visible(),
            })
        });
        let mut view = wire::State {
            workspace: self.workspaces.current,
            revision: 0,
            windows: windows.by_ref().take(wire::MAX_WINDOWS).collect(),
            // A launch can finish on the other workspace. Keep the hints out
            // of the task list, focus decisions and recovery checkpoint.
            window_pids: visible
                .iter()
                .filter(|c| c.frame.rect.is_some())
                .filter_map(|c| c.pid)
                .take(wire::MAX_WINDOWS)
                .collect(),
            access: self.task_access(),
            unlocked_since: None,
            can_lock: self.test_lock,
            overflow: windows.next().is_some(),
            showing_desktop: desktop::active(visible),
            fullscreen: visible
                .iter()
                .any(|c| c.visible() && c.fullscreen.is_some()),
            switcher: self
                .inputs
                .first()
                .and_then(|input| input.shortcuts.preview())
                .cloned(),
        };
        let last = panel.views.borrow().clone();
        view.revision = last.revision;
        if !self.locked {
            view.unlocked_since = Some(last.unlocked_since.unwrap_or(last.revision + 1));
        }
        let changed = view != *last;
        if changed {
            view.revision += 1;
            // Label churn, including another application's page title,
            // does not change what a button press means. Never carry an
            // command across a focus, visibility, policy, geometry or lifetime change.
            if view.access != last.access || !view.same_windows(&last) || !view.same_focus(&last) {
                self.press_since = view.revision;
            }
            panel.views.send_replace(Arc::new(view));
        }
        // Leave the frozen checkpoint alone until River reports unlock.
        if let Some(layouts) = &panel.layouts
            && !self.locked
        {
            // The task list omits parked clients and output assignments.
            if !changed {
                let last = layouts.borrow();
                if self.can_checkpoint() == last.is_some()
                    && last
                        .as_ref()
                        .is_none_or(|l| !l.locked && self.placements_unchanged(l))
                {
                    return;
                }
            }
            let next = self.layout();
            if next.as_ref() != layouts.borrow().as_deref() {
                layouts.send_replace(next.map(Arc::new));
            }
        }
    }

    // Lock and Sign out act here. The supervisor first checks whether the
    // computer can sleep, restart or shut down before any window closes.
    fn request_session(&mut self, action: SessionAction) -> bool {
        match action {
            SessionAction::Lock => self.request_lock(),
            SessionAction::SignOut => self.request_exit(action),
            SessionAction::Sleep | SessionAction::Restart | SessionAction::ShutDown => self
                .reports
                .as_ref()
                .is_some_and(|s| s.try_send(format!("session-v1 {}", action.name())).is_ok()),
        }
    }

    pub fn manage_panel(&mut self) {
        if let Some(action) = self.panel.as_mut().and_then(|p| p.exits.try_recv().ok()) {
            self.request_exit(action);
        }
        let mut allowed = self.task_access() == wire::TaskAccess::Available;
        for _ in 0..4 {
            let Some(panel) = &mut self.panel else {
                return;
            };
            let Ok(Request { command, reply }) = panel.actions.try_recv() else {
                break;
            };
            let state = panel.views.borrow();
            let generation = panel.generation.load(Ordering::Acquire);
            if matches!(command.action, TaskAction::Session(..)) {
                let action = command
                    .current_session(generation, &state)
                    .filter(|_| !reply.is_closed());
                drop(state);
                let accepted = action.is_some_and(|action| self.request_session(action));
                let _ = reply.send(accepted);
                if accepted {
                    return;
                }
                continue;
            }
            let valid = allowed
                && state.workspace == self.workspaces.current
                && state.access == wire::TaskAccess::Available
                && !reply.is_closed()
                && command.generation == generation
                && (self.press_since..=state.revision).contains(&command.revision);
            // These operations depend on the entire ordering. A window may
            // already have changed in this manage batch, before publication.
            if matches!(
                command.action,
                TaskAction::MoveTo(_)
                    | TaskAction::ShowDesktop
                    | TaskAction::SwitchWorkspace(_)
                    | TaskAction::MoveWorkspace(_)
            ) {
                let accepted = valid
                    && self.exit.is_none()
                    && !state.overflow
                    && state.showing_desktop == desktop::active(&self.clients)
                    && state.windows.len() == self.clients.iter().filter(|c| !c.parked).count()
                    && state
                        .windows
                        .iter()
                        .zip(self.clients.iter().filter(|c| !c.parked))
                        .all(|(shown, live)| {
                            shown.handle == live.handle
                                && shown.minimized != live.visible()
                                && shown.parent == live.parent
                                && shown.focused
                                    == (self.inputs[0].focus.focused_window() == Some(&live.window))
                        })
                    && match command.action {
                        TaskAction::MoveTo(destination) => {
                            move_task(&mut self.clients, command.handle, destination, |c| c.handle)
                        }
                        TaskAction::SwitchWorkspace(destination) => {
                            if command.handle == 0 && destination == self.workspaces.current.other()
                            {
                                self.workspaces
                                    .switch(&mut self.clients, &mut self.inputs[0]);
                                true
                            } else {
                                false
                            }
                        }
                        TaskAction::MoveWorkspace(destination) => {
                            destination == self.workspaces.current.other()
                                && !self.links_changed
                                && self.workspaces.move_family(
                                    &mut self.clients,
                                    &mut self.inputs[0],
                                    command.handle,
                                )
                        }
                        TaskAction::ShowDesktop => {
                            command.handle == 0
                                && desktop::toggle(&mut self.clients, &mut self.inputs[0])
                        }
                        _ => unreachable!(),
                    };
                allowed &= !accepted;
                let _ = reply.send(accepted);
                continue;
            }
            // Interpret the press against the last rendered view. A pending
            // focus change must never turn a raise into a minimize.
            let accepted = if valid
                && let Some(shown) = state.windows.iter().find(|w| w.handle == command.handle)
                && !(shown.minimized && command.action == TaskAction::Minimize)
                // A link change can redirect activation before the new
                // parent information reaches the published view.
                && !(self.links_changed && command.action == TaskAction::Press)
                && let Some(client) = self.clients.iter_mut().find(|c| !c.parked && c.handle == command.handle)
                && client.visible() != shown.minimized
                && shown.focused == (self.inputs[0].focus.focused_window() == Some(&client.window))
            {
                let input = &mut self.inputs[0];
                // A hidden application may show an in-window save prompt.
                // Show it before close and leave it usable on cancellation.
                if !client.visible() {
                    client.show();
                }
                match command.action {
                    TaskAction::Session(..)
                    | TaskAction::ShowDesktop
                    | TaskAction::MoveTo(_)
                    | TaskAction::SwitchWorkspace(_)
                    | TaskAction::MoveWorkspace(_) => unreachable!(),
                    TaskAction::Close => {
                        if shown.minimized {
                            input.focus.select(client.window.clone(), true);
                        }
                        input.focus.expect_close_prompt(
                            vec![client.window.clone()],
                            std::time::Instant::now() + crate::policy::CLOSE_GRACE,
                        );
                        client.window.close();
                    }
                    TaskAction::Press if !shown.focused => {
                        crate::stacking::select_task(
                            &self.clients,
                            command.handle,
                            &mut input.focus,
                        );
                    }
                    TaskAction::Press | TaskAction::Minimize => {
                        client.minimize(input);
                    }
                }
                allowed = false;
                true
            } else {
                false
            };
            let _ = reply.send(accepted);
        }
    }
}

// Task order is independent of River node stacking and the seat’s focus history.
// Keep the assigned handles intact, including across moves of hidden tasks.
fn move_task<T>(
    tasks: &mut [T],
    source: u64,
    destination: u64,
    handle: impl Fn(&T) -> u64,
) -> bool {
    let locate = |id| tasks.iter().position(|task| handle(task) == id);
    match (locate(source), locate(destination)) {
        (Some(from), Some(to)) if from < to => tasks[from..=to].rotate_left(1),
        (Some(from), Some(to)) if from > to => tasks[to..=from].rotate_right(1),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_shifts_the_range_and_rejects_retired_handles() {
        let mut tasks = [7, 10, 11, 16];
        assert!(move_task(&mut tasks, 7, 11, |&id| id));
        assert_eq!(tasks, [10, 11, 7, 16]);
        assert!(move_task(&mut tasks, 16, 11, |&id| id));
        for (from, to) in [(11, 11), (11, 12), (9, 10), (0, 11)] {
            assert!(!move_task(&mut tasks, from, to, |&id| id));
        }
        assert_eq!(tasks, [10, 16, 11, 7]);
    }
}
