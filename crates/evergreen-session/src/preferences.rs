// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe the same validated snapshot as Settings, independently of the
//! panel. Never do filesystem work on the launcher's lock or sleep path.
use evergreen_settings::{ScreenLock, Settings, Watch};
use std::{future::pending, io, path::PathBuf, time::Duration};
use tokio::sync::watch::{self, Receiver};

pub async fn observe(path: PathBuf) -> io::Result<Receiver<ScreenLock>> {
    let (tx, mut rx) = watch::channel(ScreenLock::default());
    tokio::spawn(async move {
        let mut initial = true;
        loop {
            let file = path.clone();
            let Ok((watch, result)) = tokio::task::spawn_blocking(move || {
                let watch = Watch::new(Some(&file), std::iter::empty()).ok();
                let mut settings = Settings::default();
                let result = settings
                    .reload(Some(&file), &Settings::default())
                    .map(|()| settings.screen_lock());
                (watch, result)
            })
            .await
            else {
                return;
            };
            match result {
                Ok(next) => {
                    tx.send_if_modified(|current| {
                        if !initial && *current == next {
                            return false;
                        }
                        *current = next;
                        true
                    });
                }
                Err(error) => {
                    eprintln!("keeping screen lock settings: {error}");
                    if initial {
                        tx.send_replace(ScreenLock::default());
                    }
                }
            }
            initial = false;
            let changed = match watch {
                Some(watch) => tokio::select! {
                    _ = tx.closed() => return,
                    event = watch.changed() => event.is_ok(),
                },
                None => false,
            };
            tokio::time::sleep(Duration::from_millis(if changed { 50 } else { 5000 })).await;
            if tx.is_closed() {
                return;
            }
        }
    });
    rx.changed().await.map_err(io::Error::other)?;
    Ok(rx)
}

pub async fn changed(rx: &mut Option<Receiver<ScreenLock>>) -> ScreenLock {
    let Some(watch) = rx else {
        return pending().await;
    };
    if watch.changed().await.is_err() {
        // A failed observer must not leave automatic protection disabled.
        *rx = None;
        eprintln!("screen lock settings unavailable, restoring defaults");
        return ScreenLock::default();
    }
    *watch.borrow_and_update()
}
