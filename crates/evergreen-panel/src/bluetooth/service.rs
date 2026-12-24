// SPDX-License-Identifier: GPL-3.0-or-later
//! Talk to BlueZ, away from the input and frame path. It keeps the devices and
//! their keys, and connects a trusted device by itself.
use super::{
    agent::{self, Agent, Asked, Peer, Question},
    radio::{Rfkill, Switch},
    state::{ADAPTER, BATTERY, BLUEZ, DEVICE, Radio, Snapshot, adapter, snapshot},
};
use crate::objects::{Objects, get};
use iced::futures::{
    SinkExt, StreamExt, channel::mpsc::Sender, future::BoxFuture, stream::FuturesUnordered,
};
use std::{
    collections::{HashMap, HashSet},
    num::NonZeroUsize,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::{
    sync::{
        Notify,
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
        oneshot,
    },
    time::{Instant, sleep, sleep_until, timeout},
};
use zbus::{
    Connection, Message, MessageStream, OwnedObjectPath, Variant, connection::Builder,
    message::Type,
};

const DEADLINE: Duration = Duration::from_secs(5);
/// BlueZ gives up earlier by itself.
const PATIENCE: Duration = Duration::from_secs(90);
/// Signals arrive in bursts. Read once after each.
const SETTLE: Duration = Duration::from_millis(120);
/// Time to press a button on the device. A search disturbs sound and costs
/// power, so it does not go on forever.
const SEARCH: Duration = Duration::from_secs(60);
/// How long an adapter may take to appear after its radio was turned on.
const ARRIVAL: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub enum Command {
    /// The list is on screen.
    Watch(bool),
    /// Look for new devices.
    Search,
    Power(bool),
    Pair(OwnedObjectPath),
    Connect(OwnedObjectPath),
    Disconnect(OwnedObjectPath),
    Forget(OwnedObjectPath),
    /// Both sides show the same number.
    Agree(OwnedObjectPath),
    /// Stop pairing or connecting.
    Cancel(OwnedObjectPath),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Cancelled here. Not worth a message.
    Cancelled,
    /// It is off, asleep or too far away.
    Away,
    Refused,
    /// A wrong code, or one side has forgotten the other.
    Keys,
    /// Nothing on it works with this computer.
    Useless,
    Busy,
    /// Pairing worked, but the connection after it did not.
    Unconnected,
    Other,
}

#[derive(Clone, Debug)]
pub enum Update {
    Ready(UnboundedSender<Command>),
    Snapshot(Snapshot),
    Question(OwnedObjectPath, Question),
    Done(OwnedObjectPath, Result<(), Failure>),
    /// The switch did not work.
    Stuck,
}

fn failure(error: &zbus::Error) -> Failure {
    let zbus::Error::MethodError(name, detail, _) = error else {
        return Failure::Other;
    };
    let name = name.strip_prefix("org.bluez.Error.").unwrap_or("");
    let detail = detail.as_deref().unwrap_or_default();
    let reason = detail
        .strip_prefix("br-connection-")
        .or(detail.strip_prefix("le-connection-"));
    match (name, reason.unwrap_or_default()) {
        // An attempt to reach a device out of range ends with an abort here.
        (_, "page-timeout" | "timeout" | "abort-by-local" | "aborted-by-local")
        | ("ConnectionAttemptFailed" | "AuthenticationTimeout" | "DoesNotExist", _) => {
            Failure::Away
        }
        (_, "refused" | "abort-by-remote" | "aborted-by-remote")
        | ("AuthenticationRejected", _) => Failure::Refused,
        (_, "key-missing") | ("AuthenticationFailed", _) => Failure::Keys,
        (_, "not-supported")
        | ("BREDR.ProfileUnavailable" | "NotAvailable" | "NotSupported", _) => Failure::Useless,
        (_, "busy") | ("InProgress" | "Busy", _) => Failure::Busy,
        _ => Failure::Other,
    }
}

fn is(error: &zbus::Error, name: &str) -> bool {
    matches!(error, zbus::Error::MethodError(full, ..)
        if full.strip_prefix("org.bluez.Error.") == Some(name))
}

async fn call<B>(
    conn: &Connection,
    limit: Duration,
    path: &str,
    interface: &str,
    method: &str,
    body: &B,
) -> zbus::Result<Message>
where
    B: serde::ser::Serialize + zbus::DynamicType + Sync,
{
    let call = conn.call_method(Some(BLUEZ), path, Some(interface), method, body);
    timeout(limit, call)
        .await
        .unwrap_or_else(|_| Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into()))
}

