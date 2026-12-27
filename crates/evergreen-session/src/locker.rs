// SPDX-License-Identifier: GPL-3.0-or-later
//! A single foreground locker belongs to the launcher, across shell changes.
//! Its stdout is a fresh readiness pipe. Only River reports an unlock.
use crate::{idle::Monitor, seat, sleep::Guard};
use evergreen_state::layout::Layout;
use rustix::process::{Pid, Signal, kill_process};
use std::{
    future::pending,
    io,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, ExitStatus, Stdio},
    time::Duration,
};
use tokio::{
    io::AsyncReadExt,
    process::ChildStdout,
    sync::mpsc,
    time::{Instant, sleep_until},
};

#[derive(Debug)]
pub enum Event {
    Request,
    Locked,
    Unlocked,
    Bound,
}

pub type Sender = mpsc::Sender<Event>;

struct Active {
    pid: Pid,
    pipe: Option<ChildStdout>,
    deadline: Instant,
    confirmed: bool,
}

#[derive(Default)]
struct Policy {
    // Set before spawning, even if the manager hasn't saved its lock yet.
    requested: bool,
    inherited: bool,
    retries: u32,
    // The user cannot ask for a new lock by keyboard. This says nothing
    // about whether River or the locker has confirmed a lock.
    needs_recovery: bool,
}

impl Policy {
    fn handoff(&mut self, layout: &mut Layout) {
        layout.locked |= self.requested;
        self.inherited = layout.locked;
        self.requested = layout.locked;
    }

    fn retry_delay(&self) -> Option<Duration> {
        (self.requested && (self.needs_recovery || self.retries == 0))
            .then(|| Duration::from_millis(750 << self.retries.min(4)))
    }
}

pub struct Locker {
    pub preferences: Option<tokio::sync::watch::Receiver<crate::preferences::Preferences>>,
    pub idle: Option<Monitor>,
    pub sleep: Option<Guard>,
    pub seat: Option<seat::Watch>,
    river_locked: bool,
    command: Command,
    events: mpsc::Receiver<Event>,
    active: Option<Active>,
    policy: Policy,
    retry_at: Option<Instant>,
}

