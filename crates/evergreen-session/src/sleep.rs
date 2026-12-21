// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional logind delay inhibitor for the disposable launcher.
//! Keep the FD in the supervisor until confirmation or session teardown.
use futures_util::{StreamExt, future::BoxFuture};
use std::{future::pending, io, time::Duration};
use tokio::time::{Instant, sleep_until, timeout};
use zbus::{
    OwnedFd, Proxy,
    proxy::{CacheProperties, OwnerChangedStream, SignalStream},
};

const BUS: &str = "unix:path=/run/dbus/system_bus_socket";
const SETUP: Duration = Duration::from_secs(5);
const MISSED: &str = "sleep lock unconfirmed before deadline, ending disposable session";

struct Delay {
    _fd: OwnedFd,
    budget: Duration,
}

enum Phase {
    Armed(Delay),
    Preparing { _delay: Delay, deadline: Instant },
    Released,
    Rearming(BoxFuture<'static, io::Result<Delay>>),
}

pub struct Guard {
    login: Proxy<'static>,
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
    pub async fn connect(console: bool) -> io::Result<Self> {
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
                .destination("org.freedesktop.login1")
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
            let phase = Phase::Armed(acquire(login.clone()).await?);
            if login
                .get_property::<bool>("PreparingForSleep")
                .await
                .map_err(io::Error::other)?
            {
                return Err(io::Error::other("sleep already in progress at startup"));
            }
            Ok(Self {
                login,
                changes,
                owners,
                phase,
            })
        })
        .await?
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

    pub fn preparing(&self) -> bool {
        matches!(self.phase, Phase::Preparing { .. } | Phase::Released)
    }

    // All state, including the in-flight Inhibit call, survives cancellation
    // when the launcher needs to handle a child exit or a manager message.
    pub async fn wait(guard: &mut Option<Self>) -> io::Result<()> {
        let Some(this) = guard else {
            return pending().await;
        };
        loop {
            tokio::select! {
                biased;
                _ = this.owners.next() => return Err(io::Error::other("sleep guard lost logind")),
                result = advance(&mut this.phase) => this.phase = Phase::Armed(result?),
                msg = this.changes.next() => {
                    let msg = msg.ok_or_else(|| io::Error::other("sleep bus disconnected"))?;
                    let active = msg.body().deserialize::<bool>().map_err(io::Error::other)?;
                    match (&this.phase, active) {
                        (Phase::Armed(delay), true) => {
                            let deadline = Instant::now() + delay.budget;
                            let Phase::Armed(delay) = std::mem::replace(&mut this.phase, Phase::Released) else { unreachable!() };
                            this.phase = Phase::Preparing { _delay: delay, deadline };
                            eprintln!("sleep preparation started");
                            return Ok(());
                        }
                        (Phase::Preparing { .. }, false) => return Err(io::Error::other("sleep ended without confirmed lock")),
                        (Phase::Released, false) => {
                            eprintln!("sleep preparation ended, renewing delay");
                            this.phase = Phase::Rearming(Box::pin(acquire(this.login.clone())));
                        }
                        (Phase::Rearming(_), true) => return Err(io::Error::other("sleep before delay renewal")),
                        _ => {}
                    }
                }
            }
        }
    }
}

async fn advance(phase: &mut Phase) -> io::Result<Delay> {
    match phase {
        Phase::Rearming(future) => future.await,
        Phase::Preparing { deadline, .. } => {
            sleep_until(*deadline).await;
            Err(io::Error::other(MISSED))
        }
        _ => pending().await,
    }
}
