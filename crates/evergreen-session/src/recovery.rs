// SPDX-License-Identifier: GPL-3.0-or-later
//! Check the display and keep each manager's last complete layout.
use evergreen_state::layout::{INVALIDATED, Layout, MAX_SIZE};
use std::{
    env, io,
    os::{fd::AsFd, unix::net::UnixDatagram},
    path::Path,
    time::{Duration, Instant},
};
use tokio::{io::Interest, net::UnixStream, time::timeout};
use wayland_client::{Connection, backend::WaylandError, delegate_noop, protocol::wl_callback};

// A burst can indicate a broken build. Isolated crashes in a long-running
// login must not spend that login's entire recovery budget.
const WINDOW: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Restarts<const LIMIT: usize> {
    recent: Vec<Instant>,
    pub total: usize,
}

impl<const LIMIT: usize> Restarts<LIMIT> {
    pub fn allow(&mut self, now: Instant) -> bool {
        self.recent.retain(|&at| now.duration_since(at) < WINDOW);
        if self.recent.len() >= LIMIT {
            return false;
        }
        self.recent.push(now);
        self.total += 1;
        true
    }
}

// A dying compositor can close client sockets before waitpid sees its exit.
// Check the same path a replacement would use. A successful connect alone
// only means the kernel queued it, so require a reply to wl_display.sync.
pub async fn check_display(path: &Path) -> io::Result<()> {
    timeout(Duration::from_secs(2), sync(path))
        .await
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "River did not respond before recovery",
            )
        })?
        .map_err(|err| {
            io::Error::other(format!(
                "River exited or lost its display before recovery: {err}"
            ))
        })
}

async fn sync(path: &Path) -> io::Result<()> {
    struct Probe;
    delegate_noop!(Probe: ignore wl_callback::WlCallback);

    let socket = UnixStream::connect(path).await?;
    let stream = socket.as_fd().try_clone_to_owned()?.into();
    let conn = Connection::from_socket(stream).map_err(io::Error::other)?;
    let mut queue = conn.new_event_queue();
    // This callback is the only object on the queue and has just one event.
    conn.display().sync(&queue.handle(), ());
    conn.flush().map_err(io::Error::other)?;
    loop {
        socket
            .async_io(Interest::READABLE, || {
                let Some(read) = queue.prepare_read() else {
                    return Ok(());
                };
                match read.read() {
                    Ok(_) => Ok(()),
                    Err(WaylandError::Io(e)) => Err(e),
                    Err(e) => Err(io::Error::other(e)),
                }
            })
            .await?;
        let dispatched = queue
            .dispatch_pending(&mut Probe)
            .map_err(io::Error::other)?;
        if dispatched != 0 {
            return Ok(());
        }
    }
}

pub struct Checkpoints {
    buffer: Vec<u8>,
    latest: Option<Layout>,
    trace: bool,
}

impl Checkpoints {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            latest: None,
            trace: env::var_os("EVERGREEN_TEST_TRACE_STATE").is_some(),
        }
    }

    fn update(&mut self, len: usize) -> io::Result<()> {
        let packet = &self.buffer[..len];
        if packet == INVALIDATED {
            self.latest = None;
            return Ok(());
        }
        let layout = Layout::decode(packet)?;
        if self.trace {
            use evergreen_state::layout::Placement;
            let count = |state| {
                layout
                    .windows
                    .iter()
                    .filter(|(_, _, p, ..)| *p == state)
                    .count()
            };
            evergreen_state::trace_line(format_args!(
                "checkpoint count={} focused={} maximized={} left={} right={} outputs={} locked={}",
                layout.windows.len(),
                !layout.recent.is_empty(),
                count(Placement::Maximized),
                count(Placement::Left),
                count(Placement::Right),
                layout.outputs.len(),
                layout.locked
            ));
        }
        self.latest = Some(layout);
        Ok(())
    }

    pub async fn collect(&mut self, control: &UnixDatagram) -> io::Result<()> {
        self.buffer.resize(MAX_SIZE + 1, 0);
        let socket = tokio::net::UnixDatagram::from_std(control.try_clone()?)?;
        loop {
            let len = socket.recv(&mut self.buffer).await?;
            self.update(len)?;
        }
    }

    pub fn finish(mut self, control: &UnixDatagram) -> io::Result<Layout> {
        self.buffer.resize(MAX_SIZE + 1, 0);
        // Process exit and the final datagram can become ready together.
        // The old manager has been reaped, so this drain is finite.
        loop {
            match control.recv(&mut self.buffer) {
                Ok(len) => self.update(len)?,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        self.latest
            .ok_or_else(|| io::Error::other("no usable manager checkpoint"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_slide_independently_without_resetting_the_restart_count() {
        let mut manager = Restarts::<1>::default();
        let mut panel = Restarts::<2>::default();
        let start = Instant::now();
        assert!(manager.allow(start));
        assert!(panel.allow(start));
        assert!(panel.allow(start + WINDOW / 2));
        let just_before = start + WINDOW - Duration::from_millis(1);
        assert!(!panel.allow(just_before));
        assert!(!manager.allow(just_before));
        assert!(manager.allow(start + WINDOW));
        assert!(panel.allow(start + WINDOW));
        assert!(!panel.allow(start + WINDOW));
        assert!(panel.allow(start + WINDOW + WINDOW / 2));
        assert_eq!((manager.total, panel.total), (2, 4));
    }

    #[test]
    fn no_report_or_a_legacy_empty_layout_cannot_enable_recovery() {
        let (launcher, manager) = UnixDatagram::pair().unwrap();
        launcher.set_nonblocking(true).unwrap();
        assert!(Checkpoints::new().finish(&launcher).is_err());
        let mut packet = Layout::default().encode().unwrap();
        packet[7] = 1;
        manager.send(&packet).unwrap();
        assert!(Checkpoints::new().finish(&launcher).is_err());
    }

    #[test]
    fn last_queued_datagram_wins_including_explicit_invalidation() {
        let mut layout = Layout::default();
        layout.outputs.push(42);
        layout.windows.push((
            "live".into(),
            [1, 2, 3, 4],
            evergreen_state::layout::Placement::Left,
            evergreen_state::Workspace::One,
            0,
        ));
        for invalidate in [false, true] {
            let (launcher, manager) = UnixDatagram::pair().unwrap();
            launcher.set_nonblocking(true).unwrap();
            manager.send(&layout.encode().unwrap()).unwrap();
            if invalidate {
                manager.send(INVALIDATED).unwrap();
            }
            drop(manager);
            let result = Checkpoints::new().finish(&launcher);
            if invalidate {
                assert!(result.is_err());
            } else {
                assert!(result.unwrap() == layout);
            }
        }
    }
}
