// SPDX-License-Identifier: GPL-3.0-or-later
//! Validate the whole snapshot on both external reload and graphical edits.
pub mod desktop;
pub mod field;
pub mod folders;
pub mod icons;
pub mod lists;
pub mod paste;
pub mod theme;
pub mod touchpad;
mod watch;
pub mod web;
use rustix::fs::{FlockOperation, OFlags, flock};
use serde::Deserialize;
use std::{
    env, fs,
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
pub use watch::Watch;

/// Status from the current session. A reader can only display it, never
/// request a brightness change through this file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PowerState {
    Battery,
    Plugged,
    NoBacklight,
    Blocked,
    Failed,
    #[default]
    Unavailable,
}

impl PowerState {
    pub const FILE: &str = "evergreen-dimming";

    pub const SLEEP_FILE: &str = "evergreen-automatic-sleep";

    pub const OFF_FILE: &str = "evergreen-screen-off";

    pub fn path(file: &str) -> Option<PathBuf> {
        env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .map(|path| path.join(file))
    }

    pub fn token(self) -> &'static str {
        match self {
            Self::Battery => "battery",
            Self::Plugged => "plugged",
            Self::NoBacklight => "no-backlight",
            Self::Blocked => "blocked",
            Self::Failed => "failed",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn read(path: Option<&Path>) -> Self {
        let state = path.and_then(|p| source(p, false).ok().flatten());
        [
            Self::Battery,
            Self::Plugged,
            Self::NoBacklight,
            Self::Blocked,
            Self::Failed,
        ]
        .into_iter()
        .find(|item| state.as_deref() == Some(item.token()))
        .unwrap_or_default()
    }
}
pub const QUICK_LAUNCH: &str = "EVERGREEN_QUICK_LAUNCH";
pub const TERMINAL: &str = "EVERGREEN_TERMINAL_DESKTOP";

pub type Slots = [String; 3];
type ShortcutArray = toml::Spanned<Vec<toml::Spanned<String>>>;

mod pictures;
pub use pictures::{Import, Wallpaper};

const LIMIT: u64 = 64 * 1024;

#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    terminal: Option<toml::Spanned<String>>,
    schema_version: Option<u32>,
    wallpaper: Option<toml::Spanned<Wallpaper>>,
    app_color_scheme: Option<toml::Spanned<AppColors>>,
    quick_launch: Option<ShortcutArray>,
    tap_to_click: Option<toml::Spanned<bool>>,
    automatic_lock: Option<toml::Spanned<bool>>,
    idle_lock_minutes: Option<toml::Spanned<u8>>,
    dim_battery_seconds: Option<toml::Spanned<u16>>,
    dim_plugged_seconds: Option<toml::Spanned<u16>>,
    off_battery_seconds: Option<toml::Spanned<u16>>,
    off_plugged_seconds: Option<toml::Spanned<u16>>,
    sleep_battery_seconds: Option<toml::Spanned<u16>>,
    sleep_plugged_seconds: Option<toml::Spanned<u16>>,
}

/// A preference for applications that follow the desktop.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AppColors {
    #[default]
    Dark,
    Light,
}

impl AppColors {
    fn key(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// Independent inactivity timers. Zero means Never.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    pub dim: Delays,
    pub off: Delays,
    pub sleep: Delays,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Delays {
    pub battery: u16,
    pub plugged: u16,
}

impl Delays {
    pub const DIM: [u16; 6] = [30, 60, 120, 300, 600, 0];

    pub const SLEEP: [u16; 8] = [60, 120, 300, 600, 900, 1800, 3600, 0];

    pub const OFF: [u16; 9] = [30, 60, 120, 300, 600, 900, 1800, 3600, 0];

    pub fn delay(self, on_battery: bool) -> Option<u32> {
        let seconds = if on_battery {
            self.battery
        } else {
            self.plugged
        };
        (seconds != 0).then(|| u32::from(seconds) * 1000)
    }
}

/// Zero disables the inactivity timer alone. Manual-only mode remembers
/// the chosen timeout, so switching back restores the previous behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenLock {
    pub automatic: bool,
    pub idle_minutes: u8,
}

impl ScreenLock {
    pub const MINUTES: [u8; 8] = [1, 2, 5, 10, 15, 30, 60, 0];

