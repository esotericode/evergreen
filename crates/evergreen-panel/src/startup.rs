// SPDX-License-Identifier: GPL-3.0-or-later
//! Start what packages and the user want at login. Once, not again when the
//! panel is replaced, and only when the tray can take the icons.
use crate::{Message, applications};
use evergreen_settings::{
    desktop::{self, Installed},
    lists::{STARTUP_APPS, STARTUP_OFF},
};
use freedesktop_desktop_entry::default_paths;
use iced::Task;
use std::{path::PathBuf, time::Duration};

/// Entries from the autostart folders that are not switched off, then the
/// applications that the user added.
fn plan(
    folders: Vec<PathBuf>,
    apps: Vec<PathBuf>,
    off: &[String],
    added: &[String],
) -> Vec<Installed> {
    let mut programs: Vec<_> = desktop::startup(folders.into_iter()).collect();
    for id in added {
        let mut found = desktop::installed(apps.iter().cloned(), Some(id), true);
        if let Some(app) = found.find(|app| app.id() == *id)
            && programs.iter().all(|old| old.id() != *id)
        {
            programs.push(app);
        }
    }
    programs.retain(|app| !off.contains(&app.id()));
    programs
}

fn chosen() -> Result<Vec<Installed>, &'static str> {
    let load = |list: &evergreen_settings::lists::List| {
        let path = list.path().ok_or("Missing settings directory")?;
        list.load(&path).map(Option::unwrap_or_default)
    };
    let (off, added) = (load(&STARTUP_OFF)?, load(&STARTUP_APPS)?);
    let apps = default_paths().collect();
    Ok(plan(desktop::startup_paths(), apps, &off, &added))
}

/// Only the first panel of a login gets this. A replacement finds the
/// programs running.
pub fn wanted() -> bool {
    std::env::args().any(|arg| arg == "--startup")
}

/// Do not wait forever for a tray that never answers.
pub fn deadline() -> Task<Message> {
    if !wanted() {
        return Task::none();
    }
    let wait = tokio::time::sleep(Duration::from_secs(10));
    Task::perform(wait, |()| Message::Startup)
}

pub async fn run() {
    let programs = match tokio::task::spawn_blocking(chosen).await {
        Ok(Ok(programs)) => programs,
        // Never start something that may have been switched off.
        Ok(Err(error)) => return eprintln!("startup programs: {error}"),
        Err(error) => return eprintln!("startup programs: {error}"),
    };
    for program in programs {
        match applications::start(&program) {
            Some(child) => applications::follow(child),
            None => eprintln!("could not start {}", program.id()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn starts_what_is_wanted_here_and_nothing_twice() {
        let root = tempfile::tempdir().unwrap();
        let folder = |name: &str| root.path().join(name);
        for name in ["user", "system", "apps"] {
            fs::create_dir(folder(name)).unwrap();
        }
        let write = |place: &str, extra: &str| {
            let text = format!(
                "[Desktop Entry]\nType=Application\nName=Test\nExec=/bin/true {place}\n{extra}\n"
            );
            fs::write(folder(place).with_extension("desktop"), text).unwrap();
        };
        write("system/tray", "NoDisplay=true");
        write("system/plasma", "OnlyShowIn=KDE;");
        write("system/elsewhere", "NotShowIn=Evergreen;");
        write("system/missing", "TryExec=/missing-evergreen-test");
        write("system/disabled", "X-GNOME-Autostart-enabled=false");
        write("system/masked", "");
        write("user/masked", "Hidden=true");
        write("system/changed", "");
        write("user/changed", "");
        write("system/off", "");
        write("apps/editor", "");
        write("apps/tray", "");
        let ids = |names: &[&str]| -> Vec<String> {
            names.iter().map(|name| format!("{name}.desktop")).collect()
        };
        let programs = plan(
            vec![folder("user"), folder("system"), folder("none")],
            vec![folder("apps")],
            &ids(&["off"]),
            &ids(&["editor", "tray", "gone"]),
        );
        let started: Vec<_> = programs.iter().map(|app| app.args[0].as_str()).collect();
        assert_eq!(started, ["user/changed", "system/tray", "apps/editor"]);
    }
}
