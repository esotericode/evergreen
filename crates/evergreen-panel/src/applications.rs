// SPDX-License-Identifier: GPL-3.0-or-later
//! Resolve installed applications off the input path. Activation never takes
//! search text or a command supplied by the menu. The only file argument is
//! one of the folders in `folders`.
use freedesktop_desktop_entry::{default_paths, get_languages_from_env};
use rustix::fs::{Access, access};
use std::{
    collections::HashSet,
    env,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    process::{Child, Command},
    sync::broadcast,
};

use evergreen_settings::{
    TERMINAL as PREFERENCE,
    desktop::{self, Installed},
    folders::Folder,
};
mod folders;
/// The Settings app, and two of its pages that Start finds by name.
pub const SETTINGS: &str = "evergreen-settings.desktop";
pub const SHORTCUTS: &str = "evergreen-settings-shortcuts.desktop";
pub const ABOUT: &str = "evergreen-settings-about.desktop";
pub const LAUNCH_TIMEOUT: Duration = Duration::from_secs(1);
/// A program that ends later than this has been in use.
const START_LIMIT: Duration = Duration::from_secs(20);

// Use the boot clock so suspend also ages a queued menu activation.
pub fn now() -> Duration {
    use rustix::time::{ClockId, clock_gettime};
    clock_gettime(ClockId::Boottime).try_into().unwrap()
}

// People search for "photo", not for Gwenview or an image viewer. The desktop
// file's categories say what an application is without a list of their names.
// The kinds before the gap are also suggested as favorites, in this order.
type Kind = (&'static [&'static str], &'static [&'static str]);
const KINDS: [Kind; 6] = [
    (&["Email"], &["email", "mail"]),
    (&["WordProcessor"], &["word processor"]),
    (&["TextEditor"], &["notes", "notepad"]),
    (
        &["Graphics", "Viewer"],
        &["photo", "photos", "picture", "pictures", "image", "images"],
    ),
    (
        &["Player", "Video"],
        &["video", "videos", "movie", "movies"],
    ),
    (&["Calculator"], &["calculator"]),
];
const MORE_KINDS: [Kind; 5] = [
    (&["FileManager"], &["files", "folders"]),
    (&["WebBrowser"], &["browser", "web", "internet"]),
    (
        &["TerminalEmulator"],
        &["terminal", "console", "command line"],
    ),
    (&["Player", "Audio"], &["music", "audio player"]),
    (&["Mixer"], &["sound", "audio", "volume"]),
];

fn kinds(categories: &[&str]) -> (impl Iterator<Item = &'static str>, Option<usize>) {
    let is = |kind: &Kind| kind.0.iter().all(|c| categories.contains(c));
    let words: Vec<_> = KINDS
        .iter()
        .chain(&MORE_KINDS)
        .filter(|kind| is(kind))
        .flat_map(|kind| kind.1.iter().copied())
        .collect();
    (words.into_iter(), KINDS.iter().position(is))
}

#[derive(Debug, PartialEq, Eq)]
pub struct Application {
    pub id: String,
    pub lowercase: String,
    /// What it is, in the words of its author and in everyday ones.
    pub roles: Vec<String>,
    pub keywords: Vec<String>,
    /// Its place among the first favorites of a new profile.
    pub suggested: Option<usize>,
    pub generic_name: Option<String>,
    pub icon: Option<String>,
    /// What its windows call themselves, if that is not the desktop ID.
    pub window_class: Option<String>,
    terminal: bool,
    /// The ID of the terminal that it runs in, if it needs one.
    inside: Option<String>,
    pub name: String,
    full_name: Option<String>,
    file: Option<PathBuf>,
    program: PathBuf,
    args: Vec<String>,
    directory: Option<PathBuf>,
    opens: Opens,
    /// The folder to open, and the ID of the application that opens it.
    folder: Option<(Folder, String)>,
}

