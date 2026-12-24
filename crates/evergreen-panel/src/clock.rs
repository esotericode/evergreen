// SPDX-License-Identifier: GPL-3.0-or-later
use iced::futures::{SinkExt, Stream};
use jiff::{ZonedDateTime, tz::reset_system_time_zone_cache};
use rustix::{
    fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags},
    io::Errno,
    time::{
        Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
        timerfd_settime,
    },
};
use std::{io, mem::MaybeUninit, os::fd::OwnedFd, path::Path, time::Duration};
use tokio::io::{Interest, unix::AsyncFd};

pub fn display() -> String {
    ZonedDateTime::now().strftime("%H:%M").to_string()
}

pub fn ticks() -> impl Stream<Item = String> {
    iced::stream::channel(1, async |mut output| {
        let mut last = String::new();
        let mut watch = Watch::new(Path::new("/etc")).ok();
        loop {
            let now = ZonedDateTime::now();
            let label = now.strftime("%H:%M").to_string();
            if last != label {
                if output.send(label.clone()).await.is_err() {
                    return;
                }
                last = label;
            }
            if let Some(ref watcher) = watch {
                if watcher.wait(now.timestamp().as_second()).await.is_ok() {
                    continue;
                }
                watch = None;
            }
            // Keep the clock usable if file watches or timers are unavailable.
            tokio::time::sleep(Duration::from_secs(1)).await;
            reset_system_time_zone_cache();
        }
    })
}

struct Watch {
    timer: AsyncFd<OwnedFd>,
    zone: AsyncFd<OwnedFd>,
}

impl Watch {
    fn new(directory: &Path) -> io::Result<Self> {
        let timer = timerfd_create(
            TimerfdClockId::Realtime,
            TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
        )?;
        // Watch the directory because timezone changes usually replace the symlink.
        let zone = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        inotify::add_watch(
            &zone,
            directory,
            WatchFlags::CREATE
                | WatchFlags::DELETE
                | WatchFlags::MOVED_TO
                | WatchFlags::MOVED_FROM
                | WatchFlags::CLOSE_WRITE
                | WatchFlags::ATTRIB,
        )?;
        // SAFETY: Each OwnedFd moves into the reactor registration and stays
        // open and unchanged until the corresponding AsyncFd is dropped.
        let register =
            |fd: OwnedFd| unsafe { AsyncFd::register_with_interest(fd, Interest::READABLE) };
        Ok(Self {
            timer: register(timer)?,
            zone: register(zone)?,
        })
    }

    async fn wait(&self, now: i64) -> io::Result<()> {
        // An absolute realtime deadline expires across suspend without waking
        // the machine. A discontinuous clock adjustment cancels the wait.
        let deadline = Itimerspec {
            it_interval: Timespec::default(),
            it_value: Timespec {
                tv_sec: now - now.rem_euclid(60) + 60,
                tv_nsec: 0,
            },
        };
        match timerfd_settime(
            self.timer.get_ref(),
            TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET,
            &deadline,
        ) {
            Ok(_) => {}
            Err(Errno::CANCELED) => return Ok(()),
            Err(e) => return Err(e.into()),
        }
        tokio::select! {
            result = self.timer.async_io(Interest::READABLE, |fd| {
                match rustix::io::read(fd, &mut [0_u8; 8]) {
                    Ok(_) | Err(Errno::CANCELED) => Ok(()),
                    Err(e) => Err(e.into()),
                }
            }) => result,
            result = self.zone.async_io(Interest::READABLE, localtime_changed) => {
                result?;
                // Jiff keeps the zone for five minutes.
                reset_system_time_zone_cache();
                Ok(())
            }
        }
    }
}

fn localtime_changed(fd: &OwnedFd) -> io::Result<()> {
    let mut buf = [MaybeUninit::uninit(); 1024];
    let mut events = inotify::Reader::new(fd, &mut buf);
    loop {
        let event = events.next()?;
        if event.file_name() == Some(c"localtime")
            || event.events().contains(ReadFlags::QUEUE_OVERFLOW)
        {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Timestamp;
    use tokio::time::timeout;

    #[tokio::test]
    async fn missed_minute_is_due_immediately() {
        let dir = tempfile::tempdir().unwrap();
        let watcher = Watch::new(dir.path()).unwrap();
        let before_suspend = Timestamp::now().as_second() - 3600;
        timeout(Duration::from_secs(2), watcher.wait(before_suspend))
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn timezone_replacement_interrupts_a_future_deadline() {
        let dir = tempfile::tempdir().unwrap();
        let watcher = Watch::new(dir.path()).unwrap();
        let future = Timestamp::now().as_second() + 3600;
        let staged = dir.path().join("staged");
        std::fs::write(&staged, []).unwrap();
        assert!(
            timeout(Duration::from_millis(100), watcher.wait(future))
                .await
                .is_err()
        );
        std::fs::rename(staged, dir.path().join("localtime")).unwrap();
        timeout(Duration::from_secs(3), watcher.wait(future))
            .await
            .unwrap()
            .unwrap();
    }
}
