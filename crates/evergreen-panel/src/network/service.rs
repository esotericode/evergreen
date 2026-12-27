// SPDX-License-Identifier: GPL-3.0-or-later
//! Talk to NetworkManager, away from the input and frame path.
//!
//! It stores the passwords and decides who may change what. A new network is
//! temporary until it has connected once, so a wrong password leaves nothing
//! behind.
use super::state::{Key, MANAGER, NM, PROFILE, Profiles, Snapshot, View, profile};
use crate::objects::Objects;
use iced::futures::{SinkExt, StreamExt, channel::mpsc::Sender};
use std::{
    collections::HashMap,
    fmt,
    num::NonZeroUsize,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{
        Notify,
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    },
    time::{Instant, sleep, sleep_until, timeout},
};
use zbus::{
    Connection, Message, MessageStream, OwnedObjectPath, OwnedVariant, Variant, connection::Builder,
};

/// NetworkManager gives up earlier by itself.
const PATIENCE: Duration = Duration::from_secs(90);
const DEADLINE: Duration = Duration::from_secs(5);
/// Signals arrive in bursts. Read once after each.
const SETTLE: Duration = Duration::from_millis(120);
const SEARCH: Duration = Duration::from_secs(12);
const POINTS: &str = "/org/freedesktop/NetworkManager/AccessPoint/";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const COUNTERS: &str = "org.freedesktop.NetworkManager.Device.Statistics";

/// Never printed, not even while debugging.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret")
    }
}

#[derive(Debug)]
pub enum Command {
    /// The list is on screen, so look around.
    Watch(bool),
    Power(bool),
    Join(Key, Option<Secret>),
    /// Stop joining, or disconnect.
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Password,
    /// The lock did not open, but nobody said why.
    Unsure,
    Address,
    Range,
    Denied,
    Disconnect,
    Unavailable,
    /// It works now and has to be joined again next time.
    Unsaved,
    Other,
}

#[derive(Clone, Debug)]
pub enum Update {
    Ready(UnboundedSender<Command>),
    Snapshot(Snapshot),
    Joined(Key),
    Failed(Key, Failure),
    /// The switch or Disconnect did not work.
    Refused(Failure),
}

fn reason(code: u32) -> Failure {
    // NMDeviceStateReason
    match code {
        7 => Failure::Password,
        8..=11 => Failure::Unsure,
        5 | 6 | 15..=17 => Failure::Address,
        53 => Failure::Range,
        _ => Failure::Other,
    }
}

fn error(error: &zbus::Error) -> Failure {
    match error {
        zbus::Error::MethodError(name, ..)
            if name.ends_with(".PermissionDenied") || name.ends_with(".AccessDenied") =>
        {
            Failure::Denied
        }
        _ => Failure::Other,
    }
}