/// What an application can be asked to open. Its MIME types do not say if it
/// is a file manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Opens {
    Nothing,
    Files,
    Folders,
}

/// A process of its own, in its own systemd scope if the session has them.
fn command(program: &Path) -> Option<Command> {
    let runtime = env::args_os()
        .skip_while(|arg| arg != "--scope-runtime")
        .nth(1);
    if let Some(runtime) = runtime {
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
        scope.arg(program);
        // Only this opt-in unit routes application output to its log.
        Some(scope)
    } else {
        let mut direct = Command::new(program);
        direct.stdout(Stdio::null()).stderr(Stdio::null());
        Some(direct)
    }
}

/// Start a program that came from outside, without what only the shell needs.
pub fn start(app: &Installed) -> Option<Child> {
    let mut cmd = command(&app.program)?;
    foreign(&mut cmd);
    cmd.args(&app.args).stdin(Stdio::null());
    if let Some(dir) = &app.directory {
        cmd.current_dir(dir);
    }
    cmd.spawn().ok()
}

// Use the supervisor's renderer in Settings, including software sessions on
// hosts that cannot present GPU surfaces.
fn foreign(cmd: &mut Command) {
    cmd.env_remove(PREFERENCE)
        .env_remove(crate::quick::PREFERENCE)
        .env_remove("ICED_BACKEND")
        .env_remove("WGPU_BACKEND");
}

/// A launcher may start the actual program as a child. Check while both
/// processes still exist. A missing or reused PID can only affect a notice.
fn descended_from(mut pid: u32, root: u32) -> bool {
    for _ in 0..16 {
        let Ok(status) = std::fs::read_to_string(format!("/proc/{pid}/status")) else {
            break;
        };
        let parent = status.lines().find_map(|line| line.strip_prefix("PPid:"));
        let Some(parent) = parent.and_then(|s| s.trim().parse::<u32>().ok()) else {
            break;
        };
        if parent == root {
            return true;
        }
        if parent <= 1 {
            break;
        }
        pid = parent;
    }
    false
}

async fn appeared(root: Option<u32>, mut openings: broadcast::Receiver<u32>) -> bool {
    let Some(root) = root else { return false };
    loop {
        let pid = match openings.recv().await {
            Ok(pid) => pid,
            Err(broadcast::error::RecvError::Closed) => return false,
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
        };
        if pid == root
            || tokio::task::spawn_blocking(move || descended_from(pid, root))
                .await
                .unwrap_or(false)
        {
            return true;
        }
    }
}

/// Only an early error without a window of this launch needs a notice.
pub async fn fails(mut child: Child, openings: broadcast::Receiver<u32>) -> bool {
    let window = appeared(child.id(), openings);
    tokio::select! {
        biased;
        true = window => (),
        status = child.wait() => return status.is_ok_and(|status| !status.success()),
        () = tokio::time::sleep(START_LIMIT) => (),
    }
    follow(child);
    false
}

/// The session subreaper takes over if the panel is replaced first.
pub fn follow(mut child: Child) {
    tokio::spawn(async move {
        if let Ok(status) = child.wait().await
            && !status.success()
        {
            eprintln!("application process exited with {status}");
        }
    });
}

