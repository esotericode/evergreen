// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional logind delay inhibitor for the session launcher.
//! Keep the FD in the supervisor until confirmation or session teardown.
use futures_util::{StreamExt, future::BoxFuture};
use std::{future::pending, io, path::PathBuf, time::Duration};
use tokio::time::{Instant, sleep_until, timeout};
use zbus::{
    OwnedFd, Proxy,
    proxy::{CacheProperties, OwnerChangedStream, SignalStream},
};

const BUS: &str = "unix:path=/run/dbus/system_bus_socket";
const SETUP: Duration = Duration::from_secs(5);
const MISSED: &str = "sleep lock unconfirmed before deadline, ending session";

struct Delay {
    _fd: OwnedFd,
    budget: Duration,
}

enum Phase {
    Armed(Delay),
    Preparing {
        _delay: Delay,
        deadline: Instant,
        backup: Option<Instant>,
    },
    Covering {
        _delay: Delay,
        deadline: Instant,
        lock: BoxFuture<'static, io::Result<()>>,
    },
    Released,
    // The delay was surrendered for a manual-only sleep. No authentication
    // is pending. Reacquire on resume so automatic mode can return live.
    Skipped,
    Rearming {
        attempt: BoxFuture<'static, io::Result<Delay>>,
        failures: u32,
        unprotected_until: Option<Instant>,
    },
}

pub enum Action {
    Request,
    ReplaceLocker,
}

/// A renewed delay covers external sleep immediately. A new idle sleep
/// must also wait for the user to return from the previous one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdleGate {
    Ready,
    Paused,
    AwaitInput,
}

pub struct Guard {
    pub automatic: bool,
    display: PathBuf,
    pub(crate) login: Proxy<'static>,
    pub(crate) idle_gate: tokio::sync::watch::Sender<IdleGate>,
    changes: SignalStream<'static>,
    owners: OwnerChangedStream<'static>,
    phase: Phase,
}

async fn acquire(login: Proxy<'static>) -> io::Result<Delay> {
    timeout(SETUP, async {
        let fd: OwnedFd = login
            .call(
                "Inhibit",
                &("sleep", "Evergreen", "Lock before sleep", "delay"),
            )
            .await
            .map_err(io::Error::other)?;
        let limit: u64 = login
            .get_property("InhibitDelayMaxUSec")
            .await
            .map_err(io::Error::other)?;
        // This is a maximum, not a veto. Leave a margin for dispatch and
        // teardown. Never rely on a timer to establish that River locked.
        let duration = Duration::from_micros(limit);
        let budget = duration - duration / 4;
        if budget < Duration::from_millis(250) {
            return Err(io::Error::other("sleep delay too short for a lock test"));
        }
        eprintln!("sleep delay acquired, limit {limit} us");
        Ok(Delay { _fd: fd, budget })
    })
    .await?
}