/// A device can disappear or finish disconnecting between the last
/// snapshot and the request. In either case the desired state is reached.
fn stopped(reply: zbus::Result<Message>) -> zbus::Result<()> {
    match reply {
        Ok(_) => Ok(()),
        Err(zbus::Error::MethodError(name, ..))
            if matches!(
                name.as_str(),
                "org.freedesktop.NetworkManager.ConnectionNotActive"
                    | "org.freedesktop.NetworkManager.Device.NotActive"
                    | "org.freedesktop.DBus.Error.UnknownObject"
            ) =>
        {
            Ok(())
        }
        Err(zbus::Error::FDO(error)) if matches!(*error, zbus::fdo::Error::UnknownObject(_)) => {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// One attempt to join. Only its own signals count.
struct Attempt {
    key: Key,
    device: OwnedObjectPath,
    active: OwnedObjectPath,
    created: Option<OwnedObjectPath>,
    /// Older entries of this account that the new password replaces.
    replaces: Vec<OwnedObjectPath>,
    until: Instant,
}

/// What the signals said since the last look.
#[derive(Default)]
struct Seen {
    changed: Notify,
    /// A device gave up, and why.
    refused: Mutex<Option<(String, u32)>>,
    /// Saved entries that have to be read again.
    stale: Mutex<Vec<String>>,
    detailed: AtomicBool,
    point: Mutex<Option<OwnedObjectPath>>,
}

impl Seen {
    fn note(&self, message: &Message) {
        let header = message.header();
        let (Some(path), Some(member)) = (header.path(), header.member()) else {
            return;
        };
        let (path, member) = (path.as_str(), member.as_str());
        // The strength of every neighbor changes all the time. While the list
        // is closed, only the network in use matters.
        if path.starts_with(POINTS)
            && !self.detailed.load(Ordering::Relaxed)
            && lock(&self.point).as_ref().map(|point| point.as_str()) != Some(path)
        {
            return;
        }
        let interface = header.interface().map(|name| name.as_str());
        // Neither do its traffic counters, twice a second while another
        // program wants to see them.
        if member == "PropertiesChanged" {
            let body = message.body();
            let changed = body.deserialize::<(&str, HashMap<&str, Variant<'_>>, Vec<&str>)>();
            if changed.is_ok_and(|(interface, ..)| interface == COUNTERS) {
                return;
            }
        }
        if interface == Some(PROFILE) {
            lock(&self.stale).push(path.to_owned());
        }
        if interface == Some(DEVICE)
            && member == "StateChanged"
            && let Ok((120, _, reason)) = message.body().deserialize::<(u32, u32, u32)>()
        {
            *lock(&self.refused) = Some((path.to_owned(), reason));
        }
        self.changed.notify_one();
    }

    async fn listen(&self, mut signals: MessageStream) -> zbus::Error {
        while let Some(message) = signals.next().await {
            match message {
                Ok(message) => self.note(&message),
                Err(error) => return error,
            }
        }
        zbus::Error::Failure("Network bus closed".into())
    }
}

fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Worker<'a> {
    conn: Connection,
    seen: &'a Seen,
    output: &'a mut Sender<Update>,
    account: Option<String>,
    profiles: Profiles,
    objects: Objects,
    last: Option<Snapshot>,
    attempt: Option<Attempt>,
    /// The last search before the list opened, and when to stop waiting.
    opened: Option<(i64, Instant)>,
    /// When to look around again. Signals must not put it off.
    search: Instant,
}

/// The panel went away.
struct Gone;

impl Worker<'_> {
    async fn call<B>(
        &self,
        path: &str,
        interface: &str,
        method: &str,
        body: &B,
    ) -> zbus::Result<Message>
    where
        B: serde::ser::Serialize + zbus::DynamicType + Sync,
    {
        self.conn
            .call_method(Some(NM), path, Some(interface), method, body)
            .await
    }

    async fn read(&mut self) -> zbus::Result<()> {
        const OBJECTS: &str = "org.freedesktop.DBus.ObjectManager";
        let reply = self
            .call("/org/freedesktop", OBJECTS, "GetManagedObjects", &())
            .await?;
        self.objects = reply.body().deserialize()?;
        let stale = std::mem::take(&mut *lock(&self.seen.stale));
        self.profiles.retain(|path, _| {
            self.objects.contains_key(path) && !stale.iter().any(|old| old == path.as_str())
        });
        if self.opened.is_none() {
            return Ok(());
        }
        let unread: Vec<_> = self
            .objects
            .iter()
            .filter(|(path, interfaces)| {
                interfaces.contains_key(PROFILE) && !self.profiles.contains_key(*path)
            })
            .map(|(path, _)| path.clone())
            .collect();
        for path in unread {
            // An entry of another account cannot be read. Do not ask again.
            let entry = match self.call(path.as_str(), PROFILE, "GetSettings", &()).await {
                Ok(reply) => reply
                    .body()
                    .deserialize::<HashMap<String, HashMap<String, OwnedVariant>>>()
                    .ok()
                    .and_then(|settings| profile(&settings, self.account.as_deref())),
                Err(_) => None,
            };
            self.profiles.insert(path, entry.unwrap_or_default());
        }
        Ok(())
    }

    fn view(&self) -> View<'_> {
        View::new(&self.objects, &self.profiles)
    }

    async fn send(&mut self, update: Update) -> Result<(), Gone> {
        self.output.send(update).await.map_err(|_| Gone)
    }

    /// Returns whether the service answered.
    async fn refresh(&mut self) -> Result<bool, Gone> {
        let answered = matches!(timeout(DEADLINE, self.read()).await, Ok(Ok(())));
        if !answered {
            self.objects.clear();
        }
        let view = self.view();
        *lock(&self.seen.point) = view.point();
        let mut snapshot = view.snapshot(self.opened.is_some()).unwrap_or_default();
        snapshot.searched = self
            .opened
            .is_some_and(|(before, until)| view.searched() != before || Instant::now() >= until);
        if self.last.as_ref() != Some(&snapshot) {
            self.last = Some(snapshot.clone());
            self.send(Update::Snapshot(snapshot)).await?;
        }
        self.judge().await?;
        Ok(answered)
    }

    /// See how the attempt is going.
    async fn judge(&mut self) -> Result<(), Gone> {
        let Some(attempt) = self.attempt.take() else {
            return Ok(());
        };
        let refused = |seen: &Seen| {
            lock(&seen.refused)
                .take_if(|(device, _)| device == attempt.device.as_str())
                .map(|(_, code)| reason(code))
        };
        let failure = match (refused(self.seen), self.view().active(&attempt.active)) {
            (Some(failure), _) => failure,
            (None, Some(2)) => {
                let update = match self.keep(&attempt).await {
                    Ok(()) => Update::Joined(attempt.key),
                    Err(_) => Update::Failed(attempt.key, Failure::Unsaved),
                };
                return self.send(update).await;
            }
            (None, Some(0 | 1)) if Instant::now() < attempt.until => {
                self.attempt = Some(attempt);
                return Ok(());
            }
            _ => {
                // The connection is gone. Its reason was sent before that, but
                // may not have been read yet.
                sleep(SETTLE).await;
                refused(self.seen).unwrap_or(Failure::Other)
            }
        };
        let _ = self.discard(&attempt).await;
        self.send(Update::Failed(attempt.key, failure)).await
    }

    /// It connected, so remember it.
    async fn keep(&self, attempt: &Attempt) -> zbus::Result<()> {
        const TO_DISK: u32 = 1;
        let Some(created) = &attempt.created else {
            return Ok(());
        };
        let same = HashMap::<&str, HashMap<&str, Variant<'_>>>::new();
        let options = HashMap::<&str, Variant<'_>>::new();
        self.call(
            created.as_str(),
            PROFILE,
            "Update2",
            &(same, TO_DISK, options),
        )
        .await?;
        for old in &attempt.replaces {
            let _ = self.call(old.as_str(), PROFILE, "Delete", &()).await;
        }
        Ok(())
    }

    async fn discard(&self, attempt: &Attempt) -> zbus::Result<()> {
        stopped(
            self.call(MANAGER, NM, "DeactivateConnection", &(&attempt.active,))
                .await,
        )?;
        // NetworkManager drops a temporary entry on its own. Make sure.
        if let Some(created) = &attempt.created {
            let _ = self.call(created.as_str(), PROFILE, "Delete", &()).await;
        }
        Ok(())
    }

    async fn join(&mut self, key: Key, secret: Option<Secret>) -> Result<(), Gone> {
        if let Some(attempt) = self.attempt.take()
            && self.discard(&attempt).await.is_err()
        {
            return self.send(Update::Failed(key, Failure::Disconnect)).await;
        }
        let Some(route) = self.view().route(&key) else {
            return self.send(Update::Failed(key, Failure::Range)).await;
        };
        // Anything from before belongs to an earlier connection.
        lock(&self.seen.refused).take();
        let started = match (&secret, route.profiles.first()) {
            (None, Some(saved)) => self
                .call(
                    MANAGER,
                    NM,
                    "ActivateConnection",
                    &(saved, &route.device, &route.point),
                )
                .await
                .and_then(|reply| Ok((None, reply.body().deserialize()?))),
            _ => {
                let Some(account) = &self.account else {
                    return self.send(Update::Failed(key, Failure::Denied)).await;
                };
                let settings = settings(&key, route.method, secret.as_ref(), account);
                let options = HashMap::from([("persist", Variant::from("volatile"))]);
                self.call(
                    MANAGER,
                    NM,
                    "AddAndActivateConnection2",
                    &(settings, &route.device, &route.point, options),
                )
                .await
                .and_then(|reply| {
                    let (created, active, _): (_, _, HashMap<String, OwnedVariant>) =
                        reply.body().deserialize()?;
                    Ok((Some(created), active))
                })
            }
        };
        match started {
            Ok((created, active)) => {
                let own = |path: &OwnedObjectPath| {
                    created.is_some() && self.profiles.get(path).is_some_and(|entry| entry.own)
                };
                self.attempt = Some(Attempt {
                    key,
                    device: route.device,
                    active,
                    replaces: route.profiles.into_iter().filter(own).collect(),
                    created,
                    until: Instant::now() + PATIENCE,
                });
                Ok(())
            }
            Err(problem) => self.send(Update::Failed(key, error(&problem))).await,
        }
    }

    async fn search(&mut self) {
        self.search = Instant::now() + SEARCH;
        // It refuses when the last search is only moments ago.
        if let Some(device) = self.view().device() {
            let wireless = "org.freedesktop.NetworkManager.Device.Wireless";
            let options = HashMap::<&str, Variant<'_>>::new();
            let _ = self
                .call(device.as_str(), wireless, "RequestScan", &(options,))
                .await;
        }
    }

    async fn obey(&mut self, command: Command) -> Result<(), Gone> {
        let result = match command {
            Command::Watch(open) => {
                self.seen.detailed.store(open, Ordering::Relaxed);
                self.opened = open.then(|| (self.view().searched(), Instant::now() + SEARCH));
                if open {
                    self.search().await;
                }
                Ok(())
            }
            Command::Join(key, secret) => return self.join(key, secret).await,
            Command::Leave => {
                // Never promote a cancelled volatile profile, even if the
                // service refuses to stop and the connection later succeeds.
                let result = if let Some(attempt) = self.attempt.take() {
                    self.discard(&attempt).await
                } else if let Some(device) = self.view().device().cloned() {
                    stopped(self.call(device.as_str(), DEVICE, "Disconnect", &()).await)
                } else {
                    return Ok(());
                };
                if result.is_err() {
                    return self.send(Update::Refused(Failure::Disconnect)).await;
                }
                Ok(())
            }
            Command::Power(on) => self
                .call(
                    MANAGER,
                    "org.freedesktop.DBus.Properties",
                    "Set",
                    &(NM, "WirelessEnabled", Variant::from(on)),
                )
                .await
                .map(drop),
        };
        match result {
            Ok(()) => Ok(()),
            Err(problem) => self.send(Update::Refused(error(&problem))).await,
        }
    }

    async fn work(&mut self, commands: &mut UnboundedReceiver<Command>) -> Result<(), Gone> {
        loop {
            let answered = self.refresh().await?;
            let patience = self.attempt.as_ref().map(|attempt| attempt.until);
            tokio::select! {
                biased;
                command = commands.recv() => {
                    self.obey(command.ok_or(Gone)?).await?;
                }
                () = self.seen.changed.notified() => sleep(SETTLE).await,
                () = sleep_until(self.search), if self.opened.is_some() => self.search().await,
                () = sleep_until(patience.unwrap_or(self.search)), if patience.is_some() => {}
                () = sleep(Duration::from_secs(30)), if !answered => {}
            }
        }
    }
}

/// Only this account may use the entry, so no administrator has to agree. The
/// network sees an address made up for it, and not the name of the computer.
fn settings<'a>(
    key: &'a Key,
    method: Option<&'a str>,
    secret: Option<&'a Secret>,
    account: &str,
) -> HashMap<&'a str, HashMap<&'a str, Variant<'a>>> {
    let mut all = HashMap::from([
        (
            "connection",
            HashMap::from([
                ("id", Variant::from(super::state::printable(&key.ssid))),
                ("type", Variant::from("802-11-wireless")),
                (
                    "permissions",
                    Variant::from(vec![format!("user:{account}:")]),
                ),
            ]),
        ),
        (
            "802-11-wireless",
            HashMap::from([
                ("ssid", Variant::from(key.ssid.clone())),
                ("assigned-mac-address", Variant::from("stable-ssid")),
            ]),
        ),
    ]);
    for family in ["ipv4", "ipv6"] {
        all.insert(
            family,
            HashMap::from([
                ("method", Variant::from("auto")),
                ("dhcp-send-hostname-v2", Variant::from(0_i32)),
            ]),
        );
    }
    if let Some(method) = method {
        let mut security = HashMap::from([("key-mgmt", Variant::from(method))]);
        if let Some(Secret(password)) = secret {
            security.insert("psk", Variant::from(password.as_str()));
        }
        all.insert("802-11-wireless-security", security);
    }
    all
}