    pub fn idle_ms(self) -> Option<u32> {
        (self.automatic && self.idle_minutes != 0).then(|| u32::from(self.idle_minutes) * 60_000)
    }
}

impl Default for ScreenLock {
    fn default() -> Self {
        Self {
            automatic: true,
            idle_minutes: 5,
        }
    }
}

fn config_home(redirect: Option<std::ffi::OsString>) -> Option<PathBuf> {
    redirect
        .or_else(|| env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
}

pub fn path() -> Option<PathBuf> {
    let redirect = env::args_os()
        .skip_while(|arg| arg != "--settings-root")
        .nth(1);
    config_home(redirect).map(|root| root.join("evergreen/settings.toml"))
}

/// Whether a desktop ID can be stored in a preference.
pub fn desktop_id(s: &str) -> bool {
    s.len() > ".desktop".len()
        && s.ends_with(".desktop")
        && !s.contains(['/', ':'])
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
}

impl Settings {
    pub fn initial() -> Self {
        let mut defaults = Self::parse(include_str!("../defaults.toml")).expect("bundled defaults");
        // Keep old launch commands as fallbacks for omitted fields.
        defaults.terminal = env::var_os(TERMINAL)
            .map(|s| toml::Spanned::new(0..0, s.into_string().unwrap_or_default()));
        if let Some(value) = env::var_os(QUICK_LAUNCH) {
            defaults.quick_launch = Some(toml::Spanned::new(
                0..0,
                value
                    .into_string()
                    .unwrap_or_default()
                    .split(':')
                    .take(3)
                    .map(|s| toml::Spanned::new(0..0, s.to_owned()))
                    .collect(),
            ));
        }
        defaults
    }

    fn parse(text: &str) -> Result<Self, &'static str> {
        let settings: Self = toml::from_str(text).map_err(|_| "Invalid settings.toml")?;
        if settings.schema_version.is_some_and(|version| version != 1) {
            return Err("Unsupported settings version");
        }
        if settings.terminal().is_some_and(|id| !desktop_id(id)) {
            return Err("Invalid terminal setting");
        }
        if let Some(ids) = &settings.quick_launch
            && (ids.get_ref().len() > 3 || ids.get_ref().iter().any(|id| !valid_slot(id.get_ref())))
        {
            return Err("Invalid quick_launch setting");
        }
        if !ScreenLock::MINUTES.contains(&settings.screen_lock().idle_minutes) {
            return Err("Invalid idle_lock_minutes");
        }
        let power = settings.power();
        for (delays, allowed) in [
            (power.dim, &Delays::DIM[..]),
            (power.off, &Delays::OFF[..]),
            (power.sleep, &Delays::SLEEP[..]),
        ] {
            if !allowed.contains(&delays.battery) || !allowed.contains(&delays.plugged) {
                return Err("Invalid power timeout");
            }
        }
        Ok(settings)
    }

    pub fn power(&self) -> Power {
        let seconds = |v: &Option<toml::Spanned<u16>>| v.as_ref().map_or(0, |v| *v.get_ref());
        Power {
            dim: Delays {
                battery: seconds(&self.dim_battery_seconds),
                plugged: seconds(&self.dim_plugged_seconds),
            },
            sleep: Delays {
                battery: seconds(&self.sleep_battery_seconds),
                plugged: seconds(&self.sleep_plugged_seconds),
            },
            off: Delays {
                battery: seconds(&self.off_battery_seconds),
                plugged: seconds(&self.off_plugged_seconds),
            },
        }
    }

    pub fn screen_lock(&self) -> ScreenLock {
        let mut lock = ScreenLock::default();
        if let Some(value) = &self.automatic_lock {
            lock.automatic = *value.get_ref();
        }
        if let Some(value) = &self.idle_lock_minutes {
            lock.idle_minutes = *value.get_ref();
        }
        lock
    }

    pub fn tapping(&self) -> Option<bool> {
        self.tap_to_click.as_ref().map(|v| *v.get_ref())
    }

    pub fn shortcuts(&self) -> Option<Slots> {
        let slots = self.quick_launch.as_ref()?.get_ref();
        Some(std::array::from_fn(|index| {
            slots
                .get(index)
                .map(|slot| slot.get_ref().clone())
                .unwrap_or_default()
        }))
    }

    pub fn terminal(&self) -> Option<&str> {
        self.terminal.as_ref().map(|v| v.get_ref().as_str())
    }

    pub fn app_colors(&self) -> AppColors {
        self.app_color_scheme
            .as_ref()
            .map(|v| *v.get_ref())
            .unwrap_or_default()
    }

    pub fn picture(&self) -> Wallpaper {
        self.wallpaper
            .as_ref()
            .map(|value| *value.get_ref())
            .unwrap_or_default()
    }

    pub fn reload(&mut self, path: Option<&Path>, defaults: &Self) -> Result<(), &'static str> {
        let text = source(path.ok_or("Missing config directory")?, false)?;
        let next = Self::parse(text.as_deref().unwrap_or_default())?;
        self.app_color_scheme = next.app_color_scheme;
        self.wallpaper = next.wallpaper.or_else(|| defaults.wallpaper.clone());
        self.terminal = next.terminal.or_else(|| defaults.terminal.clone());
        self.quick_launch = next.quick_launch.or_else(|| defaults.quick_launch.clone());
        self.tap_to_click = next.tap_to_click;
        self.automatic_lock = next.automatic_lock;
        self.idle_lock_minutes = next.idle_lock_minutes;
        self.dim_battery_seconds = next.dim_battery_seconds;
        self.dim_plugged_seconds = next.dim_plugged_seconds;
        self.off_battery_seconds = next.off_battery_seconds;
        self.off_plugged_seconds = next.off_plugged_seconds;
        self.sleep_battery_seconds = next.sleep_battery_seconds;
        self.sleep_plugged_seconds = next.sleep_plugged_seconds;
        Ok(())
    }
}

