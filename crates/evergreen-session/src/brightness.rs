// SPDX-License-Identifier: GPL-3.0-or-later
//! Only the current manager drives repeat. Backlight I/O runs in the
//! display worker and never blocks the manager report pipe.
use crate::Reports;
use std::{
    io::{self, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    time::Duration,
};
use tokio::{
    sync::{mpsc, watch},
    time::{Instant, timeout_at},
};

#[derive(Clone)]
pub struct Keys {
    active: watch::Receiver<bool>,
    steps: mpsc::Sender<(Instant, bool)>,
    feedback: watch::Sender<Option<UnixStream>>,
}

pub struct Controls {
    pub steps: mpsc::Receiver<(Instant, bool)>,
    feedback: watch::Receiver<Option<UnixStream>>,
}

pub fn channel(active: watch::Receiver<bool>) -> (Keys, Controls) {
    let (steps, rx) = mpsc::channel(8);
    let (feedback, panel) = watch::channel(None);
    (
        Keys {
            active,
            steps,
            feedback,
        },
        Controls {
            steps: rx,
            feedback: panel,
        },
    )
}

impl Controls {
    pub fn show(&self, percent: Option<u8>) {
        // A slow or missing panel can miss a reading. No replay on restart.
        if let Some(mut stream) = self.feedback.borrow().as_ref() {
            let _ = stream.write(&[percent.unwrap_or(u8::MAX)]);
        }
    }
}

impl Keys {
    pub fn attach(&self, peer: &UnixStream) -> io::Result<()> {
        // Queue the descriptor before the manager gets its copy of the
        // stream. The panel can only read the one-byte level reports.
        let (sender, receiver) = UnixStream::pair()?;
        sender.shutdown(Shutdown::Read)?;
        sender.set_nonblocking(true)?;
        receiver.shutdown(Shutdown::Write)?;
        evergreen_state::attach(peer, &receiver)?;
        self.feedback.send_replace(Some(sender));
        Ok(())
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn replacing_the_panel_replaces_only_its_read_only_feedback_stream() {
        let (_seat, active) = watch::channel(true);
        let (keys, controls) = channel(active);
        let connect = || {
            let (mut manager, mut panel) = UnixStream::pair().unwrap();
            keys.attach(&manager).unwrap();
            // The manager may have emitted its handshake before the panel
            // starts. The descriptor must not eat any of those bytes.
            manager.write_all(b"hello").unwrap();
            let mut meter = evergreen_state::receive(&panel).unwrap();
            let mut bytes = [0; 5];
            panel.read_exact(&mut bytes).unwrap();
            assert_eq!(&bytes, b"hello");
            assert!(meter.write_all(b"no").is_err());
            meter
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            meter
        };
        let mut first = connect();
        controls.show(Some(47));
        let mut level = [0];
        first.read_exact(&mut level).unwrap();
        assert_eq!(level, [47]);
        let mut next = connect();
        assert_eq!(first.read(&mut level).unwrap(), 0);
        controls.show(None);
        next.read_exact(&mut level).unwrap();
        assert_eq!(level, [u8::MAX]);
    }
}