/// Runs until the bus or the panel goes away. Returns true for the panel.
pub async fn run(
    builder: Builder<'_>,
    account: Option<String>,
    open: &mut bool,
    commands: &mut UnboundedReceiver<Command>,
    output: &mut Sender<Update>,
) -> bool {
    let connect = async {
        let conn = builder.method_timeout(DEADLINE).build().await?;
        let changes = format!("type='signal',sender='{NM}',path_namespace='{MANAGER}'");
        let owner = format!(
            "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{NM}'"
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
        seen: &seen,
        output,
        account,
        profiles: HashMap::new(),
        objects: HashMap::new(),
        last: None,
        attempt: None,
        opened: None,
        search: Instant::now(),
    };
    let work = async {
        if *open {
            worker.refresh().await?;
            worker.obey(Command::Watch(true)).await?;
        }
        worker.work(commands).await
    };
    let gone = tokio::select! {
        result = work => result.is_err(),
        _ = seen.listen(changes) => false,
        _ = seen.listen(owner) => false,
    };
    *open = worker.opened.is_some();
    gone
}

pub fn listen() -> impl iced::futures::Stream<Item = Update> {
    iced::stream::channel(8, async move |mut output| {
        let (sender, mut commands) = unbounded_channel();
        if output.send(Update::Ready(sender)).await.is_err() {
            return;
        }
        let account = std::env::var("USER").ok().filter(|name| !name.is_empty());
        let mut open = false;
        loop {
            let builder = Builder::system();
            if run(
                builder,
                account.clone(),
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
    use iced::futures::FutureExt;

    #[test]
    fn only_changes_that_matter_cause_another_look() {
        let seen = Seen::default();
        let point = |number: u32| format!("{POINTS}{number}");
        *lock(&seen.point) = Some(point(1).try_into().unwrap());
        let looks = |path: &str, interface: &str, name: &str| {
            let change = (
                interface,
                HashMap::from([(name, Variant::from(7_u64))]),
                Vec::<&str>::new(),
            );
            let message =
                Message::signal(path, "org.freedesktop.DBus.Properties", "PropertiesChanged")
                    .build(&change)
                    .unwrap();
            seen.note(&message);
            seen.changed.notified().now_or_never().is_some()
        };
        let device = "/org/freedesktop/NetworkManager/Devices/3";
        let access = "org.freedesktop.NetworkManager.AccessPoint";
        assert!(looks(device, DEVICE, "State"));
        assert!(!looks(device, COUNTERS, "RxBytes"));
        assert!(looks(&point(1), access, "Strength"));
        assert!(!looks(&point(2), access, "Strength"));
        seen.detailed.store(true, Ordering::Relaxed);
        assert!(looks(&point(2), access, "Strength"));
        assert!(!looks(device, COUNTERS, "TxBytes"));
    }
}