async fn set(
    conn: &Connection,
    path: &str,
    interface: &str,
    name: &str,
    value: bool,
) -> zbus::Result<()> {
    let properties = "org.freedesktop.DBus.Properties";
    let body = (interface, name, Variant::from(value));
    call(conn, DEADLINE, path, properties, "Set", &body)
        .await
        .map(drop)
}

/// Also returns who answered.
async fn objects(conn: &Connection) -> zbus::Result<(Objects, Option<String>)> {
    // Do not start the service. The system does so if there is an adapter.
    let bus = "org.freedesktop.DBus";
    let (path, body) = ("/org/freedesktop/DBus", &(BLUEZ,));
    let present = conn.call_method(Some(bus), path, Some(bus), "NameHasOwner", body);
    if !present.await?.body().deserialize::<bool>()? {
        return Ok(Default::default());
    }
    let manager = "org.freedesktop.DBus.ObjectManager";
    let reply = call(conn, DEADLINE, "/", manager, "GetManagedObjects", &()).await?;
    let sender = reply.header().sender().map(ToString::to_string);
    Ok((reply.body().deserialize()?, sender))
}

async fn connect(conn: &Connection, path: &OwnedObjectPath) -> Result<(), Failure> {
    match call(conn, PATIENCE, path, DEVICE, "Connect", &()).await {
        Err(error) if is(&error, "AlreadyConnected") => Ok(()),
        Err(error) => {
            // Without an answer the attempt may still be running.
            if matches!(error, zbus::Error::InputOutput(_)) {
                let _ = call(conn, DEADLINE, path, DEVICE, "Disconnect", &()).await;
                return Err(Failure::Away);
            }
            Err(failure(&error))
        }
        Ok(_) => Ok(()),
    }
}

async fn pair(conn: &Connection, path: &OwnedObjectPath) -> Result<(), Failure> {
    // Only for devices that are paired from this connection. It never becomes
    // the default, so strangers cannot ask anything. It has a screen and can
    // say yes, but takes no codes.
    let manager = "org.bluez.AgentManager1";
    let body = (
        zbus::ObjectPath::from_static_str_unchecked(agent::PATH),
        "DisplayYesNo",
    );
    match call(
        conn,
        DEADLINE,
        "/org/bluez",
        manager,
        "RegisterAgent",
        &body,
    )
    .await
    {
        Err(error) if !is(&error, "AlreadyExists") => return Err(Failure::Other),
        _ => {}
    }
    match call(conn, PATIENCE, path, DEVICE, "Pair", &()).await {
        Err(error) if is(&error, "AlreadyExists") => {}
        Err(error) => {
            if matches!(error, zbus::Error::InputOutput(_)) {
                let _ = call(conn, DEADLINE, path, DEVICE, "CancelPairing", &()).await;
                return Err(Failure::Away);
            }
            return Err(failure(&error));
        }
        Ok(_) => {}
    }
    // From now on it may connect by itself, for example when it is switched on.
    let _ = set(conn, path, DEVICE, "Trusted", true).await;
    match connect(conn, path).await {
        // A phone has nothing that a computer would connect to.
        Ok(()) | Err(Failure::Useless | Failure::Busy) => Ok(()),
        Err(_) => Err(Failure::Unconnected),
    }
}

async fn power(conn: &Connection, rfkill: &Rfkill, on: bool) -> zbus::Result<()> {
    let switched = rfkill.turn(on);
    if !on && switched.is_ok() {
        return Ok(());
    }
    let until = Instant::now() + ARRIVAL;
    loop {
        // The adapter may only just have returned, and BlueZ turns it on too.
        let result = match objects(conn).await {
            Ok((objects, _)) => match adapter(&objects) {
                Some((_, adapter)) if get(adapter, "Powered") == Some(on) => return Ok(()),
                Some((path, _)) => set(conn, path, ADAPTER, "Powered", on).await,
                None => Err(zbus::Error::InterfaceNotFound),
            },
            Err(error) => Err(error),
        };
        if result.is_ok() || !on || Instant::now() >= until {
            return result;
        }
        sleep(Duration::from_millis(300)).await;
    }
}

/// What the signals said since the last look.
#[derive(Default)]
struct Seen {
    changed: Notify,
    searching: AtomicBool,
}

