// SPDX-License-Identifier: GPL-3.0-or-later
//! The kernel's radio switch. BlueZ forgets that it was turned off when the
//! computer restarts. The system remembers this switch, and other desktops use
//! it too. On some laptops the adapter is gone while it is off.
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Switch {
    #[default]
    Open,
    /// Turned off by a program or a key, and open to change.
    Off,
    /// Turned off by a switch on the machine.
    Locked,
}

/// Where the kernel keeps it.
#[derive(Clone, Debug)]
pub struct Rfkill {
    pub switches: PathBuf,
    pub device: PathBuf,
}

impl Default for Rfkill {
    fn default() -> Self {
        Self {
            switches: "/sys/class/rfkill".into(),
            device: "/dev/rfkill".into(),
        }
    }
}

impl Rfkill {
    pub fn read(&self) -> Switch {
        let value = |path: &Path, name| fs::read_to_string(path.join(name)).unwrap_or_default();
        let switch = |path: &Path| match () {
            () if value(path, "hard").trim() == "1" => Switch::Locked,
            () if value(path, "soft").trim() == "1" => Switch::Off,
            () => Switch::Open,
        };
        fs::read_dir(&self.switches)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| value(path, "type").trim() == "bluetooth")
            .map(|path| switch(&path))
            .max()
            .unwrap_or_default()
    }

    /// Change it for every Bluetooth adapter. Whoever sits at the computer
    /// may.
    pub fn turn(&self, on: bool) -> io::Result<()> {
        const BLUETOOTH: u8 = 2;
        const CHANGE_ALL: u8 = 3;
        let event = [0, 0, 0, 0, BLUETOOTH, CHANGE_ALL, u8::from(!on), 0];
        OpenOptions::new()
            .write(true)
            .open(&self.device)?
            .write_all(&event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strictest_bluetooth_switch_counts() {
        let folder = tempfile::tempdir().unwrap();
        let add = |name: &str, kind: &str, soft: &str, hard: &str| {
            let path = folder.path().join(name);
            fs::create_dir(&path).unwrap();
            for (name, value) in [("type", kind), ("soft", soft), ("hard", hard)] {
                fs::write(path.join(name), format!("{value}\n")).unwrap();
            }
        };
        let rfkill = Rfkill {
            switches: folder.path().into(),
            device: folder.path().join("device"),
        };
        add("rfkill0", "wlan", "1", "1");
        add("rfkill1", "bluetooth", "0", "0");
        assert_eq!(rfkill.read(), Switch::Open);
        add("rfkill2", "bluetooth", "1", "0");
        assert_eq!(rfkill.read(), Switch::Off);
        add("rfkill3", "bluetooth", "0", "1");
        assert_eq!(rfkill.read(), Switch::Locked);
        // Never make a file where the device is missing.
        assert!(rfkill.turn(false).is_err());
        fs::write(&rfkill.device, "").unwrap();
        rfkill.turn(false).unwrap();
        assert_eq!(fs::read(&rfkill.device).unwrap(), [0, 0, 0, 0, 2, 3, 1, 0]);
    }
}
