// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe the same validated snapshot as Settings, independently of the
//! panel. Never do filesystem work on the launcher's lock or sleep path.
use evergreen_settings::{Power, ScreenLock, Watch};
use std::{future::pending, io, path::PathBuf};
use tokio::sync::watch::Receiver;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Preferences {
    pub lock: ScreenLock,
    pub power: Power,
}

pub async fn observe(path: PathBuf) -> io::Result<Receiver<Preferences>> {
    Watch::observe(
        path,
        "screen lock settings and display timers",
        |settings| Preferences {
            lock: settings.screen_lock(),
            power: settings.power(),
        },
    )
    .await
}

pub async fn changed(rx: &mut Option<Receiver<Preferences>>) -> ScreenLock {
    let Some(watch) = rx else {
        return pending().await;
    };
    if watch.changed().await.is_err() {
        // A failed observer must not leave automatic protection disabled.
        *rx = None;
        eprintln!("screen lock settings unavailable, restoring defaults");
        return ScreenLock::default();
    }
    watch.borrow_and_update().lock
}
