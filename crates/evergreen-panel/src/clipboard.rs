// SPDX-License-Identifier: GPL-3.0-or-later
//! On Wayland, copied text stays with its application and is gone once that
//! closes. This keeps the last thing copied, in memory only, and offers it
//! again after its application closed. It also offers screenshots.
//!
//! Taking over has a price: River then refuses copies that were asked for
//! earlier, without telling their application. So this never steps in while
//! another application still has something to offer.
use calloop::{EventLoop, channel};
use calloop_wayland_source::WaylandSource;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    error::Error,
    fs::File,
    io::{self, PipeReader, Read, Write},
    os::fd::AsFd,
    sync::Arc,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop, event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self as device, ExtDataControlDeviceV1 as Device},
    ext_data_control_manager_v1::ExtDataControlManagerV1 as Manager,
    ext_data_control_offer_v1::{self as offer, ExtDataControlOfferV1 as Offer},
    ext_data_control_source_v1::{self as source, ExtDataControlSourceV1 as Source},
};

/// What people paste. Reading every format of an office document is slow.
const KINDS: [&str; 10] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "utf8_string",
    "string",
    "text",
    "text/html",
    "text/uri-list",
    "image/png",
    "application/x-kde-cutselection",
    "x-special/gnome-copied-files",
];
/// Tells our own offers from those of applications. Without a slash, because
/// Dolphin takes the first name with one as the format of the file to make.
const OURS: &str = "EVERGREEN_KEPT";
const LARGEST: usize = 32 << 20;
/// An application that copies twice leaves the clipboard empty in between.
const SETTLE: Duration = Duration::from_millis(300);
/// A closing application takes its windows down first. Without a closed
/// window, somebody emptied the clipboard on purpose.
const CLOSING: Duration = Duration::from_secs(10);
/// The windows of a crashed application can also go last.
const LATE: Duration = Duration::from_secs(2);
/// How long an application may stay silent while it hands over the contents.
const PATIENCE: Duration = Duration::from_secs(5);

type Contents = Vec<(String, Arc<[u8]>)>;

enum Change {
    Picture(Arc<[u8]>),
    WindowClosed,
    Read(u64, Contents),
}

#[derive(Clone, Default)]
pub struct Clipboard(Option<channel::Sender<Change>>);

impl Clipboard {
    pub fn start() -> Self {
        let (changes, received) = channel::channel();
        let sender = changes.clone();
        let started = std::thread::Builder::new()
            .name("clipboard".into())
            .spawn(move || {
                if let Err(error) = run(sender, received) {
                    eprintln!("evergreen-panel: clipboard unavailable: {error}");
                }
            });
        if let Err(error) = started {
            eprintln!("evergreen-panel: starting clipboard: {error}");
        }
        Self(Some(changes))
    }

    pub fn offer(&self, png: Arc<[u8]>) {
        if !self.send(Change::Picture(png)) {
            eprintln!("evergreen-panel: screenshot not copied");
        }
    }

    pub fn window_closed(&self) {
        self.send(Change::WindowClosed);
    }

    fn send(&self, change: Change) -> bool {
        self.0.as_ref().is_some_and(|to| to.send(change).is_ok())
    }
}

/// Decides what to keep and when to offer it.
#[derive(Default)]
struct Keeper {
    /// Counts the copies, because reading one can outlast it.
    copy: u64,
    kept: Contents,
    /// Since when nobody offers anything.
    empty: Option<Instant>,
    closed: Option<Instant>,
}

impl Keeper {
    /// An application copied something. Returns what to read of it.
    fn copied(&mut self, kinds: &[String]) -> Vec<String> {
        self.copy += 1;
        self.kept.clear();
        self.empty = None;
        let mut wanted: Vec<String> = Vec::new();
        for kind in kinds {
            if KINDS.iter().any(|known| known.eq_ignore_ascii_case(kind)) && !wanted.contains(kind)
            {
                wanted.push(kind.clone());
            }
        }
        wanted
    }

    fn read(&mut self, copy: u64, contents: Contents) {
        if copy == self.copy {
            self.kept = contents;
        }
    }

    fn emptied(&mut self, now: Instant) {
        self.empty.get_or_insert(now);
    }

    /// When to call `due` again if nothing else happens.
    fn wait(&self, now: Instant) -> Option<Duration> {
        let since = self.empty?;
        let next = if now < since + SETTLE { SETTLE } else { LATE };
        Some((since + next).saturating_duration_since(now))
    }

    /// Whether the application is gone and its copy should be offered now.
    fn due(&mut self, now: Instant) -> bool {
        let Some(since) = self.empty.filter(|&since| now >= since + SETTLE) else {
            return false;
        };
        let quit = self
            .closed
            .is_some_and(|closed| closed + CLOSING >= since && closed <= since + LATE);
        if quit && !self.kept.is_empty() {
            return true;
        }
        if now >= since + LATE {
            // Emptied on purpose, so do not hold on to it either.
            self.kept.clear();
            self.empty = None;
        }
        false
    }
}

