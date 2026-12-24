// SPDX-License-Identifier: GPL-3.0-or-later
//! Monitor and adjust the login's default output through the Pulse service, and
//! mute its default microphone. All libpulse
//! objects and callbacks belong to one worker, separate from Iced's executor.
use iced::futures::{SinkExt, Stream};
use libpulse_binding::{
    callbacks::ListResult,
    context::{Context, FlagSet, State, subscribe::InterestMaskSet},
    error::Code,
    mainloop::{api::Mainloop as _, events::io, standard::Mainloop},
    operation::{Operation, State as OpState},
    time::MicroSeconds,
    volume::{ChannelVolumes, Volume},
};
use std::{
    cell::Cell,
    collections::VecDeque,
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    rc::Rc,
    sync::{Arc, Mutex, Weak},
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

// A handle is valid for one continuous selection on one live connection.
// Never replay an edit against a reconnected or reselected device.
#[derive(Clone, Debug)]
pub struct Target {
    port: Weak<Port>,
    generation: Arc<()>,
}

impl PartialEq for Target {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.generation, &other.generation)
    }
}
impl Eq for Target {}

/// Without a target there is no microphone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Microphone {
    pub target: Option<Target>,
    pub muted: bool,
    pub failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub reading: Reading,
    pub target: Option<Target>,
    pub microphone: Microphone,
    pub failed: bool,
}

