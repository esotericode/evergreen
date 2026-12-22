// SPDX-License-Identifier: GPL-3.0-or-later
//! Install watches before scanning so changes during a scan schedule another.
use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs, io,
    mem::MaybeUninit,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::PathBuf,
};
use tokio::io::{Interest, unix::AsyncFd};

pub struct Watch {
    fd: OwnedFd,
    // An absent applications directory may have several absent parents.
    // Ignore unrelated activity in e.g. the user's home.
    missing: HashMap<i32, Vec<OsString>>,
}

impl Watch {
    pub fn new(
        config: Option<&std::path::Path>,
        applications: impl Iterator<Item = PathBuf>,
    ) -> io::Result<Self> {
        Self::with_files(config.into_iter().map(PathBuf::from), applications)
    }

    pub fn with_files(
        files: impl Iterator<Item = PathBuf>,
        applications: impl Iterator<Item = PathBuf>,
    ) -> io::Result<Self> {
        let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        let mut missing: HashMap<i32, Vec<OsString>> = HashMap::new();
        let mut directories = HashSet::new();
        let mut pending: Vec<_> = applications.map(|path| (path, None)).collect();
        for file in files {
            if let (Some(dir), Some(name)) = (file.parent(), file.file_name()) {
                pending.push((dir.to_owned(), Some(name.to_owned())));
            }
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
        while let Some((path, filter)) = pending.pop() {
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
                    pending.push((path, filter));
                } else {
                    missing.entry(wd).or_default().push(name.to_owned());
                }
            } else if let Some(name) = filter {
                missing.entry(wd).or_default().push(name);
            } else if directories.insert(wd) {
                for entry in fs::read_dir(path)?.flatten() {
                    if entry.path().is_dir() {
                        pending.push((entry.path(), None));
                    }
                }
            }
        }
        missing.retain(|wd, _| !directories.contains(wd));
        Ok(Self { fd, missing })
    }

    pub async fn changed(self) -> io::Result<()> {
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

impl Watch {
    /// Watch a projection of the validated file. Install the watch before reading
    /// and keep the last good value through invalid or incomplete edits.
    pub async fn observe<T: Default + PartialEq + Send + Sync + 'static>(
        path: PathBuf,
        description: &'static str,
        project: fn(&crate::Settings) -> T,
    ) -> io::Result<tokio::sync::watch::Receiver<T>> {
        use crate::Settings;
        use std::time::Duration;
        use tokio::sync::watch;
        let (tx, mut rx) = watch::channel(T::default());
        tokio::spawn(async move {
            let mut initial = true;
            loop {
                let file = path.clone();
                let Ok((watch, result)) = tokio::task::spawn_blocking(move || {
                    let watch = Watch::new(Some(&file), std::iter::empty()).ok();
                    let mut settings = Settings::default();
                    let result = settings
                        .reload(Some(&file), &Settings::default())
                        .map(|()| project(&settings));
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
                        eprintln!("keeping {description}: {error}");
                        if initial {
                            tx.send_replace(T::default());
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
}
