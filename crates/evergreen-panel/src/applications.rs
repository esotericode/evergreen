// SPDX-License-Identifier: GPL-3.0-or-later
//! Resolve installed applications off the input path. Activation never takes
//! search text, file arguments or a command supplied by the menu.
use freedesktop_desktop_entry::{DesktopEntry, Iter, default_paths, get_languages_from_env};
use rustix::fs::{Access, access};
use std::{
    collections::HashSet,
    env,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::process::Command;

use evergreen_settings::TERMINAL as PREFERENCE;
pub const LAUNCH_TIMEOUT: Duration = Duration::from_secs(1);

// Use the boot clock so suspend also ages a queued menu activation.
pub fn now() -> Duration {
    use rustix::time::{ClockId, clock_gettime};
    clock_gettime(ClockId::Boottime).try_into().unwrap()
}

#[derive(Debug, PartialEq, Eq)]
pub struct Application {
    pub id: String,
    pub lowercase: String,
    pub aliases: Vec<String>,
    pub generic_name: Option<String>,
    pub icon: Option<String>,
    terminal: bool,
    pub name: String,
    full_name: Option<String>,
    file: Option<PathBuf>,
    program: PathBuf,
    args: Vec<String>,
    directory: Option<PathBuf>,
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

impl Application {
    fn from_entry(entry: DesktopEntry, languages: &[String]) -> Option<Self> {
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
        let generic_name = entry.generic_name(languages);
        Some(Self {
            id: format!("{}.desktop", entry.id()),
            lowercase: name.to_lowercase(),
            aliases: generic_name
                .clone()
                .into_iter()
                .chain(entry.keywords(languages).unwrap_or_default())
                .map(|s| s.to_lowercase())
                .collect(),
            generic_name: generic_name
                .map(|role| role.trim().to_owned())
                .filter(|role| {
                    !role.is_empty()
                        && !role.eq_ignore_ascii_case(&name)
                        && !role.contains(char::is_control)
                }),
            icon: entry.icon().map(str::to_owned),
            terminal: entry
                .categories()
                .is_some_and(|v| v.contains(&"TerminalEmulator")),
            full_name: entry
                .full_name(languages)
                .filter(|full| full != &name && !full.contains(char::is_control))
                .map(|full| full.into_owned()),
            name,
            program: executable(program)?,
            args: args.to_vec(),
            directory,
            file: Some(entry.path),
        })
    }

    // Only shorten a title when a separate icon or caption identifies the app.
    pub fn document_title<'a>(&self, title: &'a str) -> &'a str {
        for separator in [" — ", " – ", " - "] {
            if let Some((document, suffix)) = title.rsplit_once(separator)
                && !document.trim().is_empty()
                && (suffix == self.name || Some(suffix) == self.full_name.as_deref())
            {
                return document.trim_end();
            }
        }
        title
    }

    // The trial installs all Evergreen executables side by side, outside
    // PATH. Offer Settings through the normal app list only in this session.
    fn settings() -> Option<Self> {
        if !env::args_os().any(|arg| arg == "--panel-state") {
            return None;
        }
        let program = env::current_exe()
            .ok()?
            .with_file_name("evergreen-settings");
        if !program.is_file() || access(&program, Access::EXEC_OK).is_err() {
            return None;
        }
        Some(Self {
            id: "evergreen-settings.desktop".into(),
            name: "Evergreen Settings".into(),
            lowercase: "evergreen settings".into(),
            aliases: vec!["wallpaper".into(), "background".into()],
            generic_name: None,
            icon: Some("preferences-system".into()),
            full_name: None,
            file: None,
            terminal: false,
            program,
            args: vec![],
            directory: None,
        })
    }

    fn entries(
        paths: impl Iterator<Item = PathBuf>,
        target: Option<&str>,
    ) -> impl Iterator<Item = Self> {
        let languages = get_languages_from_env();
        let mut seen = HashSet::new();
        let settings = Self::settings();
        if settings.is_some() {
            seen.insert("evergreen-settings".to_string());
        }
        let installed = Iter::new(paths)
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
                    .and_then(|entry| Self::from_entry(entry, &languages))
            });
        settings
            .into_iter()
            .filter(move |app| target.is_none_or(|id| app.id == id))
            .chain(installed)
    }

    fn prepare(&self, paths: impl Iterator<Item = PathBuf>, deadline: Duration) -> Option<Command> {
        // Check exactly the previously displayed entry. Never retry a
        // failed activation against a different application.
        if Self::entries(paths, Some(&self.id))
            .find(|app| app.id == self.id)
            .as_ref()
            != Some(self)
            || now() >= deadline
        {
            return None;
        }
        let runtime = env::args_os()
            .skip_while(|arg| arg != "--scope-runtime")
            .nth(1);
        let mut cmd = if let Some(runtime) = runtime {
            // Only systemd-run uses the service manager's runtime. Restore
            // the disposable bus and display environment before exec.
            let mut scope = Command::new("/usr/bin/systemd-run");
            scope
                .env("XDG_RUNTIME_DIR", runtime)
                .env_remove("DBUS_SESSION_BUS_ADDRESS")
                .args([
                    "--user",
                    "--scope",
                    "--quiet",
                    "--collect",
                    "--slice=app.slice",
                    "--property=BindsTo=evergreen-private.service",
                    "--property=After=evergreen-private.service",
                    "--description=Evergreen application",
                    "--expand-environment=no",
                    "--",
                    "/usr/bin/env",
                ]);
            for key in ["XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"] {
                let mut value = std::ffi::OsString::from(format!("{key}="));
                value.push(env::var_os(key)?);
                scope.arg(value);
            }
            scope.arg(&self.program);
            // Only this opt-in unit routes application output to its log.
            scope
        } else {
            let mut direct = Command::new(&self.program);
            direct.stdout(Stdio::null()).stderr(Stdio::null());
            direct
        };
        if self.file.is_none()
            && let Some(root) = env::args_os()
                .skip_while(|arg| arg != "--settings-root")
                .nth(1)
        {
            cmd.arg("--settings-root").arg(root);
        }
        // Use the supervisor's renderer in Settings, including software
        // sessions on hosts that cannot present GPU surfaces.
        if self.file.is_some() {
            cmd.env_remove("ICED_BACKEND").env_remove("WGPU_BACKEND");
        }
        cmd.args(&self.args)
            .env_remove(PREFERENCE)
            .env_remove(crate::quick::PREFERENCE)
            .stdin(Stdio::null());
        if let Some(dir) = &self.directory {
            cmd.current_dir(dir);
        }
        Some(cmd)
    }

    pub async fn launch(self: Arc<Self>, deadline: Duration) -> bool {
        let result = tokio::task::spawn_blocking(move || {
            self.prepare(default_paths(), deadline)?.spawn().ok()
        })
        .await;
        let Ok(Some(mut child)) = result else {
            return false;
        };
        // The session subreaper takes over if the panel is replaced first.
        tokio::spawn(async move {
            if let Ok(status) = child.wait().await
                && !status.success()
            {
                eprintln!("application process exited with {status}");
            }
        });
        true
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    pub apps: Vec<Arc<Application>>,
    pub terminal: Option<Arc<Application>>,
    pub duplicates: HashSet<String>,
    pub quick_launch: Vec<String>,
    pub wallpaper: crate::wallpaper::Wallpaper,
    pub settings_error: Option<&'static str>,
}

