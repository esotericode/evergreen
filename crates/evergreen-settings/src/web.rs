// SPDX-License-Identifier: GPL-3.0-or-later
//! Account-wide HTTP and HTTPS preferences. No URL is opened by Settings.
use crate::{
    CONFLICT, LIMIT, SYNC_FAILED, desktop, desktop_id, lock_directory, publish, source, stage_text,
};
use std::{
    env,
    ops::Range,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, &'static str>;
const TYPES: [&str; 2] = ["x-scheme-handler/http", "x-scheme-handler/https"];
pub(crate) const DEFAULTS: &str = "[Default Applications]";
const INVALID: &str = "Check mimeapps.list";
const OVERRIDE: &str = "Desktop overrides web links";
const UNAVAILABLE: &str = "Browser unavailable. Choose another.";

// A URI association alone also finds applications that only open certain
// sites. Offer visible browsers that take a URL and declare both schemes.
pub(crate) fn eligible(app: &desktop::Installed) -> bool {
    valid(&app.id())
        && !app.in_terminal
        && app
            .entry
            .categories()
            .is_some_and(|c| c.contains(&"WebBrowser"))
        && app
            .entry
            .mime_type()
            .is_some_and(|m| TYPES.iter().all(|t| m.contains(t)))
        && app.entry.exec().is_some_and(|e| {
            e.split_ascii_whitespace()
                .any(|arg| matches!(arg, "%u" | "%U"))
        })
}

fn valid(id: &str) -> bool {
    desktop_id(id) && !id.contains([';', '\\', '='])
}

#[derive(Default)]
struct File<'a> {
    // Byte offsets let us preserve every other association, group and comment.
    insert: Option<usize>,
    defaults: [Option<(Range<usize>, &'a str)>; 2],
    removed: [Option<&'a str>; 2],
}

impl<'a> File<'a> {
    fn parse(text: &'a str) -> Result<Self> {
        let mut file = File::default();
        let mut group = "";
        let mut offset = 0;
        if text.contains('\0') {
            return Err(INVALID);
        }
        for line in text.split_inclusive('\n') {
            let start = offset;
            offset += line.len();
            let body = line.trim_end_matches(['\r', '\n']);
            let trimmed = body.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if trimmed.starts_with('[') {
                if !trimmed.ends_with(']') || trimmed != body {
                    return Err(INVALID);
                }
                group = trimmed;
                if group == DEFAULTS && file.insert.replace(offset).is_some() {
                    return Err(INVALID);
                }
                continue;
            }
            let (key, value) = body.split_once('=').ok_or(INVALID)?;
            if group.is_empty() || key.trim().is_empty() {
                return Err(INVALID);
            }
            let Some(i) = TYPES.iter().position(|&t| t == key.trim()) else {
                continue;
            };
            if !matches!(group, DEFAULTS | "[Removed Associations]") {
                continue;
            }
            // Reject ambiguous syntax instead of letting different readers
            // choose different lines, or flattening an escaped list.
            if key != key.trim() || value.split_terminator(';').any(|id| !valid(id)) {
                return Err(INVALID);
            }
            let duplicate = if group == DEFAULTS {
                let range = start + key.len() + 1..start + body.len();
                file.defaults[i].replace((range, value)).is_some()
            } else {
                file.removed[i].replace(value).is_some()
            };
            if duplicate {
                return Err(INVALID);
            }
        }
        Ok(file)
    }

    fn values(&self) -> [Option<&'a str>; 2] {
        self.defaults
            .each_ref()
            .map(|entry| entry.as_ref().map(|(_, v)| *v))
    }

    fn reset(&self, text: &str) -> String {
        let mut out = text.to_owned();
        let mut lines = self
            .defaults
            .iter()
            .flatten()
            .map(|(value, _)| {
                let start = text[..value.start].rfind('\n').map_or(0, |p| p + 1);
                let end = text[value.end..]
                    .find('\n')
                    .map_or(text.len(), |p| value.end + p + 1);
                start..end
            })
            .collect::<Vec<_>>();
        lines.sort_by_key(|line| line.start);
        for line in lines.into_iter().rev() {
            out.replace_range(line, "");
        }
        out
    }

    fn update(&self, text: &str, id: &str) -> Result<String> {
        if self
            .removed
            .iter()
            .flatten()
            .any(|list| list.split(';').any(|item| item == id))
        {
            return Err("Browser excluded in mimeapps.list");
        }
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let mut out = text.to_owned();
        let mut edits = Vec::new();
        let mut extra = Vec::new();
        for (key, slot) in TYPES.iter().zip(&self.defaults) {
            if let Some((range, list)) = slot {
                let mut ids: Vec<_> = list.split_terminator(';').collect();
                // If a fallback becomes primary, swap them. Selecting the
                // old primary again restores its original fallback list.
                if let Some(index) = ids.iter().position(|&item| item == id) {
                    ids.swap(0, index);
                } else if ids.is_empty() {
                    ids.push(id);
                } else {
                    ids[0] = id;
                }
                let mut value = ids.join(";");
                if list.ends_with(';') {
                    value.push(';');
                }
                edits.push((range.clone(), value));
            } else {
                extra.push(format!("{key}={id};"));
            }
        }
        edits.sort_by_key(|(range, _)| range.start);
        for (range, value) in edits.into_iter().rev() {
            out.replace_range(range, &value);
        }
        if !extra.is_empty() {
            let at = self.insert.unwrap_or(out.len());
            if self.insert.is_none() {
                extra.insert(0, DEFAULTS.to_owned());
            }
            let mut addition = extra.join(newline);
            if at > 0 && !out[..at].ends_with('\n') {
                addition.insert_str(0, newline);
            }
            addition.push_str(newline);
            out.insert_str(at, &addition);
        }
        if out.len() as u64 > LIMIT {
            return Err("Settings file too large");
        }
        Ok(out)
    }
}

// Higher-priority desktop-specific assignments cannot be changed by editing
// the shared file. Never write through them, even for just one scheme.
pub(crate) fn override_paths(dir: &Path, desktops: &str) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for name in desktops.split(':').filter(|s| !s.is_empty()) {
        if name.contains('/') || name.contains(char::is_control) {
            return Err(OVERRIDE);
        }
        paths.push(dir.join(format!("{}-mimeapps.list", name.to_ascii_lowercase())));
    }
    Ok(paths)
}

fn check_overrides(dir: &Path, desktops: &str) -> Result<()> {
    for override_path in override_paths(dir, desktops)? {
        if let Some(text) = source(&override_path, false)?
            && File::parse(&text)?.defaults.iter().any(Option::is_some)
        {
            return Err(OVERRIDE);
        }
    }
    Ok(())
}

/// Explicit account assignments, including fallback lists. An absent key
/// inherits a system choice. Leave resolution of that choice to the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebLinks {
    dir: PathBuf,
    desktops: String,
    original: [Option<String>; 2],
}

impl WebLinks {
    pub fn watch_paths() -> Vec<PathBuf> {
        let Some(dir) = crate::config_home(None) else {
            return vec![];
        };
        let mut paths = override_paths(&dir, &env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
            .unwrap_or_default();
        paths.push(dir.join("mimeapps.list"));
        paths
    }

    pub fn read() -> Result<Self> {
        // --settings-root only redirects Evergreen's TOML. Use the same
        // configuration directory as the applications opening the links.
        let dir = crate::config_home(None).ok_or("Missing config directory")?;
        let desktops = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Self::read_at(dir, desktops)
    }

    fn read_at(dir: PathBuf, desktops: String) -> Result<Self> {
        check_overrides(&dir, &desktops)?;
        let source = source(&dir.join("mimeapps.list"), false)?;
        let original = File::parse(source.as_deref().unwrap_or_default())?
            .values()
            .map(|v| v.map(str::to_owned));
        Ok(Self {
            dir,
            desktops,
            original,
        })
    }

    /// HTTP, then HTTPS. Keep missing and NoDisplay entries identifiable.
    pub fn configured(&self) -> [Option<&str>; 2] {
        self.original
            .each_ref()
            .map(|value| value.as_ref()?.split_terminator(';').next())
    }

    /// Reset must never silently discard a hand-written chain of fallbacks.
    pub fn can_reset(&self) -> bool {
        self.original
            .iter()
            .flatten()
            .all(|v| v.split_terminator(';').count() <= 1)
    }

    pub fn apply(&self, id: Option<&str>) -> Result<Self> {
        self.apply_from(id, freedesktop_desktop_entry::default_paths())
    }

    fn apply_from(&self, id: Option<&str>, paths: impl Iterator<Item = PathBuf>) -> Result<Self> {
        if let Some(id) = id
            && (!valid(id)
                || !desktop::installed(paths, Some(id), true)
                    .any(|app| app.id() == id && eligible(&app)))
        {
            return Err(UNAVAILABLE);
        }
        let path = self.dir.join("mimeapps.list");
        let directory = lock_directory(&self.dir)?;
        let original = source(&path, true)?;
        let text = original.as_deref().unwrap_or_default();
        let file = File::parse(text)?;
        if file.values() != self.original.each_ref().map(|v| v.as_deref()) {
            return Err(CONFLICT);
        }
        let updated = match id {
            Some(id) => file.update(text, id)?,
            None if self.can_reset() => file.reset(text),
            None => return Err("Keep the existing browser fallback list"),
        };
        let stage = stage_text(&self.dir, &updated)?;
        check_overrides(&self.dir, &self.desktops)?;
        publish(&path, original.as_deref(), stage)?;
        directory.sync_all().map_err(|_| SYNC_FAILED)?;
        let saved = Self::read_at(self.dir.clone(), self.desktops.clone())?;
        if saved.configured() != [id; 2] {
            return Err(CONFLICT);
        }
        Ok(saved)
    }
}

#[cfg(test)]
mod tests;
