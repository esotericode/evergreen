// SPDX-License-Identifier: GPL-3.0-or-later
//! One validated snapshot per reload. Never overwrite the user's file.
use serde::Deserialize;
use std::{
    env, fs,
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const LIMIT: u64 = 64 * 1024;

#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    pub terminal: Option<String>,
    pub wallpaper: Option<crate::wallpaper::Wallpaper>,
    pub quick_launch: Option<Vec<String>>,
}

pub(super) fn path() -> Option<PathBuf> {
    env::args_os()
        .skip_while(|arg| arg != "--settings-root")
        .nth(1)
        .or_else(|| env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .map(|root| root.join("evergreen/settings.toml"))
}

fn desktop_id(s: &str) -> bool {
    s.len() > ".desktop".len()
        && s.ends_with(".desktop")
        && !s.contains(['/', ':'])
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
}

impl Settings {
    pub fn initial() -> Self {
        let mut defaults =
            Self::parse(include_str!("../../defaults.toml")).expect("bundled defaults");
        // Keep old launch commands as fallbacks for omitted fields.
        defaults.terminal =
            env::var_os(super::PREFERENCE).map(|s| s.into_string().unwrap_or_default());
        if let Some(value) = env::var_os(crate::quick::PREFERENCE) {
            defaults.quick_launch = Some(
                value
                    .into_string()
                    .unwrap_or_default()
                    .split(':')
                    .take(3)
                    .map(str::to_owned)
                    .collect(),
            );
        }
        defaults
    }

    fn parse(text: &str) -> Result<Self, &'static str> {
        let settings: Self = toml::from_str(text).map_err(|_| "Invalid settings.toml")?;
        if settings
            .terminal
            .as_deref()
            .is_some_and(|id| !desktop_id(id))
        {
            return Err("Invalid terminal setting");
        }
        if let Some(ids) = &settings.quick_launch
            && (ids.len() > 3
                || ids
                    .iter()
                    .any(|id| !id.is_empty() && id != "@terminal" && !desktop_id(id)))
        {
            return Err("Invalid quick_launch setting");
        }
        Ok(settings)
    }

    fn read(path: &Path) -> Result<Self, &'static str> {
        let file = match fs::File::options()
            .read(true)
            .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
            .open(path)
        {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Ok(file) if file.metadata().is_ok_and(|m| m.is_file()) => file,
            _ => return Err("Cannot read settings.toml"),
        };
        let mut text = String::new();
        file.take(LIMIT + 1)
            .read_to_string(&mut text)
            .map_err(|_| "Cannot read settings.toml")?;
        if text.len() as u64 > LIMIT {
            return Err("Settings file too large");
        }
        Self::parse(&text)
    }

    pub fn reload(&mut self, path: Option<&Path>, defaults: &Self) -> Result<(), &'static str> {
        let next = Self::read(path.ok_or("Missing config directory")?)?;
        self.wallpaper = next.wallpaper.or(defaults.wallpaper);
        self.terminal = next.terminal.or_else(|| defaults.terminal.clone());
        self.quick_launch = next.quick_launch.or_else(|| defaults.quick_launch.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reload_is_atomic_and_deletion_restores_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let defaults = Settings::parse(include_str!("../../defaults.toml")).unwrap();
        let mut current = defaults.clone();
        fs::write(
            &path,
            "terminal = 'test.desktop'\nquick_launch = ['', '@terminal']\nwallpaper = 'drift'",
        )
        .unwrap();
        current.reload(Some(&path), &defaults).unwrap();
        for invalid in [
            "terminal =",
            "terminal = '../test.desktop'",
            "quick_launch = ['a', 'b']",
            "quick_launch = ['', '', '', '']",
            "wallpaper = '../photo.png'",
            "wallpaper = 'unknown'",
            "termial = 'other.desktop'",
            "terminal = 'x.desktop'\nquick_launch = 1",
        ] {
            fs::write(&path, invalid).unwrap();
            assert!(current.reload(Some(&path), &defaults).is_err());
            assert_eq!(current.wallpaper, Some(crate::wallpaper::Wallpaper::Drift));
            assert_eq!(current.terminal.as_deref(), Some("test.desktop"));
            assert_eq!(current.quick_launch.as_ref().unwrap(), &["", "@terminal"]);
        }
        fs::write(&path, " ".repeat(LIMIT as usize + 1)).unwrap();
        assert!(current.reload(Some(&path), &defaults).is_err());
        fs::remove_file(&path).unwrap();
        current.reload(Some(&path), &defaults).unwrap();
        assert!(current.terminal.is_none());
        assert_eq!(current.quick_launch, defaults.quick_launch);
        assert_eq!(
            current.wallpaper,
            Some(crate::wallpaper::Wallpaper::Daybreak)
        );
    }
}
