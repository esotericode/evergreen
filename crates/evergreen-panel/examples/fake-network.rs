// SPDX-License-Identifier: GPL-3.0-or-later
//! A stand-in for NetworkManager on a private bus, for tests and pictures. It
//! keeps the objects the panel reads and plays the steps of a connection.
//! Every line on standard input sets off an event, and it prints each request.
use iced::futures::StreamExt;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tokio::time::sleep;
use zbus::{Connection, Message, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

const ROOT: &str = "/org/freedesktop/NetworkManager";
const NM: &str = "org.freedesktop.NetworkManager";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const PROFILE: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// The only password that opens a network here.
pub const PASSWORD: &str = "correct horse";

type Properties = HashMap<String, OwnedVariant>;
type Settings = HashMap<String, Properties>;
pub type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

pub fn path(kind: &str, number: u32) -> OwnedObjectPath {
    OwnedObjectPath::try_from(format!("{ROOT}/{kind}/{number}")).unwrap()
}
pub fn root() -> OwnedObjectPath {
    OwnedObjectPath::try_from(ROOT).unwrap()
}
fn none() -> OwnedObjectPath {
    OwnedObjectPath::try_from("/").unwrap()
}
pub fn device() -> OwnedObjectPath {
    path("Devices", 1)
}

fn owned<'a>(value: impl Into<Variant<'a>>) -> OwnedVariant {
    value.into().try_to_owned().unwrap()
}

pub struct World {
    pub objects: Objects,
    settings: HashMap<OwnedObjectPath, Settings>,
    /// Whether an entry disappears with its connection.
    volatile: HashMap<OwnedObjectPath, bool>,
    next: u32,
    pub log: Vec<String>,
    pub stop_error: Option<&'static str>,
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
        properties.insert(key.into(), owned(value));
    }

    fn get(&self, path: &OwnedObjectPath, interface: &str, key: &str) -> Option<OwnedVariant> {
        let value = self.objects.get(path)?.get(interface)?.get(key)?;
        value.try_clone().ok()
    }

    pub fn point(&mut self, number: u32, name: &[u8], strength: u8, lock: u32) {
        let path = path("AccessPoint", number);
        self.set(&path, POINT, "Ssid", name.to_vec());
        self.set(&path, POINT, "Strength", strength);
        self.set(&path, POINT, "Flags", u32::from(lock != 0));
        self.set(&path, POINT, "WpaFlags", 0_u32);
        self.set(&path, POINT, "RsnFlags", lock);
        self.list(WIRELESS, "AccessPoints", |points| {
            if !points.contains(&path) {
                points.push(path);
            }
        });
    }

    /// Change a list of paths on the device.
    pub fn list(
        &mut self,
        interface: &str,
        key: &str,
        change: impl FnOnce(&mut Vec<OwnedObjectPath>),
    ) {
        let mut paths = self
            .get(&device(), interface, key)
            .and_then(|value| Vec::try_from(value).ok())
            .unwrap_or_default();
        change(&mut paths);
        self.set(&device(), interface, key, paths);
    }

    pub fn save(&mut self, settings: Settings, volatile: bool) -> OwnedObjectPath {
        self.next += 1;
        let path = path("Settings", self.next);
        self.set(&path, PROFILE, "Unsaved", volatile);
        self.settings.insert(path.clone(), settings);
        self.volatile.insert(path.clone(), volatile);
        self.list(DEVICE, "AvailableConnections", |all| all.push(path.clone()));
        path
    }

    fn forget(&mut self, path: &OwnedObjectPath) {
        self.objects.remove(path);
        self.settings.remove(path);
        self.list(DEVICE, "AvailableConnections", |all| {
            all.retain(|p| p != path)
        });
    }

    /// The network of an entry.
    fn ssid(&self, profile: &OwnedObjectPath) -> Vec<u8> {
        self.settings
            .get(profile)
            .and_then(|all| all.get("802-11-wireless")?.get("ssid")?.try_clone().ok())
            .and_then(|value| Vec::try_from(value).ok())
            .unwrap_or_default()
    }

    pub fn activate(
        &mut self,
        profile: &OwnedObjectPath,
        point: &OwnedObjectPath,
    ) -> OwnedObjectPath {
        self.end();
        self.next += 1;
        let active = path("ActiveConnection", self.next);
        let name = String::from_utf8_lossy(&self.ssid(profile)).into_owned();
        self.set(&active, ACTIVE, "Id", name);
        self.set(&active, ACTIVE, "State", 1_u32);
        self.set(&active, ACTIVE, "SpecificObject", point.clone());
        self.set(&active, ACTIVE, "Connection", profile.clone());
        self.set(&device(), DEVICE, "ActiveConnection", active.clone());
        self.set(&device(), DEVICE, "State", 50_u32);
        self.set(&root(), NM, "State", 40_u32);
        active
    }

    pub fn connect(&mut self, active: &OwnedObjectPath) {
        let point = self.get(active, ACTIVE, "SpecificObject").unwrap();
        self.set(active, ACTIVE, "State", 2_u32);
        self.set(&device(), WIRELESS, "ActiveAccessPoint", point);
        self.set(&device(), DEVICE, "State", 100_u32);
        self.set(&root(), NM, "State", 70_u32);
        self.set(&root(), NM, "Connectivity", 4_u32);
        self.set(&root(), NM, "PrimaryConnectionType", "802-11-wireless");
    }

    fn active(&self) -> Option<OwnedObjectPath> {
        let active = self.get(&device(), DEVICE, "ActiveConnection")?;
        let active = OwnedObjectPath::try_from(active).ok()?;
        (active != none()).then_some(active)
    }

    /// Drop the connection and, with it, an entry that was only tried out.
    pub fn end(&mut self) {
        if let Some(active) = self.active() {
            let profile = self
                .get(&active, ACTIVE, "Connection")
                .and_then(|value| OwnedObjectPath::try_from(value).ok());
            if let Some(profile) = profile.filter(|path| self.volatile.get(path) == Some(&true)) {
                self.forget(&profile);
            }
            self.objects.remove(&active);
        }
        self.set(&device(), DEVICE, "ActiveConnection", none());
        self.set(&device(), DEVICE, "State", 30_u32);
        self.set(&device(), WIRELESS, "ActiveAccessPoint", none());
        self.set(&root(), NM, "State", 20_u32);
        self.set(&root(), NM, "Connectivity", 1_u32);
        self.set(&root(), NM, "PrimaryConnectionType", "");
    }
}

