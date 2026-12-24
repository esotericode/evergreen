// SPDX-License-Identifier: GPL-3.0-or-later
//! A stand-in for BlueZ on a private bus, for tests and pictures. It keeps the
//! objects the panel reads, plays the steps of a connection and asks the
//! panel's agent while pairing. Every line on standard input sets off an event,
//! and it prints each request.
use iced::futures::StreamExt;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tokio::{sync::Notify, time::sleep};
use zbus::{Connection, Message, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

const BLUEZ: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

type Properties = HashMap<String, OwnedVariant>;
pub type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

pub fn adapter() -> OwnedObjectPath {
    OwnedObjectPath::try_from("/org/bluez/hci0").unwrap()
}
pub fn device(number: u8) -> OwnedObjectPath {
    OwnedObjectPath::try_from(format!("/org/bluez/hci0/dev_02_00_00_00_00_{number:02X}")).unwrap()
}

#[derive(Default)]
pub struct World {
    pub objects: Objects,
    pub log: Vec<String>,
    /// Who pairs, and where its agent is.
    agent: Option<(String, OwnedObjectPath)>,
}

impl World {
    pub fn set<'a>(
        &mut self,
        path: &OwnedObjectPath,
        interface: &str,
        key: &str,
        value: impl Into<Variant<'a>>,
    ) {
        let interfaces = self.objects.entry(path.clone()).or_default();
        let properties = interfaces.entry(interface.into()).or_default();
        properties.insert(key.into(), value.into().try_to_owned().unwrap());
    }

    pub fn add(&mut self, number: u8, name: &str, icon: &str, paired: bool) {
        let path = device(number);
        self.set(&path, DEVICE, "Adapter", adapter());
        // Without a name the address takes its place.
        if name.is_empty() {
            self.set(
                &path,
                DEVICE,
                "Alias",
                format!("02-00-00-00-00-{number:02X}"),
            );
        } else {
            self.set(&path, DEVICE, "Name", name);
            self.set(&path, DEVICE, "Alias", name);
        }
        self.set(&path, DEVICE, "Icon", icon);
        self.set(&path, DEVICE, "Connected", false);
        for key in ["Paired", "Trusted"] {
            self.set(&path, DEVICE, key, paired);
        }
    }

    pub fn connect(&mut self, path: &OwnedObjectPath, on: bool) {
        self.set(path, DEVICE, "Connected", on);
    }

    pub fn power(&mut self, on: bool) {
        self.set(&adapter(), ADAPTER, "Powered", on);
        let devices = || (1..=30).map(device);
        for path in devices()
            .filter(|path| self.objects.contains_key(path))
            .collect::<Vec<_>>()
        {
            if !on {
                self.connect(&path, false);
            }
        }
    }

    /// Devices in range that want to be found.
    fn find(&mut self) {
        for (number, name, icon, strength) in [
            (4, "Keys Mini", "input-keyboard", -48_i16),
            (5, "Pocket Phone", "phone", -52),
            (6, "Garden Speaker", "audio-speakers", -60),
            (7, "Stubborn Watch", "", -71),
            (8, "", "", -40),
        ] {
            if !self.objects.contains_key(&device(number)) {
                self.add(number, name, icon, false);
            }
            self.set(&device(number), DEVICE, "RSSI", strength);
        }
    }

    fn lose(&mut self) {
        for interfaces in self.objects.values_mut() {
            if let Some(device) = interfaces.get_mut(DEVICE) {
                device.remove("RSSI");
            }
        }
    }
}

/// Headphones in use, a mouse that is off, and a speaker far away.
pub fn home() -> World {
    let mut world = World::default();
    world.power(true);
    world.add(1, "Studio Headphones", "audio-headset", true);
    world.connect(&device(1), true);
    world.set(&device(1), BATTERY, "Percentage", 80_u8);
    world.add(2, "Travel Mouse", "input-mouse", true);
    world.add(3, "Attic Speaker", "audio-speakers", true);
    world
}

type Answer = Result<(), (&'static str, &'static str)>;

pub struct Fake {
    conn: Connection,
    world: Mutex<World>,
    /// How long a connection takes.
    delay: Duration,
    cancelled: Notify,
}

