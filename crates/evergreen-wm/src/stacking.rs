// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep related windows together without changing the taskbar's order.
use crate::{Client, Window, policy::Focus};
use std::collections::HashMap;
use wayland_client::Proxy;

// Active paths run from a visible owner to the last-used window in its
// subtree. A missing or hidden parent breaks the path. River guarantees
// acyclic parent links. Walk iteratively even for deeply nested dialogs.
#[derive(Default)]
struct Tree {
    parent: HashMap<u64, u64>,
    children: HashMap<u64, Vec<u64>>,
    recent: HashMap<u64, usize>,
}

impl Tree {
    fn new(
        links: impl Iterator<Item = (u64, u64)>,
        history: impl DoubleEndedIterator<Item = u64>,
    ) -> Self {
        let mut tree = Self::default();
        for (child, parent) in links {
            tree.parent.insert(child, parent);
            tree.children.entry(parent).or_default().push(child);
        }
        // Give each branch its most recent descendant's rank. Each link
        // is followed at most once, regardless of focus history length.
        for (rank, mut id) in history.rev().enumerate() {
            while let std::collections::hash_map::Entry::Vacant(entry) = tree.recent.entry(id) {
                entry.insert(rank);
                let Some(&parent) = tree.parent.get(&id) else {
                    break;
                };
                id = parent;
            }
        }
        for children in tree.children.values_mut() {
            children.sort_unstable_by_key(|id| (tree.recent.get(id).map(std::cmp::Reverse), *id));
        }
        tree
    }

    fn root(&self, mut id: u64) -> u64 {
        while let Some(&parent) = self.parent.get(&id) {
            id = parent;
        }
        id
    }

    // Follow only previously focused descendants. Parentage alone does
    // not imply a blocking dialog or authorize a new recipient of typing.
    fn resume(&self, owner: u64) -> Vec<u64> {
        let mut path = vec![owner];
        let mut id = owner;
        while let Some(&child) = self.children.get(&id).and_then(|v| v.last())
            && self.recent.contains_key(&child)
            && self.recent.get(&child) == self.recent.get(&id)
        {
            path.push(child);
            id = child;
        }
        path
    }

    fn above(&self, owner: u64) -> impl Iterator<Item = u64> + '_ {
        let mut pending = vec![owner];
        std::iter::from_fn(move || {
            let id = pending.pop()?;
            if let Some(children) = self.children.get(&id) {
                pending.extend(children.iter().rev());
            }
            Some(id)
        })
    }
}

struct Visible<'a> {
    clients: HashMap<u64, &'a Client>,
    tree: Tree,
}

impl<'a> Visible<'a> {
    fn new(clients: &'a [Client], focus: &Focus<Window>) -> Self {
        let clients: HashMap<_, _> = clients
            .iter()
            .filter(|c| c.visible() && c.task_ready())
            .map(|c| (c.handle, c))
            .collect();
        let ids: HashMap<_, _> = clients
            .values()
            .map(|c| (c.window.id().protocol_id(), c.handle))
            .collect();
        let links = clients.values().filter_map(|c| {
            let parent = c.parent?;
            clients.contains_key(&parent).then_some((c.handle, parent))
        });
        let history = focus
            .history()
            .iter()
            .filter_map(|window| ids.get(&window.id().protocol_id()).copied());
        let tree = Tree::new(links, history);
        Self { clients, tree }
    }

    // Keep background groups at their owner's existing depth. Only the
    // group receiving focus moves past unrelated windows.
    fn arrange(&self, root: u64, raise: bool) {
        let mut lower = &self.clients[&root].node;
        if raise {
            lower.place_top();
        }
        for id in self.tree.above(root).skip(1) {
            let node = &self.clients[&id].node;
            node.place_above(lower);
            lower = node;
        }
    }
}

pub fn arrange(clients: &[Client], focus: &Focus<Window>, links_changed: bool) {
    let active = focus
        .focused_window()
        .and_then(|w| clients.iter().find(|c| c.window == *w && c.task_ready()));
    if !links_changed
        && let Some(client) = active
        && client.parent.is_none()
        && !clients.iter().any(|c| c.parent == Some(client.handle))
    {
        client.node.place_top();
        return;
    }
    let visible = Visible::new(clients, focus);
    let top = active
        .filter(|c| c.visible())
        .map(|c| visible.tree.root(c.handle));
    if links_changed {
        for &owner in visible.tree.children.keys() {
            if !visible.tree.parent.contains_key(&owner) && Some(owner) != top {
                visible.arrange(owner, false);
            }
        }
    }
    if let Some(root) = top {
        visible.arrange(root, true);
    }
}

