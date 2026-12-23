// SPDX-License-Identifier: GPL-3.0-or-later
//! Read requested levels from the kernel. Only the active session's login1
//! object can change them. Keep a restore point for our own change alone.
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::time::timeout;
use zbus::Proxy;

#[derive(Debug, PartialEq)]
struct Device {
    name: String,
    inode: u64,
    max: u32,
}

struct Reading {
    device: Device,
    level: u32,
}

impl Reading {
    fn read(root: &Path) -> io::Result<Self> {
        // Multiple providers can refer to the same panel or to different
        // displays. Don't guess which one the user intended.
        let mut entries = fs::read_dir(root)?;
        let entry = entries.next().transpose()?.ok_or(io::ErrorKind::NotFound)?;
        if entries.next().is_some() {
            return Err(io::Error::other("ambiguous backlight"));
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        let dir = entry.path();
        let read = |file: &str| -> io::Result<u32> {
            fs::read_to_string(dir.join(file))?
                .trim()
                .parse()
                .map_err(io::Error::other)
        };
        let inode = fs::metadata(&dir)?.ino();
        let max = read("max_brightness")?;
        let level = read("brightness")?;
        if max == 0 || level > max || fs::metadata(dir)?.ino() != inode {
            return Err(io::Error::other("invalid backlight reading"));
        }
        Ok(Self {
            device: Device { name, inode, max },
            level,
        })
    }

    fn target(&self) -> Option<u32> {
        // Halve the requested level, never below ten percent of the range.
        // Already dim displays must not brighten or be switched off.
        let target = (self.level / 2).max(self.device.max.div_ceil(10));
        (target < self.level).then_some(target)
    }

    fn step(&self, up: bool) -> u32 {
        let increment = self.device.max.div_ceil(20);
        if up {
            self.level.saturating_add(increment).min(self.device.max)
        } else {
            // Never turn the panel off, or raise an already lower setting.
            self.level
                .saturating_sub(increment)
                .max(increment.min(self.level))
        }
    }

    fn percent(&self) -> u8 {
        ((u64::from(self.level) * 100 + u64::from(self.device.max) / 2)
            / u64::from(self.device.max)) as u8
    }

    fn still_dimmed(&self, current: &Self) -> bool {
        self.device == current.device && self.target() == Some(current.level)
    }
}

pub struct Backlight {
    root: PathBuf,
    login: Proxy<'static>,
    original: Option<Reading>,
}

impl Backlight {
    pub fn new(root: PathBuf, login: Proxy<'static>) -> Self {
        Self {
            root,
            login,
            original: None,
        }
    }

    pub fn pending(&self) -> bool {
        self.original.is_some()
    }

    async fn read(&self) -> io::Result<Reading> {
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || Reading::read(&root)).await?
    }

    pub async fn available(&self) -> bool {
        self.read().await.is_ok()
    }

    async fn set(&self, device: &Device, level: u32) -> io::Result<()> {
        timeout(Duration::from_millis(1200), async {
            self.login
                .call::<_, _, ()>("SetBrightness", &("backlight", device.name.as_str(), level))
                .await
                .map_err(io::Error::other)
        })
        .await??;
        Ok(())
    }

    pub async fn adjust(&mut self, up: bool) -> io::Result<u8> {
        let current = self.read().await?;
        // River can deliver the key before or after the idle resume. Both
        // orders must step from the same normal (pre-dim) level.
        let base = self
            .original
            .as_ref()
            .filter(|old| old.still_dimmed(&current))
            .unwrap_or(&current);
        let target = base.step(up);
        if target != current.level {
            self.set(&current.device, target).await?;
        }
        self.original = None;
        let actual = self.read().await?;
        if actual.device != current.device {
            return Err(io::Error::other("backlight replaced"));
        }
        Ok(actual.percent())
    }

    pub async fn dim(&mut self) -> io::Result<()> {
        if self.pending() {
            return Ok(());
        }
        let current = self.read().await?;
        if let Some(target) = current.target() {
            // Preserve the restore point even if a reply times out after
            // the provider accepted the change.
            self.original = Some(current);
            self.set(&self.original.as_ref().unwrap().device, target)
                .await?;
            eprintln!("idle display dimmed");
        }
        Ok(())
    }

    pub async fn restore(&mut self) -> io::Result<()> {
        if let Some(original) = &self.original {
            let current = self.read().await?;
            if original.still_dimmed(&current) {
                self.set(&original.device, original.level).await?;
                eprintln!("idle brightness restored");
            } else {
                eprintln!("backlight changed, keeping current level");
            }
            self.original = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_steps_preserve_fine_levels_and_never_switch_the_panel_off() {
        for (max, level, down, up, percent) in [
            (96_000, 45_200, 40_400, 50_000, 47),
            (100, 3, 3, 8, 3),
            (100, 8, 5, 13, 8),
            (1, 1, 1, 1, 100),
            (9, 0, 0, 1, 0),
            (
                u32::MAX,
                u32::MAX,
                u32::MAX - u32::MAX.div_ceil(20),
                u32::MAX,
                100,
            ),
        ] {
            let reading = Reading {
                device: Device {
                    name: "panel".into(),
                    inode: 1,
                    max,
                },
                level,
            };
            assert_eq!(
                (reading.step(false), reading.step(true), reading.percent()),
                (down, up, percent)
            );
        }
    }

    #[test]
    fn dimming_cannot_black_out_or_brighten_a_low_display() {
        for (max, level, expected) in [
            (1, 1, None),
            (100, 0, None),
            (100, 5, None),
            (100, 10, None),
            (101, 14, Some(11)),
            (96_000, 45_201, Some(22_600)),
        ] {
            let reading = Reading {
                device: Device {
                    name: "panel".into(),
                    inode: 1,
                    max,
                },
                level,
            };
            assert_eq!(reading.target(), expected);
        }
    }

    #[test]
    fn restore_only_the_original_device_at_the_level_we_requested() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let read = || Reading::read(root);
        assert!(read().is_err());
        let panel = root.join("panel");
        fs::create_dir(&panel).unwrap();
        fs::write(panel.join("max_brightness"), "1000\n").unwrap();
        let value = panel.join("brightness");
        for bad in ["", "1001", "bad"] {
            fs::write(&value, bad).unwrap();
            assert!(read().is_err());
        }
        fs::write(&value, "501").unwrap();
        let start = read().unwrap();
        fs::write(&value, "250").unwrap();
        assert!(start.still_dimmed(&read().unwrap()));
        fs::write(&value, "251").unwrap();
        assert!(!start.still_dimmed(&read().unwrap()));
        fs::write(&value, "250").unwrap();
        fs::create_dir(root.join("duplicate")).unwrap();
        assert!(read().is_err());
        fs::remove_dir(root.join("duplicate")).unwrap();
        fs::rename(panel, root.join("other")).unwrap();
        assert!(!start.still_dimmed(&read().unwrap()));
    }
}