pub fn settings(name: &[u8], used: u64, account: &str) -> Settings {
    let mut connection = Properties::from([
        (
            "id".into(),
            owned(String::from_utf8_lossy(name).into_owned()),
        ),
        ("timestamp".into(), owned(used)),
    ]);
    if !account.is_empty() {
        let people = vec![format!("user:{account}:")];
        connection.insert("permissions".into(), owned(people));
    }
    let wireless = Properties::from([("ssid".into(), owned(name.to_vec()))]);
    HashMap::from([
        ("connection".into(), connection),
        ("802-11-wireless".into(), wireless),
    ])
}

/// The home of the pictures: connected to Birchwood, with four neighbors.
pub fn home() -> World {
    const PSK: u32 = 0x188;
    let mut world = World {
        objects: HashMap::new(),
        settings: HashMap::new(),
        volatile: HashMap::new(),
        next: 0,
        stop_error: None,
        log: Vec::new(),
    };
    for (key, value) in [("WirelessEnabled", true), ("WirelessHardwareEnabled", true)] {
        world.set(&root(), NM, key, value);
    }
    world.set(&device(), DEVICE, "DeviceType", 2_u32);
    world.set(&device(), WIRELESS, "LastScan", 1000_i64);
    world.point(1, b"Birchwood", 82, PSK);
    world.point(2, b"Birchwood", 41, PSK);
    world.point(3, b"Maple House", 71, PSK);
    world.point(4, b"Cafe Lumen", 58, 0);
    world.point(5, b"Harbor-5G", 49, 0x488);
    world.point(6, b"Printer Room", 22, PSK);
    let birch = world.save(settings(b"Birchwood", 900, ""), false);
    world.save(settings(b"Maple House", 500, ""), false);
    let active = world.activate(&birch, &path("AccessPoint", 1));
    world.connect(&active);
    world
}

pub struct Fake {
    conn: Connection,
    world: Mutex<World>,
    /// How long a connection takes.
    delay: Duration,
}

