// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in end-to-end check. Always create a fresh headless River instance.
//! No application, keyboard or pointer in this test uses the login display.
use std::{
    fs::{self, File},
    os::unix::fs::{FileTypeExt, PermissionsExt},
    path::PathBuf,
    process::{Child, Command},
    sync::OnceLock,
    thread::sleep,
    time::{Duration, Instant},
};

pub struct Process(pub Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[track_caller]
pub fn wait_for(label: &str, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(8);
    while !ready() {
        assert!(Instant::now() < until, "timed out waiting for {label}");
        sleep(Duration::from_millis(25));
    }
}

pub struct Session {
    pub dir: tempfile::TempDir,
    pub socket: PathBuf,
}

impl Session {
    pub fn cmd(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut cmd = Command::new(program);
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", self.dir.path())
            .env("XDG_RUNTIME_DIR", self.dir.path())
            .env("LANG", "C.UTF-8")
            .env("WAYLAND_DISPLAY", &self.socket)
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}/bus", self.dir.path().display()),
            );
        cmd
    }

    pub fn start(&self, cmd: &mut Command, name: &str) -> Process {
        let log = File::create(self.dir.path().join(name)).unwrap();
        Process(
            cmd.stdout(log)
                .spawn()
                .unwrap_or_else(|e| panic!("cannot start {name}: {e}")),
        )
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap()
    }

    pub fn run(&self, program: &str, args: &[&str]) {
        let mut child = self.start(self.cmd(program).args(args), program);
        wait_for(program, || match child.0.try_wait().unwrap() {
            None => false,
            Some(status) => {
                assert!(status.success(), "{program} failed: {status}");
                true
            }
        });
    }

    #[track_caller]
    pub fn expect(&self, name: &str, event: &str) {
        self.expect_after(name, 0, event);
    }

    #[track_caller]
    pub fn expect_after(&self, name: &str, offset: usize, event: &str) {
        wait_for(event, || self.read(name)[offset..].contains(event));
    }

    #[track_caller]
    pub fn area(&self, width: i32, height: i32) {
        let expected = format!(" 0 0 {width} {height}");
        wait_for(&format!("work area{expected}"), || {
            self.read("wm")
                .lines()
                .rev()
                .find(|s| s.starts_with("area "))
                .is_some_and(|line| line.ends_with(&expected))
        });
        println!("Work area {width} x {height}");
    }
}

pub fn with_river(test: impl FnOnce(&Session)) {
    with_outputs(1, test);
}

pub fn with_outputs(count: u32, test: impl FnOnce(&Session)) {
    with_manager(count, None, test);
}

pub fn with_manager(
    count: u32,
    control: Option<std::os::unix::net::UnixDatagram>,
    test: impl FnOnce(&Session),
) {
    with_server(count, |session, manager| {
        let mut command = session.cmd(manager);
        if let Some(peer) = control {
            command
                .arg("--panel-state")
                .stdin(std::os::fd::OwnedFd::from(peer));
        }
        let _wm = session.start(command.arg("--trace"), "wm");
        drop(command);
        if count == 1 {
            session.area(1280, 720);
        } else {
            session.expect("wm", " 0 0 1280 720");
        }
        test(session);
    });
}

pub fn with_server(count: u32, test: impl FnOnce(&Session, &std::path::Path)) {
    static MANAGER: OnceLock<[PathBuf; 1]> = OnceLock::new();
    let [manager] = MANAGER.get_or_init(|| evergreen_test_support::build(["evergreen-wm"]));
    let dir = tempfile::Builder::new()
        .prefix("evergreen-test-")
        .tempdir()
        .unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let mut session = Session {
        socket: PathBuf::new(),
        dir,
    };
    let address = format!("--address=unix:path={}/bus", session.dir.path().display());
    let _bus = session.start(
        session
            .cmd("dbus-daemon")
            .args(["--session", "--nofork", &address]),
        "dbus",
    );
    let mut river = session.cmd("river");
    river
        .env_remove("WAYLAND_DISPLAY")
        .env("WLR_BACKENDS", "headless")
        .env("WLR_HEADLESS_OUTPUTS", count.to_string())
        .args(["-no-xwayland", "-log-level", "warning", "-c", "true"]);
    if let Some(device) = std::env::var_os("EVERGREEN_TEST_RENDER_NODE") {
        river
            .env("WLR_RENDERER", "gles2")
            .env("WLR_RENDER_DRM_DEVICE", device);
    } else {
        river.env("WLR_RENDERER", "pixman");
    }
    let mut server = session.start(&mut river, "river");
    wait_for("private River socket", || {
        assert!(server.0.try_wait().unwrap().is_none(), "River exited early");
        let found = fs::read_dir(session.dir.path())
            .unwrap()
            .flatten()
            .find(|e| {
                e.file_name().as_encoded_bytes().starts_with(b"wayland-")
                    && e.file_type().is_ok_and(|stat| stat.is_socket())
            });
        if let Some(socket) = found {
            session.socket = socket.path();
            true
        } else {
            false
        }
    });
    test(&session, manager);
}