impl Snapshot {
    fn offline() -> Self {
        Self {
            reading: Reading::Unavailable,
            target: None,
            microphone: Microphone::default(),
            failed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Level(u8),
    Step(i8),
    Mute(bool),
    /// A volume key acts on the state at the time of the edit. The panel's
    /// copy can be one press behind.
    Raise(i8),
    Toggle,
}

/// The new level and mute state, if they change.
fn plan(percent: u32, muted: bool, edit: Edit) -> (Option<u8>, Option<bool>) {
    let step = |by: i8| {
        let goal = (i64::from(percent) + i64::from(by)).clamp(0, 100) as u8;
        // Another program can amplify beyond 100%. Never answer Up with less.
        (by < 0 || u32::from(goal) > percent).then_some(goal)
    };
    match edit {
        Edit::Level(value) => (Some(value), None),
        Edit::Step(by) => (step(by), None),
        Edit::Mute(muted) => (None, Some(muted)),
        Edit::Raise(by) => (step(by), muted.then_some(false)),
        Edit::Toggle => (None, Some(!muted)),
    }
}

#[derive(Debug)]
struct Port {
    wake: UnixStream,
    queue: Mutex<VecDeque<(Target, Edit)>>,
}

impl Target {
    pub fn request(&self, edit: Edit) -> bool {
        let Some(port) = self.port.upgrade() else {
            return false;
        };
        let Ok(mut queue) = port.queue.lock() else {
            return false;
        };
        // Keep only the latest point from a drag. Preserve ordering with mute.
        if matches!(edit, Edit::Level(_))
            && let Some((target, last @ Edit::Level(_))) = queue.back_mut()
            && target == self
        {
            *last = edit;
            return true;
        }
        if queue.len() >= 16 {
            return false;
        }
        if queue.is_empty() && (&port.wake).write(&[1]).ok() != Some(1) {
            return false;
        }
        queue.push_back((self.clone(), edit));
        true
    }
}

fn scaled(channels: &[u32], level: u8) -> ChannelVolumes {
    let mut volumes = ChannelVolumes::default();
    volumes.set_len(channels.len() as u8);
    let goal = Volume((u32::from(level.min(100)) * Volume::NORMAL.0 + 50) / 100);
    for (volume, raw) in volumes.get_mut().iter_mut().zip(channels) {
        *volume = Volume(*raw);
    }
    if volumes.max().is_muted() {
        volumes.set(volumes.len(), goal);
    } else {
        volumes.scale(goal);
    }
    volumes
}

type Reply = Option<Box<dyn FnMut(bool) + 'static>>;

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

    fn apply(&mut self, index: u32, current: &Reading, edit: Edit) -> Option<bool> {
        let Reading::Output {
            channels, muted, ..
        } = current
        else {
            return Some(false);
        };
        // The default was refreshed just before this call. Use its exact index,
        // never @DEFAULT_SINK@, even if policy changes during the round trip.
        let mut api = self.context.introspect();
        let (level, mute) = plan(current.percent()?, *muted, edit);
        // Reach the new level before any sound comes back.
        if let Some(level) = level {
            let volumes = scaled(channels, level);
            if !self.confirm(|done| api.set_sink_volume_by_index(index, &volumes, done))? {
                return Some(false);
            }
        }
        if let Some(mute) = mute {
            return self.confirm(|done| api.set_sink_mute_by_index(index, mute, done));
        }
        Some(true)
    }

    /// The index and the mute state of the default input. The monitor of an
    /// output is the default when there is no real one.
    fn microphone(&mut self) -> Option<Option<(u32, bool)>> {
        let result = Rc::new(Cell::new(None));
        let reply = result.clone();
        let op =
            self.context
                .introspect()
                .get_source_info_by_name("@DEFAULT_SOURCE@", move |item| {
                    if let ListResult::Item(source) = item
                        && source.monitor_of_sink.is_none()
                        && source.name.as_deref() != Some("auto_null.monitor")
                    {
                        reply.set(Some((source.index, source.mute)));
                    }
                });
        self.finish(op)?;
        Some(result.take())
    }

    fn confirm(&mut self, start: impl FnOnce(Reply) -> Operation<dyn FnMut(bool)>) -> Option<bool> {
        let ok = Rc::new(Cell::new(false));
        let reply = ok.clone();
        let operation = start(Some(Box::new(move |value| reply.set(value))));
        self.finish(operation)?;
        Some(ok.get())
    }

    fn read(&mut self) -> Option<(u32, Reading)> {
        // Resolve the default and all of its fields in one server request.
        let result = Rc::new(Cell::new(None));
        let reply = result.clone();
        let op = self
            .context
            .introspect()
            .get_sink_info_by_name("@DEFAULT_SINK@", move |item| {
                if let ListResult::Item(sink) = item {
                    reply.set(Some((
                        sink.index,
                        output(
                            sink.name.as_deref().unwrap_or_default(),
                            sink.description.as_deref(),
                            sink.volume.get(),
                            sink.mute,
                        ),
                    )));
                }
            });
        self.finish(op)?;
        result.take().or_else(|| {
            // pa_context_errno returns a positive error number, whereas
            // PAErr::from(Code) negates it. Missing defaults during hotplug
            // do not mean the connection failed.
            (self.context.errno().0 == Code::NoEntity as i32)
                .then_some((u32::MAX, Reading::NoOutput))
        })
    }
}

fn listen(
    server: &str,
    stop: &UnixStream,
    updates: &watch::Sender<Snapshot>,
    port: &Weak<Port>,
) -> Option<()> {
    let mut events = Mainloop::new()?;
    let stopped = Rc::new(Cell::new(false));
    let closed = stopped.clone();
    // Dropping the stream wakes even a completely idle mainloop.
    let pending = Rc::new(Cell::new(true));
    let notified = pending.clone();
    let mut input = stop.try_clone().ok()?;
    let _cancel = events.new_io_event(
        input.as_raw_fd(),
        io::FlagSet::INPUT | io::FlagSet::HANGUP,
        Box::new(move |_, _, _| match input.read(&mut [0; 64]) {
            Ok(0) => closed.set(true),
            Ok(_) => notified.set(true),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => (),
            Err(_) => closed.set(true),
        }),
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
    let attached = Rc::new(Cell::new(false));
    let added = attached.clone();
    conn.context
        .set_subscribe_callback(Some(Box::new(move |_, op, _| {
            if op == Some(libpulse_binding::context::subscribe::Operation::New) {
                added.set(true);
            }
            changed.set(true);
        })));
    let accepted = Rc::new(Cell::new(false));
    let ack = accepted.clone();
    let op = conn.context.subscribe(
        InterestMaskSet::SERVER | InterestMaskSet::SINK | InterestMaskSet::SOURCE,
        move |ok| ack.set(ok),
    );
    conn.finish(op)?;
    if !accepted.get() {
        return None;
    }
    let mut selected = None;
    let mut target = None;
    let mut input = None;
    let mut microphone = Microphone::default();
    let mut failed = false;
    let select = || Target {
        port: port.clone(),
        generation: Arc::new(()),
    };
    loop {
        while !dirty.get() && !pending.get() {
            conn.dispatch(None)?;
        }
        dirty.set(false);
        let source = conn.microphone()?;
        let mut sample = conn.read()?;
        if sample.1 == Reading::NoOutput {
            // Allow policy to pick the fallback. On PipeWire a long-lived
            // connection can keep reporting NoEntity after a replacement
            // appears. Reconnect once on this transition, never in a loop
            // for a machine with no devices.
            let until = Instant::now() + Duration::from_millis(120);
            while !dirty.get()
                && let Some(left) = until.checked_duration_since(Instant::now())
            {
                conn.dispatch(Some(left))?;
            }
            if dirty.get() {
                continue;
            }
            sample = conn.read()?;
            if sample.0 == u32::MAX && (selected.is_some() || attached.get()) {
                return Some(());
            }
        }
        if dirty.get() {
            continue;
        }
        attached.set(false);
        let (index, reading) = sample;
        let identity = match &reading {
            Reading::Output { name, .. } => Some((index, name.clone())),
            _ => None,
        };
        if identity != selected {
            selected = identity;
            target = selected.as_ref().map(|_| select());
            failed = false;
        }
        let index_of = |source: (u32, bool)| source.0;
        if source.map(index_of) != input {
            input = source.map(index_of);
            microphone.target = input.map(|_| select());
            microphone.failed = false;
        }
        microphone.muted = source.is_some_and(|(_, muted)| muted);
        if pending.get() {
            let request = {
                let port = port.upgrade()?;
                let mut queue = port.queue.lock().ok()?;
                let request = queue.pop_front();
                pending.set(!queue.is_empty());
                request
            };
            if let Some((expected, edit)) = request {
                if target.as_ref() == Some(&expected) {
                    failed = !conn.apply(index, &reading, edit)?;
                    dirty.set(true);
                    continue;
                }
                if microphone.target.as_ref() == Some(&expected)
                    && let Some((index, muted)) = source
                {
                    let mut api = conn.context.introspect();
                    microphone.failed =
                        !conn.confirm(|done| api.set_source_mute_by_index(index, !muted, done))?;
                    dirty.set(true);
                    continue;
                }
            }
        }
        let snapshot = Snapshot {
            reading,
            target: target.clone(),
            microphone: microphone.clone(),
            failed,
        };
        updates.send_if_modified(|last| {
            if *last == snapshot {
                return false;
            }
            *last = snapshot;
            true
        });
    }
}

fn connect(server: String) -> Option<(Arc<Port>, watch::Receiver<Snapshot>)> {
    let (wake, stop) = UnixStream::pair().ok()?;
    wake.set_nonblocking(true).ok()?;
    stop.set_nonblocking(true).ok()?;
    let guard = Arc::new(Port {
        wake,
        queue: Mutex::default(),
    });
    let weak = Arc::downgrade(&guard);
    let (updates, rx) = watch::channel(Snapshot::offline());
    thread::Builder::new()
        .name("evergreen-audio".into())
        .spawn(move || {
            while listen(&server, &stop, &updates, &weak).is_some() {
                // Invalidate all controls before subscribing again.
                updates.send_replace(Snapshot {
                    reading: Reading::NoOutput,
                    target: None,
                    microphone: Microphone::default(),
                    failed: false,
                });
            }
        })
        .ok()?;
    Some((guard, rx))
}

/// Start only in a supervised trial. Never fall back to a discovered server.
pub fn observe() -> impl Stream<Item = Snapshot> {
    iced::stream::channel(1, async |mut output| {
        let uid = rustix::process::getuid().as_raw();
        let server = format!("unix:/run/user/{uid}/pulse/native");
        if std::env::var("PULSE_SERVER").as_deref() != Ok(server.as_str()) {
            let _ = output.send(Snapshot::offline()).await;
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
            if !offline && output.send(Snapshot::offline()).await.is_err() {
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

    #[test]
    fn volume_scaling_keeps_balance_and_caps_the_user_range() {
        let stereo = [Volume::NORMAL.0, Volume::NORMAL.0 / 2];
        assert_eq!(scaled(&stereo, 50).get(), &[Volume(32768), Volume(16384)]);
        assert_eq!(scaled(&[0, 0], 50).get(), &[Volume(32768); 2]);
        assert_eq!(scaled(&stereo, 0).get(), &[Volume(0); 2]);
        assert_eq!(scaled(&stereo, 120).max(), Volume::NORMAL);
    }

    #[test]
    fn volume_keys_plan_from_the_current_state() {
        for (percent, muted, edit, expected) in [
            (42, false, Edit::Raise(5), (Some(47), None)),
            (98, false, Edit::Raise(5), (Some(100), None)),
            (100, false, Edit::Raise(5), (None, None)),
            // Up asks to hear something. Down must not make a sound.
            (42, true, Edit::Raise(5), (Some(47), Some(false))),
            (100, true, Edit::Raise(5), (None, Some(false))),
            (42, true, Edit::Step(-5), (Some(37), None)),
            (3, false, Edit::Step(-5), (Some(0), None)),
            // An amplified output never gets quieter on Up.
            (125, false, Edit::Raise(5), (None, None)),
            (125, false, Edit::Step(1), (None, None)),
            (125, false, Edit::Step(-5), (Some(100), None)),
            (42, false, Edit::Toggle, (None, Some(true))),
            (42, true, Edit::Toggle, (None, Some(false))),
            (42, true, Edit::Level(60), (Some(60), None)),
        ] {
            assert_eq!(plan(percent, muted, edit), expected, "{percent} {edit:?}");
        }
    }

    #[test]
    fn queued_drags_coalesce_only_within_the_same_selection() {
        let (wake, _peer) = UnixStream::pair().unwrap();
        let port = Arc::new(Port {
            wake,
            queue: Mutex::default(),
        });
        let select = || Target {
            port: Arc::downgrade(&port),
            generation: Arc::new(()),
        };
        let first = select();
        let second = select();
        assert_ne!(first, second);
        for n in 0..=100 {
            assert!(first.request(Edit::Level(n)));
        }
        assert!(second.request(Edit::Level(23)));
        assert!(second.request(Edit::Mute(true)));
        assert!(second.request(Edit::Level(34)));
        let commands = port.queue.lock().unwrap().drain(..).collect::<Vec<_>>();
        assert_eq!(
            commands,
            [
                (first.clone(), Edit::Level(100)),
                (second.clone(), Edit::Level(23)),
                (second.clone(), Edit::Mute(true)),
                (second, Edit::Level(34)),
            ]
        );
        drop(port);
        assert!(!first.request(Edit::Mute(false)));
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
