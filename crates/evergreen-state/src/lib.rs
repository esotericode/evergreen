// SPDX-License-Identifier: GPL-3.0-or-later
//! Private window-state protocol. No named listener and no application entry point.
use rustix::{
    io::{FdFlags, fcntl_setfd},
    net::{
        RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
        SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
    },
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    io::{self, IoSlice, IoSliceMut},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::Arc,
    time::Duration,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub mod authentication;
pub mod feedback;
pub mod layout;

/// The panel and launcher share stderr. Format each short record before
/// writing so concurrent processes cannot splice fields into one another.
pub fn trace_line(message: std::fmt::Arguments<'_>) {
    use std::io::Write;
    let _ = io::stderr().write_all(format!("{message}\n").as_bytes());
}

/// Answer `--help` and `--version`, and end. Call it first in each program:
/// another taskbar or window manager would get in the way of the one in use.
pub fn explain(about: &str) {
    let first = std::env::args_os().nth(1);
    if first.is_some_and(|arg| arg == "--help" || arg == "--version") {
        println!("Evergreen {}\n{about}", env!("CARGO_PKG_VERSION"));
        std::process::exit(0);
    }
}

const HEADER: &[u8; 8] = b"EVGW\0\0\0\x13";
const MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_WINDOWS: usize = 1024;

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid window state message")
}

/// Called before starting the event loop or spawning any descendants.
pub fn inherited() -> io::Result<OwnedFd> {
    let input = io::stdin();
    fcntl_setfd(&input, FdFlags::CLOEXEC)?;
    input.as_fd().try_clone_to_owned()
}

/// What the supervisor sends a running manager.
pub enum Control {
    Panel(UnixStream),
    /// Close every window, then report the exit for this action.
    Close(SessionAction),
}

const PANEL: u8 = b'P';

/// Only the supervisor holds the other end of a manager's control socket.
pub fn ask_to_close(control: impl AsFd, action: SessionAction) -> io::Result<()> {
    rustix::net::send(control, &[action as u8], SendFlags::DONTWAIT)?;
    Ok(())
}

/// Pass an unnamed stream before the receiver starts its normal protocol.
pub fn attach(control: impl AsFd, peer: &UnixStream) -> io::Result<()> {
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut buf = SendAncillaryBuffer::new(&mut space);
    let fds = [peer.as_fd()];
    if !buf.push(SendAncillaryMessage::ScmRights(&fds)) {
        return Err(invalid());
    }
    sendmsg(
        control,
        &[IoSlice::new(&[PANEL])],
        &mut buf,
        SendFlags::DONTWAIT,
    )?;
    Ok(())
}

pub fn receive(control: impl AsFd) -> io::Result<UnixStream> {
    match receive_control(control)? {
        Control::Panel(peer) => Ok(peer),
        Control::Close(_) => Err(invalid()),
    }
}

pub fn receive_control(control: impl AsFd) -> io::Result<Control> {
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut buf = RecvAncillaryBuffer::new(&mut space);
    let mut marker = [0; 2];
    let read = recvmsg(
        control,
        &mut [IoSliceMut::new(&mut marker)],
        &mut buf,
        RecvFlags::CMSG_CLOEXEC | RecvFlags::DONTWAIT,
    )?;
    if read.bytes != 1 || read.flags.contains(rustix::net::ReturnFlags::CTRUNC) {
        return Err(invalid());
    }
    let mut messages = buf.drain();
    if marker[0] != PANEL {
        return match (SessionAction::from_byte(marker[0]), messages.next()) {
            (Some(action), None) if action.closes_windows() => Ok(Control::Close(action)),
            _ => Err(invalid()),
        };
    }
    let Some(RecvAncillaryMessage::ScmRights(mut descriptors)) = messages.next() else {
        return Err(invalid());
    };
    let peer = descriptors.next().ok_or_else(invalid)?;
    if descriptors.next().is_some() {
        return Err(invalid());
    }
    Ok(Control::Panel(peer.into()))
}

pub async fn handshake(stream: &mut (impl AsyncRead + AsyncWrite + Unpin)) -> io::Result<()> {
    tokio::time::timeout(Duration::from_secs(5), async {
        stream.write_all(HEADER).await?;
        let mut version = [0; 8];
        stream.read_exact(&mut version).await?;
        if &version != HEADER {
            return Err(invalid());
        }
        Ok(())
    })
    .await?
}

