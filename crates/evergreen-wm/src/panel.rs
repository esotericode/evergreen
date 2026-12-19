// SPDX-License-Identifier: GPL-3.0-or-later
//! A slow or lost panel cannot hold up River. Publish the most recent complete
//! view after render_finish. Only the manager thread can act on a live window.
use crate::{Manager, State, recovery};
use evergreen_state::{self as wire, Activate, Event, layout::Layout};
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
    action: Activate,
    reply: oneshot::Sender<bool>,
}

pub struct Panel {
    layouts: Option<watch::Sender<Arc<Layout>>>,
    views: watch::Sender<Arc<wire::State>>,
    actions: mpsc::Receiver<Request>,
    generation: Arc<AtomicU64>,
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
        let (layouts, updates) = watch::channel(Arc::new(Layout::default()));
        let save = std::env::args().any(|a| a == "--checkpoint");
        let (views, rx) = watch::channel(Arc::new(wire::State::default()));
        let (tx, actions) = mpsc::channel(4);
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
                    let control = tokio::net::UnixDatagram::from_std(control)?;
                    let next = || control.async_io(Interest::READABLE, || wire::receive(&control));
                    let mut peer = next().await?;
                    loop {
                        let mut bytes = [0; 8];
                        std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
                        let id = u64::from_ne_bytes(bytes).max(1);
                        active.store(id, Ordering::Release);
                        let replacement = tokio::select! {
                            biased;
                            result=next()=>Some(result),
                            _=serve(peer,id,rx.clone(),&tx,&manager,&connection)=>None,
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
            generation,
        })
    }
}

async fn serve(
    peer: UnixStream,
    generation: u64,
    mut views: watch::Receiver<Arc<wire::State>>,
    actions: &mpsc::Sender<Request>,
    manager: &Manager,
    connection: &Connection,
) -> io::Result<()> {
    peer.set_nonblocking(true)?;
    let mut stream = tokio::net::UnixStream::from_std(peer)?;
    wire::handshake(&mut stream).await?;
    let (mut reader, mut writer) = stream.split();
    let first = views.borrow_and_update().clone();
    let mut revision = first.revision;
    wire::send(&mut writer, &Event::change(generation, None, first)).await?;
    let (results, mut replies) = mpsc::channel(1);

    // A read may be partway through a packet when a view changes. Keep it
    // alive until the whole connection ends, independently of the writer.
    let requests = async {
        loop {
            let action: Activate = wire::read(&mut reader).await?;
            let (reply, response) = oneshot::channel();
            let accepted = if action.generation == generation {
                actions
                    .send(Request { action, reply })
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
                    handle: action.handle,
                    accepted,
                })
                .await
                .map_err(|_| io::ErrorKind::BrokenPipe)?;
        }
    };
    let updates = async {
        loop {
            let packet = tokio::select! {
                result=views.changed()=>{
                    result.map_err(|_|io::ErrorKind::BrokenPipe)?;
                    let state=views.borrow_and_update().clone();
                    let previous=revision;
                    revision=state.revision;
                    Event::change(generation,Some(previous),state)
                }
                reply=replies.recv()=>reply.ok_or(io::ErrorKind::BrokenPipe)?,
            };
            wire::send(&mut writer, &packet).await?;
        }
    };
    tokio::select! { result=requests=>result, result=updates=>result }
}

impl State {
    fn can_activate(&self) -> bool {
        !self.locked
            && self.inputs.len() == 1
            && self.inputs[0].focus.available()
            && !self.inputs[0].pointer.busy()
    }

    pub fn publish(&self) {
        let Some(panel) = &self.panel else {
            return;
        };
        let focused = self.inputs.first().and_then(|i| i.focus.focused_window());
        let visible = if self.locked {
            &[][..]
        } else {
            &self.clients[..]
        };
        let mut windows = visible.iter().filter_map(|c| {
            let rect = c.frame.rect?;
            Some(wire::Window {
                handle: c.handle,
                title: c.title.clone(),
                app_id: c.app_id.clone(),
                parent: c.parent,
                rect: [rect.x, rect.y, rect.width, rect.height],
                focused: focused == Some(&c.window),
            })
        });
        let mut view = wire::State {
            revision: 0,
            windows: windows.by_ref().take(wire::MAX_WINDOWS).collect(),
            can_activate: self.can_activate(),
            overflow: windows.next().is_some(),
        };
        let last = panel.views.borrow().clone();
        view.revision = last.revision;
        if view != *last {
            view.revision += 1;
            panel.views.send_replace(Arc::new(view));
            if let Some(layouts) = &panel.layouts {
                let next = self.layout();
                if next != **layouts.borrow() {
                    layouts.send_replace(Arc::new(next));
                }
            }
        }
    }

    pub fn manage_panel(&mut self) {
        let allowed = self.can_activate();
        let Some(panel) = &mut self.panel else {
            return;
        };
        for _ in 0..4 {
            let Ok(Request { action, reply }) = panel.actions.try_recv() else {
                break;
            };
            let state = panel.views.borrow();
            let valid = allowed
                && state.can_activate
                && !reply.is_closed()
                && action.generation == panel.generation.load(Ordering::Acquire)
                && action.revision == state.revision
                && state.windows.iter().any(|w| w.handle == action.handle);
            let target = self.clients.iter().find(|c| c.handle == action.handle);
            let accepted = if valid && let Some(client) = target {
                self.inputs[0].focus.select(client.window.clone(), true);
                true
            } else {
                false
            };
            let _ = reply.send(accepted);
        }
    }
}
