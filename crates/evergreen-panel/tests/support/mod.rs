// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in end-to-end check. Always create a fresh headless River instance.
//! No application, keyboard or pointer in this test uses the login display.
use std::{
    fs::{self, File},
    os::unix::fs::{FileTypeExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::OnceLock,
    thread::sleep,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, globals::GlobalListContents, protocol::wl_registry,
};

pub struct Driver;
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Driver {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

pub struct Process(pub Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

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

    pub fn expect(&self, name: &str, event: &str) {
        self.expect_after(name, 0, event);
    }

    pub fn expect_after(&self, name: &str, offset: usize, event: &str) {
        wait_for(event, || self.read(name)[offset..].contains(event));
    }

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

// Cargo only supplies CARGO_BIN_EXE for this package. Ask it for the current
// manager artifact once per test executable, before starting any sessions.
fn manager_binary() -> &'static Path {
    static MANAGER: OnceLock<PathBuf> = OnceLock::new();
    MANAGER.get_or_init(|| {
        let mut build = Command::new(env!("CARGO"));
        build
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args([
                "build",
                "--locked",
                "-p",
                "evergreen-wm",
                "--message-format=json-render-diagnostics",
            ])
            .stderr(std::process::Stdio::inherit());
        if !cfg!(debug_assertions) {
            build.arg("--release");
        }
        let result = build
            .output()
            .expect("cannot run Cargo to build evergreen-wm");
        assert!(result.status.success(), "evergreen-wm build failed");
        result
            .stdout
            .split(|&b| b == b'\n')
            .find_map(|line| {
                let event: serde_json::Value = serde_json::from_slice(line).ok()?;
                if event["reason"] != "compiler-artifact"
                    || event["target"]["name"] != "evergreen-wm"
                {
                    return None;
                }
                event["executable"].as_str().map(PathBuf::from)
            })
            .expect("Cargo did not report an evergreen-wm executable")
    })
}

pub fn with_outputs(count: u32, test: impl FnOnce(&Session)) {
    let manager = manager_binary();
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
    let _wm = session.start(session.cmd(manager).arg("--trace"), "wm");
    if count == 1 {
        session.area(1280, 720);
    } else {
        session.expect("wm", " 0 0 1280 720");
    }
    test(&session);
}