impl Seen {
    fn matters(&self, message: &Message) -> bool {
        let header = message.header();
        if header.member().map(|name| name.as_str()) != Some("PropertiesChanged") {
            return true;
        }
        let body = message.body();
        let Ok((interface, changed, gone)) =
            body.deserialize::<(&str, HashMap<&str, Variant<'_>>, Vec<&str>)>()
        else {
            // Better one look too many.
            return true;
        };
        // What a device sends out changes all the time. Its strength says that
        // a search has found it.
        let quiet = |name: &str| match name {
            "RSSI" => !self.searching.load(Ordering::Relaxed),
            "TxPower" | "ManufacturerData" | "ServiceData" | "AdvertisingData"
            | "AdvertisingFlags" => true,
            _ => false,
        };
        [ADAPTER, DEVICE, BATTERY].contains(&interface)
            && !changed.keys().chain(&gone).all(|name| quiet(name))
    }

    async fn listen(&self, mut signals: MessageStream) -> zbus::Error {
        while let Some(message) = signals.next().await {
            match message {
                Ok(message) if message.message_type() == Type::Signal => {
                    if self.matters(&message) {
                        self.changed.notify_one();
                    }
                }
                Ok(_) => {}
                Err(error) => return error,
            }
        }
        zbus::Error::Failure("Bluetooth bus closed".into())
    }
}

/// Something that takes a while, by device.
struct Doing {
    path: OwnedObjectPath,
    cancelled: bool,
    pairing: bool,
    /// BlueZ waits until both numbers have been compared.
    answer: Option<oneshot::Sender<()>>,
}

enum Finished {
    Device(OwnedObjectPath, Result<(), Failure>),
    Power(zbus::Result<()>),
}

struct Worker<'a> {
    conn: Connection,
    rfkill: Rfkill,
    seen: &'a Seen,
    peer: Peer,
    asked: UnboundedReceiver<Asked>,
    output: &'a mut Sender<Update>,
    objects: Objects,
    last: Option<Snapshot>,
    open: bool,
    /// When the search ends.
    search: Option<Instant>,
    found: HashSet<OwnedObjectPath>,
    doing: Vec<Doing>,
    tasks: FuturesUnordered<BoxFuture<'static, Finished>>,
}

/// The panel went away.
struct Gone;

