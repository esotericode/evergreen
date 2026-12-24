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

fn program(command: &[u8]) -> Option<String> {
    let mut words = command
        .split(|byte| *byte == 0)
        .map(String::from_utf8_lossy)
        .filter(|word| !word.is_empty());
    let first = words.next()?;
    let first = Path::new(&*first).file_name()?.to_str()?;
    let telling = |word: &str| {
        let parts = Path::new(word).iter().rev();
        parts
            .filter_map(|part| part.to_str())
            .find(|part| !UNNAMED.contains(part) && *part != "/")
            .map(str::to_owned)
    };
    if RUNNERS.iter().any(|runner| first.starts_with(runner))
        && let Some(name) = words
            .find(|word| !word.starts_with('-'))
            .and_then(|word| telling(&word))
    {
        return Some(name);
    }
    Some(first.to_owned())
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
    let read = move || std::fs::read(format!("/proc/{process}/cmdline"));
    let command = tokio::task::spawn_blocking(read).await.ok()?.ok()?;
    let name = format!("{}/{}", program(&command)?, id.trim());
    icon_name(&name).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::program;

    #[test]
    fn a_program_is_what_the_user_started() {
        for (command, name) in [
            ("/usr/lib/chat/Chat App\0--flag\0", "Chat App"),
            ("telegram-desktop\0", "telegram-desktop"),
            ("/usr/bin/python3\0-u\0/usr/bin/blueman-applet\0", "blueman-applet"),
            ("electron38\0--ozone\0/usr/lib/element/app.asar\0", "element"),
            ("/usr/lib/electron\0/opt/signal/resources/app.asar\0--x\0", "signal"),
            ("python3\0", "python3"),
            ("python3\0-c\0", "python3"),
            ("node\0/app/main.js\0", "node"),
        ] {
            assert_eq!(program(command.as_bytes()).as_deref(), Some(name));
        }
        assert_eq!(program(b""), None);
    }
}