impl Application {
    fn from_entry(app: Installed, languages: &[String]) -> Self {
        let id = app.id();
        let Installed {
            entry,
            name,
            terminal,
            in_terminal,
            program,
            args,
            directory,
        } = app;
        let generic_name = entry.generic_name(languages);
        let categories = entry.categories().unwrap_or_default();
        let (words, suggested) = kinds(&categories);
        // No category tells a system monitor from the tools around it.
        let untranslated: [Option<_>; 2] = [
            entry.name::<&str>(&[]).map(|s| s.into_owned()),
            entry.generic_name::<&str>(&[]).map(|s| s.into_owned()),
        ];
        let takes_files = entry.exec().is_some_and(|exec| {
            exec.split_ascii_whitespace()
                .any(|arg| matches!(arg, "%f" | "%F" | "%u" | "%U"))
        });
        let opens = match takes_files && !in_terminal {
            false => Opens::Nothing,
            true if categories.contains(&"FileManager") => Opens::Folders,
            true => Opens::Files,
        };
        let monitor = untranslated.iter().flatten().any(|s| s == "System Monitor");
        Self {
            id,
            lowercase: name.to_lowercase(),
            roles: generic_name
                .iter()
                .map(|role| role.to_lowercase())
                .chain(words.map(str::to_owned))
                .chain(monitor.then(|| "task manager".to_owned()))
                .collect(),
            keywords: entry
                .keywords(languages)
                .unwrap_or_default()
                .iter()
                .map(|s| s.to_lowercase())
                .collect(),
            // Vim is a text editor, but not the one to suggest to everybody.
            suggested: suggested
                .or(monitor.then_some(KINDS.len()))
                .filter(|_| !in_terminal),
            generic_name: generic_name
                .map(|role| role.trim().to_owned())
                .filter(|role| {
                    !role.is_empty()
                        && !role.eq_ignore_ascii_case(&name)
                        && !role.contains(char::is_control)
                }),
            icon: entry.icon().map(str::to_owned),
            window_class: entry.startup_wm_class().map(str::to_owned),
            terminal,
            inside: None,
            full_name: entry
                .full_name(languages)
                .filter(|full| full != &name && !full.contains(char::is_control))
                .map(|full| full.into_owned()),
            name,
            program,
            args,
            directory,
            opens,
            folder: None,
            file: Some(entry.path),
        }
    }

