// SPDX-License-Identifier: GPL-3.0-or-later
//! Only the current manager drives repeat. Backlight I/O runs in the
//! display worker and never blocks the manager report pipe.
use crate::{Reports, feedback::Stream};
use evergreen_state::feedback::Feedback;
use std::{io, time::Duration};
use tokio::{
    sync::{mpsc, watch},
    time::{Instant, timeout_at},
};

#[derive(Clone)]
pub struct Keys {
    active: watch::Receiver<bool>,
    steps: mpsc::Sender<(Instant, bool)>,
}

pub struct Controls {
    pub steps: mpsc::Receiver<(Instant, bool)>,
    feedback: Stream,
}

pub fn channel(active: watch::Receiver<bool>, feedback: Stream) -> (Keys, Controls) {
    let (steps, rx) = mpsc::channel(8);
    (
        Keys { active, steps },
        Controls {
            steps: rx,
            feedback,
        },
    )
}

impl Controls {
    pub fn show(&self, percent: Option<u8>) {
        self.feedback.show(Feedback::Brightness(percent));
    }
}

impl Keys {
    fn step(&self, up: bool) {
        let _ = self.steps.try_send((Instant::now(), up));
    }
}

pub struct Repeat {
    up: bool,
    next: Instant,
    left: u8,
}

// Keep the deadline across unrelated reports, but never repeat indefinitely
// if a device disappears without a release or a report is lost.
impl Repeat {
    pub async fn next_line(
        held: &mut Option<Self>,
        keys: &mut Option<Keys>,
        reports: &mut Reports,
    ) -> io::Result<Option<String>> {
        let Some(keys) = keys else {
            return reports.next_line().await;
        };
        loop {
            let line = if let Some(repeat) = held {
                match timeout_at(repeat.next, reports.next_line()).await {
                    Ok(line) => line?,
                    Err(_) => {
                        if keys.active.has_changed().unwrap_or(true) || repeat.left == 0 {
                            *held = None;
                        } else {
                            keys.step(repeat.up);
                            repeat.left -= 1;
                            repeat.next = Instant::now() + Duration::from_millis(120);
                        }
                        continue;
                    }
                }
            } else {
                reports.next_line().await?
            };
            match line.as_deref() {
                Some(name @ ("brightness-up-v1" | "brightness-down-v1")) => {
                    *held = None;
                    if *keys.active.borrow_and_update() {
                        let up = name == "brightness-up-v1";
                        keys.step(up);
                        *held = Some(Self {
                            up,
                            next: Instant::now() + Duration::from_millis(420),
                            left: 20,
                        });
                    }
                }
                Some("brightness-stop-v1") => *held = None,
                Some("lock-v1" | "locked-v1") => {
                    *held = None;
                    return Ok(line);
                }
                _ => return Ok(line),
            }
        }
    }
}