const SYNC_FAILED: &str = "Check saved settings";
const WRITE_FAILED: &str = "Could not save settings";
const CONFLICT: &str = "Settings changed. Try again.";

// These messages also have to fit above the favorites in Start.
fn write_error(error: io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => "No space to save",
        io::ErrorKind::ReadOnlyFilesystem | io::ErrorKind::PermissionDenied => {
            "Cannot write settings"
        }
        _ => WRITE_FAILED,
    }
}

fn source(path: &Path, editing: bool) -> Result<Option<String>, &'static str> {
    let mut flags = OFlags::NONBLOCK;
    if editing {
        flags |= OFlags::NOFOLLOW;
    }
    let file = match fs::File::options()
        .read(true)
        .write(editing)
        .custom_flags(flags.bits() as i32)
        .open(path)
    {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(file)
            if file.metadata().is_ok_and(|m| {
                m.is_file() && (!editing || (m.nlink() == 1 && !m.permissions().readonly()))
            }) =>
        {
            file
        }
        Err(error) if editing => return Err(write_error(error)),
        Ok(_) if editing => return Err("Cannot write settings"),
        _ => return Err("Cannot read settings file"),
    };
    let mut text = String::new();
    file.take(LIMIT + 1)
        .read_to_string(&mut text)
        .map_err(|_| "Cannot read settings file")?;
    if text.len() as u64 > LIMIT {
        return Err("Settings file too large");
    }
    Ok(Some(text))
}

pub fn save_app_colors(expected: AppColors, next: AppColors) -> Result<(), &'static str> {
    edit_at(
        &path().ok_or("Missing config directory")?,
        Change::AppColors(expected, next),
    )
}

pub fn save_power(expected: Power, next: Power) -> Result<(), &'static str> {
    edit_at(
        &path().ok_or("Missing config directory")?,
        Change::Power(expected, next),
    )
}

pub fn save_screen_lock(expected: ScreenLock, next: ScreenLock) -> Result<(), &'static str> {
    edit_at(
        &path().ok_or("Missing config directory")?,
        Change::ScreenLock(expected, next),
    )
}

pub fn save_tapping(expected: Option<bool>, next: bool) -> Result<(), &'static str> {
    edit_at(
        &path().ok_or("Missing config directory")?,
        Change::Tapping(expected, next),
    )
}

pub fn save_wallpaper(expected: Wallpaper, next: Wallpaper) -> Result<(), &'static str> {
    let path = path().ok_or("Missing config directory")?;
    save_at(&path, expected, next)
}

fn save_at(path: &Path, expected: Wallpaper, next: Wallpaper) -> Result<(), &'static str> {
    edit_at(path, Change::Wallpaper(expected, next))
}

pub fn save_terminal(expected: Option<&str>, next: Option<&str>) -> Result<(), &'static str> {
    let path = path().ok_or("Missing config directory")?;
    if let Some(id) = next
        && !desktop::installed(freedesktop_desktop_entry::default_paths(), Some(id), true)
            .any(|app| app.terminal && app.id() == id)
    {
        return Err("Terminal unavailable. Choose another.");
    }
    edit_at(&path, Change::Terminal(expected, next))
}

fn valid_slot(id: &str) -> bool {
    id.is_empty() || id == "@terminal" || desktop_id(id)
}

pub fn save_shortcuts(expected: &Slots, next: &Slots) -> Result<(), &'static str> {
    let path = path().ok_or("Missing config directory")?;
    let defaults = Settings::initial().shortcuts().unwrap_or_default();
    // Keep old missing entries in place, but never silently pin a new stale ID.
    let needs_app =
        |i: usize| next[i] != expected[i] && !next[i].is_empty() && next[i] != "@terminal";
    if (0..3).any(needs_app) {
        let apps = desktop::choices(freedesktop_desktop_entry::default_paths(), None);
        if (0..3).any(|i| needs_app(i) && !apps.apps.iter().any(|app| app.id == next[i])) {
            return Err("App unavailable. Choose another.");
        }
    }
    edit_at(&path, Change::Shortcuts(expected, next, &defaults))
}

