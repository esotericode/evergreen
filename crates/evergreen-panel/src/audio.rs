// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the login's default output through the Pulse service. All libpulse
//! objects and callbacks belong to one worker, separate from Iced's executor.
use iced::futures::{SinkExt, Stream};
use libpulse_binding::{
    callbacks::ListResult,
    context::{Context, FlagSet, State, subscribe::InterestMaskSet},
    error::Code,
    mainloop::{api::Mainloop as _, events::io, standard::Mainloop},
    operation::{Operation, State as OpState},
    time::MicroSeconds,
    volume::Volume,
};
use std::{
    cell::Cell,
    os::{fd::AsRawFd, unix::net::UnixStream},
    rc::Rc,
    thread,
    time::{Duration, Instant},
};
use tokio::sync::watch;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    Unavailable,
    NoOutput,
    Output {
        name: String,
        description: String,
        /// Per-channel Pulse volume units. Preserve balance and amplification.
        channels: Vec<u32>,
        muted: bool,
    },
}

impl Reading {
    pub fn percent(&self) -> Option<u32> {
        let Self::Output { channels, .. } = self else {
            return None;
        };
        let peak = u64::from(*channels.iter().max()?);
        let normal = u64::from(Volume::NORMAL.0);
        Some(((peak * 100 + normal / 2) / normal) as u32)
    }
}

fn output(name: &str, description: Option<&str>, channels: &[Volume], muted: bool) -> Reading {
    if name.is_empty() || name == "auto_null" || channels.is_empty() {
        return Reading::NoOutput;
    }
    Reading::Output {
        name: name.to_owned(),
        description: description
            .filter(|d| !d.is_empty())
            .unwrap_or(name)
            .to_owned(),
        channels: channels.iter().map(|v| v.0).collect(),
        muted,
    }
}

struct Connection {
    events: Mainloop,
    context: Context,
    stopped: Rc<Cell<bool>>,
}

impl Connection {
    // Wait indefinitely only between events. A stalled connection, subscribe
    // or read must eventually yield Unavailable and allow a fresh connection.
    fn dispatch(&mut self, limit: Option<Duration>) -> Option<()> {
        self.events
            .prepare(limit.map(|t| MicroSeconds(t.as_micros() as u64)))
            .ok()?;
        self.events.poll().ok()?;
        self.events.dispatch().ok()?;
        (!self.stopped.get() && self.context.get_state().is_good()).then_some(())
    }

    fn wait(&mut self, ready: impl Fn(&Context) -> bool) -> Option<()> {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !ready(&self.context) {
            self.dispatch(Some(deadline.checked_duration_since(Instant::now())?))?;
        }
        Some(())
    }

    fn finish<T: ?Sized>(&mut self, mut operation: Operation<T>) -> Option<()> {
        let done = self.wait(|_| operation.get_state() != OpState::Running);
        if operation.get_state() != OpState::Done {
            operation.cancel();
            return None;
        }
        done
    }

    fn read(&mut self) -> Option<Reading> {
        // Resolve the default and all of its fields in one server request.
        let result = Rc::new(Cell::new(None));
        let reply = result.clone();
        let op = self
            .context
            .introspect()
            .get_sink_info_by_name("@DEFAULT_SINK@", move |item| {
                if let ListResult::Item(sink) = item {
                    reply.set(Some(output(
                        sink.name.as_deref().unwrap_or_default(),
                        sink.description.as_deref(),
                        sink.volume.get(),
                        sink.mute,
                    )));
                }
            });
        self.finish(op)?;
        result.take().or_else(|| {
            // pa_context_errno returns a positive error number, whereas
            // PAErr::from(Code) negates it. Missing defaults during hotplug
            // do not mean the connection failed.
            (self.context.errno().0 == Code::NoEntity as i32).then_some(Reading::NoOutput)
        })
    }
}

