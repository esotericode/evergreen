// SPDX-License-Identifier: GPL-3.0-or-later
//! What NetworkManager reports, reduced to what the taskbar shows.
use std::collections::HashMap;
use zbus::{ObjectPath, OwnedObjectPath, OwnedVariant, Variant};

pub const NM: &str = "org.freedesktop.NetworkManager";
pub const MANAGER: &str = "/org/freedesktop/NetworkManager";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
pub const PROFILE: &str = "org.freedesktop.NetworkManager.Settings.Connection";

type Properties = HashMap<String, OwnedVariant>;
pub type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Access {
    Open,
    Password,
    /// A company login or an outdated lock. Only a saved one can be used.
    Other,
}

/// Access points with the same name and the same kind of lock are one network.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub ssid: Vec<u8>,
    pub access: Access,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub key: Key,
    pub name: String,
    /// One to three.
    pub bars: u8,
    pub saved: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link {
    /// The service does not answer.
    #[default]
    Unknown,
    Offline,
    Joining,
    Wifi {
        bars: u8,
        limited: bool,
    },
    Cable {
        limited: bool,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Radio {
    #[default]
    Missing,
    /// A switch or a key on the machine turned it off.
    Blocked,
    Off,
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Joining,
    Connected,
    Limited,
    /// The network wants a sign-in on a web page first.
    Portal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Current {
    pub network: Network,
    pub phase: Phase,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub link: Link,
    pub radio: Radio,
    pub current: Option<Current>,
    /// Everything else in range. Empty while the list is closed.
    pub others: Vec<Network>,
    /// A search has finished since the list was opened.
    pub searched: bool,
}

/// A saved network. Its password never leaves NetworkManager.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub ssid: Vec<u8>,
    pub used: u64,
    /// It belongs to this account alone, so it can be replaced.
    pub own: bool,
}
pub type Profiles = HashMap<OwnedObjectPath, Profile>;

fn get<'a, T: TryFrom<&'a Variant<'a>>>(properties: &'a Properties, key: &str) -> Option<T> {
    properties
        .get(key)
        .and_then(|value| T::try_from(value).ok())
}

fn list<T>(properties: &Properties, key: &str) -> Vec<T>
where
    Vec<T>: TryFrom<OwnedVariant>,
{
    properties
        .get(key)
        .and_then(|value| value.try_clone().ok())
        .and_then(|value| Vec::try_from(value).ok())
        .unwrap_or_default()
}

fn path(properties: &Properties, key: &str) -> Option<OwnedObjectPath> {
    let value = properties.get(key)?.try_clone().ok()?;
    let path = OwnedObjectPath::try_from(value).ok()?;
    (path.as_str() != "/").then_some(path)
}

/// A network can call itself anything. Keep it on one line and in its row.
pub fn printable(ssid: &[u8]) -> String {
    let name: String = String::from_utf8_lossy(ssid)
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect();
    if name.trim().is_empty() {
        "Network without a name".into()
    } else {
        name
    }
}

pub fn bars(strength: u8) -> u8 {
    match strength {
        0..34 => 1,
        34..67 => 2,
        _ => 3,
    }
}

/// An access point in range.
struct Point {
    key: Key,
    strength: u8,
    /// What NetworkManager calls the lock.
    method: Option<&'static str>,
}

impl Point {
    fn read(properties: &Properties) -> Option<Self> {
        const PRIVATE: u32 = 1;
        const PSK: u32 = 0x100;
        const SAE: u32 = 0x400;
        const OWE: u32 = 0x800;
        let ssid: Vec<u8> = list(properties, "Ssid");
        // Hidden networks send no name, or one made of zeros.
        if ssid.iter().all(|&byte| byte == 0) {
            return None;
        }
        let flags = |key| get::<u32>(properties, key).unwrap_or_default();
        let lock = flags("WpaFlags") | flags("RsnFlags");
        let (access, method) = if lock & PSK != 0 {
            (Access::Password, Some("wpa-psk"))
        } else if lock & SAE != 0 {
            (Access::Password, Some("sae"))
        } else if lock & OWE != 0 {
            (Access::Open, Some("owe"))
        } else if lock & 0x2200 != 0 || flags("Flags") & PRIVATE != 0 {
            (Access::Other, None)
        } else {
            (Access::Open, None)
        };
        Some(Self {
            key: Key { ssid, access },
            strength: get(properties, "Strength").unwrap_or_default(),
            method,
        })
    }
}

/// Where a request for one network has to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub device: OwnedObjectPath,
    pub point: OwnedObjectPath,
    pub method: Option<&'static str>,
    /// Saved entries for it, the most recently used one first.
    pub profiles: Vec<OwnedObjectPath>,
}

