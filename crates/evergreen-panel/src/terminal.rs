// SPDX-License-Identifier: GPL-3.0-or-later
//! Resolve an installed terminal off the input path. Activation never takes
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

const PREFERENCE: &str = "EVERGREEN_TERMINAL_DESKTOP";
pub const LAUNCH_TIMEOUT: Duration = Duration::from_secs(1);

// Use the boot clock so suspend also ages a queued menu activation.
pub fn now() -> Duration {
    use rustix::time::{ClockId, clock_gettime};
    clock_gettime(ClockId::Boottime).try_into().unwrap()
}

#[derive(Debug, PartialEq, Eq)]
pub struct Terminal {
    id: String,
    pub name: String,
    file: PathBuf,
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

impl Terminal {
    fn from_entry(entry: DesktopEntry, languages: &[String]) -> Option<Self> {
        if entry.type_() != Some("Application")
            || entry.hidden()
            || entry.no_display()
            || entry.terminal()
            || !entry.categories()?.contains(&"TerminalEmulator")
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
        Some(Self {
            id: format!("{}.desktop", entry.id()),
            name: entry.name(languages)?.into_owned(),
            program: executable(program)?,
            args: args.to_vec(),
            directory,
            file: entry.path,
        })
    }

    fn find(paths: impl Iterator<Item = PathBuf>, preferred: Option<&str>) -> Option<Self> {
        let languages = get_languages_from_env();
        let mut seen = HashSet::new();
        let mut candidates = Iter::new(paths)
            // A nested desktop file contributes its directory prefixes to
            // the ID. Skip unrelated files when rechecking one selection.
            .filter(|path| {
                preferred.is_none_or(|id| {
                    path.file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|name| id.ends_with(name))
                })
            })
            .filter_map(|path| DesktopEntry::from_path(path, Some(&languages)).ok())
            // An earlier hidden entry must also mask a system copy.
            .filter(|entry| seen.insert(entry.id().to_owned()))
            .filter_map(|entry| Self::from_entry(entry, &languages));
        match preferred {
            Some(id) => candidates.find(|entry| entry.id == id),
            None => candidates.min_by(|a, b| a.id.cmp(&b.id)),
        }
    }

    pub async fn discover() -> Option<Arc<Self>> {
        tokio::task::spawn_blocking(|| {
            let id = env::var_os(PREFERENCE);
            Self::find(
                default_paths(),
                id.as_ref().map(|id| id.to_str().unwrap_or_default()),
            )
        })
        .await
        .ok()
        .flatten()
        .map(Arc::new)
    }

    fn prepare(&self, paths: impl Iterator<Item = PathBuf>, deadline: Duration) -> Option<Command> {
        // Check exactly the previously displayed entry. Never retry a
        // failed activation against a different application.
        if Self::find(paths, Some(&self.id)).as_ref() != Some(self) || now() >= deadline {
            return None;
        }
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args)
            .env_remove(PREFERENCE)
            .env_remove("ICED_BACKEND")
            .env_remove("WGPU_BACKEND")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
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
            let _ = child.wait().await;
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const VALID: &str = "[Desktop Entry]\nName=Test console\nType=Application\nCategories=System;TerminalEmulator;\nExec=/bin/true \"two words\" %F\n";

    #[test]
    fn an_expired_activation_cannot_start_even_an_unchanged_terminal() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("test.desktop"), VALID).unwrap();
        let paths = || std::iter::once(root.path().to_owned());
        let app = Terminal::find(paths(), None).unwrap();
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
        let find = |id| Terminal::find(paths.clone().into_iter(), id);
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
                Terminal::find(std::iter::once(root.path().to_owned()), None).is_none(),
                "{extra}"
            );
        }
        for invalid in [
            VALID.replace("/bin/true", "/missing-evergreen-test"),
            VALID.replace("TerminalEmulator", "Utility"),
            VALID.replace("Type=Application", "Type=Link"),
        ] {
            fs::write(&entry, invalid).unwrap();
            assert!(Terminal::find(std::iter::once(root.path().to_owned()), None).is_none());
        }
    }
}