impl Worker<'_> {
    async fn send(&mut self, update: Update) -> Result<(), Gone> {
        self.output.send(update).await.map_err(|_| Gone)
    }

    async fn refresh(&mut self) -> Result<(), Gone> {
        let (objects, peer) = timeout(DEADLINE, objects(&self.conn))
            .await
            .unwrap_or_else(|_| Err(zbus::Error::InterfaceNotFound))
            .unwrap_or_default();
        self.peer.set(peer);
        self.objects = objects;
        let mut snapshot = snapshot(&self.objects, self.search.is_some(), &mut self.found);
        if snapshot.radio != Radio::On {
            snapshot.radio = match (self.rfkill.read(), snapshot.radio) {
                (Switch::Locked, _) => Radio::Blocked,
                (Switch::Off, _) => Radio::Off,
                (Switch::Open, radio) => radio,
            };
            self.search = None;
            snapshot.searching = false;
        }
        self.seen
            .searching
            .store(self.search.is_some(), Ordering::Relaxed);
        if self.last.as_ref() != Some(&snapshot) {
            self.last = Some(snapshot.clone());
            self.send(Update::Snapshot(snapshot)).await?;
        }
        Ok(())
    }

    async fn search(&mut self, on: bool) {
        if on == self.search.is_some() {
            return;
        }
        self.search = None;
        let Some((home, _)) = adapter(&self.objects) else {
            return;
        };
        let method = if on {
            "StartDiscovery"
        } else {
            "StopDiscovery"
        };
        let result = call(&self.conn, DEADLINE, home, ADAPTER, method, &()).await;
        if on && result.is_ok() {
            self.search = Some(Instant::now() + SEARCH);
        } else if on {
            // The list shows a search already. Tell it that there is none.
            self.last = None;
        }
    }

    fn start(&mut self, path: OwnedObjectPath, pairing: bool, task: BoxFuture<'static, Finished>) {
        self.doing.push(Doing {
            path,
            pairing,
            cancelled: false,
            answer: None,
        });
        self.tasks.push(task);
    }

    async fn obey(&mut self, command: Command) -> Result<(), Gone> {
        let conn = self.conn.clone();
        let busy = |path: &OwnedObjectPath| self.doing.iter().any(|doing| doing.path == *path);
        match command {
            Command::Watch(open) => {
                self.open = open;
                if !open {
                    self.search(false).await;
                    let doing = &self.doing;
                    self.found
                        .retain(|path| doing.iter().any(|doing| doing.path == *path));
                }
            }
            Command::Search => {
                if self.open {
                    self.search(true).await;
                }
            }
            Command::Power(on) => {
                self.search(false).await;
                let rfkill = self.rfkill.clone();
                self.tasks.push(Box::pin(async move {
                    Finished::Power(power(&conn, &rfkill, on).await)
                }));
            }
            Command::Pair(path) if !busy(&path) => {
                // It needs the radio for itself.
                self.search(false).await;
                self.start(path.clone(), true, {
                    Box::pin(async move {
                        let result = pair(&conn, &path).await;
                        Finished::Device(path, result)
                    })
                });
            }
            Command::Connect(path) if !busy(&path) => {
                self.search(false).await;
                self.start(path.clone(), false, {
                    Box::pin(async move {
                        let result = connect(&conn, &path).await;
                        Finished::Device(path, result)
                    })
                });
            }
            Command::Disconnect(path) if !busy(&path) => {
                self.start(path.clone(), false, {
                    Box::pin(async move {
                        let result = call(&conn, PATIENCE, &path, DEVICE, "Disconnect", &()).await;
                        let result = match result {
                            Err(error) if !is(&error, "NotConnected") => Err(failure(&error)),
                            _ => Ok(()),
                        };
                        Finished::Device(path, result)
                    })
                });
            }
            Command::Forget(path) if !busy(&path) => {
                let home = path.rsplit_once('/').map(|(home, _)| home.to_owned());
                self.start(path.clone(), false, {
                    Box::pin(async move {
                        let home = home.unwrap_or_default();
                        let body = &(&path,);
                        let result =
                            call(&conn, DEADLINE, &home, ADAPTER, "RemoveDevice", body).await;
                        let result = match result {
                            Err(error) if !is(&error, "DoesNotExist") => Err(Failure::Other),
                            _ => Ok(()),
                        };
                        Finished::Device(path, result)
                    })
                });
            }
            Command::Agree(path) => {
                if let Some(doing) = self.doing.iter_mut().find(|doing| doing.path == path)
                    && let Some(answer) = doing.answer.take()
                {
                    let _ = answer.send(());
                }
            }
            Command::Cancel(path) => {
                let Some(doing) = self.doing.iter_mut().find(|doing| doing.path == path) else {
                    return Ok(());
                };
                doing.cancelled = true;
                // Without an answer it is refused.
                doing.answer = None;
                let cancel = async |method| {
                    call(&conn, DEADLINE, &path, DEVICE, method, &())
                        .await
                        .is_ok()
                };
                // Pairing goes on to connect.
                if !(doing.pairing && cancel("CancelPairing").await) {
                    cancel("Disconnect").await;
                }
            }
            // It is already doing something with this device.
            Command::Pair(_)
            | Command::Connect(_)
            | Command::Disconnect(_)
            | Command::Forget(_) => {}
        }
        Ok(())
    }

    async fn question(&mut self, asked: Asked) -> Result<(), Gone> {
        match asked {
            Asked::Question(path, question, reply) => {
                let Some(doing) = self
                    .doing
                    .iter_mut()
                    .find(|doing| doing.path == path && doing.pairing && !doing.cancelled)
                else {
                    return Ok(());
                };
                match question {
                    Some(Question::Same(_)) => doing.answer = Some(reply),
                    _ => {
                        let _ = reply.send(());
                    }
                }
                if let Some(question) = question {
                    self.send(Update::Question(path, question)).await?;
                }
            }
            Asked::Withdrawn => {
                for doing in &mut self.doing {
                    doing.answer = None;
                }
            }
        }
        Ok(())
    }

    async fn finish(&mut self, finished: Finished) -> Result<(), Gone> {
        match finished {
            Finished::Device(path, result) => {
                let at = self.doing.iter().position(|doing| doing.path == path);
                let cancelled = at.is_some_and(|at| self.doing.swap_remove(at).cancelled);
                let result = if cancelled {
                    Err(Failure::Cancelled)
                } else {
                    result
                };
                // Show the outcome and the new state at the same time.
                self.refresh().await?;
                self.send(Update::Done(path, result)).await
            }
            Finished::Power(result) => {
                // Without BlueZ nobody else tells that the radio has changed.
                self.refresh().await?;
                match result {
                    Ok(()) => Ok(()),
                    Err(_) => self.send(Update::Stuck).await,
                }
            }
        }
    }

    async fn work(&mut self, commands: &mut UnboundedReceiver<Command>) -> Result<(), Gone> {
        // When to look again. A click must not wait for that.
        let mut due = Some(Instant::now());
        loop {
            if due.take_if(|due| *due <= Instant::now()).is_some() {
                self.refresh().await?;
            }
            let end = self.search;
            tokio::select! {
                biased;
                command = commands.recv() => {
                    self.obey(command.ok_or(Gone)?).await?;
                    due = Some(Instant::now());
                }
                Some(asked) = self.asked.recv() => self.question(asked).await?,
                Some(finished) = self.tasks.next(), if !self.tasks.is_empty() => {
                    self.finish(finished).await?;
                }
                () = self.seen.changed.notified() => {
                    due.get_or_insert_with(|| Instant::now() + SETTLE);
                }
                () = sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {}
                () = sleep_until(end.unwrap_or_else(Instant::now)), if end.is_some() => {
                    self.search(false).await;
                    due = Some(Instant::now());
                }
            }
        }
    }
}