pub struct View<'a> {
    objects: &'a Objects,
    profiles: &'a Profiles,
    device: Option<(&'a OwnedObjectPath, &'a Properties, &'a Properties)>,
}

impl<'a> View<'a> {
    pub fn new(objects: &'a Objects, profiles: &'a Profiles) -> Self {
        const WIFI: u32 = 2;
        const UNMANAGED: u32 = 10;
        let mut devices: Vec<_> =
            objects
                .iter()
                .filter_map(|(path, interfaces)| {
                    let device = interfaces.get(DEVICE)?;
                    let state = get::<u32>(device, "State")?;
                    (get::<u32>(device, "DeviceType") == Some(WIFI) && state > UNMANAGED)
                        .then_some((path, device, interfaces.get(WIRELESS)?, state))
                })
                .collect();
        // With two adapters, take the one in use.
        devices.sort_by_key(|(path, .., state)| {
            (std::cmp::Reverse((40..=100).contains(state)), path.as_str())
        });
        Self {
            objects,
            profiles,
            device: devices
                .first()
                .map(|&(path, device, wireless, _)| (path, device, wireless)),
        }
    }

    fn interface(&self, path: &ObjectPath<'_>, name: &str) -> Option<&'a Properties> {
        self.objects.get(path)?.get(name)
    }

    pub fn device(&self) -> Option<&'a OwnedObjectPath> {
        self.device.map(|(path, ..)| path)
    }

    /// When the last search ended, on a clock that only counts up.
    pub fn searched(&self) -> i64 {
        self.device
            .and_then(|(.., wireless)| get(wireless, "LastScan"))
            .unwrap_or(-1)
    }

    pub fn active(&self, path: &OwnedObjectPath) -> Option<u32> {
        get(self.interface(path, ACTIVE)?, "State")
    }

    fn points(&self) -> Vec<(OwnedObjectPath, Point)> {
        let Some((.., wireless)) = self.device else {
            return Vec::new();
        };
        list::<OwnedObjectPath>(wireless, "AccessPoints")
            .into_iter()
            .filter_map(|path| {
                let point = Point::read(self.interface(&path, POINT)?)?;
                Some((path, point))
            })
            .collect()
    }

    /// Entries that NetworkManager would accept for this network right now.
    fn saved(&self, key: &Key) -> Vec<OwnedObjectPath> {
        let Some((_, device, _)) = self.device else {
            return Vec::new();
        };
        let mut found: Vec<_> = list::<OwnedObjectPath>(device, "AvailableConnections")
            .into_iter()
            .filter_map(|path| {
                let profile = self.profiles.get(&path)?;
                (profile.ssid == key.ssid).then_some((profile.used, path))
            })
            .collect();
        found.sort_by(|(a, first), (b, second)| (b, second.as_str()).cmp(&(a, first.as_str())));
        found.into_iter().map(|(_, path)| path).collect()
    }

    pub fn route(&self, key: &Key) -> Option<Route> {
        let (point, best) = self
            .points()
            .into_iter()
            .filter(|(_, point)| point.key == *key)
            .max_by_key(|(_, point)| point.strength)?;
        Some(Route {
            device: self.device()?.clone(),
            point,
            method: best.method,
            profiles: self.saved(key),
        })
    }

    /// The access point in use, also while joining.
    pub fn point(&self) -> Option<OwnedObjectPath> {
        let (_, device, wireless) = self.device?;
        path(wireless, "ActiveAccessPoint").or_else(|| {
            let active = path(device, "ActiveConnection")?;
            path(self.interface(&active, ACTIVE)?, "SpecificObject")
        })
    }