    /// Settings, or one of its pages. The shell draws their icons.
    pub fn builtin(&self) -> bool {
        self.file.is_none()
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
    fn settings() -> Vec<Self> {
        Self::built_in().unwrap_or_default()
    }

    fn built_in() -> Option<Vec<Self>> {
        if !env::args_os().any(|arg| arg == "--panel-state") {
            return None;
        }
        let program = env::current_exe()
            .ok()?
            .with_file_name("evergreen-settings");
        if !program.is_file() || access(&program, Access::EXEC_OK).is_err() {
            return None;
        }
        let page = |id: &str, name: &str, roles: &[&str], keywords: &[&str], args: &[&str]| Self {
            id: id.into(),
            name: name.into(),
            lowercase: name.to_lowercase(),
            roles: roles.iter().map(|&s| s.into()).collect(),
            keywords: keywords.iter().map(|&s| s.into()).collect(),
            suggested: None,
            generic_name: None,
            icon: Some("preferences-system".into()),
            window_class: None,
            full_name: Some("Evergreen Settings".into()),
            file: None,
            terminal: false,
            inside: None,
            program: program.clone(),
            args: args.iter().map(|&s| s.into()).collect(),
            directory: None,
            opens: Opens::Nothing,
            folder: None,
        };
        Some(vec![
            page(
                SETTINGS,
                "Settings",
                &["evergreen settings"],
                &[
                    "wallpaper",
                    "background",
                    "dark",
                    "light",
                    "theme",
                    "taskbar",
                    "touchpad",
                    "tap to click",
                    "mouse",
                    "battery",
                    "screen lock",
                    "default applications",
                    "startup",
                    "autostart",
                ],
                &[],
            ),
            page(
                SHORTCUTS,
                "Keyboard shortcuts",
                &[],
                &["keys", "hotkeys"],
                &["--page", "shortcuts"],
            ),
            page(
                ABOUT,
                "About Evergreen",
                &[],
                &["version"],
                &["--page", "about"],
            ),
        ])
    }

    fn entries(
        paths: impl Iterator<Item = PathBuf>,
        target: Option<&str>,
        terminal: Option<&str>,
    ) -> impl Iterator<Item = Self> {
        let languages = get_languages_from_env();
        let settings = Self::settings();
        let paths: Vec<_> = paths.collect();
        let scan = |target: Option<&str>| -> Vec<_> {
            desktop::installed(paths.iter().cloned(), target, !settings.is_empty()).collect()
        };
        let mut installed = scan(target);
        if target.is_some() && installed.iter().any(|app| app.in_terminal) {
            let mut terminals = scan(terminal);
            if terminals.iter().all(|app| !app.terminal) {
                terminals = scan(None);
            }
            installed.extend(terminals.into_iter().filter(|app| app.terminal));
        }
        // Only what identifies it, because the list itself moves on.
        let around =
            desktop::terminal(installed.iter(), terminal).map(|app| (app.id(), app.around()));
        let installed = installed.into_iter().filter_map(move |app| {
            let inside = around.as_ref().filter(|_| app.in_terminal);
            let app = app.with_terminal(around.as_ref().map(|(_, around)| around))?;
            Some(Self {
                inside: inside.map(|(id, _)| id.clone()),
                ..Self::from_entry(app, &languages)
            })
        });
        settings
            .into_iter()
            .filter(move |app| target.is_none_or(|id| app.id == id))
            .chain(installed)
    }

    fn prepare(&self, paths: impl Iterator<Item = PathBuf>, deadline: Duration) -> Option<Command> {
        // Check exactly the previously displayed entry. Never retry a
        // failed activation against a different application.
        let current = match &self.folder {
            Some((folder, by)) => folder
                .path
                .is_dir()
                .then(|| Self::folders(paths, by, vec![folder.clone()]).pop())
                .flatten(),
            None => Self::entries(paths, Some(&self.id), self.inside.as_deref())
                .find(|app| app.id == self.id),
        };
        if current.as_ref() != Some(self) || now() >= deadline {
            return None;
        }
        let mut cmd = command(&self.program)?;
        if self.file.is_none()
            && let Some(root) = env::args_os()
                .skip_while(|arg| arg != "--settings-root")
                .nth(1)
        {
            cmd.arg("--settings-root").arg(root);
        }
        if self.file.is_some() {
            foreign(&mut cmd);
        }
        cmd.args(&self.args).stdin(Stdio::null());
        if let Some(dir) = &self.directory {
            cmd.current_dir(dir);
        }
        Some(cmd)
    }

    pub async fn launch(self: Arc<Self>, deadline: Duration) -> Option<Child> {
        let start = move || self.prepare(default_paths(), deadline)?.spawn().ok();
        tokio::task::spawn_blocking(start).await.ok()?
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    pub apps: Vec<Arc<Application>>,
    /// Pages of Settings, then folders. Only a search shows them.
    pub pages: Vec<Arc<Application>>,
    pub terminal: Option<Arc<Application>>,
    pub duplicates: HashSet<String>,
    pub quick_launch: Vec<String>,
    /// Chosen by the user. Until then Start suggests some.
    pub favorites: Option<Vec<String>>,
    /// Tray icons that stay behind the arrow.
    pub hidden_icons: Option<Vec<String>>,
    pub wallpaper: crate::wallpaper::Wallpaper,
    pub settings_error: Option<&'static str>,
}

impl Catalog {
    pub fn read(paths: impl Iterator<Item = PathBuf>, preferred: Option<&str>) -> Self {
        let (pages, mut apps): (Vec<_>, Vec<_>) = Application::entries(paths, None, preferred)
            .map(Arc::new)
            .partition(|app| app.builtin() && app.id != SETTINGS);
        let terminal = apps
            .iter()
            .filter(|app| app.terminal)
            .min_by_key(|app| (preferred != Some(app.id.as_str()), &app.id))
            .cloned();
        apps.sort_unstable_by(|a, b| a.lowercase.cmp(&b.lowercase).then_with(|| a.id.cmp(&b.id)));
        let duplicates = apps
            .windows(2)
            .filter(|pair| pair[0].lowercase == pair[1].lowercase)
            .map(|pair| pair[0].lowercase.clone())
            .collect();
        Self {
            apps,
            pages,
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
            // Never read as a path or a command. The first one stands in.
            assert_eq!(find(Some(invalid)), Some(first.clone()));
        }
        fs::write(paths[0].join("a.desktop"), "[Desktop Entry]\nHidden=true\n").unwrap();
        assert_eq!(find(Some("a.desktop")).unwrap().id, "b.desktop");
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
    fn a_program_without_a_window_opens_in_the_chosen_terminal() {
        let root = tempfile::tempdir().unwrap();
        let write = |id: &str, text: &str| fs::write(root.path().join(id), text).unwrap();
        let tool = "[Desktop Entry]\nName=Updates\nType=Application\nTerminal=true\nExec=/bin/echo all %F\nCategories=TextEditor;\nMimeType=text/plain;\n";
        write("updates.desktop", tool);
        let paths = || std::iter::once(root.path().to_owned());
        let find = |preferred| {
            let apps = Catalog::read(paths(), preferred).apps;
            apps.into_iter().find(|app| app.name == "Updates")
        };
        assert!(find(None).is_none(), "nowhere to run");
        write("a.desktop", VALID);
        write("b.desktop", &format!("{VALID}X-TerminalArgExec=--\n"));
        let line = |app: &Application| format!("{} {}", app.program.display(), app.args.join(" "));
        let first = find(None).unwrap();
        assert_eq!(line(&first), "/bin/true two words -e /bin/echo all");
        assert_eq!(first.opens, Opens::Nothing);
        assert_eq!(first.suggested, None);
        let chosen = find(Some("b.desktop")).unwrap();
        assert_eq!(line(&chosen), "/bin/true two words -- /bin/echo all");
        // The chosen one was uninstalled.
        assert_eq!(line(&find(Some("gone.desktop")).unwrap()), line(&first));
        let catalog = Catalog::read(paths(), Some("gone.desktop"));
        assert_eq!(catalog.terminal.unwrap().id, "a.desktop");
        let other = Application::entries(paths(), Some("updates.desktop"), Some("gone.desktop"));
        assert!(other.into_iter().any(|app| app.name == "Updates"));
        let ready = |app: &Application| app.prepare(paths(), now() + LAUNCH_TIMEOUT).is_some();
        assert!(ready(&first) && ready(&chosen));
        // The terminal went away while the menu was open.
        fs::remove_file(root.path().join("b.desktop")).unwrap();
        assert!(ready(&first) && !ready(&chosen));
    }

    #[tokio::test]
    async fn only_a_window_of_this_launch_suppresses_the_error() {
        let (openings, _) = broadcast::channel(4);
        let run = || Command::new("/bin/false").spawn().unwrap();
        let changes = openings.subscribe();
        let child = run();
        openings.send(child.id().unwrap()).unwrap();
        assert!(!fails(child, changes).await);

        let changes = openings.subscribe();
        openings.send(std::process::id()).unwrap();
        assert!(fails(run(), changes).await);
    }

    #[tokio::test]
    async fn a_live_wrapper_counts_its_child_window() {
        let (openings, changes) = broadcast::channel(4);
        let mut child = Command::new("/bin/cat")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        openings.send(child.id().unwrap()).unwrap();
        drop(openings);
        let seen = appeared(Some(std::process::id()), changes).await;
        child.wait().await.unwrap();
        assert!(seen);
    }

    #[tokio::test]
    async fn only_an_early_error_counts_as_failed() {
        let run = |line: &str| Command::new("/bin/sh").args(["-c", line]).spawn().unwrap();
        let (openings, _) = broadcast::channel(4);
        let fails = |child| fails(child, openings.subscribe());
        assert!(fails(run("exit 1")).await);
        assert!(fails(run("kill -ABRT $$")).await);
        assert!(!fails(run("exit 0")).await);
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
