// SPDX-License-Identifier: GPL-3.0-or-later
//! Validate the whole snapshot on both external reload and graphical edits.
pub mod desktop;
mod watch;
use rustix::fs::{FlockOperation, OFlags, flock};
use serde::Deserialize;
use std::{
    env, fs,
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
pub use watch::Watch;

pub const QUICK_LAUNCH: &str = "EVERGREEN_QUICK_LAUNCH";
pub const TERMINAL: &str = "EVERGREEN_TERMINAL_DESKTOP";

mod pictures;
pub use pictures::{Import, Wallpaper};

const LIMIT: u64 = 64 * 1024;

#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    terminal: Option<toml::Spanned<String>>,
    schema_version: Option<u32>,
    wallpaper: Option<toml::Spanned<Wallpaper>>,
    pub quick_launch: Option<Vec<String>>,
}

pub fn path() -> Option<PathBuf> {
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
        let mut defaults = Self::parse(include_str!("../defaults.toml")).expect("bundled defaults");
        // Keep old launch commands as fallbacks for omitted fields.
        defaults.terminal = env::var_os(TERMINAL)
            .map(|s| toml::Spanned::new(0..0, s.into_string().unwrap_or_default()));
        if let Some(value) = env::var_os(QUICK_LAUNCH) {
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
        if settings.schema_version.is_some_and(|version| version != 1) {
            return Err("Unsupported settings version");
        }
        if settings.terminal().is_some_and(|id| !desktop_id(id)) {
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

    pub fn terminal(&self) -> Option<&str> {
        self.terminal.as_ref().map(|v| v.get_ref().as_str())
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
        self.wallpaper = next.wallpaper.or_else(|| defaults.wallpaper.clone());
        self.terminal = next.terminal.or_else(|| defaults.terminal.clone());
        self.quick_launch = next.quick_launch.or_else(|| defaults.quick_launch.clone());
        Ok(())
    }
}

const SYNC_FAILED: &str = "Check saved settings";
const WRITE_FAILED: &str = "Could not save settings";
const CONFLICT: &str = "Settings changed. Try again.";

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
        _ => return Err("Cannot read settings.toml"),
    };
    let mut text = String::new();
    file.take(LIMIT + 1)
        .read_to_string(&mut text)
        .map_err(|_| "Cannot read settings.toml")?;
    if text.len() as u64 > LIMIT {
        return Err("Settings file too large");
    }
    Ok(Some(text))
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

enum Change<'a> {
    Wallpaper(Wallpaper, Wallpaper),
    Terminal(Option<&'a str>, Option<&'a str>),
}

fn edit_at(path: &Path, change: Change<'_>) -> Result<(), &'static str> {
    let dir = path.parent().ok_or(WRITE_FAILED)?;
    fs::create_dir_all(dir).map_err(|_| WRITE_FAILED)?;
    // The file itself changes inode on every save. Serialize cooperating
    // writers on the directory, including first creation of settings.toml.
    let directory = fs::File::open(dir).map_err(|_| WRITE_FAILED)?;
    flock(&directory, FlockOperation::NonBlockingLockExclusive).map_err(|_| CONFLICT)?;
    let original = source(path, true)?;
    let text = original.as_deref().unwrap_or_default();
    let settings = Settings::parse(text)?;
    let (key, span, next) = match change {
        Change::Wallpaper(expected, next) if settings.picture() == expected => (
            "wallpaper",
            settings.wallpaper.as_ref().map(|v| v.span()),
            Some(next.key().to_string()),
        ),
        Change::Terminal(expected, next) if settings.terminal() == expected => {
            if next.is_some_and(|id| !desktop_id(id)) {
                return Err("Invalid terminal setting");
            }
            (
                "terminal",
                settings.terminal.as_ref().map(|v| v.span()),
                next.map(str::to_owned),
            )
        }
        _ => return Err(CONFLICT),
    };
    // Both fields reject control characters. Only quotes and backslashes
    // need escaping in these single-line TOML basic strings.
    let value = next.map(|s| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")));
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut updated = text.to_owned();
    if let Some(range) = &span {
        if let Some(value) = &value {
            updated.replace_range(range.clone(), value);
        } else {
            // Automatic means omission. Preserve a trailing comment and
            // handle quoted keys and even multiline string values.
            let start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
            let line = text[range.end..]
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
    }
    if !updated.is_empty()
        && !updated.ends_with('\n')
        && (settings.schema_version.is_none() || span.is_none())
    {
        updated.push_str(newline);
    }
    if settings.schema_version.is_none() {
        updated.push_str("schema_version = 1");
        updated.push_str(newline);
    }
    if span.is_none()
        && let Some(value) = value
    {
        updated.push_str(key);
        updated.push_str(" = ");
        updated.push_str(&value);
        updated.push_str(newline);
    }
    if updated.len() as u64 > LIMIT {
        return Err("Settings file too large");
    }
    let saved = Settings::parse(&updated)?;
    match change {
        Change::Wallpaper(_, next) if saved.picture() == next => (),
        Change::Terminal(_, next) if saved.terminal() == next => (),
        _ => return Err(WRITE_FAILED),
    }
    let mut stage = tempfile::NamedTempFile::new_in(dir).map_err(|_| WRITE_FAILED)?;
    stage
        .write_all(updated.as_bytes())
        .map_err(|_| WRITE_FAILED)?;
    stage.as_file().sync_all().map_err(|_| WRITE_FAILED)?;
    publish(path, original.as_deref(), stage)?;
    directory.sync_all().map_err(|_| SYNC_FAILED)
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
        stage.persist(path).map_err(|_| WRITE_FAILED)?;
    } else {
        stage.persist_noclobber(path).map_err(|e| {
            if e.error.kind() == io::ErrorKind::AlreadyExists {
                CONFLICT
            } else {
                WRITE_FAILED
            }
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(save_at(&file, Daybreak, Drift).is_err());
        assert_eq!(fs::read_to_string(file).unwrap(), "# keep");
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
            assert_eq!(current.quick_launch.as_ref().unwrap(), &["", "@terminal"]);
        }
        fs::write(&path, " ".repeat(LIMIT as usize + 1)).unwrap();
        assert!(current.reload(Some(&path), &defaults).is_err());
        fs::remove_file(&path).unwrap();
        current.reload(Some(&path), &defaults).unwrap();
        assert!(current.terminal.is_none());
        assert_eq!(current.quick_launch, defaults.quick_launch);
        assert_eq!(current.picture(), Wallpaper::Daybreak);
    }
}
