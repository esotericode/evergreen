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
    /// Offers a terminal itself.
    pub terminal: bool,
    /// Has no window of its own and needs a terminal around it.
    pub in_terminal: bool,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub directory: Option<PathBuf>,
}

/// The start of a command line that opens a terminal with a program in it.
#[derive(Clone)]
pub struct Around {
    program: PathBuf,
    args: Vec<String>,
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
    fn parse(entry: DesktopEntry, languages: &[String], startup: bool) -> Option<Self> {
        if entry.type_() != Some("Application")
            || entry.hidden()
            // Many programs that start at login have no place in a menu.
            || (!startup && entry.no_display())
            || (startup && entry.desktop_entry("X-GNOME-Autostart-enabled") == Some("false"))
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
            terminal: !entry.terminal()
                && entry
                    .categories()
                    .is_some_and(|v| v.contains(&"TerminalEmulator")),
            in_terminal: entry.terminal(),
            program: executable(program)?,
            args: args.to_vec(),
            directory,
            entry,
        })
    }

    pub fn id(&self) -> String {
        format!("{}.desktop", self.entry.id())
    }

    /// Run in a window of `terminal` if it needs one.
    pub fn with_terminal(mut self, terminal: Option<&Around>) -> Option<Self> {
        if !self.in_terminal {
            return Some(self);
        }
        let Around { program, mut args } = terminal?.clone();
        args.push(self.program.to_str()?.to_owned());
        args.append(&mut self.args);
        Some(Self {
            program,
            args,
            ..self
        })
    }

    /// How this terminal runs a command.
    pub fn around(&self) -> Around {
        // Terminals name the option before the command in their desktop file.
        // Almost all of them understand -e, also those that do not name it.
        let option = ["TerminalArgExec", "X-TerminalArgExec"]
            .iter()
            .find_map(|key| self.entry.desktop_entry(key))
            .unwrap_or("-e");
        let option = (!option.is_empty()).then(|| option.to_owned());
        Around {
            program: self.program.clone(),
            args: self.args.iter().cloned().chain(option).collect(),
        }
    }
}

/// The preferred terminal while it is installed, otherwise the first one.
pub fn terminal<'a>(
    apps: impl Iterator<Item = &'a Installed>,
    preferred: Option<&str>,
) -> Option<&'a Installed> {
    apps.filter(|app| app.terminal)
        .map(|app| (app.id(), app))
        .min_by_key(|(id, _)| (preferred != Some(id), id.clone()))
        .map(|(_, app)| app)
}

pub fn installed(
    paths: impl Iterator<Item = PathBuf>,
    target: Option<&str>,
    reserve_settings: bool,
) -> impl Iterator<Item = Installed> {
    let seen = reserve_settings.then(|| "evergreen-settings".to_string());
    scan(paths, target, seen.into_iter().collect(), false)
}

/// Where packages and the user leave programs that start at login. The user's
/// folder comes first and masks the others.
pub fn startup_paths() -> Vec<PathBuf> {
    let system = env::var_os("XDG_CONFIG_DIRS")
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    crate::config_home(None)
        .into_iter()
        .chain(env::split_paths(&system))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("autostart"))
        .collect()
}

/// Every program that wants to start at login under this desktop.
pub fn startup(paths: impl Iterator<Item = PathBuf>) -> impl Iterator<Item = Installed> {
    // The session opens KWallet itself, before anything else can ask for it.
    let own = HashSet::from(["pam_kwallet_init".to_string()]);
    scan(paths, None, own, true)
}

/// The same programs for the list in Settings.
fn startup_choices() -> Vec<App> {
    let languages = get_languages_from_env();
    let mut apps: Vec<_> = startup(startup_paths().into_iter())
        .filter(|entry| crate::desktop_id(&entry.id()))
        .map(|entry| App {
            id: entry.id(),
            icon: entry.entry.icon().map(str::to_owned),
            detail: entry
                .entry
                .comment(&languages)
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty() && !text.contains(char::is_control)),
            name: entry.name,
        })
        .collect();
    apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
    apps
}