struct State {
    keeper: Keeper,
    changes: channel::Sender<Change>,
    conn: Connection,
    manager: Manager,
    device: Device,
    /// The formats of the offer that is being announced.
    announced: Vec<String>,
    /// Set while the clipboard is ours.
    source: Option<Source>,
    finished: bool,
}

impl State {
    fn take_over(&mut self, qh: &QueueHandle<Self>) {
        let source = self.manager.create_data_source(qh, ());
        source.offer(OURS.into());
        for (kind, _) in &self.keeper.kept {
            source.offer(kind.clone());
        }
        self.device.set_selection(Some(&source));
        if let Some(last) = self.source.replace(source) {
            last.destroy();
        }
        self.keeper.empty = None;
    }

    fn read(&mut self, offer: &Offer) {
        let kinds = std::mem::take(&mut self.announced);
        if kinds.iter().any(|kind| kind == OURS) {
            return;
        }
        let wanted = self.keeper.copied(&kinds);
        if wanted.is_empty() {
            return;
        }
        let mut pipes = Vec::new();
        for kind in wanted {
            let Ok((reader, writer)) = io::pipe() else {
                return;
            };
            offer.receive(kind.clone(), writer.as_fd());
            pipes.push((kind, reader, writer));
        }
        // Our writing ends have to be gone before the reading ones can end.
        if self.conn.flush().is_err() {
            return;
        }
        let pipes: Vec<_> = pipes.into_iter().map(|(kind, r, _)| (kind, r)).collect();
        let (copy, changes) = (self.keeper.copy, self.changes.clone());
        // The application decides how fast this goes.
        std::thread::spawn(move || {
            if let Some(contents) = receive(pipes, LARGEST) {
                let _ = changes.send(Change::Read(copy, contents));
            }
        });
    }
}

/// All of it or nothing. In the order of the requests, because some
/// applications answer one after the other.
fn receive(pipes: Vec<(String, PipeReader)>, mut room: usize) -> Option<Contents> {
    let patience = Timespec::try_from(PATIENCE).ok()?;
    let mut contents = Contents::new();
    let mut chunk = vec![0; 64 << 10];
    for (kind, mut pipe) in pipes {
        let mut data = Vec::new();
        loop {
            let mut ready = [PollFd::new(&pipe, PollFlags::IN)];
            match poll(&mut ready, Some(&patience)) {
                Ok(0) => return None,
                Err(rustix::io::Errno::INTR) => continue,
                Err(_) => return None,
                Ok(_) => (),
            }
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(size) if size > room => return None,
                Ok(size) => {
                    room -= size;
                    data.extend_from_slice(&chunk[..size]);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => (),
                Err(_) => return None,
            }
        }
        if !data.is_empty() {
            contents.push((kind, data.into()));
        }
    }
    Some(contents)
}

impl Dispatch<Source, ()> for State {
    fn event(
        state: &mut Self,
        source: &Source,
        event: source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            source::Event::Send { mime_type, fd } => {
                let kept = &state.keeper.kept;
                let Some((_, data)) = kept.iter().find(|(kind, _)| *kind == mime_type) else {
                    return;
                };
                let data = data.clone();
                // The reader decides how fast this goes, and may give up.
                std::thread::spawn(move || {
                    let _ = File::from(fd).write_all(&data);
                });
            }
            source::Event::Cancelled => {
                source.destroy();
                if state.source.as_ref() == Some(source) {
                    // Somebody else copied, or emptied the clipboard.
                    state.source = None;
                    state.keeper.kept.clear();
                }
            }
            _ => (),
        }
    }
}

impl Dispatch<Device, ()> for State {
    fn event(
        state: &mut Self,
        _: &Device,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            device::Event::DataOffer { .. } => state.announced.clear(),
            device::Event::Selection { id: Some(offer) } => {
                state.read(&offer);
                offer.destroy();
            }
            device::Event::Selection { id: None } => state.keeper.emptied(Instant::now()),
            // Marking text is not copying it.
            device::Event::PrimarySelection { id: Some(offer) } => offer.destroy(),
            device::Event::Finished => state.finished = true,
            _ => (),
        }
    }

    event_created_child!(State, Device, [
        device::EVT_DATA_OFFER_OPCODE => (Offer, ()),
    ]);
}