impl Catalog {
    pub fn read(paths: impl Iterator<Item = PathBuf>, preferred: Option<&str>) -> Self {
        let mut apps: Vec<_> = Application::entries(paths, None).map(Arc::new).collect();
        let terminal = apps
            .iter()
            .filter(|app| app.terminal && preferred.is_none_or(|id| id == app.id))
            .min_by_key(|app| &app.id)
            .cloned();
        apps.sort_unstable_by(|a, b| a.lowercase.cmp(&b.lowercase).then_with(|| a.id.cmp(&b.id)));
        let duplicates = apps
            .windows(2)
            .filter(|pair| pair[0].lowercase == pair[1].lowercase)
            .map(|pair| pair[0].lowercase.clone())
            .collect();
        Self {
            apps,
            terminal,
            duplicates,
            ..Self::default()
        }
    }
}

mod watch;
pub use watch::catalogs;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn terminal_for(
        paths: impl Iterator<Item = PathBuf>,
        preference: Option<&str>,
    ) -> Option<Arc<Application>> {
        Catalog::read(paths, preference).terminal
    }

    const VALID: &str = "[Desktop Entry]\nName=Test console\nType=Application\nCategories=System;TerminalEmulator;\nExec=/bin/true \"two words\" %F\n";

    #[test]
    fn an_expired_activation_cannot_start_even_an_unchanged_terminal() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("test.desktop"), VALID).unwrap();
        let paths = || std::iter::once(root.path().to_owned());
        let app = terminal_for(paths(), None).unwrap();
        assert!(app.prepare(paths(), now() + LAUNCH_TIMEOUT).is_some());
        assert!(app.prepare(paths(), now()).is_none());
    }

    #[test]
    fn preference_is_an_exact_id_and_hidden_user_entry_masks_system_copy() {
        let root = tempfile::tempdir().unwrap();
        let paths = ["user", "system"].map(|part| root.path().join(part).join("applications"));
        for path in &paths {
            fs::create_dir_all(path).unwrap();
        }
        let find = |id| terminal_for(paths.clone().into_iter(), id);
        for id in ["b.desktop", "a.desktop"] {
            fs::write(paths[1].join(id), VALID).unwrap();
        }
        let first = find(None).unwrap();
        assert_eq!(first.id, "a.desktop");
        assert_eq!(first.args, ["two words"]);
        assert_eq!(find(Some("b.desktop")).unwrap().id, "b.desktop");
        for invalid in ["missing.desktop", "../b.desktop", "b.desktop -e test"] {
            assert!(find(Some(invalid)).is_none());
        }
        fs::write(paths[0].join("a.desktop"), "[Desktop Entry]\nHidden=true\n").unwrap();
        assert!(find(Some("a.desktop")).is_none());
        assert_eq!(find(None).unwrap().id, "b.desktop");
    }

    #[test]
    fn hidden_override_masks_a_nested_application_even_during_activation() {
        let root = tempfile::tempdir().unwrap();
        let paths = ["user", "system"].map(|dir| root.path().join(dir).join("applications"));
        fs::create_dir_all(&paths[0]).unwrap();
        fs::create_dir_all(paths[1].join("tools")).unwrap();
        fs::write(
            paths[1].join("tools/editor.desktop"),
            VALID.replace("TerminalEmulator", "Utility"),
        )
        .unwrap();
        let read = || Catalog::read(paths.clone().into_iter(), None);
        let catalog = read();
        assert!(catalog.terminal.is_none());
        let app = &catalog.apps[0];
        assert_eq!(app.id, "tools-editor.desktop");
        assert!(
            app.prepare(paths.clone().into_iter(), now() + LAUNCH_TIMEOUT)
                .is_some()
        );
        fs::write(paths[0].join(&app.id), "[Desktop Entry]\nHidden=true\n").unwrap();
        assert!(read().apps.is_empty());
        assert!(
            app.prepare(paths.into_iter(), now() + LAUNCH_TIMEOUT)
                .is_none()
        );
    }

    #[test]
    fn skip_ineligible_or_unavailable_terminals() {
        let root = tempfile::tempdir().unwrap();
        let entry = root.path().join("test.desktop");
        for extra in [
            "NoDisplay=true",
            "Terminal=true",
            "OnlyShowIn=Other;",
            "NotShowIn=Evergreen;",
            "TryExec=/missing-evergreen-test",
            "Path=relative",
        ] {
            fs::write(&entry, format!("{VALID}{extra}\n")).unwrap();
            assert!(
                terminal_for(std::iter::once(root.path().to_owned()), None).is_none(),
                "{extra}"
            );
        }
        for invalid in [
            VALID.replace("/bin/true", "/missing-evergreen-test"),
            VALID.replace("TerminalEmulator", "Utility"),
            VALID.replace("Type=Application", "Type=Link"),
        ] {
            fs::write(&entry, invalid).unwrap();
            assert!(terminal_for(std::iter::once(root.path().to_owned()), None).is_none());
        }
    }
}
