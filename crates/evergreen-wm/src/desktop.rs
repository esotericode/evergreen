// SPDX-License-Identifier: GPL-3.0-or-later
//! Show Desktop belongs to the manager. A panel can disappear mid-toggle.
use crate::{Client, Input};
use std::collections::HashMap;
use wayland_client::Proxy;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Minimized,
    // The rank is local to one toggle. Zero denotes no prior focus.
    Desktop(usize),
}

pub fn active(clients: &[Client]) -> bool {
    clients
        .iter()
        .any(|c| !c.parked && matches!(c.visibility, Visibility::Desktop(_)))
}

// Called only at manage_start. River keeps hidden nodes in their render order.
// Showing one task explicitly removes just that task from the saved group.
pub fn toggle(clients: &mut [Client], input: &mut Input) -> bool {
    if !input.focus.available() || input.pointer.busy() {
        return false;
    }
    if active(clients) {
        let mut saved = Vec::new();
        for client in clients.iter_mut().filter(|c| !c.parked) {
            if let Visibility::Desktop(rank) = client.visibility {
                client.show();
                if rank != 0 {
                    saved.push((rank, client.window.clone()));
                }
            }
        }
        saved.sort_unstable_by_key(|(rank, _)| *rank);
        // Any work selected since the hide stays ahead of the restored group.
        let history = saved
            .into_iter()
            .map(|(_, window)| window)
            .chain(input.focus.history().iter().cloned())
            .collect();
        input.focus.recover(history);
        return true;
    }

    let ranks: HashMap<_, _> = input
        .focus
        .history()
        .iter()
        .enumerate()
        .map(|(index, window)| (window.id().protocol_id(), index + 1))
        .collect();
    let mut changed = false;
    for client in clients.iter_mut().filter(|c| c.visible() && c.proposed) {
        let rank = ranks
            .get(&client.window.id().protocol_id())
            .copied()
            .unwrap_or(0);
        client.visibility = Visibility::Desktop(rank);
        client.window.hide();
        changed = true;
    }
    if changed {
        input.focus.recover(Vec::new());
        input.seat.clear_focus();
    }
    changed
}