impl Guard {
    pub async fn connect(
        console: bool,
        display: PathBuf,
    ) -> io::Result<(Self, crate::seat::Watch)> {
        // A private application test can use only its own fixture socket.
        // The real console never takes an address from the environment.
        let address = if console {
            BUS.to_owned()
        } else {
            let path = std::env::var("EVERGREEN_TEST_LOGIN1_SOCKET").map_err(io::Error::other)?;
            if !path.starts_with("/tmp/")
                || !path
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b))
                || path.contains("..")
            {
                return Err(io::Error::other("expected a private login1 fixture socket"));
            }
            format!("unix:path={path}")
        };
        timeout(SETUP, async {
            let connection = zbus::connection::Builder::address(address.as_str())
                .build()
                .await
                .map_err(io::Error::other)?;
            let login: Proxy<'static> = zbus::proxy::Builder::new(&connection)
                // A private test must never address the machine's sleep service,
                // even if its fixture socket points to the wrong bus.
                .destination(if console {
                    "org.freedesktop.login1"
                } else {
                    "org.evergreen.TestLogin1"
                })
                .path("/org/freedesktop/login1")
                .interface("org.freedesktop.login1.Manager")
                .cache_properties(CacheProperties::No)
                .build()
                .await
                .map_err(io::Error::other)?;
            let owners = login
                .receive_owner_changed()
                .await
                .map_err(io::Error::other)?;
            let changes = login
                .receive_signal("PrepareForSleep")
                .await
                .map_err(io::Error::other)?;
            let seat = crate::seat::Watch::connect(&login, display.clone()).await?;
            let phase = Phase::Armed(acquire(login.clone()).await?);
            if login
                .get_property::<bool>("PreparingForSleep")
                .await
                .map_err(io::Error::other)?
            {
                return Err(io::Error::other("sleep already in progress at startup"));
            }
            Ok((
                Self {
                    automatic: true,
                    display,
                    login,
                    idle_gate: tokio::sync::watch::channel(IdleGate::Ready).0,
                    changes,
                    owners,
                    phase,
                },
                seat,
            ))
        })
        .await?
    }

    pub fn unlocked(&self) {
        if matches!(self.phase, Phase::Armed(_)) {
            self.idle_gate.send_replace(IdleGate::Ready);
        }
    }

    pub fn confirm(&mut self) -> io::Result<()> {
        if let Phase::Preparing { deadline, .. } = self.phase {
            if Instant::now() >= deadline {
                return Err(io::Error::other(MISSED));
            }
            self.phase = Phase::Released;
            eprintln!("sleep delay released after confirmed lock");
        }
        Ok(())
    }

    fn renew(&mut self, failures: u32, unprotected_until: Option<Instant>) {
        let login = self.login.clone();
        self.phase = Phase::Rearming {
            attempt: Box::pin(async move {
                if failures > 0 {
                    tokio::time::sleep(Duration::from_millis(250 << (failures - 1).min(5))).await;
                }
                acquire(login).await
            }),
            failures,
            unprotected_until,
        };
    }

    pub fn needs_lock(&self) -> bool {
        matches!(
            self.phase,
            Phase::Preparing { .. } | Phase::Covering { .. } | Phase::Released
        ) || (self.automatic
            && matches!(
                self.phase,
                Phase::Skipped | Phase::Rearming { failures: 1.., .. }
            ))
    }

    // All state, including the in-flight Inhibit call, survives cancellation
    // when the launcher needs to handle a child exit or a manager message.
    pub async fn wait(guard: &mut Option<Self>, river_locked: bool) -> io::Result<Action> {
        let Some(this) = guard else {
            return pending().await;
        };
        loop {
            tokio::select! {
                biased;
                _ = this.owners.next() => return Err(io::Error::other("sleep guard lost logind")),
                result = advance(&mut this.phase, river_locked, this.automatic) => match result? {
                    Progress::Renewed(delay) => {
                        this.phase = Phase::Armed(delay);
                        // Wake events can look like input to River. When protected,
                        // wait for a real unlock even if the pointer moved.
                        this.idle_gate.send_replace(if river_locked {
                            IdleGate::Paused
                        } else {
                            IdleGate::AwaitInput
                        });
                    }
                    Progress::Retry => {
                        let Phase::Rearming { failures, unprotected_until, .. } = this.phase else { unreachable!() };
                        this.renew(failures.saturating_add(1), unprotected_until);
                        // Return to the supervisor to relock if a valid unlock
                        // already arrived. Never infer an unlock from the bus.
                        if this.automatic && !river_locked {
                            return Ok(Action::Request);
                        }
                    }
                    Progress::StartCover => {
                        let Phase::Preparing { _delay, deadline, .. } = std::mem::replace(&mut this.phase, Phase::Released) else {unreachable!()};
                        let display = this.display.clone();
                        this.phase = Phase::Covering { _delay, deadline,
                            lock: Box::pin(async move {crate::cover::lock(&display).await}) };
                    }
                    Progress::Covered => {
                        this.phase = Phase::Released;
                        eprintln!("River confirmed emergency cover, requesting a replacement locker");
                        return Ok(Action::ReplaceLocker);
                    }
                    Progress::Refused => {
                        // The original locker can win the race. Require both
                        // ordinary confirmations and keep the original deadline.
                        let Phase::Covering { _delay, deadline, .. } = std::mem::replace(&mut this.phase, Phase::Released) else {unreachable!()};
                        this.phase = Phase::Preparing { _delay, deadline, backup: None };
                        return Ok(Action::Request);
                    }
                },
                msg = this.changes.next() => {
                    let msg = msg.ok_or_else(|| io::Error::other("sleep bus disconnected"))?;
                    let active = msg.body().deserialize::<bool>().map_err(io::Error::other)?;
                    if active {
                        this.idle_gate.send_replace(IdleGate::Paused);
                    }
                    match (&this.phase, active) {
                        (Phase::Armed(_) | Phase::Rearming { .. }, true) if !this.automatic => {
                            this.phase = Phase::Skipped;
                            eprintln!("sleep delay released in manual-only mode");
                        }
                        (Phase::Armed(delay), true) => {
                            let deadline = Instant::now() + delay.budget;
                            let Phase::Armed(delay) = std::mem::replace(&mut this.phase, Phase::Released) else { unreachable!() };
                            let backup = Some(deadline - delay.budget / 3);
                            this.phase = Phase::Preparing { _delay: delay, deadline, backup };
                            eprintln!("sleep preparation started");
                            return Ok(Action::Request);
                        }
                        (Phase::Preparing { .. } | Phase::Covering { .. }, false) => return Err(io::Error::other("sleep ended without confirmed lock")),
                        (Phase::Released | Phase::Skipped, false) => {
                            eprintln!("sleep preparation ended, renewing delay");
                            this.renew(0, None);
                        }
                        (Phase::Rearming { .. }, true) if river_locked => {
                            // Already covered. Cancel this attempt and acquire a
                            // fresh descriptor after the next resume signal.
                            this.phase = Phase::Released;
                            eprintln!("sleep before delay renewal, still locked");
                        }
                        (Phase::Rearming { .. }, true) => return Err(io::Error::other("sleep before delay renewal")),
                        _ => {}
                    }
                }
            }
        }
    }
}

