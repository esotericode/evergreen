// SPDX-License-Identifier: GPL-3.0-or-later
//! Signing out, restarting and shutting down first ask every window to close.
//! The supervisor ends the session only after a report that none are left.
use crate::{State, policy::CLOSE_GRACE};
use evergreen_state::SessionAction;
use std::time::Instant;

#[derive(Clone, Copy)]
pub struct Exit {
    action: SessionAction,
    until: Instant,
    closing: bool,
}

impl State {
    /// The menu can still have the keyboard when its request arrives. Give
    /// that layer time to go, so a save prompt can take focus.
    pub fn request_exit(&mut self, action: SessionAction) -> bool {
        if !self.private || self.locked || !action.closes_windows() {
            self.report(&format!("cancel-v2 {}", action.name()));
            return false;
        }
        if let Some(exit) = &mut self.exit {
            // The windows were already asked. Only the ending changes.
            exit.action = action;
        } else {
            self.schedule_exit(action, false);
        }
        true
    }

    fn schedule_exit(&mut self, action: SessionAction, closing: bool) {
        let until = Instant::now() + CLOSE_GRACE;
        self.exit = Some(Exit {
            action,
            until,
            closing,
        });
        // An application can keep its window without causing any event.
        if let Some(panel) = &self.panel {
            panel.wake_at(until);
        }
    }

    // Let each application choose whether to close. Never carry an exit
    // through a newly mapped prompt or a later, unrelated window close.
    pub fn close_windows(&mut self, action: SessionAction) {
        self.schedule_exit(action, true);
        // As with minimized windows, expose every document before
        // asking it to close. A save prompt can be embedded in it.
        self.workspaces.other_recent.clear();
        for client in &mut self.clients {
            if !client.visible() {
                client.parked = false;
                client.show();
                if let [input] = self.inputs.as_mut_slice()
                    && input.focus.available()
                    && input.focus.focused_window().is_none()
                {
                    input.focus.select(client.window.clone(), true);
                }
            }
            client.window.close();
        }
        // A new window cancels exit before its parent is known. Keep the
        // prompt decision separate until the next manage sequence.
        if let [input] = self.inputs.as_mut_slice() {
            input.focus.expect_close_prompt(
                self.clients.iter().map(|c| c.window.clone()).collect(),
                Instant::now() + CLOSE_GRACE,
            );
        }
    }

    pub fn cancel_exit(&mut self) {
        if let Some(exit) = self.exit.take() {
            self.report(&format!("cancel-v2 {}", exit.action.name()));
        }
    }

    pub fn manage_exit(&mut self) {
        if let Some(exit) = self.exit
            && !exit.closing
            && (Instant::now() >= exit.until || self.inputs.iter().all(|i| i.focus.available()))
        {
            self.close_windows(exit.action);
        }
        let Some(exit) = self.exit.filter(|exit| exit.closing) else {
            return;
        };
        if Instant::now() >= exit.until {
            self.cancel_exit();
        } else if self.clients.is_empty() {
            self.exit = None;
            self.report(&format!("exit-v2 {}", exit.action.name()));
        }
    }
}