// All supported strings exclude control characters.
fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

// Only splice the individual values that changed. In particular, keep
// comments attached to each slot, even when appending to a short array.
fn shortcut_text(text: &str, old: Option<&ShortcutArray>, next: &Slots) -> String {
    let Some(old) = old else {
        return format!("[{}]", next.each_ref().map(|id| quote(id)).join(", "));
    };
    let range = old.span();
    let slot_values = old.get_ref();
    let mut array = text[range.clone()].to_owned();
    let extra = &next[slot_values.len()..];
    if let Some(last) = extra.iter().rposition(|s| !s.is_empty()) {
        let tail = slot_values.last().map_or(1, |v| v.span().end - range.start);
        // Only comments and punctuation can follow the last parsed value.
        let has_comma = array[tail..]
            .lines()
            .any(|line| line.trim_start().starts_with(','));
        if !slot_values.is_empty() && !has_comma {
            array.insert(tail, ',');
        }
        let mut append = extra[..=last]
            .iter()
            .map(|s| quote(s))
            .collect::<Vec<_>>()
            .join(", ");
        if array[..array.len() - 1].ends_with(',') {
            append.insert(0, ' ');
        }
        array.insert_str(array.len() - 1, &append);
    }
    for (old, id) in slot_values.iter().zip(next).rev() {
        if old.get_ref() != id {
            array.replace_range(
                old.span().start - range.start..old.span().end - range.start,
                &quote(id),
            );
        }
    }
    array
}

enum Change<'a> {
    AppColors(AppColors, AppColors),
    Power(Power, Power),
    ScreenLock(ScreenLock, ScreenLock),
    Tapping(Option<bool>, bool),
    Wallpaper(Wallpaper, Wallpaper),
    Terminal(Option<&'a str>, Option<&'a str>),
    Shortcuts(&'a Slots, &'a Slots, &'a Slots),
}

fn lock_directory(dir: &Path) -> Result<fs::File, &'static str> {
    fs::create_dir_all(dir).map_err(write_error)?;
    // The file itself changes inode on every save. Serialize cooperating
    // writers on the directory, including first creation.
    let directory = fs::File::open(dir).map_err(write_error)?;
    // Start and Settings can save at the same moment, into different files.
    // Neither holds the lock for long.
    for _ in 0..20 {
        match flock(&directory, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => return Ok(directory),
            Err(rustix::io::Errno::WOULDBLOCK) => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(error) => return Err(write_error(error.into())),
        }
    }
    Err(CONFLICT)
}

