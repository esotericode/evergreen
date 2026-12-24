// SPDX-License-Identifier: GPL-3.0-or-later
//! Recognize an icon after its application starts again. Chrome and every
//! Electron application give theirs the same name, so the program counts too.
use super::{icon, watcher::Item};
use evergreen_settings::lists::icon_name;
use std::path::Path;
use zbus::Connection;

const BUS: &str = "org.freedesktop.DBus";
/// These only run the application that follows them.
const RUNNERS: [&str; 4] = ["electron", "python", "node", "gjs"];
const UNNAMED: [&str; 9] = [
    "app",
    "app.asar",
    "resources",
    "dist",
    "src",
    "main.js",
    "index.js",
    "main.py",
    "__main__.py",
];

fn program(path: Option<&Path>, command: &[u8]) -> Option<String> {
    let command = String::from_utf8_lossy(command);
    let mut words: Vec<&str> = command
        .split('\0')
        .filter(|word| !word.is_empty())
        .collect();
    // Chromium joins its command line into one word, options included.
    if let [all] = words[..] {
        words = all.split_whitespace().collect();
    }
    let path = path.or(words.first().map(Path::new))?;
    let name = path.file_name()?.to_str()?;
    // An update can replace a program while it runs.
    let name = name.strip_suffix(" (deleted)").unwrap_or(name);
    if RUNNERS.iter().any(|runner| name.starts_with(runner)) {
        let mut words = words
            .iter()
            .skip(1)
            // Code on the command line is no name.
            .take_while(|word| !["-c", "-e"].contains(*word));
        let started = words.find(|word| !word.starts_with('-'));
        let mut parts = Path::new(started.copied().unwrap_or_default()).iter().rev();
        let telling = parts.find_map(|part| {
            let part = part.to_str()?;
            (part != "/" && !UNNAMED.contains(&part)).then_some(part)
        });
        return Some(telling.unwrap_or(name).to_owned());
    }
    Some(name.to_owned())
}

pub async fn read(conn: &Connection, item: &Item) -> Option<String> {
    let id = icon::get::<String>(conn, item, "Id", 512).await?;
    let reply = conn
        .call_method(
            Some(BUS),
            "/org/freedesktop/DBus",
            Some(BUS),
            "GetConnectionUnixProcessID",
            &(item.owner.as_str(),),
        )
        .await
        .ok()?;
    let process: u32 = reply.body().deserialize().ok()?;
    // A program in trouble can hold up even this.
    let read = move || {
        let path = std::fs::read_link(format!("/proc/{process}/exe")).ok();
        let command = std::fs::read(format!("/proc/{process}/cmdline")).ok()?;
        program(path.as_deref(), &command)
    };
    let program = tokio::task::spawn_blocking(read).await.ok()??;
    let name = format!("{program}/{}", id.trim());
    icon_name(&name).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::{Path, program};

    #[test]
    fn a_program_is_what_the_user_started() {
        for (path, command, name) in [
            (
                "/usr/lib/chat/Chat App",
                "/usr/lib/chat/Chat App\0--flag\0",
                "Chat App",
            ),
            (
                "/opt/chat/Chat (deleted)",
                "/opt/chat/Chat --key=a/b\0",
                "Chat",
            ),
            ("", "/opt/chat/Chat --key=a/b\0", "Chat"),
            ("", "telegram-desktop\0", "telegram-desktop"),
            (
                "/usr/bin/python3.14",
                "/usr/bin/python3\0-u\0/usr/bin/blueman-applet\0",
                "blueman-applet",
            ),
            (
                "/usr/lib/electron38/electron",
                "electron38\0--ozone\0/usr/lib/element/app.asar\0",
                "element",
            ),
            (
                "/usr/lib/electron38/electron",
                "/usr/lib/electron38/electron /opt/signal/resources/app.asar --x\0",
                "signal",
            ),
            ("/usr/bin/python3.14", "python3\0", "python3.14"),
            (
                "/usr/bin/python3.14",
                "python3\0-c\0open('/tmp/x')\0",
                "python3.14",
            ),
            ("/usr/bin/node", "node\0/app/main.js\0", "node"),
        ] {
            let path = (!path.is_empty()).then_some(Path::new(path));
            assert_eq!(program(path, command.as_bytes()).as_deref(), Some(name));
        }
        assert_eq!(program(None, b""), None);
    }
}
