// SPDX-License-Identifier: GPL-3.0-or-later
//! A replacement manager gets one chance to match River's initial window set.
//! Never match by local handle, object number, title, application or map order.
use crate::{State, Visibility, policy::Rect};
use evergreen_state::{
    MAX_WINDOWS,
    layout::{INVALIDATED, Layout, MAX_SIZE},
};
use std::{collections::HashMap, io, os::unix::net::UnixDatagram, sync::Arc};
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

    // Compare in task order without rebuilding both histories on each
    // render. The active task list was already compared by publish().
    pub fn parked_unchanged(&self, layout: &Layout) -> bool {
        self.clients.len() == layout.windows.len()
            && self.clients.iter().zip(&layout.windows).all(
                |(c, (id, rect, placement, workspace))| {
                    if !c.parked {
                        return *workspace == layout.workspace;
                    }
                    *workspace != layout.workspace
                        && c.identifier.as_ref() == Some(id)
                        && c.frame.placement() == *placement
                        && c.frame
                            .normal()
                            .is_some_and(|r| [r.x, r.y, r.width, r.height] == *rect)
                },
            )
    }

    pub fn layout(&self) -> Option<Layout> {
        if !self.can_checkpoint() {
            return None;
        }
        // Local object numbers only index simultaneous live proxies on this
        // connection. Only River identifiers cross the process boundary.
        let mut ids = std::collections::HashMap::new();
        let mut layout = Layout {
            workspace: self.workspaces.current,
            ..Layout::default()
        };
        for client in &self.clients {
            let id = client.identifier.as_ref()?;
            let r = client.frame.normal()?;
            layout.windows.push((
                id.clone(),
                [r.x, r.y, r.width, r.height],
                client.frame.placement(),
                if client.parked {
                    layout.workspace.other()
                } else {
                    layout.workspace
                },
            ));
            ids.insert(client.window.id().protocol_id(), id);
            match client.visibility {
                Visibility::Visible => {}
                Visibility::Minimized => layout.minimized.push(id.clone()),
                Visibility::Desktop(rank) => {
                    layout.desktop.insert(id.clone(), rank);
                }
            }
        }
        for window in self.inputs[0].focus.history() {
            let &id = ids.get(&window.id().protocol_id())?;
            layout.recent.push(id.clone());
        }
        for window in &self.workspaces.other_recent {
            let &id = ids.get(&window.id().protocol_id())?;
            layout.other_recent.push(id.clone());
        }
        Some(layout)
    }

    pub fn restore(&mut self, layout: Layout) -> HashMap<u64, usize> {
        let mut slots = HashMap::new();
        let mut saved: HashMap<_, _> = layout
            .windows
            .into_iter()
            .enumerate()
            .map(|(rank, (id, rect, placement, workspace))| {
                (id, (rank, rect, placement, workspace))
            })
            .collect();
        let mut matched = std::collections::BTreeMap::new();
        let minimized: std::collections::HashSet<_> = layout.minimized.into_iter().collect();
        if !self.locked && self.inputs.len() == 1 && self.screens.len() == 1 {
            self.workspaces.current = layout.workspace;
            for client in &mut self.clients {
                let Some(id) = &client.identifier else {
                    continue;
                };
                let Some((slot, [x, y, width, height], placement, workspace)) = saved.remove(id)
                else {
                    continue;
                };
                slots.insert(client.handle, slot);
                client.parked = workspace != layout.workspace;
                client.visibility = if minimized.contains(id) {
                    Visibility::Minimized
                } else if let Some(&rank) = layout.desktop.get(id) {
                    Visibility::Desktop(rank)
                } else {
                    Visibility::Visible
                };
                if client.visible() {
                    client.window.show();
                } else {
                    client.window.hide();
                }
                // Floating::place fits this to the current work area using
                // the actual dimensions committed in response to our offer.
                client.frame.rect = Some(Rect {
                    x,
                    y,
                    width,
                    height,
                });
                client.frame.request = Some(placement);
                matched.insert(id.clone(), client.window.clone());
            }
        }
        // A prompt may have opened while no manager was listening. Do
        // not transfer a missing target's focus to any surviving window.
        let exact = matched.len() == self.clients.len() && saved.is_empty();
        if exact {
            self.workspaces.other_recent = layout
                .other_recent
                .iter()
                .map(|id| matched[id].clone())
                .collect();
        } else {
            // Discard deferred focus too. We can still show the surviving
            // windows on request without guessing which should get input.
            for client in &mut self.clients {
                if let Visibility::Desktop(rank) = &mut client.visibility {
                    *rank = 0;
                }
            }
        }
        let mut restored_focus = false;
        for input in &mut self.inputs {
            let recent = if exact {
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
        slots
    }
}