// Represent a visible family once, by the window that would resume.
// Minimized windows have left the focus history. Keep them reachable
// after recent work, in the same order as their task buttons.
pub fn switch_order(clients: &[Client], focus: &Focus<Window>) -> Vec<u64> {
    let visible = Visible::new(clients, focus);
    ordered(
        &visible.tree,
        clients
            .iter()
            .filter(|c| c.task_ready())
            .map(|c| (c.handle, c.visible())),
    )
}

fn ordered(tree: &Tree, tasks: impl Iterator<Item = (u64, bool)>) -> Vec<u64> {
    let mut roots = tasks
        .filter(|(id, _)| !tree.parent.contains_key(id))
        .collect::<Vec<_>>();
    roots.sort_by_key(|(id, shown)| (!shown, tree.recent.get(id).copied().unwrap_or(usize::MAX)));
    roots
        .into_iter()
        .map(|(id, _)| *tree.resume(id).last().unwrap())
        .collect()
}

pub fn activate_choice(clients: &mut [Client], handle: u64, focus: &mut Focus<Window>) {
    let Some(target) = clients.iter_mut().find(|c| !c.parked && c.handle == handle) else {
        return;
    };
    // Wrapping back to the starting dialog must leave its fallback alone.
    if focus.focused_window() == Some(&target.window) {
        return;
    }
    if !target.visible() || target.parent.is_none() {
        if !target.visible() {
            target.show();
        }
        focus.select(target.window.clone(), true);
    } else {
        let visible = Visible::new(clients, focus);
        let root = visible.tree.root(handle);
        let path = visible.tree.resume(root);
        if path.last() == Some(&handle) {
            focus.select_path(
                path.iter()
                    .map(|id| visible.clients[id].window.clone())
                    .collect(),
            );
        }
    }
}

pub fn select_task(clients: &[Client], owner: u64, focus: &mut Focus<Window>) {
    if !clients
        .iter()
        .any(|c| c.parent == Some(owner) && c.visible())
    {
        if let Some(client) = clients.iter().find(|c| c.handle == owner) {
            focus.select(client.window.clone(), true);
        }
        return;
    }
    let visible = Visible::new(clients, focus);
    let path = visible.tree.resume(owner);
    focus.select_path(
        path.iter()
            .map(|id| visible.clients[id].window.clone())
            .collect(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_shows_each_family_once_then_keeps_unvisited_and_minimized_tasks_reachable() {
        // Windows 2 and 7 are minimized. 3 belongs to 1, and 6 to 3.
        let tree = Tree::new([(3, 1), (6, 3)].into_iter(), [1, 3, 4, 6].into_iter());
        let order = ordered(
            &tree,
            [
                (7, false),
                (5, true),
                (4, true),
                (6, true),
                (1, true),
                (2, false),
                (3, true),
            ]
            .into_iter(),
        );
        assert_eq!(order, [6, 4, 5, 7, 2]);
    }

    #[test]
    fn the_last_used_branch_stays_above_siblings_with_its_deepest_dialog_on_top() {
        let links = [(3, 1), (4, 2), (2, 1), (6, 5)];
        let tree = Tree::new(links.into_iter(), [1, 2, 3, 4, 5].into_iter());
        assert_eq!(tree.root(4), 1);
        assert_eq!(tree.above(1).collect::<Vec<_>>(), [1, 3, 2, 4]);
        assert_eq!(tree.resume(1), [1, 2, 4]);
        assert_eq!(tree.resume(2), [2, 4]);
        assert_eq!(tree.resume(3), [3]);
    }

    #[test]
    fn a_background_child_or_an_older_dialog_does_not_redirect_typing() {
        let tree = Tree::new([(3, 1), (2, 1), (4, 2)].into_iter(), [2, 1].into_iter());
        assert_eq!(tree.resume(1), [1]);
        assert_eq!(tree.resume(2), [2]);
        assert_eq!(tree.above(1).collect::<Vec<_>>(), [1, 3, 2, 4]);
        assert_eq!(tree.root(5), 5);
        assert_eq!(tree.resume(5), [5]);
    }
}
