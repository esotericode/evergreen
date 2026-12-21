// SPDX-License-Identifier: GPL-3.0-or-later
//! Match windows to live River outputs. Layout positions and sizes are logical.
use crate::{Client, Output, Rect, Screen, State, workspaces::family};
use std::collections::HashMap;

#[derive(Clone)]
pub struct Location {
    output: Output,
    origin: (i32, i32),
}

impl Screen {
    // The panel stays on its first output even if that output moves to
    // the right. During startup and panel replacement use connection order
    // until River reports the full-width reservation again.
    fn reserved(&self) -> bool {
        matches!((self.dimensions, self.area), (Some((w, h)), Some(work))
            if w == work.width && work.height < h)
    }

    pub fn primary(screens: &[Self]) -> Option<&Self> {
        screens
            .iter()
            .find(|s| s.reserved())
            .or_else(|| screens.iter().find(|s| s.area.is_some()))
            .or_else(|| screens.first())
    }

    // Sort left to right, breaking ties top to bottom for a vertical pair.
    pub fn neighbor<'a>(&self, screens: &'a [Self], right: bool) -> Option<&'a Self> {
        let available = screens.iter().filter(|s| s.area.is_some());
        if right {
            available
                .filter(|s| s.origin > self.origin)
                .min_by_key(|s| s.origin)
        } else {
            available
                .filter(|s| s.origin < self.origin)
                .max_by_key(|s| s.origin)
        }
    }

    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        let Some((width, height)) = self.dimensions else {
            return false;
        };
        (0..width).contains(&x.saturating_sub(self.origin.0))
            && (0..height).contains(&y.saturating_sub(self.origin.1))
    }

    // A change to the desktop bounds during a move cancels the grab.
    pub fn span(screens: &[Self]) -> Option<Rect> {
        screens.iter().filter_map(|s| s.area).reduce(Rect::union)
    }

    pub fn location(&self) -> Location {
        Location {
            output: self.output.clone(),
            origin: self.origin,
        }
    }
}

impl Client {
    pub fn screen_index(&self, screens: &[Screen]) -> Option<usize> {
        let here = self.location.as_ref()?;
        screens.iter().position(|s| s.output == here.output)
    }

    pub fn screen<'a>(&self, screens: &'a [Screen]) -> Option<&'a Screen> {
        self.screen_index(screens).map(|i| &screens[i])
    }

    pub fn dropped_on(&mut self, destination: &Screen) {
        // The drag delta already positioned this window in global space.
        self.location = Some(destination.location());
        if let Some(work) = destination.area {
            self.frame.dropped(self.content_area(work));
        }
    }

    pub fn relocate(&mut self, next: &Location) {
        if let Some(old) = &self.location {
            if old.output == next.output && old.origin == next.origin {
                return;
            }
            if old.output != next.output && self.fullscreen.is_some() {
                // River leaves fullscreen when an output disappears.
                self.fullscreen_request = Some(false);
            }
            self.frame.translate(old.origin, next.origin);
        }
        self.location = Some(next.clone());
    }
}

impl State {
    pub fn locate_windows(&mut self) {
        let Some(primary) = Screen::primary(&self.screens) else {
            return;
        };
        // River reports the pointer in logical desktop coordinates. A tab
        // torn off over another display arrives as an ordinary new window.
        let initial = match self.inputs.as_slice() {
            [input] if !self.locked && !input.pointer.busy() => input
                .pointer
                .position
                .and_then(|pos| {
                    self.screens
                        .iter()
                        .find(|s| s.area.is_some() && s.contains(pos))
                })
                .unwrap_or(primary),
            _ => primary,
        };
        let mut displaced = Vec::new();
        for client in &mut self.clients {
            let previous = client.screen(&self.screens);
            let lost = previous.is_none() && client.location.is_some();
            let screen = if client.location.is_none() && client.parent.is_none() {
                initial
            } else {
                previous.unwrap_or(primary)
            };
            if client
                .location
                .as_ref()
                .is_none_or(|old| old.output != screen.output || old.origin != screen.origin)
            {
                client.relocate(&screen.location());
                if lost {
                    displaced.push(client);
                }
            }
        }
        if let Some(work) = primary.area
            && displaced.len() > 1
        {
            fit_displaced(displaced, work);
        }
    }
}

