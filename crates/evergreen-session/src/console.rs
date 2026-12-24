// SPDX-License-Identifier: GPL-3.0-or-later
//! Validate the active local login before starting River. Never switch VTs,
//! acquire a seat on behalf of another login or fall back to headless.
use std::{env, fs, io, path::Path, process::Command};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Login {
    Text,
    Wayland,
}

// Display managers can give us /dev/null on stdin. In that case logind
// must independently associate the Wayland session with the active VT.
fn validate(tty: Option<&Path>, active: &str, properties: &str, uid: u32) -> io::Result<()> {
    let active = active.trim();
    let number = active.strip_prefix("tty").unwrap_or_default();
    let (kind, terminal) = if let Some(tty) = tty {
        if tty != Path::new("/dev").join(active) {
            return Err(io::Error::other("requires the active console on stdin"));
        }
        ("Type=tty", format!("TTY={active}"))
    } else {
        ("Type=wayland", format!("VTNr={number}"))
    };
    if uid == 0
        || number.parse::<u32>().unwrap_or(0) == 0
        || ![
            "Active=yes",
            "Remote=no",
            kind,
            "Class=user",
            "Seat=seat0",
            &terminal,
            &format!("User={uid}"),
        ]
        .iter()
        .all(|expected| properties.lines().any(|line| line == *expected))
    {
        return Err(io::Error::other(
            "requires a non-root active local console on seat0 in a dedicated test login",
        ));
    }
    Ok(())
}

/// Two desktops would write to the same wallet and browser profiles.
pub fn require_only_desktop() -> io::Result<()> {
    let loginctl = |args: &[&str]| {
        let reply = Command::new("/usr/bin/loginctl").args(args).output()?;
        if !reply.status.success() {
            return Err(io::Error::other("cannot list the logins of this account"));
        }
        Ok(String::from_utf8_lossy(&reply.stdout).into_owned())
    };
    let uid = rustix::process::getuid().as_raw().to_string();
    let own = loginctl(&["show-session", "self", "-p", "Id", "--value"])?;
    let all = loginctl(&["show-user", &uid, "-p", "Sessions", "--value"])?;
    for id in all.split_whitespace().filter(|id| *id != own.trim()) {
        // It may have ended since.
        if loginctl(&["show-session", id]).is_ok_and(|properties| desktop(&properties)) {
            return Err(io::Error::other(
                "this account is still signed in to another desktop, sign out there first",
            ));
        }
    }
    Ok(())
}

/// A login that is on its way out no longer counts.
fn desktop(properties: &str) -> bool {
    let has = |line: &str| properties.lines().any(|other| other == line);
    (has("Type=wayland") || has("Type=x11")) && has("Class=user") && !has("State=closing")
}

pub fn require_login_shell(pid: rustix::process::Pid, sid: rustix::process::Pid) -> io::Result<()> {
    if pid != sid {
        return Err(io::Error::other(
            "replace the top-level console login shell with exec /usr/lib/evergreen-trial/evergreen-session --trial",
        ));
    }
    Ok(())
}

pub fn check(login: Login) -> io::Result<()> {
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
            "run from a fresh local login without an existing display or render override",
        ));
    }
    let tty = match login {
        Login::Text => Some(fs::read_link("/proc/self/fd/0")?),
        Login::Wayland => None,
    };
    let active = fs::read_to_string("/sys/class/tty/tty0/active")?;
    let info = Command::new("/usr/bin/loginctl")
        .args(["show-session", "self", "--no-pager"])
        .output()?;
    if !info.status.success() {
        return Err(io::Error::other(
            "cannot confirm this login owns an active local console",
        ));
    }
    validate(
        tty.as_deref(),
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
    fn text_trial_rejects_a_child_of_the_login_shell() {
        let pid = rustix::process::Pid::from_raw(42).unwrap();
        assert!(require_login_shell(pid, pid).is_ok());
        assert!(require_login_shell(pid, rustix::process::Pid::INIT).is_err());
    }

    #[test]
    fn only_another_open_desktop_is_in_the_way() {
        let plasma = "Id=2\nType=wayland\nClass=user\nActive=no\nState=online\n";
        assert!(desktop(plasma));
        assert!(desktop(&plasma.replace("wayland", "x11")));
        assert!(!desktop(&plasma.replace("online", "closing")));
        assert!(!desktop(&plasma.replace("wayland", "tty")));
        assert!(!desktop(&plasma.replace("Class=user", "Class=manager")));
        assert!(!desktop(""));
    }

    #[test]
    fn wayland_login_requires_its_own_active_vt_and_user() {
        let props =
            "Active=yes\nRemote=no\nType=wayland\nClass=user\nSeat=seat0\nVTNr=3\nUser=1001\n";
        assert!(validate(None, "tty3\n", props, 1001).is_ok());
        for field in props.lines() {
            assert!(validate(None, "tty3", &props.replace(field, ""), 1001).is_err());
        }
        assert!(validate(None, "tty4", props, 1001).is_err());
        assert!(validate(None, "tty3", props, 1002).is_err());
        assert!(validate(None, "tty3", &props.replace("wayland", "tty"), 1001).is_err());
        assert!(validate(None, "tty3", &props.replace("1001", "0"), 0).is_err());
        assert!(validate(Some(Path::new("/dev/tty3")), "tty3", props, 1001).is_err());
    }

    #[test]
    fn only_the_active_local_login_can_run_a_console_test() {
        let props =
            "Active=yes\nRemote=no\nType=tty\nClass=user\nSeat=seat0\nTTY=tty3\nUser=1001\n";
        let check = |path: &str, active: &str, properties: &str, uid| {
            validate(Some(Path::new(path)), active, properties, uid)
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
