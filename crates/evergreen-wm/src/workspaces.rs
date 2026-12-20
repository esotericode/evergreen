// SPDX-License-Identifier: GPL-3.0-or-later
//! One workspace across all outputs. A parked client belongs to the other
//! workspace. Its own minimized or Show Desktop state survives the switch.
use crate::{Client, Input, Visibility, Window};
use evergreen_state::Workspace;
use std::collections::{HashMap, HashSet};
use wayland_client::Proxy;

#[derive(Default)]
pub struct Workspaces {
    pub current: Workspace,
    pub other_recent: Vec<Window>,
}

impl Client {
    fn park(&mut self, away: bool) {
        self.parked = away;
        if self.visible() {
            self.window.show();
        } else {
            self.window.hide();
        }
    }
}

impl Workspaces {
    pub fn switch(&mut self, clients: &mut [Client], input: &mut Input) {
        let recent = std::mem::replace(&mut self.other_recent, input.focus.history().to_vec());
        for client in clients {
            client.park(!client.parked);
        }
        self.current = self.current.other();
        input.pointer.hovered = None;
        input.frame_input.reset();
        if recent.is_empty() {
            input.seat.clear_focus();
        }
        input.focus.recover(recent);
    }

    // Select by live handle. Walk both up to the root and down to all
    // descendants, including minimized siblings and nested prompts.
    pub fn move_family(&mut self, clients: &mut [Client], input: &mut Input, handle: u64) -> bool {
        let family = family(
            clients
                .iter()
                .filter(|c| !c.parked)
                .map(|c| (c.handle, c.parent)),
            handle,
        );
        if family.is_empty() {
            return false;
        }
        let mut moved = HashSet::new();
        for client in clients.iter_mut().filter(|c| family.contains(&c.handle)) {
            // A temporary hide is local to the source desktop. Keep a hidden
            // task hidden until explicitly restored at the destination.
            if matches!(client.visibility, Visibility::Desktop(_)) {
                client.visibility = Visibility::Minimized;
            }
            client.park(true);
            moved.insert(client.window.id().protocol_id());
        }
        let (sent, kept): (Vec<_>, Vec<_>) = input
            .focus
            .history()
            .iter()
            .cloned()
            .partition(|w| moved.contains(&w.id().protocol_id()));
        self.other_recent.extend(sent);
        if kept.is_empty() {
            input.seat.clear_focus();
        }
        input.focus.recover(kept);
        input.pointer.hovered = None;
        input.frame_input.reset();
        true
    }

    // River may send a parent after either window, including during
    // recovery. Resolve the complete batch before deciding who can type.
    pub fn follow_parents(&mut self, clients: &mut [Client], inputs: &mut [Input]) {
        let mut children: HashMap<_, Vec<_>> = HashMap::new();
        let mut roots = Vec::new();
        for (i, client) in clients.iter().enumerate() {
            if let Some(parent) = client.parent {
                children.entry(parent).or_default().push(i);
            } else {
                roots.push(i);
            }
        }
        while let Some(i) = roots.pop() {
            let parked = clients[i].parked;
            let location = clients[i].location.clone();
            if let Some(group) = children.remove(&clients[i].handle) {
                for j in group {
                    let child = &mut clients[j];
                    if let Some(location) = &location {
                        child.relocate(location);
                    }
                    if child.parked != parked {
                        self.other_recent.retain(|w| w != &child.window);
                        if parked && child.proposed {
                            for input in &mut *inputs {
                                if input.focus.remove(&child.window) && !input.focus.layer_active()
                                {
                                    input.seat.clear_focus();
                                }
                            }
                        }
                        if matches!(child.visibility, Visibility::Desktop(_)) {
                            child.visibility = Visibility::Minimized;
                        }
                        child.park(parked);
                    }
                    roots.push(j);
                }
            }
        }
    }
}

pub fn family(links: impl Iterator<Item = (u64, Option<u64>)>, target: u64) -> HashSet<u64> {
    let mut neighbors: HashMap<u64, Vec<u64>> = HashMap::new();
    for (id, parent) in links {
        neighbors.entry(id).or_default();
        if let Some(parent) = parent {
            neighbors.entry(id).or_default().push(parent);
            neighbors.entry(parent).or_default().push(id);
        }
    }
    let mut group = HashSet::new();
    let mut pending = vec![target];
    while let Some(id) = pending.pop() {
        if let Some(adjacent) = neighbors.remove(&id) {
            group.insert(id);
            pending.extend(adjacent);
        }
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_a_nested_dialog_includes_siblings_and_rejects_a_closed_target() {
        let links = [
            (4, Some(3)),
            (2, Some(1)),
            (3, Some(1)),
            (1, None),
            (5, None),
        ];
        assert_eq!(family(links.into_iter(), 4), HashSet::from([1, 2, 3, 4]));
        assert!(family(links.into_iter(), 6).is_empty());
    }
}