fn edit_at(path: &Path, change: Change<'_>) -> Result<(), &'static str> {
    let dir = path.parent().ok_or(WRITE_FAILED)?;
    let directory = lock_directory(dir)?;
    let original = source(path, true)?;
    let mut updated = original.clone().unwrap_or_default();
    let settings = Settings::parse(&updated)?;
    let mut edits = Vec::with_capacity(3);
    if settings.schema_version.is_none() {
        edits.push(("schema_version", None, Some("1".into())));
    }
    let edit = match change {
        Change::AppColors(expected, next) if settings.app_colors() == expected => (
            "app_color_scheme",
            settings.app_color_scheme.as_ref().map(|v| v.span()),
            Some(quote(next.key())),
        ),
        Change::Power(expected, next) if settings.power() == expected => {
            for (key, old, seconds) in [
                (
                    "dim_battery_seconds",
                    &settings.dim_battery_seconds,
                    next.dim.battery,
                ),
                (
                    "dim_plugged_seconds",
                    &settings.dim_plugged_seconds,
                    next.dim.plugged,
                ),
                (
                    "off_battery_seconds",
                    &settings.off_battery_seconds,
                    next.off.battery,
                ),
                (
                    "off_plugged_seconds",
                    &settings.off_plugged_seconds,
                    next.off.plugged,
                ),
                (
                    "sleep_battery_seconds",
                    &settings.sleep_battery_seconds,
                    next.sleep.battery,
                ),
            ] {
                edits.push((
                    key,
                    old.as_ref().map(|v| v.span()),
                    Some(seconds.to_string()),
                ));
            }
            (
                "sleep_plugged_seconds",
                settings.sleep_plugged_seconds.as_ref().map(|v| v.span()),
                Some(next.sleep.plugged.to_string()),
            )
        }
        Change::ScreenLock(expected, next) if settings.screen_lock() == expected => {
            edits.push((
                "automatic_lock",
                settings.automatic_lock.as_ref().map(|v| v.span()),
                Some(next.automatic.to_string()),
            ));
            (
                "idle_lock_minutes",
                settings.idle_lock_minutes.as_ref().map(|v| v.span()),
                Some(next.idle_minutes.to_string()),
            )
        }
        Change::Tapping(expected, next) if settings.tapping() == expected => (
            "tap_to_click",
            settings.tap_to_click.as_ref().map(|v| v.span()),
            Some(next.to_string()),
        ),
        Change::Wallpaper(expected, next) if settings.picture() == expected => (
            "wallpaper",
            settings.wallpaper.as_ref().map(|v| v.span()),
            Some(quote(&next.key())),
        ),
        Change::Terminal(expected, next) if settings.terminal() == expected => {
            if next.is_some_and(|id| !desktop_id(id)) {
                return Err("Invalid terminal setting");
            }
            (
                "terminal",
                settings.terminal.as_ref().map(|v| v.span()),
                next.map(quote),
            )
        }
        Change::Shortcuts(expected, next, defaults)
            if settings.shortcuts().as_ref().unwrap_or(defaults) == expected =>
        {
            if !next.iter().all(|id| valid_slot(id)) {
                return Err("Invalid quick_launch setting");
            }
            (
                "quick_launch",
                settings.quick_launch.as_ref().map(|v| v.span()),
                Some(shortcut_text(
                    &updated,
                    settings.quick_launch.as_ref(),
                    next,
                )),
            )
        }
        _ => return Err(CONFLICT),
    };
    edits.push(edit);
    // Replace existing values from the end, then append missing keys.
    // All fields on the edited page are validated and published as one snapshot.
    edits.sort_by_key(|(_, span, _)| std::cmp::Reverse(span.as_ref().map(|r| r.start)));
    let newline = if updated.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    for (key, span, value) in edits {
        if let Some(range) = &span {
            if let Some(value) = &value {
                updated.replace_range(range.clone(), value);
            } else {
                // Automatic means omission. Preserve a trailing comment and
                // handle quoted keys and even multiline string values.
                let start = updated[..range.start].rfind('\n').map_or(0, |i| i + 1);
                let line = updated[range.end..]
                    .split_inclusive('\n')
                    .next()
                    .unwrap_or_default();
                let end = range.end
                    + if line.trim().is_empty() {
                        line.len()
                    } else {
                        0
                    };
                updated.replace_range(start..end, "");
            }
        } else if let Some(value) = value {
            append(&mut updated, key, &value, newline);
        }
    }
    if updated.len() as u64 > LIMIT {
        return Err("Settings file too large");
    }
    let saved = Settings::parse(&updated)?;
    match change {
        Change::AppColors(_, next) if saved.app_colors() == next => (),
        Change::Power(_, next) if saved.power() == next => (),
        Change::ScreenLock(_, next) if saved.screen_lock() == next => (),
        Change::Tapping(_, next) if saved.tapping() == Some(next) => (),
        Change::Wallpaper(_, next) if saved.picture() == next => (),
        Change::Terminal(_, next) if saved.terminal() == next => (),
        Change::Shortcuts(_, next, _) if saved.shortcuts().as_ref() == Some(next) => (),
        _ => return Err(WRITE_FAILED),
    }
    let stage = stage_text(dir, &updated)?;
    publish(path, original.as_deref(), stage)?;
    directory.sync_all().map_err(|_| SYNC_FAILED)
}

fn append(text: &mut String, key: &str, value: &str, newline: &str) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push_str(newline);
    }
    text.push_str(key);
    text.push_str(" = ");
    text.push_str(value);
    text.push_str(newline);
}

fn stage_text(dir: &Path, updated: &str) -> Result<tempfile::NamedTempFile, &'static str> {
    let mut stage = tempfile::NamedTempFile::new_in(dir).map_err(write_error)?;
    stage.write_all(updated.as_bytes()).map_err(write_error)?;
    stage.as_file().sync_all().map_err(write_error)?;
    Ok(stage)
}

