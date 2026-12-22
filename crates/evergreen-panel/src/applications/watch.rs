// SPDX-License-Identifier: GPL-3.0-or-later
//! Install watches before scanning so changes during a scan schedule another.
use super::{Catalog, default_paths, settings};
use iced::futures::{SinkExt, Stream};
use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs, io,
    mem::MaybeUninit,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use tokio::io::{Interest, unix::AsyncFd};

struct Watch {
    fd: OwnedFd,
    // An absent applications directory may have several absent parents.
    // Ignore unrelated activity in e.g. the user's home.
    missing: HashMap<i32, Vec<OsString>>,
}

impl Watch {
    fn new(config: Option<&std::path::Path>) -> io::Result<Self> {
        let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        let mut missing: HashMap<i32, Vec<OsString>> = HashMap::new();
        let mut directories = HashSet::new();
        let mut pending: Vec<PathBuf> = default_paths().collect();
        if let Some(dir) = config.and_then(|p| p.parent()) {
            pending.push(dir.to_owned());
        }
        let flags = WatchFlags::ONLYDIR
            | WatchFlags::CREATE
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::DELETE
            | WatchFlags::MOVED_TO
            | WatchFlags::MOVED_FROM
            | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF
            | WatchFlags::ATTRIB;
        while let Some(path) = pending.pop() {
            let mut parent = path.as_path();
            let wd = loop {
                match inotify::add_watch(&fd, parent, flags) {
                    Ok(wd) => break wd,
                    Err(rustix::io::Errno::NOENT) if parent.parent().is_some() => {
                        parent = parent.parent().unwrap();
                    }
                    Err(e) => return Err(e.into()),
                }
            };
            if parent != path {
                let name = path.strip_prefix(parent).unwrap().iter().next().unwrap();
                // Even one missing component may have appeared before its
                // parent was watched. Follow the new directory in that case.
                if parent.join(name).is_dir() {
                    pending.push(path);
                } else {
                    missing.entry(wd).or_default().push(name.to_owned());
                }
            } else if let Some(file) = config.filter(|p| p.parent() == Some(path.as_path())) {
                missing
                    .entry(wd)
                    .or_default()
                    .push(file.file_name().unwrap().to_owned());
            } else if directories.insert(wd) {
                for entry in fs::read_dir(path)?.flatten() {
                    if entry.path().is_dir() {
                        pending.push(entry.path());
                    }
                }
            }
        }
        missing.retain(|wd, _| !directories.contains(wd));
        Ok(Self { fd, missing })
    }

    async fn changed(self) -> io::Result<()> {
        // SAFETY: AsyncFd owns this nonblocking descriptor exclusively until drop.
        let fd = unsafe { AsyncFd::register_with_interest(self.fd, Interest::READABLE)? };
        fd.async_io(Interest::READABLE, |fd| {
            let mut buf = [MaybeUninit::uninit(); 4096];
            let mut events = inotify::Reader::new(fd, &mut buf);
            loop {
                let event = events.next()?;
                if let (Some(names), Some(file)) =
                    (self.missing.get(&event.wd()), event.file_name())
                    && !names.iter().any(|name| name.as_bytes() == file.to_bytes())
                {
                    continue;
                }
                // Includes queue overflow and invalidated watches.
                return Ok(());
            }
        })
        .await
    }
}

pub fn catalogs() -> impl Stream<Item = Arc<Catalog>> {
    iced::stream::channel(1, async |mut output| {
        let mut last = None;
        let defaults = settings::Settings::initial();
        let mut current = defaults.clone();
        loop {
            let fallback = defaults.clone();
            let Ok((watch, catalog, next)) = tokio::task::spawn_blocking(move || {
                let path = settings::path();
                let watch = Watch::new(path.as_deref()).ok();
                let error = current.reload(path.as_deref(), &fallback).err();
                let mut catalog = Catalog::read(default_paths(), current.terminal.as_deref());
                catalog.quick_launch = current.quick_launch.clone().unwrap_or_default();
                catalog.wallpaper = current.wallpaper.unwrap_or_default();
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
