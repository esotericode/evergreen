// SPDX-License-Identifier: GPL-3.0-or-later
//! Follow the launcher's own login. A return to the seat never unlocks it.
use futures_util::{StreamExt, future::BoxFuture};
use std::{collections::HashMap, future::pending, io, path::PathBuf, time::Duration};
use tokio::time::{Instant, sleep_until};
use zbus::{
    OwnedObjectPath, OwnedVariant, Proxy,
    proxy::{CacheProperties, SignalStream},
};

const SESSION: &str = "org.freedesktop.login1.Session";

pub struct Watch {
    pub automatic: bool,
    pub session: Proxy<'static>,
    pub active: tokio::sync::watch::Sender<bool>,
    changes: SignalStream<'static>,
    locks: SignalStream<'static>,
    display: PathBuf,
    away: bool,
    required: bool,
    cover: Option<BoxFuture<'static, io::Result<()>>>,
    deadline: Option<Instant>,
}

pub enum Action {
    Request,
    Covered,
    Away,
    Returned,
}

impl Watch {
    pub async fn connect(login: &Proxy<'static>, display: PathBuf) -> io::Result<Self> {
        // login1 emits signals on the concrete path, never on /session/self.
        let path: OwnedObjectPath = login
            .call("GetSessionByPID", &(0u32,))
            .await
            .map_err(io::Error::other)?;
        let proxy = |interface: &'static str| {
            zbus::proxy::Builder::<Proxy<'static>>::new(login.connection())
                .destination(login.destination().clone())
                .path(path.clone())
                .interface(interface)
                .cache_properties(CacheProperties::No)
                .build()
        };
        let session = proxy(SESSION).await.map_err(io::Error::other)?;
        let properties = proxy("org.freedesktop.DBus.Properties")
            .await
            .map_err(io::Error::other)?;
        // Keep every transition. Reading a cached property after a fast
        // round trip could see only the final Active=true.
        let changes = properties
            .receive_signal_with_args("PropertiesChanged", &[(0, SESSION)])
            .await
            .map_err(io::Error::other)?;
        let locks = session
            .receive_signal("Lock")
            .await
            .map_err(io::Error::other)?;
        if !session
            .get_property::<bool>("Active")
            .await
            .map_err(io::Error::other)?
        {
            return Err(io::Error::other("login inactive during startup"));
        }
        Ok(Self {
            automatic: true,
            session,
            active: tokio::sync::watch::channel(true).0,
            changes,
            locks,
            display,
            away: false,
            required: false,
            cover: None,
            deadline: None,
        })
    }

    pub fn away(&self) -> bool {
        self.away
    }

    pub fn needs_lock(&self) -> bool {
        self.cover.is_none() && (self.required || (self.automatic && self.away))
    }

    pub fn locked(&mut self) {
        self.required = false;
        self.deadline = None;
    }

    // Also handle authentication completing just as the user switches away.
    pub fn unlocked(&mut self) {
        if self.automatic && self.away && self.cover.is_none() {
            self.required = true;
            let display = self.display.clone();
            self.cover = Some(Box::pin(async move { crate::cover::lock(&display).await }));
        }
    }

    pub async fn wait(watch: &mut Option<Self>, locked: bool) -> io::Result<Action> {
        let Some(this) = watch else {
            return pending().await;
        };
        loop {
            tokio::select! {
                biased;
                _ = deadline(this.deadline) => return Err(io::Error::other("seat returned without confirmed lock")),
                result = cover(&mut this.cover) => {
                    this.cover = None;
                    if result.is_ok() {
                        this.locked();
                        eprintln!("River confirmed seat cover");
                        return Ok(Action::Covered);
                    }
                    // An existing locker may already own the lock.
                    eprintln!("seat cover unavailable, requesting supervised lock");
                    return Ok(Action::Request);
                }
                msg = this.changes.next() => {
                    let msg = msg.ok_or_else(|| io::Error::other("seat monitor disconnected"))?;
                    let body = msg.body();
                    let (interface, values, invalidated): (&str, HashMap<&str, OwnedVariant>, Vec<&str>) =
                        body.deserialize().map_err(io::Error::other)?;
                    if interface != SESSION { continue }
                    let active = match values.get("Active") {
                        Some(value) => bool::try_from(value).map_err(io::Error::other)?,
                        None if this.automatic && invalidated.contains(&"Active") => {
                            // An invalidation cannot establish that we kept the seat.
                            this.required = !locked;
                            return Ok(Action::Request);
                        }
                        None => continue,
                    };
                    let away = !active;
                    if this.away == away { continue }
                    this.away = away;
                    this.active.send_replace(active);
                    if active {
                        eprintln!("local login active again");
                        // An inactive output can wait for its first page flip
                        // until the VT returns. Never cancel the pending cover.
                        if this.required && !locked {
                            this.deadline = Some(Instant::now() + Duration::from_secs(5));
                        }
                        return Ok(Action::Returned);
                    }
                    eprintln!("local login inactive");
                    this.deadline = None;
                    if !locked {
                        // Request compositor protection without waiting for
                        // process startup or PAM initialization.
                        this.unlocked();
                    }
                    return Ok(Action::Away);
                }
                msg = this.locks.next() => {
                    msg.ok_or_else(|| io::Error::other("login lock monitor disconnected"))?;
                    if !locked && this.cover.is_none() {
                        eprintln!("local login requested lock");
                        this.required = true;
                        return Ok(Action::Request);
                    }
                }
            }
        }
    }
}

async fn deadline(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => pending().await,
    }
}

async fn cover(attempt: &mut Option<BoxFuture<'static, io::Result<()>>>) -> io::Result<()> {
    match attempt {
        Some(attempt) => attempt.await,
        None => pending().await,
    }
}