/// Runs until the bus or the panel goes away. Returns true for the panel.
pub async fn run(
    builder: Builder<'_>,
    rfkill: Rfkill,
    open: &mut bool,
    commands: &mut UnboundedReceiver<Command>,
    output: &mut Sender<Update>,
) -> bool {
    let peer = Peer::default();
    let (sender, asked) = unbounded_channel();
    let agent = Agent {
        peer: peer.clone(),
        asked: sender,
    };
    let connect = async {
        let conn = builder.serve_at(agent::PATH, agent).build().await?;
        let changes = format!("type='signal',sender='{BLUEZ}'");
        let owner = format!(
            "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{BLUEZ}'"
        );
        let changes =
            MessageStream::for_match_rule(changes.as_str(), &conn, NonZeroUsize::new(512)).await?;
        let owner = MessageStream::for_match_rule(owner.as_str(), &conn, None).await?;
        zbus::Result::Ok((conn, changes, owner))
    };
    let Ok(Ok((conn, changes, owner))) = timeout(DEADLINE, connect).await else {
        return false;
    };
    // Nobody wants a request from before the interruption any more.
    while let Ok(command) = commands.try_recv() {
        if let Command::Watch(now) = command {
            *open = now;
        }
    }
    let seen = Seen::default();
    let mut worker = Worker {
        conn,
        rfkill,
        seen: &seen,
        peer,
        asked,
        output,
        objects: Objects::new(),
        last: None,
        open: *open,
        search: None,
        found: HashSet::new(),
        doing: Vec::new(),
        tasks: FuturesUnordered::new(),
    };
    let gone = tokio::select! {
        result = worker.work(commands) => result.is_err(),
        _ = seen.listen(changes) => false,
        _ = seen.listen(owner) => false,
    };
    *open = worker.open;
    gone
}

pub fn listen() -> impl iced::futures::Stream<Item = Update> {
    iced::stream::channel(8, async move |mut output| {
        let (sender, mut commands) = unbounded_channel();
        if output.send(Update::Ready(sender)).await.is_err() {
            return;
        }
        let mut open = false;
        loop {
            if run(
                Builder::system(),
                Rfkill::default(),
                &mut open,
                &mut commands,
                &mut output,
            )
            .await
                || output
                    .send(Update::Snapshot(Snapshot::default()))
                    .await
                    .is_err()
            {
                return;
            }
            sleep(Duration::from_secs(5)).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_that_matter_cause_another_look() {
        let seen = Seen::default();
        let matters = |interface: &str, name: &str| {
            let change = (
                interface,
                HashMap::from([(name, Variant::from(7_i16))]),
                Vec::<&str>::new(),
            );
            let message = Message::signal(
                "/org/bluez/hci0/dev_1",
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
            )
            .build(&change)
            .unwrap();
            seen.matters(&message)
        };
        assert!(matters(DEVICE, "Connected"));
        assert!(matters(BATTERY, "Percentage"));
        assert!(!matters(DEVICE, "ManufacturerData"));
        assert!(!matters("org.bluez.MediaPlayer1", "Position"));
        assert!(!matters(DEVICE, "RSSI"));
        seen.searching.store(true, Ordering::Relaxed);
        assert!(matters(DEVICE, "RSSI"));
        assert!(!matters(DEVICE, "ManufacturerData"));
    }
}