// Only move windows from the removed output. Keep independent documents
// separate and walk nested dialogs without recursing on client input.
fn fit_displaced(clients: Vec<&mut Client>, work: Rect) {
    let mut children: HashMap<u64, Vec<&mut Client>> = HashMap::new();
    let mut roots = Vec::new();
    for client in clients {
        if let Some(parent) = client.parent {
            children.entry(parent).or_default().push(client);
        } else {
            roots.push(client);
        }
    }
    for root in roots {
        let Some(mut group) = children.remove(&root.handle) else {
            continue;
        };
        let mut i = 0;
        while i < group.len() {
            if let Some(nested) = children.remove(&group[i].handle) {
                group.extend(nested);
            }
            i += 1;
        }
        group.push(root);
        fit_family(group, work);
    }
}

// Intersect the shifts allowed by each window's content bounds. This
// preserves the offsets between a document and its dialogs even when
// only the document would hit an edge. Allow for different frame insets.
fn common_shift(members: impl Iterator<Item = Option<(Rect, Rect)>>) -> Option<(i32, i32)> {
    let (mut min_x, mut min_y) = (i32::MIN, i32::MIN);
    let (mut max_x, mut max_y) = (i32::MAX, i32::MAX);
    for member in members {
        let (rect, area) = member?;
        let dx = area.x.saturating_sub(rect.x);
        let dy = area.y.saturating_sub(rect.y);
        min_x = min_x.max(dx);
        min_y = min_y.max(dy);
        max_x = max_x.min(dx.saturating_add(area.width - rect.width));
        max_y = max_y.min(dy.saturating_add(area.height - rect.height));
    }
    (min_x <= max_x && min_y <= max_y).then(|| (0.clamp(min_x, max_x), 0.clamp(min_y, max_y)))
}

pub enum Transfer {
    Shortcut,
    Drag,
}

pub fn move_family(clients: &mut [Client], target: u64, destination: &Screen, via: Transfer) {
    let group = family(clients.iter().map(|c| (c.handle, c.parent)), target);
    let next = destination.location();
    let mut moved = Vec::new();
    for client in clients {
        if group.contains(&client.handle) {
            client.relocate(&next);
            // A drag already has a pointer anchor.
            if matches!(via, Transfer::Shortcut) && group.len() > 1 {
                moved.push(client);
            }
        }
    }
    if let Some(work) = destination.area
        && moved.len() > 1
    {
        fit_family(moved, work);
    }
}

fn fit_family(members: Vec<&mut Client>, work: Rect) {
    // Tiled windows and in-flight placements have their own targets.
    // Keep independent placement if any member is unsettled or if the
    // family cannot fit as a whole.
    let bounds = members.iter().map(|c| {
        if c.frame.placed()
            || c.fullscreen.is_some()
            || c.frame.proposal.is_some()
            || c.frame.request.is_some()
            || c.frame.dimensions.is_some()
        {
            return None;
        }
        Some((c.frame.rect?, c.content_area(work)))
    });
    if let Some(shift) = common_shift(bounds) {
        for c in members {
            c.frame.translate((0, 0), shift);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn floating_dialog_moves_by_the_same_amount_as_its_owner() {
        let area = rect(1284, 36, 1016, 536);
        let owner = rect(1600, 114, 640, 480);
        let prompt = rect(1743, 292, 354, 124);
        assert_eq!(
            common_shift([Some((owner, area)), Some((prompt, area))].into_iter()),
            Some((0, -22))
        );
    }

    #[test]
    fn nested_dialogs_can_constrain_different_edges_with_mixed_frames() {
        let full = rect(-1024, 0, 1024, 576);
        let framed = rect(-1020, 36, 1016, 536);
        let editor = (rect(-1040, 0, 640, 480), full);
        let chooser = (rect(-900, 12, 600, 450), framed);
        let warning = (rect(-640, 150, 240, 120), framed);
        let group = [editor, chooser, warning];
        assert_eq!(common_shift(group.into_iter().map(Some)), Some((16, 24)));
        assert_eq!(
            common_shift(group.into_iter().rev().map(Some)),
            Some((16, 24))
        );
        assert_eq!(common_shift([Some(warning)].into_iter()), Some((0, 0)));
    }

    #[test]
    fn fall_back_if_offsets_cannot_be_preserved() {
        let area = rect(0, 0, 800, 600);
        let left = Some((rect(-20, 50, 640, 480), area));
        let right = Some((rect(605, 50, 200, 150), area));
        assert_eq!(common_shift([left, right].into_iter()), None);
        assert_eq!(common_shift([left, None].into_iter()), None);
        assert_eq!(
            common_shift([Some((rect(0, 0, 801, 600), area))].into_iter()),
            None
        );
    }
}