fn scan(
    paths: impl Iterator<Item = PathBuf>,
    target: Option<&str>,
    mut seen: HashSet<String>,
    startup: bool,
) -> impl Iterator<Item = Installed> {
    let languages = get_languages_from_env();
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
            DesktopEntry::from_path(&path, Some(&languages))
                // An unreadable entry still owns its ID. Let the same decoder
                // derive it from the path, including any directory prefixes.
                .or_else(|_| DesktopEntry::from_str(path, "", Some(&languages)))
                .ok()
                // User entries mask lower priority copies, even when hidden.
                .filter(|entry| seen.insert(entry.id().to_owned()))
                .and_then(|entry| Installed::parse(entry, &languages, startup))
        })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Terminals {
    pub automatic: String,
    pub automatic_id: Option<String>,
    pub items: Vec<App>,
    pub duplicates: HashSet<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Choices {
    pub terminals: Terminals,
    pub browsers: Vec<App>,
    pub apps: Vec<App>,
    pub startup: Vec<App>,
}

/// Build the lists on the worker from the same scan. Compute Automatic
/// before filtering out IDs that cannot be saved in TOML.
pub fn choices(paths: impl Iterator<Item = PathBuf>, fallback: Option<&str>) -> Choices {
    let languages = get_languages_from_env();
    let mut items = Vec::new();
    let mut browser_ids = HashSet::new();
    let mut apps = Vec::new();
    let entries: Vec<_> = installed(paths, None, true).collect();
    let terminal = entries.iter().any(|entry| entry.terminal);
    for entry in entries {
        // It could not open. Start leaves it out as well.
        if entry.in_terminal && !terminal {
            continue;
        }
        if crate::web::eligible(&entry) {
            browser_ids.insert(entry.id());
        }
        let app = App {
            id: entry.id(),
            icon: entry.entry.icon().map(str::to_owned),
            detail: entry
                .entry
                .generic_name(&languages)
                .map(|name| name.trim().to_owned())
                .filter(|name| {
                    !name.is_empty()
                        && !name.eq_ignore_ascii_case(&entry.name)
                        && !name.contains(char::is_control)
                }),
            name: entry.name,
        };
        if entry.terminal {
            items.push(app.clone());
        }
        if crate::desktop_id(&app.id) {
            apps.push(app);
        }
    }
    // The supervisor also publishes Settings as a built-in application.
    if let Ok(program) = env::current_exe().map(|path| path.with_file_name("evergreen-settings"))
        && program.is_file()
        && access(&program, Access::EXEC_OK).is_ok()
    {
        apps.push(App {
            id: "evergreen-settings.desktop".into(),
            name: "Evergreen Settings".into(),
            icon: Some("preferences-system".into()),
            detail: None,
        });
    }
    apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
    let duplicates: HashSet<String> = apps
        .windows(2)
        .filter(|pair| pair[0].name == pair[1].name)
        .map(|pair| pair[0].name.clone())
        .collect();
    for app in &mut apps {
        if duplicates.contains(&app.name) {
            app.detail = Some(app.id.clone());
        }
    }
    // The same rule as `terminal`.
    let default_app = items
        .iter()
        .min_by_key(|app| (fallback != Some(app.id.as_str()), &app.id));
    let automatic_id = default_app.map(|app| app.id.clone());
    let automatic = default_app.map_or_else(
        || "No terminal available".into(),
        |app| format!("Uses {}", app.name),
    );
    items.retain(|app| crate::desktop_id(&app.id));
    items.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
    let duplicates = items
        .windows(2)
        .filter(|pair| pair[0].name == pair[1].name)
        .map(|pair| pair[0].name.clone())
        .collect();
    Choices {
        browsers: apps
            .iter()
            .filter(|app| browser_ids.contains(&app.id))
            .cloned()
            .collect(),
        apps,
        startup: startup_choices(),
        terminals: Terminals {
            automatic,
            automatic_id,
            items,
            duplicates,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_entries_still_mask_the_system_copy() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let root = tempfile::tempdir().unwrap();
        let entry = "[Desktop Entry]\nName=Lower\nType=Application\nExec=/bin/true\n";
        for (folder, name, id) in [
            ("applications", "tool.desktop", "tool.desktop"),
            ("applications", "group/tool.desktop", "group-tool.desktop"),
            ("autostart", "login.desktop", "login.desktop"),
        ] {
            let paths = ["user", "system"].map(|dir| root.path().join(dir).join(folder));
            let file = paths[0].join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::create_dir_all(&paths[1]).unwrap();
            fs::write(paths[1].join(id), entry).unwrap();
            let present = || {
                let dirs = || paths.iter().cloned();
                if folder == "autostart" {
                    startup(dirs()).any(|app| app.id() == id)
                } else {
                    let all = installed(dirs(), None, false).any(|app| app.id() == id);
                    let one = installed(dirs(), Some(id), false).any(|app| app.id() == id);
                    assert_eq!(all, one);
                    all
                }
            };
            assert!(present());
            for contents in [&[0xff][..], b"Name=Invalid", b""] {
                fs::write(&file, contents).unwrap();
                assert!(!present(), "exposed {id}");
            }
            fs::write(&file, entry).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
            if fs::File::open(&file).is_err() {
                assert!(!present());
            }
        }
    }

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
        let apps = choices([user, system].into_iter(), None).terminals;
        assert!(apps.duplicates.contains("Console"));
        assert_eq!(apps.automatic, "Uses Console");
        assert_eq!(
            apps.items,
            ["a.desktop", "b.desktop"].map(|id| App {
                id: id.into(),
                name: "Console".into(),
                icon: None,
                detail: None
            })
        );
    }

    #[test]
    fn programs_for_a_terminal_are_offered_only_with_one() {
        let root = tempfile::tempdir().unwrap();
        let write = |id: &str, extra: &str| {
            let text =
                format!("[Desktop Entry]\nName={id}\nType=Application\nExec=/bin/true\n{extra}\n");
            std::fs::write(root.path().join(format!("{id}.desktop")), text).unwrap();
        };
        let offered = || {
            let apps = choices(std::iter::once(root.path().to_owned()), None).apps;
            let ids = apps.into_iter().map(|app| app.id);
            // Settings itself is there if it was built.
            ids.filter(|id| !id.starts_with("evergreen"))
                .collect::<Vec<_>>()
        };
        write("updates", "Terminal=true");
        assert!(offered().is_empty(), "Start leaves it out too");
        write("console", "Categories=TerminalEmulator;");
        assert_eq!(offered().len(), 2);
        // The session can name one that is not installed.
        let paths = || std::iter::once(root.path().to_owned());
        let id = choices(paths(), Some("gone.desktop"))
            .terminals
            .automatic_id;
        let entries: Vec<_> = installed(paths(), None, true).collect();
        let opens = terminal(entries.iter(), Some("gone.desktop"));
        assert_eq!(id, opens.map(Installed::id));
    }
}