impl Dispatch<Offer, ()> for State {
    fn event(
        state: &mut Self,
        _: &Offer,
        event: offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = event {
            state.announced.push(mime_type);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: Manager);

fn run(
    changes: channel::Sender<Change>,
    received: channel::Channel<Change>,
) -> Result<(), Box<dyn Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<State>(&conn)?;
    let qh = queue.handle();
    let manager: Manager = globals.bind(&qh, 1..=1, ())?;
    let seat: WlSeat = globals.bind(&qh, 1..=1, ())?;
    let device = manager.get_data_device(&seat, &qh, ());
    let mut state = State {
        keeper: Keeper::default(),
        changes,
        conn: conn.clone(),
        manager,
        device,
        announced: Vec::new(),
        source: None,
        finished: false,
    };
    let mut events = EventLoop::<State>::try_new()?;
    WaylandSource::new(conn, queue).insert(events.handle())?;
    let queue = qh.clone();
    events
        .handle()
        .insert_source(received, move |event, _, state| match event {
            channel::Event::Msg(Change::Picture(png)) => {
                state.keeper.copied(&[]);
                state.keeper.kept = vec![("image/png".into(), png)];
                state.take_over(&queue);
            }
            channel::Event::Msg(Change::WindowClosed) => {
                state.keeper.closed = Some(Instant::now());
            }
            channel::Event::Msg(Change::Read(copy, contents)) => state.keeper.read(copy, contents),
            channel::Event::Closed => (),
        })?;
    while !state.finished {
        let wait = state.keeper.wait(Instant::now());
        events.dispatch(wait, &mut state)?;
        if state.keeper.due(Instant::now()) {
            state.take_over(&qh);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "text/plain;charset=utf-8";

    fn kinds(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn holding(text: &str) -> Keeper {
        let mut keeper = Keeper::default();
        assert_eq!(keeper.copied(&kinds(&[TEXT])), [TEXT]);
        keeper.read(keeper.copy, vec![(TEXT.into(), text.as_bytes().into())]);
        keeper
    }

    #[test]
    fn a_closed_application_leaves_its_copy_behind() {
        let start = Instant::now();
        let mut keeper = holding("draft");
        keeper.closed = Some(start);
        assert!(!keeper.due(start + CLOSING), "it still offers the text");
        assert_eq!(keeper.wait(start), None);
        let quit = start + Duration::from_secs(4);
        keeper.emptied(quit);
        assert!(!keeper.due(quit));
        assert_eq!(keeper.wait(quit), Some(SETTLE));
        assert!(keeper.due(quit + SETTLE));
    }

    #[test]
    fn the_window_may_also_go_last() {
        let start = Instant::now();
        let mut keeper = holding("draft");
        keeper.emptied(start);
        assert!(!keeper.due(start + SETTLE));
        assert_eq!(keeper.wait(start + SETTLE), Some(LATE - SETTLE));
        keeper.closed = Some(start + SETTLE * 2);
        assert!(keeper.due(start + SETTLE * 2));
    }

    // Chrome empties the clipboard before each new copy. Stepping in there
    // would make River refuse the new one.
    #[test]
    fn copying_twice_leaves_no_gap_to_step_into() {
        let start = Instant::now();
        let mut keeper = holding("first");
        keeper.closed = Some(start);
        keeper.emptied(start);
        assert!(!keeper.due(start + SETTLE / 2));
        keeper.copied(&kinds(&[TEXT]));
        assert!(!keeper.due(start + SETTLE * 2));
        assert_eq!(keeper.wait(start), None);
    }

    #[test]
    fn emptied_on_purpose_stays_empty() {
        let start = Instant::now();
        let mut keeper = holding("token");
        keeper.closed = Some(start);
        let cleared = start + CLOSING + SETTLE;
        keeper.emptied(cleared);
        assert!(!keeper.due(cleared + SETTLE), "that window closed long ago");
        assert!(!keeper.due(cleared + LATE));
        assert!(keeper.kept.is_empty(), "still in memory");
        assert_eq!(keeper.wait(cleared + LATE), None);
        keeper.closed = Some(cleared + CLOSING);
        assert!(
            !keeper.due(cleared + CLOSING),
            "another window closed later"
        );
    }

    #[test]
    fn late_answers_are_not_kept() {
        let start = Instant::now();
        let mut keeper = holding("before");
        let old = keeper.copy;
        assert_eq!(keeper.copied(&kinds(&[TEXT])), [TEXT]);
        keeper.read(old, vec![(TEXT.into(), b"before"[..].into())]);
        keeper.closed = Some(start);
        keeper.emptied(start);
        assert!(!keeper.due(start + SETTLE));
    }

    // Copied from a password manager to paste into a browser.
    #[test]
    fn passwords_are_kept_like_any_text() {
        let start = Instant::now();
        let mut keeper = Keeper::default();
        let offered = kinds(&[TEXT, "x-kde-passwordManagerHint"]);
        assert_eq!(keeper.copied(&offered), [TEXT]);
        keeper.read(keeper.copy, vec![(TEXT.into(), b"secret"[..].into())]);
        keeper.closed = Some(start);
        keeper.emptied(start);
        assert!(keeper.due(start + SETTLE));
    }

    #[test]
    fn reads_only_what_people_paste() {
        let mut keeper = Keeper::default();
        let offered = kinds(&[
            "text/html",
            "TARGETS",
            "UTF8_STRING",
            TEXT,
            TEXT,
            "image/tiff",
        ]);
        assert_eq!(keeper.copied(&offered), ["text/html", "UTF8_STRING", TEXT]);
    }

    #[test]
    fn receives_everything_or_nothing() {
        let pipes = || {
            let (a, mut first) = io::pipe().unwrap();
            let (b, mut second) = io::pipe().unwrap();
            first.write_all(b"one").unwrap();
            second.write_all(b"three").unwrap();
            vec![("a".to_owned(), a), ("b".to_owned(), b)]
        };
        let all = receive(pipes(), 8).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!((&*all[0].1, &*all[1].1), (&b"one"[..], &b"three"[..]));
        assert!(receive(pipes(), 7).is_none());
    }
}