pub async fn send(writer: &mut (impl AsyncWrite + Unpin), msg: &impl Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec(msg).map_err(|_| invalid())?;
    if bytes.len() > MAX_BYTES {
        return Err(invalid());
    }
    writer.write_u32(bytes.len() as u32).await?;
    writer.write_all(&bytes).await
}

pub async fn read<T: DeserializeOwned>(reader: &mut (impl AsyncRead + Unpin)) -> io::Result<T> {
    let len = reader.read_u32().await? as usize;
    if !(1..=MAX_BYTES).contains(&len) {
        return Err(invalid());
    }
    let mut bytes = vec![0; len];
    reader.read_exact(&mut bytes).await?;
    serde_json::from_slice(&bytes).map_err(|_| invalid())
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub handle: u64,
    pub title: Arc<str>,
    pub app_id: Arc<str>,
    pub parent: Option<u64>,
    pub rect: [i32; 4],
    pub focused: bool,
    pub minimized: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskAccess {
    #[default]
    Blocked,
    OnDemand,
    Available,
}

/// The manager owns traversal. The panel only paints live handles.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switcher {
    pub order: Vec<u64>,
    pub selected: usize,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Workspace {
    #[default]
    One,
    Two,
}

impl Workspace {
    pub fn other(self) -> Self {
        match self {
            Self::One => Self::Two,
            Self::Two => Self::One,
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub workspace: Workspace,
    pub revision: u64,
    pub windows: Vec<Window>,
    /// Unreliable process hints across workspaces. Only for launch notices.
    pub window_pids: Vec<u32>,
    pub access: TaskAccess,
    /// First revision in this unlocked interval. Nothing while locked.
    pub unlocked_since: Option<u64>,
    /// A supervised locker is ready to take a request.
    pub can_lock: bool,
    pub overflow: bool,
    pub showing_desktop: bool,
    /// A window covers the whole output, including the bar.
    pub fullscreen: bool,
    pub switcher: Option<Switcher>,
}

impl State {
    // Labels can change at any time. An on-demand layer also temporarily
    // takes focus, so check the underlying targets and focus separately.
    pub fn same_windows(&self, other: &Self) -> bool {
        self.workspace == other.workspace
            && self.showing_desktop == other.showing_desktop
            && self.overflow == other.overflow
            && self.windows.len() == other.windows.len()
            && self.windows.iter().zip(&other.windows).all(|(a, b)| {
                a.handle == b.handle
                    && a.parent == b.parent
                    && a.minimized == b.minimized
                    && a.rect == b.rect
            })
    }

    pub fn same_focus(&self, other: &Self) -> bool {
        self.windows.iter().find(|w| w.focused).map(|w| w.handle)
            == other.windows.iter().find(|w| w.focused).map(|w| w.handle)
    }
}

/// Everything the menu can ask of the whole session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionAction {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

impl SessionAction {
    const ALL: [(Self, &str); 5] = [
        (Self::Lock, "lock"),
        (Self::Sleep, "sleep"),
        (Self::SignOut, "sign-out"),
        (Self::Restart, "restart"),
        (Self::ShutDown, "shut-down"),
    ];

    /// The name in manager reports.
    pub fn name(self) -> &'static str {
        Self::ALL[self as usize].1
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|&(a, _)| a)
    }

    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.get(usize::from(byte)).map(|&(a, _)| a)
    }

    pub fn closes_windows(self) -> bool {
        matches!(self, Self::SignOut | Self::Restart | Self::ShutDown)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskAction {
    Press,
    Minimize,
    Close,
    /// Occupy the destination window’s current slot, shifting intervening tasks.
    MoveTo(u64),
    /// Without a window. Window handles start at one, so zero is reserved.
    ShowDesktop,
    /// Carries the time of the request.
    Session(SessionAction, Duration),
    SwitchWorkspace(Workspace),
    MoveWorkspace(Workspace),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskRequest {
    pub generation: u64,
    pub revision: u64,
    pub handle: u64,
    pub action: TaskAction,
}

impl TaskRequest {
    /// A session action has no window target. It can arrive just before or
    /// after the launcher returns focus. Count suspend time toward expiry.
    pub fn current_session(&self, generation: u64, state: &State) -> Option<SessionAction> {
        self.current_session_at(generation, state, boottime())
    }

    fn current_session_at(
        &self,
        generation: u64,
        state: &State,
        now: Duration,
    ) -> Option<SessionAction> {
        let TaskAction::Session(action, at) = self.action else {
            return None;
        };
        (self.handle == 0
            && generation != 0
            && self.generation == generation
            && state
                .unlocked_since
                .is_some_and(|first| (first..=state.revision).contains(&self.revision))
            && (state.can_lock || action != SessionAction::Lock)
            && now
                .checked_sub(at)
                .is_some_and(|age| age < Duration::from_secs(1)))
        .then_some(action)
    }

    pub fn with_action(self, action: TaskAction) -> Self {
        Self { action, ..self }
    }
}

/// A key with one meaning everywhere, also over a menu or a full screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpecialKey {
    Down,
    Up,
    Mute,
    Microphone,
    /// Play, or pause what plays.
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    Screenshot,
}

impl SpecialKey {
    /// It is for a media player, not for an audio device.
    pub fn media(self) -> bool {
        matches!(
            self,
            Self::Play | Self::Pause | Self::Stop | Self::Next | Self::Previous
        )
    }

    /// How late a press may arrive on a busy computer. The volume moves on
    /// while its key is down, so it must stop soon after.
    fn patience(self) -> Duration {
        Duration::from_millis(match self {
            Self::Up | Self::Down => 350,
            _ => 1000,
        })
    }
}

/// One of them went down, or up when `key` is empty. It never moves focus,
/// so an open menu or a newer window list does not make it stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialPress {
    pub key: Option<SpecialKey>,
    at: Duration,
}

impl SpecialPress {
    pub fn new(key: Option<SpecialKey>) -> Self {
        Self {
            key,
            at: boottime(),
        }
    }

    /// Drop a press that waited in a stalled queue. A release always counts.
    pub fn current(&self) -> bool {
        self.current_at(boottime())
    }

    fn current_at(&self, now: Duration) -> bool {
        let age = now.checked_sub(self.at);
        self.key
            .is_none_or(|key| age.is_some_and(|age| age < key.patience()))
    }
}

#[derive(Serialize, Deserialize)]
pub enum Event {
    PanelShortcut(PanelShortcut),
    Special(SpecialPress),
    Snapshot { generation: u64, state: Arc<State> },
    Update { base: u64, state: Arc<State> },
    Result { handle: u64, accepted: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelTarget {
    Tasks,
    Launcher,
    QuickLaunch(u8),
    Tray,
    Notifications,
}

impl PanelTarget {
    /// The keys for Start also close it, so they count while a menu has the
    /// keyboard. The others wait for a window or the empty desktop.
    pub fn reachable(self, access: TaskAccess) -> bool {
        match access {
            TaskAccess::Available => true,
            TaskAccess::OnDemand => self == Self::Launcher,
            _ => false,
        }
    }
}

// A shortcut is transient. A slow panel must not take keyboard focus
// long after the press, including across suspend or a panel restart.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PanelShortcut {
    pub target: PanelTarget,
    pub generation: u64,
    pub revision: u64,
    pressed: Duration,
}

fn boottime() -> Duration {
    use rustix::time::{ClockId, clock_gettime};
    clock_gettime(ClockId::Boottime).try_into().unwrap()
}

impl PanelShortcut {
    pub fn new(target: PanelTarget, generation: u64, revision: u64) -> Self {
        Self {
            target,
            generation,
            revision,
            pressed: boottime(),
        }
    }

    pub fn deadline(&self) -> Duration {
        self.pressed.saturating_add(Duration::from_secs(1))
    }

    /// A title can change between the press and its arrival. A lock ends it.
    pub fn matches(&self, view: &View) -> bool {
        let now = view.state.revision;
        self.generation == view.generation
            && (view.state.unlocked_since.unwrap_or(now)..=now).contains(&self.revision)
            && self.target.reachable(view.state.access)
            && boottime()
                .checked_sub(self.pressed)
                .is_some_and(|age| age < Duration::from_secs(1))
    }
}

impl Event {
    pub fn change(generation: u64, previous: Option<u64>, state: Arc<State>) -> Self {
        if let Some(base) = previous
            && base.checked_add(1) == Some(state.revision)
        {
            Self::Update { base, state }
        } else {
            Self::Snapshot { generation, state }
        }
    }
}

#[derive(Clone)]
pub struct View {
    pub generation: u64,
    pub state: Arc<State>,
}

// Window labels are untrusted and may contain private document names.
impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View")
            .field("revision", &self.state.revision)
            .field("count", &self.state.windows.len())
            .finish()
    }
}

