// SPDX-License-Identifier: GPL-3.0-or-later
//! An opt-in test on an already active text console. Never switch VTs,
//! acquire a seat on behalf of another login or fall back to headless.
use std::{env, fs, io, path::Path, process::Command};

fn validate(tty: &Path, active: &str, properties: &str, uid: u32) -> io::Result<()> {
    let active = active.trim();
    let number = active.strip_prefix("tty").unwrap_or_default();
    if uid == 0
        || number.parse::<u32>().unwrap_or(0) == 0
        || tty != Path::new("/dev").join(active)
        || ![
            "Active=yes",
            "Remote=no",
            "Type=tty",
            "Class=user",
            "Seat=seat0",
            &format!("TTY={active}"),
            &format!("User={uid}"),
        ]
        .iter()
        .all(|expected| properties.lines().any(|line| line == *expected))
    {
        return Err(io::Error::other(
            "requires a non-root active local text console on seat0 in a dedicated test login",
        ));
    }
    Ok(())
}

pub fn check() -> io::Result<()> {
    if [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "WAYLAND_SOCKET",
        "SSH_CONNECTION",
        "EVERGREEN_TEST_RENDER_NODE",
    ]
    .iter()
    .any(|key| env::var_os(key).is_some())
    {
        return Err(io::Error::other(
            "run from a fresh local text login without a graphical session or render override",
        ));
    }
    let tty = fs::read_link("/proc/self/fd/0")?;
    let active = fs::read_to_string("/sys/class/tty/tty0/active")?;
    let info = Command::new("loginctl")
        .args(["show-session", "self", "--no-pager"])
        .output()?;
    if !info.status.success() {
        return Err(io::Error::other(
            "cannot confirm this login owns an active local console",
        ));
    }
    validate(
        &tty,
        &active,
        &String::from_utf8_lossy(&info.stdout),
        rustix::process::getuid().as_raw(),
    )?;
    Ok(())
}

pub fn configure(river: &mut Command) {
    river
        .env("WLR_BACKENDS", "drm,libinput")
        .env("LIBSEAT_BACKEND", "logind")
        .env("WLR_RENDERER", "gles2");
    for key in ["XDG_SESSION_ID", "XDG_SEAT", "XDG_VTNR"] {
        if let Some(value) = env::var_os(key) {
            river.env(key, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_active_local_login_can_run_a_console_test() {
        let props =
            "Active=yes\nRemote=no\nType=tty\nClass=user\nSeat=seat0\nTTY=tty3\nUser=1001\n";
        let check = |path: &str, active: &str, properties: &str, uid| {
            validate(Path::new(path), active, properties, uid)
        };
        assert!(check("/dev/tty3", "tty3\n", props, 1001).is_ok());
        for bad in [
            "Active=yes",
            "Remote=no",
            "Type=tty",
            "Class=user",
            "Seat=seat0",
            "TTY=tty3",
            "User=1001",
        ] {
            assert!(check("/dev/tty3", "tty3", &props.replace(bad, ""), 1001).is_err());
        }
        assert!(check("/dev/pts/3", "tty3", props, 1001).is_err());
        assert!(check("/dev/tty3", "tty2", props, 1001).is_err());
        assert!(check("/dev/tty3", "tty3", &props.replace("1001", "0"), 0).is_err());
    }
}