fn listen(server: &str, stop: UnixStream, updates: watch::Sender<Reading>) -> Option<()> {
    let mut events = Mainloop::new()?;
    let stopped = Rc::new(Cell::new(false));
    let closed = stopped.clone();
    // Dropping the stream wakes even a completely idle mainloop.
    let _cancel = events.new_io_event(
        stop.as_raw_fd(),
        io::FlagSet::INPUT | io::FlagSet::HANGUP,
        Box::new(move |_, _, _| closed.set(true)),
    )?;
    let mut context = Context::new(&events, "Evergreen output monitor")?;
    context
        .connect(Some(server), FlagSet::NOAUTOSPAWN, None)
        .ok()?;
    let mut conn = Connection {
        events,
        context,
        stopped,
    };
    conn.wait(|ctx| ctx.get_state() == State::Ready)?;

    let dirty = Rc::new(Cell::new(true));
    let changed = dirty.clone();
    conn.context
        .set_subscribe_callback(Some(Box::new(move |_, _, _| changed.set(true))));
    let accepted = Rc::new(Cell::new(false));
    let ack = accepted.clone();
    let op = conn
        .context
        .subscribe(InterestMaskSet::SERVER | InterestMaskSet::SINK, move |ok| {
            ack.set(ok)
        });
    conn.finish(op)?;
    if !accepted.get() {
        return None;
    }
    loop {
        while !dirty.replace(false) {
            conn.dispatch(None)?;
        }
        let mut current = conn.read()?;
        if current == Reading::NoOutput {
            // Removing a device can leave a short gap before the server
            // selects a fallback. Confirm once before reporting no device.
            let until = Instant::now() + Duration::from_millis(120);
            while !dirty.get()
                && let Some(left) = until.checked_duration_since(Instant::now())
            {
                conn.dispatch(Some(left))?;
            }
            if dirty.get() {
                continue;
            }
            current = conn.read()?;
        }
        // If another event arrived during the request, retry before publishing
        // a snapshot that might describe a previous default.
        if !dirty.get() {
            updates.send_if_modified(|last| {
                if *last == current {
                    return false;
                }
                *last = current;
                true
            });
        }
    }
}

fn connect(server: String) -> Option<(UnixStream, watch::Receiver<Reading>)> {
    let (guard, stop) = UnixStream::pair().ok()?;
    let (updates, rx) = watch::channel(Reading::Unavailable);
    thread::Builder::new()
        .name("evergreen-audio".into())
        .spawn(move || {
            listen(&server, stop, updates);
        })
        .ok()?;
    Some((guard, rx))
}

/// Start only in a supervised trial. Never fall back to a discovered server.
pub fn observe() -> impl Stream<Item = Reading> {
    iced::stream::channel(1, async |mut output| {
        let uid = rustix::process::getuid().as_raw();
        let server = format!("unix:/run/user/{uid}/pulse/native");
        if std::env::var("PULSE_SERVER").as_deref() != Ok(server.as_str()) {
            let _ = output.send(Reading::Unavailable).await;
            return;
        }
        // Failed connections retry after 1, 2, 4 and then 5 seconds.
        let mut retry = 1;
        let mut offline = false;
        loop {
            if let Some((_guard, mut rx)) = connect(server.clone()) {
                while rx.changed().await.is_ok() {
                    let current = rx.borrow_and_update().clone();
                    if output.send(current).await.is_err() {
                        return;
                    }
                    retry = 1;
                    offline = false;
                }
            }
            if !offline && output.send(Reading::Unavailable).await.is_err() {
                return;
            }
            offline = true;
            tokio::time::sleep(Duration::from_secs(retry)).await;
            retry = (retry * 2).min(5);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dummy_and_empty_sinks_are_not_playback_devices() {
        for name in ["", "auto_null"] {
            assert_eq!(
                output(name, None, &[Volume::NORMAL], false),
                Reading::NoOutput
            );
        }
        assert_eq!(output("empty", None, &[], false), Reading::NoOutput);
        assert_eq!(Reading::NoOutput.percent(), None);
        assert_eq!(Reading::Unavailable.percent(), None);
        assert_ne!(Reading::NoOutput, Reading::Unavailable);
    }

    #[test]
    fn muted_output_keeps_its_balance_and_boosted_level() {
        let reading = output(
            "hdmi",
            Some("Monitor"),
            &[Volume(32_768), Volume(81_920)],
            true,
        );
        assert_eq!(reading.percent(), Some(125));
        assert_eq!(
            reading,
            Reading::Output {
                name: "hdmi".into(),
                description: "Monitor".into(),
                channels: vec![32_768, 81_920],
                muted: true,
            }
        );
    }

    #[test]
    fn a_zero_level_is_distinct_from_mute() {
        let zero = output("Desk", None, &[Volume(0)], false);
        assert_eq!(zero.percent(), Some(0));
        assert_ne!(zero, output("Desk", None, &[Volume(0)], true));
        assert_eq!(zero, output("Desk", Some("Desk"), &[Volume(0)], false));
        assert_eq!(
            output("Desk", None, &[Volume(27_525)], false).percent(),
            Some(42)
        );
    }

    #[tokio::test]
    async fn dropping_the_monitor_wakes_a_stalled_connection() {
        let home = tempfile::tempdir_in("/tmp").unwrap();
        let path = home.path().join("native");
        let server = tokio::net::UnixListener::bind(&path).unwrap();
        let (guard, mut updates) = connect(format!("unix:{}", path.display())).unwrap();
        let (peer, _) = tokio::time::timeout(Duration::from_secs(3), server.accept())
            .await
            .unwrap()
            .unwrap();
        drop(guard);
        // The worker must go away before its two-second handshake timeout.
        let closed = tokio::time::timeout(Duration::from_secs(1), updates.changed()).await;
        assert!(matches!(closed, Ok(Err(_))));
        drop(peer);
    }
}