impl Fake {
    pub async fn start(conn: Connection, world: World, delay: Duration) -> Arc<Self> {
        let calls = MessageStream::from(&conn);
        let fake = Arc::new(Self {
            conn,
            world: Mutex::new(world),
            delay,
            cancelled: Notify::new(),
        });
        let task = fake.clone();
        tokio::spawn(async move { task.serve(calls).await });
        fake.owner("RequestName", &(BLUEZ, 4_u32)).await;
        fake
    }

    async fn owner<B: serde::Serialize + zbus::DynamicType + Sync>(&self, method: &str, body: &B) {
        let bus = "org.freedesktop.DBus";
        self.conn
            .call_method(Some(bus), "/org/freedesktop/DBus", Some(bus), method, body)
            .await
            .unwrap();
    }

    pub async fn stop(&self) {
        self.owner("ReleaseName", &(BLUEZ,)).await;
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    /// Tell everyone that something is different. The panel reads all of it.
    pub async fn change(&self, change: impl FnOnce(&mut World)) {
        change(&mut self.world());
        let changed = HashMap::from([("Powered", Variant::from(true))]);
        let body = (ADAPTER, changed, Vec::<&str>::new());
        self.conn
            .emit_signal(
                None::<&str>,
                adapter(),
                PROPERTIES,
                "PropertiesChanged",
                &body,
            )
            .await
            .unwrap();
    }

    pub fn note(&self, line: String) {
        println!("{line}");
        self.world().log.push(line);
    }

    pub fn agent(&self) -> Option<String> {
        let world = self.world();
        world.agent.as_ref().map(|(peer, _)| peer.clone())
    }

    /// Ask the agent of the panel. Whether it agreed.
    pub async fn ask<B>(&self, method: &str, body: &B) -> bool
    where
        B: serde::Serialize + zbus::DynamicType + Sync,
    {
        let Some((peer, path)) = self.world().agent.clone() else {
            return false;
        };
        let agent = Some("org.bluez.Agent1");
        let answer = self
            .conn
            .call_method(Some(peer.as_str()), &path, agent, method, body)
            .await;
        self.note(format!("{method} {}", answer.is_ok()));
        answer.is_ok()
    }

    async fn pair(&self, path: &OwnedObjectPath) -> Answer {
        sleep(self.delay).await;
        self.change(|world| world.connect(path, true)).await;
        let agreed = if *path == device(4) {
            for typed in 0..=6_u16 {
                if !self.ask("DisplayPasskey", &(path, 31_415_u32, typed)).await {
                    return Err(("AuthenticationRejected", "Authentication Rejected"));
                }
                sleep(self.delay / 2).await;
            }
            true
        } else if *path == device(5) {
            self.ask("RequestConfirmation", &(path, 246_802_u32)).await
        } else {
            *path != device(7)
        };
        if !agreed {
            self.change(|world| world.connect(path, false)).await;
            return Err(("AuthenticationFailed", "Authentication Failed"));
        }
        self.change(|world| world.set(path, DEVICE, "Paired", true))
            .await;
        Ok(())
    }

    async fn connect(&self, path: &OwnedObjectPath) -> Answer {
        sleep(self.delay).await;
        if *path == device(3) {
            sleep(self.delay * 2).await;
            return Err(("Failed", "br-connection-page-timeout"));
        }
        if *path == device(5) {
            self.change(|world| world.connect(path, false)).await;
            return Err(("BREDR.ProfileUnavailable", "No more profiles to connect to"));
        }
        self.change(|world| world.connect(path, true)).await;
        Ok(())
    }

    async fn serve(self: Arc<Self>, mut calls: MessageStream) {
        while let Some(Ok(message)) = calls.next().await {
            if message.header().message_type() == zbus::message::Type::MethodCall {
                let fake = self.clone();
                tokio::spawn(async move { fake.answer(&message).await });
            }
        }
    }

    async fn answer(&self, message: &Message) {
        let header = message.header();
        let at = OwnedObjectPath::from(header.path().unwrap().to_owned());
        let body = message.body();
        let member = header.member().unwrap().to_string();
        if member == "GetManagedObjects" {
            let objects = self.world().objects.iter().map(copy).collect::<Objects>();
            return self.conn.reply(&header, &objects).await.unwrap();
        }
        let name = |path: &OwnedObjectPath| {
            let world = self.world();
            let alias = world
                .objects
                .get(path)
                .and_then(|all| all.get(DEVICE)?.get("Alias"));
            alias.map_or(String::new(), |alias| {
                <&str>::try_from(&**alias).unwrap().to_owned()
            })
        };
        let gone = Err(("AuthenticationCanceled", "Authentication Canceled"));
        let result: Answer = match member.as_str() {
            "RegisterAgent" => {
                let (path, abilities): (OwnedObjectPath, String) = body.deserialize().unwrap();
                let sender = header.sender().unwrap().to_string();
                self.note(format!("agent {abilities}"));
                match self.world().agent.replace((sender, path)) {
                    Some(_) => Err(("AlreadyExists", "Already Exists")),
                    None => Ok(()),
                }
            }
            "StartDiscovery" => {
                self.note("search".into());
                sleep(self.delay / 2).await;
                self.change(World::find).await;
                Ok(())
            }
            "StopDiscovery" => {
                self.note("stop search".into());
                self.change(World::lose).await;
                Ok(())
            }
            "Set" => {
                let (_, key, value): (String, String, OwnedVariant) = body.deserialize().unwrap();
                let on = bool::try_from(value).unwrap();
                self.note(format!("set {key} {on} {}", name(&at)));
                self.change(|world| match key.as_str() {
                    "Powered" => world.power(on),
                    _ => world.set(&at, DEVICE, &key, on),
                })
                .await;
                Ok(())
            }
            "Pair" => {
                self.note(format!("pair {}", name(&at)));
                tokio::select! {
                    result = self.pair(&at) => result,
                    () = self.cancelled.notified() => gone,
                }
            }
            "Connect" => {
                self.note(format!("connect {}", name(&at)));
                tokio::select! {
                    result = self.connect(&at) => result,
                    () = self.cancelled.notified() => Err(("Failed", "br-connection-canceled")),
                }
            }
            "CancelPairing" | "Disconnect" => {
                self.note(format!("{member} {}", name(&at)));
                self.cancelled.notify_waiters();
                self.change(|world| world.connect(&at, false)).await;
                Ok(())
            }
            "RemoveDevice" => {
                let (path,): (OwnedObjectPath,) = body.deserialize().unwrap();
                self.note(format!("remove {}", name(&path)));
                self.change(|world| drop(world.objects.remove(&path))).await;
                Ok(())
            }
            _ => Err(("DoesNotExist", "Not here")),
        };
        match result {
            Ok(()) => self.conn.reply(&header, &()).await,
            Err((name, detail)) => {
                let name = format!("org.bluez.Error.{name}");
                self.conn
                    .reply_error(&header, name.as_str(), &(detail,))
                    .await
            }
        }
        .unwrap();
    }
}

fn copy(
    (path, interfaces): (&OwnedObjectPath, &HashMap<String, Properties>),
) -> (OwnedObjectPath, HashMap<String, Properties>) {
    let copy = |(key, value): (&String, &OwnedVariant)| (key.clone(), value.try_clone().unwrap());
    let interfaces = interfaces
        .iter()
        .map(|(name, all)| (name.clone(), all.iter().map(copy).collect()))
        .collect();
    (path.clone(), interfaces)
}

#[tokio::main(flavor = "current_thread")]
#[allow(dead_code)]
async fn main() {
    use tokio::sync::mpsc;
    let conn = zbus::connection::Builder::system()
        .build()
        .await
        .expect("a private bus");
    let fake = Fake::start(conn, home(), Duration::from_millis(900)).await;
    println!("ready");
    let (sender, mut lines) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let _ = sender.send(line);
        }
    });
    while let Some(line) = lines.recv().await {
        match line.as_str() {
            // The headphones are switched off.
            "away" => {
                fake.change(|world| world.connect(&device(1), false)).await;
            }
            "new" => {
                fake.change(|world| {
                    *world = World::default();
                    world.power(true);
                })
                .await;
            }
            "many" => {
                fake.change(|world| {
                    for i in 10..24 {
                        world.add(i, &format!("Device {i}"), "", true);
                    }
                })
                .await;
            }
            "home" => {
                fake.change(|world| {
                    let agent = world.agent.take();
                    *world = World { agent, ..home() };
                })
                .await;
            }
            "unplugged" => fake.change(|world| world.objects.clear()).await,
            "stop" => fake.stop().await,
            other => panic!("unknown event {other}"),
        }
        println!("done {line}");
    }
}