    fn current(&self, connectivity: u32) -> Option<Current> {
        let (_, device, _) = self.device?;
        let active = path(device, "ActiveConnection")?;
        let active = self.interface(&active, ACTIVE)?;
        let phase = match (get::<u32>(active, "State")?, connectivity) {
            (1, _) => Phase::Joining,
            (2, 2) => Phase::Portal,
            (2, 1 | 3) => Phase::Limited,
            (2, _) => Phase::Connected,
            _ => return None,
        };
        let point = self
            .point()
            .and_then(|path| Point::read(self.interface(&path, POINT)?));
        // A hidden network, or one that has just gone out of range.
        let (key, strength) = point.map_or_else(
            || {
                let name = get::<&str>(active, "Id").unwrap_or_default();
                let key = Key {
                    ssid: name.as_bytes().to_vec(),
                    access: Access::Other,
                };
                (key, 0)
            },
            |point| (point.key, point.strength),
        );
        Some(Current {
            network: Network {
                name: printable(&key.ssid),
                key,
                bars: bars(strength),
                saved: true,
            },
            phase,
        })
    }

    pub fn snapshot(&self, detailed: bool) -> Option<Snapshot> {
        let manager = self.interface(&ObjectPath::try_from(MANAGER).ok()?, NM)?;
        let state = get::<u32>(manager, "State")?;
        let connectivity = get::<u32>(manager, "Connectivity").unwrap_or_default();
        let on = |key| get::<bool>(manager, key).unwrap_or(true);
        let radio = match () {
            () if self.device.is_none() => Radio::Missing,
            () if !on("WirelessHardwareEnabled") => Radio::Blocked,
            () if !on("WirelessEnabled") => Radio::Off,
            () => Radio::On,
        };
        let current = self.current(connectivity);
        // 50 and 60 reach only this machine or this building.
        let limited = state < 70 || matches!(connectivity, 1..=3);
        let cable = get::<&str>(manager, "PrimaryConnectionType") == Some("802-3-ethernet");
        let link = match (state, &current) {
            (40, _) => Link::Joining,
            (50..=70, Some(current)) if !cable && current.phase != Phase::Joining => Link::Wifi {
                bars: current.network.bars,
                limited,
            },
            (50..=70, _) => Link::Cable { limited },
            (10..=30, _) => Link::Offline,
            _ => Link::Unknown,
        };
        let mut others: Vec<Network> = Vec::new();
        for (_, point) in self.points().into_iter().filter(|_| detailed) {
            if current
                .as_ref()
                .is_some_and(|current| current.network.key == point.key)
            {
                continue;
            }
            let bars = bars(point.strength);
            if let Some(known) = others.iter_mut().find(|other| other.key == point.key) {
                known.bars = known.bars.max(bars);
                continue;
            }
            others.push(Network {
                name: printable(&point.key.ssid),
                bars,
                saved: !self.saved(&point.key).is_empty(),
                key: point.key,
            });
        }
        sort(&mut others);
        Some(Snapshot {
            link,
            radio,
            current,
            others,
            searched: false,
        })
    }
}

/// Saved ones first, then the strongest.
pub fn sort(networks: &mut [Network]) {
    networks.sort_by_cached_key(|network| {
        (
            !network.saved,
            std::cmp::Reverse(network.bars),
            network.name.to_lowercase(),
            network.key.ssid.clone(),
            network.key.access != Access::Open,
        )
    });
}

/// Read a saved entry. Returns nothing for a cable or a VPN.
pub fn profile(settings: &HashMap<String, Properties>, account: Option<&str>) -> Option<Profile> {
    let wireless = settings.get("802-11-wireless")?;
    let connection = settings.get("connection")?;
    let people: Vec<String> = list(connection, "permissions");
    let own = account.is_some_and(|name| {
        people.len() == 1
            && people[0]
                .strip_prefix("user:")
                .is_some_and(|rest| rest.trim_end_matches(':') == name)
    });
    Some(Profile {
        ssid: list(wireless, "ssid"),
        used: get(connection, "timestamp").unwrap_or_default(),
        own,
    })
}