impl Fake {
    pub async fn start(conn: Connection, world: World, delay: Duration) -> Arc<Self> {
        let calls = MessageStream::from(&conn);
        let fake = Arc::new(Self {
            conn,
            world: Mutex::new(world),
            delay,
        });
        let task = fake.clone();
        tokio::spawn(async move { task.serve(calls).await });
        fake.owner("RequestName", &(NM, 4_u32)).await;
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
        self.owner("ReleaseName", &(NM,)).await;
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    /// Tell everyone that something is different. The panel reads all of it.
    pub async fn changed(&self) {
        let none = HashMap::<&str, Variant<'_>>::new();
        let body = (NM, none, Vec::<&str>::new());
        self.conn
            .emit_signal(None::<&str>, ROOT, PROPERTIES, "PropertiesChanged", &body)
            .await
            .unwrap();
    }

    pub async fn change(&self, change: impl FnOnce(&mut World)) {
        change(&mut self.world());
        self.changed().await;
    }

    fn note(&self, line: String) {
        println!("{line}");
        self.world().log.push(line);
    }

    async fn fail(&self, active: &OwnedObjectPath, reason: u32) {
        if self.world().active().as_ref() != Some(active) {
            return;
        }
        let device = device();
        let body = (120_u32, 60_u32, reason);
        self.conn
            .emit_signal(None::<&str>, &device, DEVICE, "StateChanged", &body)
            .await
            .unwrap();
        self.change(World::end).await;
    }

    async fn finish(self: Arc<Self>, active: OwnedObjectPath, profile: OwnedObjectPath) {
        sleep(self.delay).await;
        let (opens, lock) = {
            let world = self.world();
            let entry = world.settings.get(&profile);
            let security = entry.and_then(|all| all.get("802-11-wireless-security"));
            let password = security
                .and_then(|all| all.get("psk"))
                .and_then(|value| <&str>::try_from(&**value).ok());
            (password == Some(PASSWORD), security.is_some())
        };
        let name = self.world().ssid(&profile);
        match name.as_slice() {
            b"Printer Room" => self.fail(&active, 5).await,
            _ if lock && !opens => self.fail(&active, 7).await,
            _ => {
                let current = self.world().active();
                if current == Some(active.clone()) {
                    self.change(|world| world.connect(&active)).await;
                }
            }
        }
    }

    async fn serve(self: Arc<Self>, mut calls: MessageStream) {
        while let Some(Ok(message)) = calls.next().await {
            if message.header().message_type() == zbus::message::Type::MethodCall {
                self.answer(&message).await;
            }
        }
    }

    async fn answer(self: &Arc<Self>, message: &Message) {
        let header = message.header();
        let at = OwnedObjectPath::from(header.path().unwrap().to_owned());
        let body = message.body();
        let conn = &self.conn;
        let begin = |profile: OwnedObjectPath, point: OwnedObjectPath| {
            let active = self.world().activate(&profile, &point);
            tokio::spawn(self.clone().finish(active.clone(), profile));
            active
        };
        let done = match header.member().unwrap().as_str() {
            "GetManagedObjects" => {
                let objects = self.world().objects.iter().map(copy).collect::<Objects>();
                conn.reply(&header, &objects).await
            }
            "GetSettings" => {
                let settings = self.world().settings.get(&at).map(copies);
                conn.reply(&header, &settings.unwrap_or_default()).await
            }
            "RequestScan" => {
                self.note("search".into());
                let fake = self.clone();
                tokio::spawn(async move {
                    sleep(fake.delay / 2).await;
                    let device = device();
                    let last = fake.world().get(&device, WIRELESS, "LastScan");
                    let last = last.and_then(|value| i64::try_from(value).ok()).unwrap();
                    fake.change(|world| world.set(&device, WIRELESS, "LastScan", last + 1))
                        .await;
                });
                conn.reply(&header, &()).await
            }
            "Set" => {
                let (_, key, value): (String, String, OwnedVariant) = body.deserialize().unwrap();
                let on = bool::try_from(value).unwrap();
                self.note(format!("set {key} {on}"));
                self.change(|world| {
                    world.end();
                    world.set(&root(), NM, &key, on);
                    if !on {
                        world.set(&device(), DEVICE, "State", 20_u32);
                        world.list(WIRELESS, "AccessPoints", Vec::clear);
                    }
                })
                .await;
                conn.reply(&header, &()).await
            }
            "ActivateConnection" => {
                let (profile, _, point): (OwnedObjectPath, OwnedObjectPath, OwnedObjectPath) =
                    body.deserialize().unwrap();
                let name = String::from_utf8_lossy(&self.world().ssid(&profile)).into_owned();
                self.note(format!("activate {name}"));
                let active = begin(profile, point);
                let done = conn.reply(&header, &active).await;
                self.changed().await;
                done
            }
            "AddAndActivateConnection2" => {
                let (settings, _, point, options): (
                    Settings,
                    OwnedObjectPath,
                    OwnedObjectPath,
                    Properties,
                ) = body.deserialize().unwrap();
                self.note(format!("add {}", describe(&settings, &options)));
                let profile = self.world().save(settings, true);
                let active = begin(profile.clone(), point);
                let done = conn
                    .reply(&header, &(profile, active, Properties::new()))
                    .await;
                self.changed().await;
                done
            }
            "Update2" => {
                let (_, flags, _): (Settings, u32, Properties) = body.deserialize().unwrap();
                self.note(format!("keep {flags}"));
                self.world().volatile.insert(at, false);
                conn.reply(&header, &Properties::new()).await
            }
            "Delete" if self.world().settings.contains_key(&at) => {
                self.note("delete".into());
                self.change(|world| world.forget(&at)).await;
                conn.reply(&header, &()).await
            }
            "DeactivateConnection" | "Disconnect" => {
                let error = self.world().stop_error.take();
                if let Some(error) = error {
                    // The connection ended just before this request reached
                    // us. The caller cannot yet have seen the change.
                    if !error.ends_with(".PermissionDenied") {
                        self.world().end();
                    }
                    self.note(format!("stop {error}"));
                    conn.reply_error(&header, error, &("Could not stop",)).await
                } else {
                    self.note("disconnect".into());
                    self.change(World::end).await;
                    conn.reply(&header, &()).await
                }
            }
            _ => {
                let error = "org.freedesktop.DBus.Error.UnknownMethod";
                conn.reply_error(&header, error, &("Not here",)).await
            }
        };
        done.unwrap();
    }
}

fn copies(settings: &Settings) -> Settings {
    let copy = |(key, value): (&String, &OwnedVariant)| (key.clone(), value.try_clone().unwrap());
    settings
        .iter()
        .map(|(name, all)| (name.clone(), all.iter().map(copy).collect()))
        .collect()
}
fn copy((path, interfaces): (&OwnedObjectPath, &Settings)) -> (OwnedObjectPath, Settings) {
    (path.clone(), copies(interfaces))
}

/// Everything about a new entry but the password.
fn describe(settings: &Settings, options: &Properties) -> String {
    let show = |group: &Properties, key: &str| {
        group.get(key).map_or("none".into(), |value| {
            if let Ok(text) = <&str>::try_from(&**value) {
                return text.to_owned();
            }
            if let Ok(number) = i32::try_from(&**value) {
                return number.to_string();
            }
            Vec::<String>::try_from(value.try_clone().unwrap())
                .map_or("?".into(), |list| list.join(","))
        })
    };
    let empty = Properties::new();
    let group = |name: &str| settings.get(name).unwrap_or(&empty);
    format!(
        "{} lock={} for={} address={} hostname={}/{} {}",
        show(group("connection"), "id"),
        show(group("802-11-wireless-security"), "key-mgmt"),
        show(group("connection"), "permissions"),
        show(group("802-11-wireless"), "assigned-mac-address"),
        show(group("ipv4"), "dhcp-send-hostname-v2"),
        show(group("ipv6"), "dhcp-send-hostname-v2"),
        show(options, "persist"),
    )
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
            "limited" => {
                fake.change(|world| world.set(&root(), NM, "Connectivity", 3_u32))
                    .await;
            }
            "offline" => fake.change(World::end).await,
            "cable" => {
                fake.change(|world| {
                    world.end();
                    world.set(&root(), NM, "State", 70_u32);
                    world.set(&root(), NM, "Connectivity", 4_u32);
                    world.set(&root(), NM, "PrimaryConnectionType", "802-3-ethernet");
                })
                .await;
            }
            "weak" => {
                fake.change(|world| world.set(&path("AccessPoint", 1), POINT, "Strength", 12_u8))
                    .await;
            }
            "many" => {
                fake.change(|world| {
                    for i in 10..30 {
                        let name = format!("Neighbor {i}");
                        world.point(i, name.as_bytes(), 90 - i as u8, 0x188);
                    }
                })
                .await;
            }
            "home" => {
                let world = home();
                fake.change(|old| *old = world).await;
            }
            "stop" => fake.stop().await,
            other => panic!("unknown event {other}"),
        }
        println!("done {line}");
    }
}
