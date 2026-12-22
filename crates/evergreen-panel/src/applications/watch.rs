// SPDX-License-Identifier: GPL-3.0-or-later
//! Install watches before scanning so changes during a scan schedule another.
use super::{Catalog, default_paths};
use evergreen_settings::{self as settings, Watch};
use iced::futures::{SinkExt, Stream};
use std::{sync::Arc, time::Duration};

pub fn catalogs() -> impl Stream<Item = Arc<Catalog>> {
    iced::stream::channel(1, async |mut output| {
        let mut last = None;
        let defaults = settings::Settings::initial();
        let mut current = defaults.clone();
        loop {
            let fallback = defaults.clone();
            let Ok((watch, catalog, next)) = tokio::task::spawn_blocking(move || {
                let path = settings::path();
                let watch = Watch::new(path.as_deref(), default_paths()).ok();
                let error = current.reload(path.as_deref(), &fallback).err();
                let mut catalog = Catalog::read(default_paths(), current.terminal.as_deref());
                catalog.quick_launch = current.quick_launch.clone().unwrap_or_default();
                catalog.wallpaper = current.picture();
                catalog.settings_error = error;
                (watch, Arc::new(catalog), current)
            })
            .await
            else {
                return;
            };
            current = next;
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