impl View {
    pub fn apply(current: Option<&Self>, event: Event) -> io::Result<Self> {
        let (generation, state) = match event {
            Event::Snapshot { generation, state }
                if current.is_none_or(|v| {
                    v.generation == generation && state.revision > v.state.revision
                }) =>
            {
                (generation, state)
            }
            Event::Update { base, state } if base.checked_add(1) == Some(state.revision) => {
                let view = current
                    .filter(|v| v.state.revision == base)
                    .ok_or_else(invalid)?;
                (view.generation, state)
            }
            _ => return Err(invalid()),
        };
        let mut handles = std::collections::HashSet::new();
        if state.windows.len() > MAX_WINDOWS
            || state.window_pids.len() > MAX_WINDOWS
            || state.window_pids.contains(&0)
            || state
                .windows
                .iter()
                .any(|w| w.handle == 0 || !handles.insert(w.handle) || (w.focused && w.minimized))
        {
            return Err(invalid());
        }
        if let Some(cycle) = &state.switcher
            && (state.access != TaskAccess::Blocked
                || state.overflow
                || cycle.selected >= cycle.order.len()
                || cycle.order.iter().any(|id| !handles.remove(id)))
        {
            return Err(invalid());
        }
        Ok(Self { generation, state })
    }

    pub fn session_request(&self, action: SessionAction) -> Option<TaskRequest> {
        (self.state.unlocked_since.is_some()
            && (self.state.can_lock || action != SessionAction::Lock))
            .then(|| {
                self.action(0)
                    .with_action(TaskAction::Session(action, boottime()))
            })
    }

