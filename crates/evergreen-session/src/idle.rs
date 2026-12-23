// SPDX-License-Identifier: GPL-3.0-or-later
//! River owns activity tracking and idle inhibition. This connection belongs
//! to the launcher, so replacing the panel or manager cannot reset the timer.
use std::{ffi::OsString, future::pending, io, os::fd::AsFd, path::Path, time::Duration};
use tokio::{io::Interest, net::UnixStream, time::timeout};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle,
    backend::WaylandError,
    delegate_noop,
    protocol::{wl_callback, wl_registry, wl_seat::WlSeat},
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1 as Notification},
    ext_idle_notifier_v1::ExtIdleNotifierV1 as Notifier,
};

pub fn milliseconds(value: Option<&OsString>) -> io::Result<u32> {
    value
        .and_then(|s| s.to_str())
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&s| s > 0)
        .and_then(|s| s.checked_mul(1000))
        // Keep the millisecond delay representable by signed timers too.
        .filter(|&ms| i32::try_from(ms).is_ok())
        .ok_or_else(|| io::Error::other("--idle-seconds must be between 1 and 2147483"))
}

struct Seat {
    name: u32,
    seat: WlSeat,
    notification: Option<Notification>,
    idle: bool,
}

impl Seat {
    fn cancel(&mut self) {
        if let Some(old) = self.notification.take() {
            old.destroy();
        }
        self.idle = false;
    }

    fn arm(&mut self, notifier: &Notifier, ms: u32, qh: &QueueHandle<State>) {
        self.cancel();
        // The input-only variant deliberately ignores inhibitors.
        self.notification = Some(notifier.get_idle_notification(ms, &self.seat, qh, ()));
    }
}

struct State {
    loaded: bool,
    notifier: Option<(u32, Notifier)>,
    seats: Vec<Seat>,
    ms: Option<u32>,
    armed: bool,
    fired: bool,
}

pub struct Monitor {
    socket: UnixStream,
    queue: EventQueue<State>,
    state: State,
}

impl Monitor {
    pub async fn connect(path: &Path, ms: Option<u32>) -> io::Result<Self> {
        timeout(Duration::from_secs(5), async {
            let socket = UnixStream::connect(path).await?;
            let stream = socket.as_fd().try_clone_to_owned()?.into();
            let conn = Connection::from_socket(stream).map_err(io::Error::other)?;
            let queue = conn.new_event_queue();
            conn.display().get_registry(&queue.handle(), ());
            conn.display().sync(&queue.handle(), ());
            let mut monitor = Self {
                socket,
                queue,
                state: State {
                    loaded: false,
                    notifier: None,
                    seats: Vec::new(),
                    ms,
                    armed: false,
                    fired: false,
                },
            };
            while !monitor.state.loaded {
                monitor.dispatch().await?;
            }
            if monitor.state.notifier.is_none() || monitor.state.seats.is_empty() {
                return Err(io::Error::other(
                    "idle locking requires ext_idle_notifier_v1 and a seat",
                ));
            }
            Ok(monitor)
        })
        .await?
    }

    pub fn pause(&mut self) {
        self.state.armed = false;
        for seat in &mut self.state.seats {
            seat.cancel();
        }
    }

    pub fn set_timeout(&mut self, ms: Option<u32>) {
        if self.state.ms != ms {
            let armed = self.state.armed;
            self.pause();
            self.state.ms = ms;
            if armed {
                self.arm();
            }
        }
    }

    pub fn arm(&mut self) {
        // A lock can span many idle periods. Start anew on actual unlock,
        // regardless of keyboard activity or time spent at the prompt.
        self.state.armed = true;
        self.state.fired = false;
        if let (Some((_, notifier)), Some(ms)) = (&self.state.notifier, self.state.ms) {
            for seat in &mut self.state.seats {
                seat.arm(notifier, ms, &self.queue.handle());
            }
            eprintln!("idle timer armed for {ms} ms");
        }
    }

    pub async fn wait(monitor: &mut Option<Self>) -> io::Result<()> {
        let Some(this) = monitor else {
            return pending().await;
        };
        while !this.transition().await? {}
        Ok(())
    }