impl Locker {
    pub fn new(mut command: Command, bin: &Path) -> Self {
        // Use only the artwork shipped alongside the launcher. Authentication,
        // the live indicator and all keyboard handling still belong to swaylock.
        let prompt = bin.join("lock-prompt.png");
        if prompt.is_file() {
            command.arg("--image").arg(prompt).args([
                "--scaling=fit",
                "--indicator-idle-visible",
                "--indicator-radius=40",
                "--indicator-thickness=4",
                "--inside-color=00000000",
                "--ring-color=5d8d80",
                "--line-uses-ring",
                "--key-hl-color=affada",
                "--bs-hl-color=fed29a",
                "--separator-color=14332d",
                "--indicator-caps-lock",
                "--inside-caps-lock-color=233f39",
                "--ring-caps-lock-color=fed29a",
                "--text-caps-lock-color=fff3db",
                "--inside-clear-color=233f39",
                "--ring-clear-color=9cbfb4",
                "--text-clear-color=eff9f4",
                "--inside-ver-color=233f39",
                "--ring-ver-color=affada",
                "--text-ver-color=eff9f4",
                "--inside-wrong-color=452d2e",
                "--ring-wrong-color=ff9f92",
                "--text-wrong-color=fff1ea",
            ]);
        }
        command
            .args([
                "--config",
                "/dev/null",
                "--color",
                "14332d",
                "--ready-fd",
                "1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .process_group(0);
        Self {
            command,
            preferences: None,
            idle: None,
            sleep: None,
            seat: None,
            river_locked: false,
            events: mpsc::channel(1).1,
            active: None,
            policy: Policy::default(),
            retry_at: None,
        }
    }

    // Only change the sources of future requests. No preference change
    // may reset an existing lock, its readiness checks or recovery.
    pub fn configure(&mut self, next: evergreen_settings::ScreenLock) {
        if let Some(idle) = &mut self.idle {
            idle.set_timeout(next.idle_ms());
        }
        if let Some(guard) = &mut self.sleep {
            guard.automatic = next.automatic;
        }
        if let Some(seat) = &mut self.seat {
            seat.automatic = next.automatic;
        }
        eprintln!(
            "screen lock automatic={} idle_minutes={}",
            next.automatic, next.idle_minutes
        );
    }

    // Discard messages from the old generation. In particular a late unlock
    // from that manager cannot release the new manager's inherited hold.
    pub fn bind(&mut self, restore: Option<&mut Layout>) -> Sender {
        let (tx, rx) = mpsc::channel(8);
        self.events = rx;
        if let Some(layout) = restore {
            self.policy.handoff(layout);
            if layout.locked
                && let Some(idle) = &mut self.idle
            {
                idle.pause();
            }
            self.retry_at = None;
        }
        tx
    }

    fn launch(&mut self) {
        self.policy.requested = true;
        self.retry_at = None;
        let mut child = match self.command.spawn() {
            Ok(child) => child,
            Err(error) => {
                eprintln!("lock unconfirmed, cannot start swaylock: {error}");
                self.failed();
                return;
            }
        };
        // The launcher's subreaper owns waitpid, including swaylock's helpers.
        let pid = Pid::from_child(&child);
        let pipe = ChildStdout::from_std(child.stdout.take().expect("piped locker stdout")).ok();
        if pipe.is_none() {
            eprintln!("lock unconfirmed, readiness pipe unavailable");
            let _ = child.kill();
        }
        self.active = Some(Active {
            pid,
            pipe,
            deadline: Instant::now() + Duration::from_secs(5),
            confirmed: false,
        });
        eprintln!("started Locker {}", pid.as_raw_pid());
    }

    fn failed(&mut self) {
        // A normal process exit may beat the manager's unlock report.
        // Give the report time to arrive. Expiry can only request a new lock.
        if let Some(delay) = self.policy.retry_delay() {
            self.retry_at = Some(Instant::now() + delay);
        } else if self.policy.requested {
            eprintln!("lock state unresolved, automatic locker retry exhausted");
        }
    }

    pub fn pid(&self) -> Option<Pid> {
        self.active.as_ref().map(|active| active.pid)
    }

    pub fn reaped(&mut self, pid: Pid, status: ExitStatus) -> bool {
        if self.pid() != Some(pid) {
            return false;
        }
        self.active = None;
        eprintln!("locker exited ({status})");
        self.failed();
        true
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Request if self.active.is_none() && self.retry_at.is_none() => {
                self.policy.retries = 0;
                self.launch();
            }
            Event::Locked => {
                self.river_locked = true;
                if let Some(seat) = &mut self.seat {
                    seat.locked();
                }
                self.policy.needs_recovery = true;
                // The manager's lock report can arrive after the child died.
                if self.active.is_none() && self.retry_at.is_none() && !self.policy.inherited {
                    self.failed();
                }
                if let Some(idle) = &mut self.idle {
                    idle.pause();
                }
                eprintln!("River reported lock");
            }
            Event::Unlocked => {
                self.river_locked = false;
                if let Some(guard) = &self.sleep {
                    guard.unlocked();
                }
                if let Some(seat) = &mut self.seat {
                    seat.unlocked();
                }
                self.policy = Policy::default();
                self.retry_at = None;
                eprintln!("River reported unlock");
                if let Some(idle) = &mut self.idle {
                    idle.arm();
                }
            }
            Event::Bound if self.policy.inherited => {
                // Unlock can fall entirely between managers. Wait for a new
                // listener before attempting a fresh, observable cycle.
                self.policy.inherited = false;
                // The replacement also freezes shortcuts for a pending
                // request. It needs an observable unlock even if the
                // original locker used both startup attempts.
                self.policy.needs_recovery = true;
                if self.active.is_none() {
                    self.failed();
                }
            }
            _ => {}
        }
    }

    pub async fn step(&mut self) -> io::Result<()> {
        // Unlock may race a pending sleep request while the old process
        // is still exiting. Request a new cycle once it has been reaped.
        if (self.sleep.as_ref().is_some_and(Guard::needs_lock)
            || self.seat.as_ref().is_some_and(seat::Watch::needs_lock))
            && !self.policy.requested
            && self.active.is_none()
        {
            self.handle(Event::Request);
        }
        let away = self.seat.as_ref().is_some_and(seat::Watch::away);
        tokio::select! {
            biased;
            event = next_event(&mut self.events) => self.handle(event),
            result = seat::Watch::wait(&mut self.seat, self.river_locked) => {
                match result? {
                    seat::Action::Request => self.handle(Event::Request),
                    seat::Action::Covered => {
                        // A previous locker may still be exiting after an
                        // unlock. Keep the new request through its reap.
                        self.policy.requested = true;
                        self.policy.needs_recovery = true;
                        self.handle(Event::Request);
                    }
                    seat::Action::Away => {} // Re-evaluate the readiness timeout.
                    seat::Action::Returned => {
                        if let Some(active) = &mut self.active {
                            active.deadline = Instant::now() + Duration::from_secs(5);
                        }
                    }
                }
            }
            result = readiness(&mut self.active, away) => {
                if let Some(active) = &mut self.active {
                    active.pipe = None;
                }
                match result {
                    Ok(b'\n') if self.policy.requested => {
                        self.active.as_mut().expect("locker readiness").confirmed = true;
                        eprintln!("swaylock confirmed compositor lock");
                    }
                    Ok(b'\n') => {}
                    _ => {
                        eprintln!("lock unconfirmed, missing readiness byte");
                        // Only the subreaper removes this PID. Keep a hung
                        // startup from blocking the next replacement attempt.
                        if let Some(pid) = self.pid() {
                            let _ = kill_process(pid, Signal::KILL);
                        }
                    }
                }
            }
            result = Guard::wait(&mut self.sleep, self.river_locked) => {
                match result? {
                    crate::sleep::Action::Request => self.handle(Event::Request),
                    crate::sleep::Action::ReplaceLocker => {
                        self.policy.needs_recovery = true;
                        self.policy.retries = 0;
                        self.retry_at = None;
                        if let Some(active) = &mut self.active {
                            // Retire its readiness state before killing it. Neither
                            // the old byte nor the resulting EOF belongs to a new lock.
                            active.pipe = None;
                            active.confirmed = false;
                            // Reaping schedules its replacement.
                            let _ = kill_process(active.pid, Signal::KILL);
                        } else {
                            self.launch();
                        }
                    }
                }
            }
            next = crate::preferences::changed(&mut self.preferences) => self.configure(next),
            result = Monitor::wait(&mut self.idle) => {
                match result {
                    Ok(()) => {
                        eprintln!("idle timeout reached");
                        self.handle(Event::Request);
                    }
                    Err(error) => {
                        self.idle = None;
                        eprintln!("idle locking unavailable: {error}");
                    }
                }
            }
            _ = retry(self.retry_at) => {
                self.retry_at = None;
                if self.active.is_none() && self.policy.requested {
                    self.policy.retries = self.policy.retries.saturating_add(1);
                    eprintln!("unlock unobserved, requesting a fresh lock");
                    self.launch();
                }
            }
        }
        if let Some(guard) = &mut self.sleep
            && self.river_locked
            && self.policy.requested
            && self.active.as_ref().is_some_and(|locker| locker.confirmed)
        {
            guard.confirm()?;
        }
        Ok(())
    }
}

async fn next_event(events: &mut mpsc::Receiver<Event>) -> Event {
    match events.recv().await {
        Some(event) => event,
        None => pending().await,
    }
}

async fn readiness(active: &mut Option<Active>, away: bool) -> io::Result<u8> {
    if let Some(active) = active
        && let Some(pipe) = &mut active.pipe
    {
        if away {
            pipe.read_u8().await
        } else {
            tokio::time::timeout_at(active.deadline, pipe.read_u8()).await?
        }
    } else {
        pending().await
    }
}

async fn retry(at: Option<Instant>) {
    if let Some(at) = at {
        sleep_until(at).await;
    } else {
        pending().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_request_covers_the_gap_before_the_first_locked_layout() {
        let mut policy = Policy {
            requested: true,
            ..Policy::default()
        };
        let mut layout = Layout::default();
        policy.handoff(&mut layout);
        assert!(layout.locked && policy.inherited);
        assert_eq!(policy.retry_delay(), Some(Duration::from_millis(750)));
        policy.retries = 1;
        assert_eq!(policy.retry_delay(), None);
    }

    #[test]
    fn a_delayed_unlock_from_the_original_manager_cannot_cancel_recovery() {
        let mut locker = Locker::new(Command::new("unused"), Path::new("/unused"));
        let old = locker.bind(None);
        old.try_send(Event::Unlocked).unwrap();
        let mut layout = Layout {
            locked: true,
            ..Layout::default()
        };
        let _current = locker.bind(Some(&mut layout));
        assert!(old.is_closed());
        assert!(locker.events.try_recv().is_err());
        assert!(locker.retry_at.is_none());
        locker.handle(Event::Bound);
        assert!(locker.retry_at.is_some());
        locker.handle(Event::Unlocked);
        assert!(locker.retry_at.is_none());
        assert_eq!(locker.policy.retry_delay(), None);
    }

    #[test]
    fn a_held_replacement_needs_a_fresh_cycle_after_startup_failed() {
        let mut locker = Locker::new(Command::new("unused"), Path::new("/unused"));
        locker.policy.requested = true;
        locker.policy.retries = 1;
        locker.failed();
        assert!(locker.retry_at.is_none());
        let mut layout = Layout::default();
        let _current = locker.bind(Some(&mut layout));
        assert!(layout.locked && locker.retry_at.is_none());
        locker.handle(Event::Bound);
        assert!(locker.retry_at.is_some());
        assert!(!locker.river_locked);
        locker.handle(Event::Unlocked);
        assert!(locker.retry_at.is_none());
        assert_eq!(locker.policy.retry_delay(), None);
    }

    #[test]
    fn an_ordinary_unlocked_replacement_never_starts_a_locker() {
        let mut policy = Policy::default();
        let mut layout = Layout::default();
        policy.handoff(&mut layout);
        assert!(!layout.locked && !policy.inherited && policy.retry_delay().is_none());
    }

    #[test]
    fn late_lock_report_restarts_bounded_backoff_and_unlock_cancels_it() {
        let mut locker = Locker::new(Command::new("unused"), Path::new("/unused"));
        locker.policy.requested = true;
        locker.policy.retries = 1;
        locker.failed();
        assert!(locker.retry_at.is_none());
        locker.handle(Event::Locked);
        assert!(locker.retry_at.is_some());
        for (count, ms) in [(1, 1500), (2, 3000), (4, 12000), (u32::MAX, 12000)] {
            locker.policy.retries = count;
            assert_eq!(locker.policy.retry_delay(), Some(Duration::from_millis(ms)));
        }
        locker.handle(Event::Unlocked);
        assert!(locker.retry_at.is_none());
        assert!(locker.policy.retry_delay().is_none());
    }
}
