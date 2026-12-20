// SPDX-License-Identifier: GPL-3.0-or-later
//! Match windows to live River outputs. Layout positions and sizes are logical.
use crate::{Client, Output, Rect, Screen, State, workspaces::family};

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
        for client in &mut self.clients {
            let screen = client.screen(&self.screens).unwrap_or(primary);
            if client
                .location
                .as_ref()
                .is_none_or(|old| old.output != screen.output || old.origin != screen.origin)
            {
                client.relocate(&screen.location());
            }
        }
    }
}

pub fn move_family(clients: &mut [Client], target: u64, destination: &Screen) {
    let group = family(clients.iter().map(|c| (c.handle, c.parent)), target);
    let next = destination.location();
    for client in clients {
        if group.contains(&client.handle) {
            client.relocate(&next);
        }
    }
}