    pub fn desktop_request(&self) -> TaskRequest {
        self.action(0).with_action(TaskAction::ShowDesktop)
    }

    pub fn action(&self, handle: u64) -> TaskRequest {
        TaskRequest {
            generation: self.generation,
            revision: self.state.revision,
            handle,
            action: TaskAction::Press,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_start_keys_count_while_a_menu_has_the_keyboard() {
        use PanelTarget::{Launcher, Notifications, QuickLaunch, Tasks, Tray};
        for target in [Launcher, Notifications, QuickLaunch(0), Tasks, Tray] {
            assert!(target.reachable(TaskAccess::Available));
            let start = target == Launcher;
            assert_eq!(target.reachable(TaskAccess::OnDemand), start);
            assert!(!target.reachable(TaskAccess::Blocked));
        }
    }

    #[test]
    fn a_late_volume_press_expires_but_its_release_does_not() {
        let press = SpecialPress::new(Some(SpecialKey::Up));
        let release = SpecialPress { key: None, ..press };
        let later = |ms| press.at + Duration::from_millis(ms);
        assert!(press.current_at(later(0)) && press.current_at(later(349)));
        assert!(!press.current_at(later(350)));
        // A clock that runs backwards is not a fresh press either.
        assert!(!press.current_at(press.at - Duration::from_nanos(1)));
        assert!(release.current_at(later(60_000)));
        let once = SpecialPress {
            key: Some(SpecialKey::Screenshot),
            ..press
        };
        assert!(once.current_at(later(999)) && !once.current_at(later(1000)));
    }

    #[test]
    fn session_actions_require_a_recent_request_from_this_unlocked_session() {
        use SessionAction::{Lock, ShutDown};
        let mut view = View {
            generation: 7,
            state: state(5),
        };
        assert!(view.session_request(ShutDown).is_none());
        Arc::make_mut(&mut view.state).unlocked_since = Some(3);
        // Signing out needs no locker. Locking does.
        assert!(view.session_request(Lock).is_none());
        let req = view.session_request(ShutDown).unwrap();
        let TaskAction::Session(ShutDown, at) = req.action else {
            panic!("expected a session action")
        };
        let mut current = (*view.state).clone();
        let check = |req: TaskRequest, generation, state: &State, now| {
            req.current_session_at(generation, state, now)
        };
        let lock = req.with_action(TaskAction::Session(Lock, at));
        assert_eq!(check(lock, 7, &current, at), None);
        current.can_lock = true;
        assert_eq!(check(lock, 7, &current, at), Some(Lock));
        current.access = TaskAccess::OnDemand;
        assert_eq!(check(req, 7, &current, at), Some(ShutDown));
        current.access = TaskAccess::Available;
        current.revision += 1;
        let late = at + Duration::from_millis(999);
        assert_eq!(check(req, 7, &current, late), Some(ShutDown));
        let expired = at + Duration::from_secs(1);
        assert_eq!(check(req, 7, &current, expired), None);
        assert_eq!(check(req, 8, &current, at), None);
        assert_eq!(
            check(TaskRequest { handle: 1, ..req }, 7, &current, at),
            None
        );
        assert_eq!(
            check(TaskRequest { revision: 9, ..req }, 7, &current, at),
            None
        );
        let desktop = req.with_action(TaskAction::ShowDesktop);
        assert_eq!(check(desktop, 7, &current, at), None);
        current.unlocked_since = None;
        assert_eq!(check(req, 7, &current, at), None);
        current.unlocked_since = Some(current.revision);
        assert_eq!(check(req, 7, &current, at), None);
    }

    #[test]
    fn a_shortcut_survives_a_new_title_but_not_a_lock_or_restart() {
        let press = PanelShortcut::new(PanelTarget::Launcher, 7, 5);
        let view = |generation, revision, unlocked_since, access| {
            let mut state = state(revision);
            let current = Arc::make_mut(&mut state);
            current.unlocked_since = unlocked_since;
            current.access = access;
            View { generation, state }
        };
        let matches = |generation, revision, unlocked_since| {
            press.matches(&view(
                generation,
                revision,
                unlocked_since,
                TaskAccess::Available,
            ))
        };
        assert!(matches(7, 5, Some(3)) && matches(7, 9, Some(3)));
        // From the future, before a lock, from another panel and while locked.
        assert!(!matches(7, 4, Some(3)) && !matches(7, 9, Some(6)));
        assert!(!matches(8, 5, Some(3)) && !matches(7, 9, None));
        // The current access counts, whatever the revision says.
        assert!(!press.matches(&view(7, 5, None, TaskAccess::Blocked)));
        let asked = view(7, 8, Some(2), TaskAccess::OnDemand);
        let tray = PanelShortcut::new(PanelTarget::Tray, 7, 5);
        assert!(press.matches(&asked) && !tray.matches(&asked));
    }

    #[test]
    fn session_actions_keep_one_name_and_byte_each() {
        for (i, (action, name)) in SessionAction::ALL.into_iter().enumerate() {
            assert_eq!(action as usize, i);
            assert_eq!(SessionAction::from_byte(i as u8), Some(action));
            assert_eq!(SessionAction::parse(name), Some(action));
            assert_eq!(action.name(), name);
        }
        assert_eq!(SessionAction::from_byte(PANEL), None);
        assert_eq!(SessionAction::parse("shutdown"), None);
    }

    #[test]
    fn the_supervisor_can_only_ask_a_manager_to_close_windows() {
        let (supervisor, manager) = std::os::unix::net::UnixDatagram::pair().unwrap();
        let next = || receive_control(&manager);
        ask_to_close(&supervisor, SessionAction::Restart).unwrap();
        assert!(matches!(next(), Ok(Control::Close(SessionAction::Restart))));
        // Neither of these closes a window. Never treat them as an exit.
        for action in [SessionAction::Lock, SessionAction::Sleep] {
            ask_to_close(&supervisor, action).unwrap();
            assert!(next().is_err());
        }
        supervisor.send(&[9]).unwrap();
        assert!(next().is_err());
        // A brightness stream is never a place to close windows from.
        ask_to_close(&supervisor, SessionAction::SignOut).unwrap();
        assert!(receive(&manager).is_err());
    }

    #[test]
    fn descriptor_is_connected_and_close_on_exec() {
        use std::io::{Read, Write};
        let (supervisor, manager) = std::os::unix::net::UnixDatagram::pair().unwrap();
        let (peer, mut panel) = UnixStream::pair().unwrap();
        attach(&supervisor, &peer).unwrap();
        drop(peer);
        let mut received = receive(&manager).unwrap();
        assert!(
            rustix::io::fcntl_getfd(&received)
                .unwrap()
                .contains(FdFlags::CLOEXEC)
        );
        panel.write_all(b"view").unwrap();
        let mut data = [0; 4];
        received.read_exact(&mut data).unwrap();
        assert_eq!(&data, b"view");
        supervisor.send(b"P").unwrap();
        assert!(receive(&manager).is_err());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn incompatible_version_and_malformed_messages_fail() {
        let (mut a, mut b) = tokio::io::duplex(64);
        b.write_all(b"EVGW\0\0\0\x0d").await.unwrap();
        assert_eq!(
            handshake(&mut a).await.unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        for len in [0, MAX_BYTES as u32 + 1] {
            let bytes = len.to_be_bytes();
            assert_eq!(
                read::<TaskRequest>(&mut &bytes[..])
                    .await
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::InvalidData
            );
        }
        assert_eq!(
            read::<TaskRequest>(&mut &b"\0\0\0\x05{"[..])
                .await
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof
        );
        let mut bytes = Vec::new();
        send(
            &mut bytes,
            &serde_json::json!({"generation":1,"revision":2,"handle":3,"action":"Press","close":true}),
        )
        .await
        .unwrap();
        assert!(read::<TaskRequest>(&mut bytes.as_slice()).await.is_err());
    }

    fn state(revision: u64) -> Arc<State> {
        Arc::new(State {
            revision,
            ..State::default()
        })
    }

    #[test]
    fn only_snapshots_start_a_stream_or_bridge_skipped_revisions() {
        let initial = View::apply(None, Event::change(7, None, state(2))).unwrap();
        let advance = || Event::change(7, Some(2), state(3));
        assert!(View::apply(None, advance()).is_err());
        let current = View::apply(Some(&initial), advance()).unwrap();
        assert!(View::apply(Some(&current), advance()).is_err());
        assert!(
            View::apply(
                Some(&current),
                Event::Update {
                    base: 3,
                    state: state(5)
                }
            )
            .is_err()
        );
        assert!(View::apply(Some(&current), Event::change(8, None, state(5))).is_err());
        let next = Event::change(7, Some(3), state(6));
        assert!(matches!(next, Event::Snapshot { .. }));
        let caught_up = View::apply(Some(&current), next).unwrap();
        let action = caught_up.action(11);
        assert_eq!(
            (action.generation, action.revision, action.handle),
            (7, 6, 11)
        );
    }

    #[test]
    fn titles_are_private_and_handles_are_distinct_in_task_order() {
        let view = |handles: Vec<u64>| {
            let windows = handles
                .into_iter()
                .map(|handle| Window {
                    handle,
                    title: "private title".into(),
                    app_id: "private id".into(),
                    parent: None,
                    rect: [0, 0, 640, 480],
                    focused: false,
                    minimized: false,
                })
                .collect();
            View::apply(
                None,
                Event::change(
                    1,
                    None,
                    Arc::new(State {
                        windows,
                        ..State::default()
                    }),
                ),
            )
        };
        let good = view(vec![2, 5]).unwrap();
        assert!(!format!("{good:?}").contains("private"));
        let mut invalid = (*good.state).clone();
        invalid.windows[0].focused = true;
        invalid.windows[0].minimized = true;
        assert!(View::apply(None, Event::change(1, None, Arc::new(invalid))).is_err());
        assert!(view(vec![0]).is_err());
        assert!(view(vec![2, 2]).is_err());
        assert!(view(vec![5, 2, 5]).is_err());
        assert!(view(vec![5, 0]).is_err());
        let with_preview = |order, selected| {
            let mut state = (*good.state).clone();
            state.switcher = Some(Switcher { order, selected });
            View::apply(None, Event::change(1, None, Arc::new(state)))
        };
        assert!(with_preview(vec![5, 2], 1).is_ok());
        assert!(with_preview(vec![], 0).is_err());
        assert!(with_preview(vec![5, 2], 2).is_err());
        assert!(with_preview(vec![5, 7], 1).is_err());
        assert!(with_preview(vec![5, 5], 0).is_err());
        let moved = view(vec![5, 2]).unwrap();
        assert!(!good.state.same_windows(&moved.state));
        assert!(view((1..=MAX_WINDOWS as u64 + 1).collect()).is_err());
    }
}