    /// Report both sides of an inhibited idle period. Locking needs only
    /// the leading edge, while dimming also needs to restore on activity.
    pub async fn transition(&mut self) -> io::Result<bool> {
        loop {
            let previous = self.state.fired;
            self.dispatch().await?;
            let state = &mut self.state;
            if state.notifier.is_none() {
                return Err(io::Error::other("idle notifier removed"));
            }
            let idle = state.armed && !state.seats.is_empty() && state.seats.iter().all(|s| s.idle);
            if idle != previous || idle != state.fired {
                state.fired = idle;
                return Ok(idle);
            }
        }
    }

    // The supervisor also handles SIGCHLD, readiness and recovery. Never
    // block it in a display roundtrip or hold a read guard across an await.
    async fn dispatch(&mut self) -> io::Result<()> {
        dispatch(&self.socket, &mut self.queue, &mut self.state).await
    }
}

pub(crate) async fn dispatch<S>(
    socket: &UnixStream,
    queue: &mut EventQueue<S>,
    state: &mut S,
) -> io::Result<()> {
    socket
        .async_io(Interest::WRITABLE, || queue.flush().map_err(wayland_io))
        .await?;
    socket
        .async_io(Interest::READABLE, || {
            if let Some(read) = queue.prepare_read() {
                // libwayland can report zero dispatched events even
                // when the socket would block. Check without consuming
                // data so Tokio can clear its cached readiness.
                use rustix::net::{RecvFlags, recv};
                let (n, _) = recv(socket, &mut [0; 1], RecvFlags::PEEK | RecvFlags::DONTWAIT)?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                read.read().map_err(wayland_io)?;
            }
            Ok(())
        })
        .await?;
    queue.dispatch_pending(state).map_err(io::Error::other)?;
    Ok(())
}

fn wayland_io(error: WaylandError) -> io::Error {
    match error {
        WaylandError::Io(e) => e,
        e => io::Error::other(e),
    }
}

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ignore Notifier);

impl Dispatch<wl_callback::WlCallback, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.loaded = true;
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use wl_registry::Event;
        match event {
            Event::Global {
                name, interface, ..
            } if interface == "ext_idle_notifier_v1" => {
                state.notifier = Some((name, registry.bind(name, 1, qh, ())));
            }
            Event::Global {
                name,
                interface,
                version,
            } if interface == "wl_seat" => {
                let mut seat = Seat {
                    name,
                    seat: registry.bind(name, version.min(5), qh, ()),
                    notification: None,
                    idle: false,
                };
                if state.armed
                    && let Some(ms) = state.ms
                    && let Some((_, notifier)) = &state.notifier
                {
                    seat.arm(notifier, ms, qh);
                }
                state.seats.push(seat);
            }
            Event::GlobalRemove { name } => {
                if state.notifier.as_ref().is_some_and(|(id, _)| *id == name) {
                    state.notifier = None;
                }
                if let Some(i) = state.seats.iter().position(|s| s.name == name) {
                    use wayland_client::Proxy;
                    let mut seat = state.seats.swap_remove(i);
                    seat.cancel();
                    if seat.seat.version() >= 5 {
                        seat.seat.release();
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<Notification, ()> for State {
    fn event(
        state: &mut Self,
        notification: &Notification,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // A queued event for a notification destroyed on lock is stale.
        if let Some(seat) = state
            .seats
            .iter_mut()
            .find(|s| s.notification.as_ref() == Some(notification))
        {
            seat.idle = matches!(event, ext_idle_notification_v1::Event::Idled);
            if !seat.idle {
                // Resumed and the next Idled can arrive in one dispatch.
                state.fired = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_is_positive_and_fits_a_signed_timer() {
        let parse = |s: &str| milliseconds(Some(&s.into()));
        assert_eq!(parse("1").unwrap(), 1000);
        assert_eq!(parse("2147483").unwrap(), 2_147_483_000);
        assert!(milliseconds(None).is_err());
        for invalid in ["0", "-1", "", "1.5", "2147484", "4294968", "invalid"] {
            assert!(parse(invalid).is_err());
        }
    }
}
