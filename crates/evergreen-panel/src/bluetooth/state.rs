// SPDX-License-Identifier: GPL-3.0-or-later
//! What BlueZ reports, reduced to what the taskbar shows.
use crate::objects::{Objects, Properties, get, line};
use std::{cmp::Reverse, collections::HashSet};
use zbus::{ObjectPath, OwnedObjectPath};

pub const BLUEZ: &str = "org.bluez";
pub const ADAPTER: &str = "org.bluez.Adapter1";
pub const DEVICE: &str = "org.bluez.Device1";
pub const BATTERY: &str = "org.bluez.Battery1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Radio {
    /// No adapter, or no service that could use it.
    #[default]
    Missing,
    /// A switch or a key on the machine turned it off.
    Blocked,
    Off,
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Headphones,
    Speaker,
    Mouse,
    Keyboard,
    Gamepad,
    Phone,
    Computer,
    Other,
}

impl Kind {
    /// BlueZ proposes the name of an icon.
    fn new(icon: &str) -> Self {
        match icon {
            "audio-headset" | "audio-headphones" => Self::Headphones,
            "audio-card" | "audio-speakers" | "multimedia-player" => Self::Speaker,
            "input-mouse" | "input-tablet" => Self::Mouse,
            "input-keyboard" => Self::Keyboard,
            "input-gaming" => Self::Gamepad,
            "phone" => Self::Phone,
            "computer" | "video-display" => Self::Computer,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub path: OwnedObjectPath,
    pub name: String,
    pub kind: Kind,
    pub connected: bool,
    /// In percent.
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub radio: Radio,
    /// The search that was asked for is running.
    pub searching: bool,
    /// Set up before, by name.
    pub known: Vec<Device>,
    /// New ones from the search, the nearest first.
    pub nearby: Vec<Device>,
}

/// The adapter in use. A second one only matters while the first is off.
pub fn adapter(objects: &Objects) -> Option<(&OwnedObjectPath, &Properties)> {
    objects
        .iter()
        .filter_map(|(path, interfaces)| Some((path, interfaces.get(ADAPTER)?)))
        .min_by_key(|(path, adapter)| (get(adapter, "Powered") != Some(true), path.as_str()))
}

/// While the search runs, add every device in range to those it found. They
/// lose their signal strength when it ends.
pub fn snapshot(
    objects: &Objects,
    searching: bool,
    found: &mut HashSet<OwnedObjectPath>,
) -> Snapshot {
    let Some((home, adapter)) = adapter(objects) else {
        return Snapshot::default();
    };
    let radio = match (get(adapter, "Powered"), get::<&str>(adapter, "PowerState")) {
        (Some(true), _) => Radio::On,
        (_, Some("off-blocked")) => Radio::Blocked,
        _ => Radio::Off,
    };
    let mut known = Vec::new();
    let mut nearby = Vec::new();
    for (path, interfaces) in objects {
        let Some(device) = interfaces.get(DEVICE) else {
            continue;
        };
        if get::<&ObjectPath<'_>>(device, "Adapter").is_none_or(|on| *on != **home) {
            continue;
        }
        let yes = |key| get(device, key) == Some(true);
        let strength = get::<i16>(device, "RSSI");
        if searching && strength.is_some() {
            found.insert(path.clone());
        }
        let connected = yes("Connected");
        let entry = Device {
            path: path.clone(),
            name: match line(get(device, "Alias").unwrap_or_default()) {
                name if name.trim().is_empty() => "Device without a name".into(),
                name => name,
            },
            kind: Kind::new(get(device, "Icon").unwrap_or_default()),
            connected,
            battery: interfaces
                .get(BATTERY)
                .and_then(|battery| get(battery, "Percentage"))
                .filter(|_| connected),
        };
        // A gamepad that was set up over its cable is trusted, not paired.
        if yes("Paired") || yes("Trusted") {
            known.push(entry);
        } else if found.contains(path) {
            // Beacons and the like have no name. Their alias is the address.
            let named = get::<&str>(device, "Name").is_some_and(|name| !name.trim().is_empty());
            if named && !yes("Blocked") && get(device, "Connectable") != Some(false) {
                nearby.push((strength.unwrap_or(i16::MIN), entry));
            }
        } else if connected {
            known.push(entry);
        }
    }
    known.sort_by_cached_key(|device| (device.name.to_lowercase(), device.path.to_string()));
    nearby.sort_by_cached_key(|(strength, device)| (Reverse(*strength), device.path.to_string()));
    Snapshot {
        radio,
        searching,
        known,
        nearby: nearby.into_iter().map(|(_, device)| device).collect(),
    }
}