fn publish(
    path: &Path,
    original: Option<&str>,
    stage: tempfile::NamedTempFile,
) -> Result<(), &'static str> {
    // An external editor may not participate in our lock. Recheck its
    // bytes immediately before rename and never clobber a new file.
    if let Some(text) = original {
        if source(path, true)?.as_deref() != Some(text) {
            return Err(CONFLICT);
        }
        stage.persist(path).map_err(|e| write_error(e.error))?;
    } else {
        stage.persist_noclobber(path).map_err(|e| {
            if e.error.kind() == io::ErrorKind::AlreadyExists {
                CONFLICT
            } else {
                write_error(e.error)
            }
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_explains_storage_failures() {
        use io::ErrorKind::*;
        for kind in [StorageFull, QuotaExceeded] {
            assert_eq!(write_error(kind.into()), "No space to save");
        }
        for kind in [PermissionDenied, ReadOnlyFilesystem] {
            assert_eq!(write_error(kind.into()), "Cannot write settings");
        }
    }

    #[test]
    fn app_colors_default_to_dark_and_keep_the_last_valid_choice() {
        use AppColors::*;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let defaults = Settings::initial();
        let mut settings = defaults.clone();
        assert_eq!(defaults.app_colors(), Dark);
        let other = "wallpaper = 'lagoon' # keep\ntap_to_click = true\n";
        fs::write(&path, other).unwrap();
        edit_at(&path, Change::AppColors(Dark, Light)).unwrap();
        assert_eq!(
            edit_at(&path, Change::AppColors(Dark, Light)),
            Err(CONFLICT)
        );
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains(other));
        settings.reload(Some(&path), &defaults).unwrap();
        assert_eq!(settings.app_colors(), Light);
        fs::write(&path, saved.replace("light", "unknown")).unwrap();
        assert!(settings.reload(Some(&path), &defaults).is_err());
        assert_eq!(settings.app_colors(), Light);
        fs::remove_file(&path).unwrap();
        settings.reload(Some(&path), &defaults).unwrap();
        assert_eq!(settings.app_colors(), Dark);
    }

    #[test]
    fn power_timers_are_opt_in_and_edits_preserve_lock_choices() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let initial = Settings::default().power();
        assert_eq!(
            (initial.dim.delay(false), initial.dim.delay(true)),
            (None, None)
        );
        assert_eq!(initial.off, Delays::default());
        assert_eq!(initial.sleep, Delays::default());
        let next = Power {
            dim: Delays {
                battery: 30,
                plugged: 600,
            },
            sleep: Delays {
                battery: 120,
                plugged: 0,
            },
            off: Delays {
                battery: 300,
                plugged: 3600,
            },
        };
        assert_eq!(next.off.delay(false), Some(3_600_000));
        assert_eq!(
            (next.dim.delay(true), next.dim.delay(false)),
            (Some(30_000), Some(600_000))
        );
        fs::write(
            &path,
            "dim_plugged_seconds = 0 # AC\nautomatic_lock = false\nidle_lock_minutes = 10\n",
        )
        .unwrap();
        edit_at(&path, Change::Power(initial, next)).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("600 # AC"));
        let settings = Settings::parse(&text).unwrap();
        assert_eq!(settings.power(), next);
        assert_eq!(
            settings.screen_lock(),
            ScreenLock {
                automatic: false,
                idle_minutes: 10
            }
        );
        assert_eq!(
            edit_at(&path, Change::Power(initial, initial)),
            Err(CONFLICT)
        );
        assert!(Settings::parse("sleep_plugged_seconds = 30").is_err());
        for bad in ["-1", "20", "65536", "false"] {
            assert!(Settings::parse(&format!("sleep_battery_seconds = {bad}")).is_err());
            assert!(Settings::parse(&format!("off_plugged_seconds = {bad}")).is_err());
            assert!(Settings::parse(&format!("dim_battery_seconds = {bad}")).is_err());
        }
    }

    #[test]
    fn lock_defaults_and_invalid_external_edits_preserve_protection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let defaults = Settings::default();
        let mut settings = Settings::default();
        assert_eq!(settings.screen_lock().idle_ms(), Some(300_000));
        for text in [
            "idle_lock_minutes = -1",
            "idle_lock_minutes = 3",
            "automatic_lock = 0",
            "automatic_lock = false\nwallpaper = 'broken'",
            "idle_lock_minutes = 'never'",
        ] {
            fs::write(&path, text).unwrap();
            assert!(settings.reload(Some(&path), &defaults).is_err());
            assert_eq!(settings.screen_lock(), ScreenLock::default());
        }
        fs::write(&path, "idle_lock_minutes = 0").unwrap();
        settings.reload(Some(&path), &defaults).unwrap();
        assert!(settings.screen_lock().automatic);
        assert_eq!(settings.screen_lock().idle_ms(), None);
        fs::remove_file(&path).unwrap();
        settings.reload(Some(&path), &defaults).unwrap();
        assert_eq!(settings.screen_lock(), ScreenLock::default());
    }

    #[test]
    fn lock_and_timeout_are_one_edit_preserving_other_settings_and_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let manual = ScreenLock {
            automatic: false,
            idle_minutes: 15,
        };
        assert_eq!(manual.idle_ms(), None);
        let default = ScreenLock::default();
        for source in [
            "",
            "automatic_lock = true\r\nidle_lock_minutes = 5 # delay\r\n",
            "idle_lock_minutes = 5 # delay\r\nautomatic_lock = true\r\n",
        ] {
            fs::write(&path, format!("{source}tap_to_click = true # keep")).unwrap();
            edit_at(&path, Change::ScreenLock(default, manual)).unwrap();
            let saved = fs::read_to_string(&path).unwrap();
            assert!(saved.contains("tap_to_click = true # keep"));
            if !source.is_empty() {
                assert!(saved.contains("15 # delay\r\n"));
            }
            assert_eq!(Settings::parse(&saved).unwrap().screen_lock(), manual);
            assert_eq!(
                edit_at(&path, Change::ScreenLock(default, manual)),
                Err(CONFLICT)
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), saved);
            edit_at(&path, Change::ScreenLock(manual, default)).unwrap();
        }
    }

    #[test]
    fn shortcut_edits_preserve_comments_gaps_and_other_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let slots = |ids: [&str; 3]| ids.map(str::to_owned);
        let defaults = slots(["one.desktop", "", "@terminal"]);
        let save =
            |old: &Slots, next: &Slots| edit_at(&path, Change::Shortcuts(old, next, &defaults));
        let next = slots(["", "two.desktop", "@terminal"]);
        save(&defaults, &next).unwrap();
        let read = || fs::read_to_string(&path).unwrap();
        assert_eq!(
            read(),
            "schema_version = 1\nquick_launch = [\"\", \"two.desktop\", \"@terminal\"]\n"
        );
        assert_eq!(save(&defaults, &next), Err(CONFLICT));
        let legacy = "wallpaper = 'drift'\r\n'quick_launch' = [\r\n  'one.desktop', # first\r\n  '', # keep gap\r\n  '@terminal',\r\n] # slots";
        fs::write(&path, legacy).unwrap();
        save(&defaults, &next).unwrap();
        assert_eq!(
            read(),
            legacy
                .replace("'one.desktop'", "\"\"")
                .replace("''", "\"two.desktop\"")
                + "\r\nschema_version = 1\r\n"
        );
        let before = read();
        assert!(save(&next, &slots(["../bad.desktop", "", ""])).is_err());
        assert_eq!(read(), before);
    }

    #[test]
    fn extending_a_short_array_preserves_its_existing_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let next = ["a.desktop", "", "b\"c.desktop"].map(str::to_owned);
        for array in [
            "[]",
            "[ # value, here\n]",
            "['a.desktop']",
            "['a.desktop',]",
            "['a.desktop' # keep\n]",
            "['a.desktop', # keep\n]",
            "['a.desktop' # keep\n , # trailing\n]",
        ] {
            let text = format!("quick_launch = {array}\n");
            fs::write(&path, &text).unwrap();
            let old = Settings::parse(&text).unwrap().shortcuts().unwrap();
            edit_at(&path, Change::Shortcuts(&old, &next, &Slots::default())).unwrap();
            let updated = fs::read_to_string(&path).unwrap();
            assert_eq!(updated.matches('#').count(), text.matches('#').count());
            assert_eq!(
                Settings::parse(&updated).unwrap().shortcuts().unwrap(),
                next
            );
        }
    }

    #[test]
    fn terminal_edits_preserve_other_fields_and_reset_to_omission() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        let edit = |old, new| edit_at(&file, Change::Terminal(old, new));
        let first = Some("a.desktop");
        edit(None, first).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "schema_version = 1\nterminal = \"a.desktop\"\n"
        );
        let id = Some("b\"\\c.desktop");
        let extra = "quick_launch = [\r\n '@terminal', # keep\r\n]\r\n";
        fs::write(
            &file,
            format!("{extra}'terminal' = '''a.desktop''' # old\r\n"),
        )
        .unwrap();
        edit(first, id).unwrap();
        save_at(&file, Wallpaper::Daybreak, Wallpaper::Drift).unwrap();
        let updated = fs::read_to_string(&file).unwrap();
        assert_eq!(Settings::parse(&updated).unwrap().terminal(), id);
        assert_eq!(edit(first, None), Err(CONFLICT));
        assert_eq!(
            edit(id, Some("../bad.desktop")),
            Err("Invalid terminal setting")
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), updated);
        edit(id, None).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("{extra} # old\r\nschema_version = 1\r\nwallpaper = \"drift\"\r\n")
        );
    }

    #[test]
    fn picker_creates_a_private_profile_and_migrates_legacy_values_in_place() {
        use Wallpaper::*;
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("evergreen/settings.toml");
        save_at(&file, Daybreak, Summit).unwrap();
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o077, 0);
        let read = || fs::read_to_string(&file).unwrap();
        assert_eq!(read(), "schema_version = 1\nwallpaper = \"summit\"\n");
        let legacy = "# wallpaper = 'decoy'\r\nquick_launch = [\r\n  'a.desktop', # keep\r\n]\r\n'wallpaper'  =  'drift' # original";
        fs::write(&file, legacy).unwrap();
        save_at(&file, Drift, Lagoon).unwrap();
        assert_eq!(
            read(),
            legacy.replace("'drift'", "\"lagoon\"") + "\r\nschema_version = 1\r\n"
        );
        for next in Wallpaper::ALL {
            let old = Settings::parse(&read()).unwrap().picture();
            save_at(&file, old, next).unwrap();
            assert_eq!(Settings::parse(&read()).unwrap().picture(), next);
            assert_eq!(read().matches("schema_version").count(), 1);
        }
    }

    #[test]
    fn picker_leaves_invalid_linked_and_read_only_files_alone() {
        use Wallpaper::*;
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("settings.toml");
        for text in [
            "schema_version = 2",
            "quick_launch = [",
            "wallpaper = 'missing'",
            "unknown = 1",
            "terminal = '../x.desktop'",
            &" ".repeat(LIMIT as usize),
        ] {
            fs::write(&file, text).unwrap();
            assert!(save_at(&file, Daybreak, Drift).is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), text);
        }
        fs::write(&file, "# keep").unwrap();
        let link = root.path().join("other");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(save_at(&link, Daybreak, Drift).is_err());
        assert!(link.is_symlink());
        fs::remove_file(&link).unwrap();
        fs::hard_link(&file, &link).unwrap();
        assert!(save_at(&file, Daybreak, Drift).is_err());
        fs::remove_file(&link).unwrap();
        let mut perms = fs::metadata(&file).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&file, perms).unwrap();
        assert_eq!(source(&file, false).unwrap().as_deref(), Some("# keep"));
        assert_eq!(
            save_at(&file, Daybreak, Drift),
            Err("Cannot write settings")
        );
        assert_eq!(fs::read_to_string(file).unwrap(), "# keep");
    }

    #[test]
    fn tapping_preserves_other_settings_and_rejects_stale_or_invalid_writes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let defaults = Settings::initial();
        let mut settings = Settings::default();
        assert_eq!(defaults.tapping(), None);
        let original = "wallpaper = 'drift'\ntap_to_click = false # local\n";
        fs::write(&path, original).unwrap();
        assert_eq!(edit_at(&path, Change::Tapping(None, true)), Err(CONFLICT));
        edit_at(&path, Change::Tapping(Some(false), true)).unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .starts_with(&original.replace("false", "true"))
        );
        settings.reload(Some(&path), &defaults).unwrap();
        assert_eq!(settings.tapping(), Some(true));
        fs::write(&path, "tap_to_click = 'yes'").unwrap();
        assert!(settings.reload(Some(&path), &defaults).is_err());
        assert!(edit_at(&path, Change::Tapping(Some(true), false)).is_err());
        assert_eq!(settings.tapping(), Some(true));
        fs::remove_file(&path).unwrap();
        settings.reload(Some(&path), &defaults).unwrap();
        assert_eq!(settings.tapping(), None);
        edit_at(&path, Change::Tapping(None, false)).unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("tap_to_click = false")
        );
    }

    #[test]
    fn picker_merges_independent_changes_and_rejects_a_racing_writer() {
        use Wallpaper::*;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let staged = || tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        let fresh = "terminal = 'latest.desktop' # current";
        fs::write(&path, fresh).unwrap();
        assert_eq!(publish(&path, None, staged()), Err(CONFLICT));
        assert_eq!(publish(&path, Some("# stale"), staged()), Err(CONFLICT));
        assert_eq!(fs::read_to_string(&path).unwrap(), fresh);
        let lock = fs::File::open(dir.path()).unwrap();
        flock(&lock, FlockOperation::NonBlockingLockExclusive).unwrap();
        assert_eq!(save_at(&path, Daybreak, Drift), Err(CONFLICT));
        drop(lock);
        save_at(&path, Daybreak, Lagoon).unwrap();
        assert_eq!(save_at(&path, Daybreak, Drift), Err(CONFLICT));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{fresh}\nschema_version = 1\nwallpaper = \"lagoon\"\n")
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn reload_is_atomic_and_deletion_restores_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let defaults = Settings::parse(include_str!("../defaults.toml")).unwrap();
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
            assert_eq!(current.picture(), Wallpaper::Drift);
            assert_eq!(current.terminal(), Some("test.desktop"));
            assert_eq!(current.shortcuts().unwrap(), ["", "@terminal", ""]);
        }
        fs::write(&path, " ".repeat(LIMIT as usize + 1)).unwrap();
        assert!(current.reload(Some(&path), &defaults).is_err());
        fs::remove_file(&path).unwrap();
        current.reload(Some(&path), &defaults).unwrap();
        assert!(current.terminal.is_none());
        assert_eq!(current.shortcuts(), defaults.shortcuts());
        assert_eq!(current.picture(), Wallpaper::Daybreak);
    }
}
