// SPDX-License-Identifier: GPL-3.0-or-later
//! One definition of a launchable desktop entry for Settings and the panel.
use freedesktop_desktop_entry::{DesktopEntry, Iter, get_languages_from_env};
use rustix::fs::{Access, access};
use std::{
    collections::HashSet,
    env,
    path::{Path, PathBuf},
};

pub struct Installed {
    pub entry: DesktopEntry,
    pub name: String,
    pub terminal: bool,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub directory: Option<PathBuf>,
}

fn executable(name: &str) -> Option<PathBuf> {
    let runnable = |p: &Path| p.is_absolute() && p.is_file() && access(p, Access::EXEC_OK).is_ok();
    if name.contains('/') {
        return runnable(Path::new(name)).then(|| PathBuf::from(name));
    }
    env::split_paths(&env::var_os("PATH")?)
        .map(|path| path.join(name))
        .find(|path| runnable(path))
}

impl Installed {
    fn parse(entry: DesktopEntry, languages: &[String]) -> Option<Self> {
        if entry.type_() != Some("Application")
            || entry.hidden()
            || entry.no_display()
            || entry.terminal()
            || entry
                .only_show_in()
                .is_some_and(|v| !v.contains(&"Evergreen"))
            || entry
                .not_show_in()
                .is_some_and(|v| v.contains(&"Evergreen"))
        {
            return None;
        }
        if let Some(required) = entry.try_exec() {
            executable(required)?;
        }
        let argv = entry.parse_exec_with_uris(&[], languages).ok()?;
        let (program, args) = argv.split_first()?;
        let directory = entry.path().filter(|s| !s.is_empty()).map(PathBuf::from);
        if directory.as_ref().is_some_and(|p| !p.is_absolute()) {
            return None;
        }
        let name = entry.name(languages)?.into_owned();
        if name.trim().is_empty() || name.contains(char::is_control) {
            return None;
        }
        Some(Self {
            name,
            terminal: entry
                .categories()
                .is_some_and(|v| v.contains(&"TerminalEmulator")),
            program: executable(program)?,
            args: args.to_vec(),
            directory,
            entry,
        })
    }

    pub fn id(&self) -> String {
        format!("{}.desktop", self.entry.id())
    }
}

pub fn installed(
    paths: impl Iterator<Item = PathBuf>,
    target: Option<&str>,
    reserve_settings: bool,
) -> impl Iterator<Item = Installed> {
    let languages = get_languages_from_env();
    let mut seen = HashSet::new();
    if reserve_settings {
        seen.insert("evergreen-settings".to_string());
    }
    Iter::new(paths)
        // Nested desktop IDs also include the directory prefixes.
        .filter(move |path| {
            target.is_none_or(|id| {
                path.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|name| id.ends_with(name))
            })
        })
        .filter_map(move |path| {
            DesktopEntry::from_path(path, Some(&languages))
                .ok()
                // User entries mask lower priority copies, even when hidden.
                .filter(|entry| seen.insert(entry.id().to_owned()))
                .and_then(|entry| Installed::parse(entry, &languages))
        })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terminal {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct Terminals {
    pub automatic: String,
    pub items: Vec<Terminal>,
    pub duplicates: HashSet<String>,
}

/// Compute Automatic before filtering out IDs that cannot be saved in TOML.
pub fn terminals(paths: impl Iterator<Item = PathBuf>, fallback: Option<&str>) -> Terminals {
    let mut items: Vec<_> = installed(paths, None, true)
        .filter(|app| app.terminal)
        .map(|app| Terminal {
            id: app.id(),
            name: app.name,
        })
        .collect();
    let automatic = items
        .iter()
        .filter(|app| fallback.is_none_or(|id| app.id == id))
        .min_by_key(|app| &app.id)
        .map_or_else(
            || {
                if fallback.is_some() {
                    "Session default unavailable".into()
                } else {
                    "No terminal available".into()
                }
            },
            |app| format!("Uses {}", app.name),
        );
    items.retain(|app| crate::desktop_id(&app.id));
    items.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
    let duplicates = items
        .windows(2)
        .filter(|pair| pair[0].name == pair[1].name)
        .map(|pair| pair[0].name.clone())
        .collect();
    Terminals {
        automatic,
        items,
        duplicates,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_excludes_masked_entries_and_disambiguates_by_id() {
        let root = tempfile::tempdir().unwrap();
        let [user, system] =
            ["user", "system"].map(|dir| root.path().join(dir).join("applications"));
        std::fs::create_dir_all(&user).unwrap();
        std::fs::create_dir_all(&system).unwrap();
        let entry = "[Desktop Entry]\nName=Console\nType=Application\nCategories=TerminalEmulator;\nExec=/bin/true\n";
        for id in ["b", "a", "masked", "evergreen-settings", "bad name"] {
            std::fs::write(system.join(format!("{id}.desktop")), entry).unwrap();
        }
        std::fs::write(
            user.join("masked.desktop"),
            "[Desktop Entry]\nHidden=true\n",
        )
        .unwrap();
        let apps = terminals([user, system].into_iter(), None);
        assert!(apps.duplicates.contains("Console"));
        assert_eq!(apps.automatic, "Uses Console");
        assert_eq!(
            apps.items,
            ["a.desktop", "b.desktop"].map(|id| Terminal {
                id: id.into(),
                name: "Console".into()
            })
        );
    }
}
