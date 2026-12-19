// SPDX-License-Identifier: GPL-3.0-or-later
//! A replacement manager gets one chance to match River's initial window set.
//! Never match by local handle, object number, title, application or map order.
use crate::{State, policy::Rect};
use evergreen_state::{
    MAX_WINDOWS,
    layout::{INVALIDATED, Layout, MAX_SIZE},
};
use std::{io, os::unix::net::UnixDatagram, sync::Arc};
use tokio::sync::watch;
use wayland_client::Proxy;

pub fn receive(control: &UnixDatagram) -> io::Result<Layout> {
    // The launcher queues this before exec, on a fresh nonblocking socket.
    let mut bytes = vec![0; MAX_SIZE + 1];
    let n = control.recv(&mut bytes)?;
    Layout::decode(&bytes[..n])
}

pub async fn send(
    control: UnixDatagram,
    mut layouts: watch::Receiver<Option<Arc<Layout>>>,
) -> io::Result<()> {
    let socket = tokio::net::UnixDatagram::from_std(control)?;
    while layouts.changed().await.is_ok() {
        let layout = layouts.borrow_and_update().clone();
        // Invalidate the previous recovery point if a complete packet
        // cannot fit the host's datagram limit.
        if let Some(layout) = layout
            && let Ok(packet) = layout.encode()
            && socket.send(&packet).await.is_ok()
        {
            continue;
        }
        socket.send(INVALIDATED).await?;
    }
    Ok(())
}

impl State {
    pub fn can_checkpoint(&self) -> bool {
        !self.locked
            && self.inputs.len() == 1
            && self.screens.len() == 1
            && self.clients.len() <= MAX_WINDOWS
            && self
                .clients
                .iter()
                .all(|c| c.identifier.is_some() && c.frame.rect.is_some())
    }

    pub fn layout(&self) -> Option<Layout> {
        if !self.can_checkpoint() {
            return None;
        }
        // Local object numbers only index simultaneous live proxies on this
        // connection. Only River identifiers cross the process boundary.
        let mut ids = std::collections::HashMap::new();
        let mut layout = Layout::default();
        for client in &self.clients {
            let id = client.identifier.as_ref()?;
            let r = client.frame.rect?;
            if layout
                .windows
                .insert(id.clone(), [r.x, r.y, r.width, r.height])
                .is_some()
            {
                return None;
            }
            ids.insert(client.window.id().protocol_id(), id);
            if client.minimized {
                layout.minimized.push(id.clone());
            }
        }
        for window in self.inputs[0].focus.history() {
            let &id = ids.get(&window.id().protocol_id())?;
            layout.recent.push(id.clone());
        }
        Some(layout)
    }

    pub fn restore(&mut self, mut layout: Layout) {
        let mut matched = std::collections::BTreeMap::new();
        let minimized: std::collections::HashSet<_> = layout.minimized.into_iter().collect();
        if !self.locked && self.inputs.len() == 1 && self.screens.len() == 1 {
            for client in &mut self.clients {
                let Some(id) = &client.identifier else {
                    continue;
                };
                let Some([x, y, width, height]) = layout.windows.remove(id) else {
                    continue;
                };
                if minimized.contains(id) {
                    client.minimized = true;
                    client.window.hide();
                } else {
                    client.window.show();
                }
                // Floating::place fits this to the current work area using
                // the actual dimensions committed in response to our offer.
                client.frame.rect = Some(Rect {
                    x,
                    y,
                    width,
                    height,
                });
                matched.insert(id.clone(), client.window.clone());
            }
        }
        // A prompt may have opened while no manager was listening. Do
        // not transfer a missing target's focus to any surviving window.
        let mut restored_focus = false;
        for input in &mut self.inputs {
            let recent = if matched.len() == self.clients.len() && layout.windows.is_empty() {
                layout.recent.iter().map(|id| matched[id].clone()).collect()
            } else {
                Vec::new()
            };
            restored_focus = !recent.is_empty() && !input.focus.layer_active();
            input.focus.recover(recent);
            if !self.locked && !input.focus.layer_active() && !restored_focus {
                input.seat.clear_focus();
            }
        }
        if let Some(reports) = &self.reports {
            let _ = reports.try_send(format!(
                "restored-v1 {} {} {restored_focus}",
                matched.len(),
                self.clients.len(),
            ));
        }
    }
}