enum Progress {
    Renewed(Delay),
    Retry,
    StartCover,
    Covered,
    Refused,
}

async fn advance(phase: &mut Phase, river_locked: bool, automatic: bool) -> io::Result<Progress> {
    match phase {
        Phase::Rearming {
            attempt,
            failures,
            unprotected_until,
        } => {
            // A user can authenticate while the renewal is being retried.
            // Bound the time to regain *either* protection across all retries.
            let result = if automatic && !river_locked && *failures > 0 {
                let end = *unprotected_until.get_or_insert_with(|| Instant::now() + SETUP);
                tokio::time::timeout_at(end, attempt)
                    .await
                    .map_err(|_| io::Error::other("neither sleep delay nor lock restored"))?
            } else {
                *unprotected_until = None;
                attempt.await
            };
            match result {
                Ok(delay) => Ok(Progress::Renewed(delay)),
                Err(_) => {
                    eprintln!("sleep delay renewal failed, retrying");
                    Ok(Progress::Retry)
                }
            }
        }
        Phase::Preparing {
            deadline, backup, ..
        } => {
            if let Some(when) = backup
                && !river_locked
            {
                sleep_until(*when).await;
                return Ok(Progress::StartCover);
            }
            sleep_until(*deadline).await;
            Err(io::Error::other(MISSED))
        }
        Phase::Covering { deadline, lock, .. } => {
            let result = tokio::time::timeout_at(*deadline, lock).await;
            if Instant::now() >= *deadline {
                return Err(io::Error::other(MISSED));
            }
            match result {
                Ok(Ok(())) => Ok(Progress::Covered),
                _ => Ok(Progress::Refused),
            }
        }
        _ => pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_renewal_without_lock_has_a_recovery_deadline() {
        let mut phase = Phase::Rearming {
            attempt: Box::pin(pending()),
            failures: 2,
            unprotected_until: Some(Instant::now()),
        };
        let Err(error) = timeout(Duration::from_secs(1), advance(&mut phase, false, true))
            .await
            .expect("recovery deadline ignored")
        else {
            panic!("unprotected renewal continued after its deadline");
        };
        assert_eq!(error.to_string(), "neither sleep delay nor lock restored");

        // The same delayed attempt while River still covers the session
        // remains pending, even if the old deadline has already elapsed.
        assert!(
            timeout(Duration::from_millis(5), advance(&mut phase, true, true))
                .await
                .is_err()
        );
        assert!(matches!(
            phase,
            Phase::Rearming {
                unprotected_until: None,
                ..
            }
        ));
    }
}
