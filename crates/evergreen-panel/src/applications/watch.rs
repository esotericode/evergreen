// SPDX-License-Identifier: GPL-3.0-or-later
//! Install watches before scanning so changes during a scan schedule another.
use super::{Catalog, default_paths};
use evergreen_settings::{self as settings, Watch};
use iced::futures::{SinkExt, Stream};
use std::{sync::Arc, time::Duration};

pub fn catalogs() -> impl Stream<Item = Arc<Catalog>> {
    iced::stream::channel(1, async |mut output| {
        // Keep one connection across reloads to follow hotplug, even when
        // the settings window is closed. Standalone panel previews are inert.
        let (tapping, changes) = tokio::sync::watch::channel(None);
        let (status, _lifetime) = tokio::sync::watch::channel(settings::touchpad::Status::Checking);
        if std::env::args_os().any(|arg| arg == "--panel-state") {
            tokio::spawn(settings::touchpad::run(Some(changes), status));
        }
        let mut last = None;
        let defaults = settings::Settings::initial();
        let mut favorites = None;
        let mut current = defaults.clone();
        loop {
            let fallback = defaults.clone();
            let kept: Option<Vec<String>> = favorites.clone();
            let Ok((watch, catalog, next)) = tokio::task::spawn_blocking(move || {
                let path = settings::path();
                let start = settings::favorites::path();
                let files = path.clone().into_iter().chain(start.clone());
                let files = files.chain(settings::folders::watch_paths());
                let watch = Watch::with_files(files, default_paths()).ok();
                let mut error = current.reload(path.as_deref(), &fallback).err();
                // Like the other settings, keep the last good list on an error.
                let favorites = match start.map(|path| settings::favorites::load(&path)) {
                    Some(Ok(list)) => list,
                    Some(Err(e)) => {
                        error = error.or(Some(e));
                        kept
                    }
                    None => kept,
                };
                let mut catalog = Catalog::read(default_paths(), current.terminal());
                catalog.quick_launch = current.shortcuts().unwrap_or_default().into();
                catalog.add_folders(
                    settings::folders::existing(),
                    settings::folders::defaults(default_paths()),
                    default_paths(),
                );
                catalog.wallpaper = current.picture();
                catalog.settings_error = error;
                catalog.favorites = favorites;
                (watch, Arc::new(catalog), current)
            })
            .await
            else {
                return;
            };
            current = next;
            favorites.clone_from(&catalog.favorites);
            tapping.send_if_modified(|last| {
                let enabled = current.tapping();
                if *last == enabled {
                    return false;
                }
                *last = enabled;
                true
            });
            if last.as_ref() != Some(&catalog) {
                if output.send(catalog.clone()).await.is_err() {
                    return;
                }
                last = Some(catalog);
            }
            // Coalesce bursts from package installs. Fall back to a slow
            // rescan if the system runs out of watches.
            let changed = if let Some(watch) = watch {
                watch.changed().await.is_ok()
            } else {
                false
            };
            tokio::time::sleep(if changed {
                Duration::from_millis(120)
            } else {
                Duration::from_secs(30)
            })
            .await;
        }
    })
}
