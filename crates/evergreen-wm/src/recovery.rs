// SPDX-License-Identifier: GPL-3.0-or-later
//! A replacement manager gets one chance to match River's initial window set.
//! Never match by local handle, object number, title, application or map order.
use crate::{State, policy::Rect};
use evergreen_state::{
    MAX_WINDOWS,
    layout::{Layout, MAX_SIZE},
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
    mut layouts: watch::Receiver<Arc<Layout>>,
) -> io::Result<()> {
    let socket = tokio::net::UnixDatagram::from_std(control)?;
    while layouts.changed().await.is_ok() {
        let layout = layouts.borrow_and_update().clone();
        // Invalidate the previous recovery point if a complete packet
        // cannot fit the host's datagram limit.
        let packet = layout.encode().or_else(|_| Layout::default().encode())?;
        if socket.send(&packet).await.is_err() {
            socket.send(&Layout::default().encode()?).await?;
        }
    }
    Ok(())
}

impl State {
    // An empty layout invalidates a previous recovery point.
    pub fn layout(&self) -> Layout {
        if self.locked
            || self.inputs.len() != 1
            || self.screens.len() != 1
            || self.clients.len() > MAX_WINDOWS
        {
            return Layout::default();
        }
        // Local object numbers only index simultaneous live proxies on this
        // connection. Only River identifiers cross the process boundary.
        let mut ids = std::collections::HashMap::new();
        let mut layout = Layout::default();
        for client in &self.clients {
            let (Some(id), Some(r)) = (&client.identifier, client.frame.rect) else {
                return Layout::default();
            };
            if layout
                .windows
                .insert(id.clone(), [r.x, r.y, r.width, r.height])
                .is_some()
            {
                return Layout::default();
            }
            ids.insert(client.window.id().protocol_id(), id);
        }
        for window in self.inputs[0].focus.history() {
            let Some(&id) = ids.get(&window.id().protocol_id()) else {
                return Layout::default();
            };
            layout.recent.push(id.clone());
        }
        layout
    }

    pub fn restore(&mut self, mut layout: Layout) {
        let mut matched = std::collections::BTreeMap::new();
        if !self.locked && self.inputs.len() == 1 && self.screens.len() == 1 {
            for client in &mut self.clients {
                let Some(id) = &client.identifier else {
                    continue;
                };
                let Some([x, y, width, height]) = layout.windows.remove(id) else {
                    continue;
                };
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
