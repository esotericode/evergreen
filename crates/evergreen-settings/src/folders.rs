// SPDX-License-Identifier: GPL-3.0-or-later
//! The folders everyone has in their home, and which application opens them.
//! Only their names and paths are used. Nothing in them is listed or read.
use crate::{config_home, source, web};
use std::{
    env,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

/// The key in `user-dirs.dirs`, the usual name and the themed icon.
const KNOWN: [(&str, &str, &str); 5] = [
    ("XDG_DOCUMENTS_DIR", "Documents", "folder-documents"),
    ("XDG_DOWNLOAD_DIR", "Downloads", "folder-download"),
    ("XDG_MUSIC_DIR", "Music", "folder-music"),
    ("XDG_PICTURES_DIR", "Pictures", "folder-pictures"),
    ("XDG_VIDEOS_DIR", "Videos", "folder-videos"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// As it appears in the file manager, often translated.
    pub name: String,
    /// The usual name, which also finds a translated one.
    pub usual: &'static str,
    pub icon: &'static str,
    pub path: PathBuf,
}

fn home() -> Option<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.parent().is_some())
}

/// xdg-user-dirs writes `"$HOME/Name"` or `"/absolute"` with shell escapes.
/// The home folder itself marks a folder that is turned off.
fn location(value: &str, home: &Path) -> Option<PathBuf> {
    let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
    let (base, rest) = match value.strip_prefix("$HOME") {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => (home, rest),
        None if value.starts_with('/') => (Path::new("/"), value),
        _ => return None,
    };
    let mut path = String::new();
    let mut chars = rest.trim_start_matches('/').chars();
    while let Some(c) = chars.next() {
        path.push(if c == '\\' { chars.next()? } else { c });
    }
    let path = base.join(path);
    (path != home).then_some(path)
}

fn named(text: &str, home: &Path) -> Vec<Folder> {
    let mut paths = KNOWN.map(|(_, usual, _)| Some(home.join(usual)));
    for line in text.lines() {
        if let Some((key, value)) = line.trim().split_once('=')
            && let Some(i) = KNOWN.iter().position(|known| known.0 == key)
        {
            paths[i] = location(value, home);
        }
    }
    let mut folders = vec![Folder {
        name: "Home".into(),
        usual: "Home",
        icon: "user-home",
        path: home.to_owned(),
    }];
    for ((_, usual, icon), path) in KNOWN.into_iter().zip(paths) {
        let Some(path) = path else { continue };
        let name = path.file_name().and_then(|name| name.to_str());
        if let Some(name) = name.filter(|name| !name.contains(char::is_control))
            && folders.iter().all(|other| other.path != path)
        {
            let name = name.to_owned();
            folders.push(Folder {
                name,
                usual,
                icon,
                path,
            });
        }
    }
    folders
}

fn read(home: &Path) -> Vec<Folder> {
    let text = config_home(None)
        .and_then(|dir| source(&dir.join("user-dirs.dirs"), false).ok()?)
        .unwrap_or_default();
    named(&text, home)
}

/// Where pictures go, whether it exists yet or not. The home folder itself if
/// there is no separate one.
pub fn pictures() -> Option<PathBuf> {
    let home = home()?;
    let mut folders = read(&home).into_iter();
    let found = folders.find(|folder| folder.usual == "Pictures");
    Some(found.map_or(home, |folder| folder.path))
}

/// The folders that exist now. Call this on a worker.
pub fn existing() -> Vec<Folder> {
    let Some(home) = home() else {
        return vec![];
    };
    let folders = read(&home);
    // One of them can be on a network drive that does not answer. The list
    // of applications must not wait for it.
    let (found, answers) = mpsc::channel();
    std::thread::spawn(move || {
        for folder in folders {
            if folder.path.is_dir() && found.send(folder).is_err() {
                return;
            }
        }
    });
    let end = Instant::now() + Duration::from_millis(500);
    std::iter::from_fn(|| {
        answers
            .recv_timeout(end.saturating_duration_since(Instant::now()))
            .ok()
    })
    .collect()
}

/// Files whose changes can add, move or remove a folder or change its
/// application. Folders elsewhere are read again with the next change.
pub fn watch_paths() -> Vec<PathBuf> {
    let mut paths = web::WebLinks::watch_paths();
    paths.extend(config_home(None).map(|dir| dir.join("user-dirs.dirs")));
    if let Some(home) = home() {
        paths.extend(KNOWN.map(|(_, usual, _)| home.join(usual)));
    }
    paths
}

fn choices(text: &str) -> Vec<String> {
    let mut inside = false;
    let mut ids = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == web::DEFAULTS;
        } else if inside
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "inode/directory"
        {
            let list = value.split(';').map(str::trim);
            ids.extend(list.filter(|id| !id.is_empty()).map(str::to_owned));
        }
    }
    ids
}

/// Applications explicitly chosen to open folders, strongest first. A program
/// that merely accepts folders is not one: disk usage tools and image viewers
/// do so too.
pub fn defaults(applications: impl Iterator<Item = PathBuf>) -> Vec<String> {
    let system = env::var_os("XDG_CONFIG_DIRS")
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    let desktops = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    config_home(None)
        .into_iter()
        .chain(env::split_paths(&system))
        .chain(applications)
        .flat_map(|dir| {
            let mut files = web::override_paths(&dir, &desktops).unwrap_or_default();
            files.push(dir.join("mimeapps.list"));
            files
        })
        .filter_map(|file| source(&file, false).ok()?)
        .flat_map(|text| choices(&text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_account_and_turned_off_folders_stay_away() {
        let home = Path::new("/home/me");
        let list = |text| -> Vec<(String, &str, PathBuf)> {
            let folders = named(text, home).into_iter();
            folders.map(|f| (f.name, f.usual, f.path)).collect()
        };
        let usual = list("");
        assert_eq!(usual.len(), 6);
        assert_eq!(usual[0], ("Home".into(), "Home", home.into()));
        assert_eq!(usual[2].2, home.join("Downloads"));
        let own = list(concat!(
            "# XDG_MUSIC_DIR=\"$HOME/no\"\n",
            "XDG_DOCUMENTS_DIR=\"$HOME/Meine \\\"Dokumente\\\"\"\n",
            "XDG_DOWNLOAD_DIR=\"$HOME/\"\n",
            "XDG_MUSIC_DIR=\"/srv/music/Musik\"\n",
            "XDG_PICTURES_DIR=\"$HOMELESS/x\"\n",
            "XDG_VIDEOS_DIR=\"/srv/music/Musik\"\n",
            "XDG_PROJECTS_DIR=\"$HOME/Projects\"\n",
        ));
        assert_eq!(
            own[1..],
            [
                (
                    "Meine \"Dokumente\"".into(),
                    "Documents",
                    home.join("Meine \"Dokumente\"")
                ),
                ("Musik".into(), "Music", "/srv/music/Musik".into()),
            ]
        );
        for value in ["$HOME/x", "\"relative\"", "\"$HOME/x", "\"$HOME/x\\\""] {
            assert_eq!(location(value, home), None, "{value}");
        }
    }

    #[test]
    fn only_explicit_defaults_for_folders_count() {
        assert_eq!(
            choices(concat!(
                "[Added Associations]\ninode/directory=viewer.desktop;\n",
                "[Default Applications]\ntext/plain=editor.desktop\n",
                "inode/directory = files.desktop;other.desktop;\n",
            )),
            ["files.desktop", "other.desktop"]
        );
    }
}
