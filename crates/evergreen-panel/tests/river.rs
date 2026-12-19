// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in end-to-end check. Always create a fresh headless River instance.
//! No application, keyboard or pointer in this test uses the login display.
use std::{
    fs::{self, File},
    os::unix::{
        fs::{FileTypeExt, PermissionsExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_pointer::ButtonState, wl_registry},
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as PointerManager,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer,
};

struct Driver;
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
delegate_noop!(Driver: ignore PointerManager);
delegate_noop!(Driver: ignore Pointer);

fn click_launcher(session: &Session, width: u32, height: u32) -> Connection {
    let conn = Connection::from_socket(UnixStream::connect(&session.socket).unwrap()).unwrap();
    let (globals, queue) = registry_queue_init::<Driver>(&conn).unwrap();
    let manager: PointerManager = globals.bind(&queue.handle(), 1..=2, ()).unwrap();
    let pointer = manager.create_virtual_pointer(None, &queue.handle(), ());
    conn.roundtrip().unwrap();

    pointer.motion_absolute(1, 62, height - 22, width, height);
    pointer.frame();
    conn.roundtrip().unwrap();
    session.expect("panel", "pointer entered");
    for (time, state) in [(2, ButtonState::Pressed), (3, ButtonState::Released)] {
        pointer.button(time, 0x110, state);
        pointer.frame();
        conn.roundtrip().unwrap();
    }
    // Keep the device connected until the session ends. Removing it here
    // would race button processing with a seat capability change.
    conn
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(label: &str, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(8);
    while !ready() {
        assert!(Instant::now() < until, "timed out waiting for {label}");
        sleep(Duration::from_millis(25));
    }
}

struct Session {
    dir: tempfile::TempDir,
    socket: PathBuf,
}

impl Session {
    fn cmd(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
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

    fn start(&self, cmd: &mut Command, name: &str) -> Process {
        let log = File::create(self.dir.path().join(name)).unwrap();
        Process(
            cmd.stdout(log)
                .spawn()
                .unwrap_or_else(|e| panic!("cannot start {name}: {e}")),
        )
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap()
    }

    fn run(&self, program: &str, args: &[&str]) {
        let mut child = self.start(self.cmd(program).args(args), program);
        wait_for(program, || match child.0.try_wait().unwrap() {
            None => false,
            Some(status) => {
                assert!(status.success(), "{program} failed: {status}");
                true
            }
        });
    }

    fn expect(&self, name: &str, event: &str) {
        wait_for(event, || self.read(name).contains(event));
    }

    fn area(&self, width: i32, height: i32) {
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

#[test]
#[ignore = "requires river, dbus-daemon, wlr-randr, stdbuf, wev and wtype"]
fn panel_reservation_and_focus() {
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
        .env("WLR_HEADLESS_OUTPUTS", "1")
        .args(["-no-xwayland", "-log-level", "warning", "-c", "true"]);
    let mut panel = session.cmd(env!("CARGO_BIN_EXE_evergreen-panel"));
    if let Some(device) = std::env::var_os("EVERGREEN_TEST_RENDER_NODE") {
        river
            .env("WLR_RENDERER", "gles2")
            .env("WLR_RENDER_DRM_DEVICE", device);
        panel
            .env("ICED_BACKEND", "wgpu")
            .env("WGPU_BACKEND", "vulkan");
    } else {
        river.env("WLR_RENDERER", "pixman");
        panel.env("ICED_BACKEND", "tiny-skia");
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
    panel.env("WAYLAND_DISPLAY", &session.socket);
    let bin = Path::new(env!("CARGO_BIN_EXE_evergreen-panel"))
        .parent()
        .unwrap();
    let _wm = session.start(session.cmd(bin.join("evergreen-wm")).arg("--trace"), "wm");
    session.area(1280, 720);
    let _client = session.start(session.cmd("stdbuf").args(["-oL", "wev"]), "client");
    session.expect("client", "activated");
    session.run("wtype", &["-s", "150", "-k", "a"]);
    session.expect("client", "utf8: 'a'");
    let panel = session.start(panel.arg("--trace"), "panel");
    session.area(1280, 676);
    session.run("wlr-randr", &["--output", "HEADLESS-1", "--scale", "1.25"]);
    session.area(1024, 532);
    let _pointer = click_launcher(&session, 1024, 576);
    session.expect("wm", "layer-focus Exclusive");
    session.area(1024, 532);
    // Keep one keyboard connected across dismissal. A reconnect could mask lost focus.
    session.run(
        "wtype",
        &[
            "-s", "200", "-k", "e", "-s", "100", "-k", "Escape", "-s", "100", "-k", "Escape", "-s",
            "200", "-k", "z",
        ],
    );
    session.expect("panel", "menu input accepted");
    session.expect("panel", "menu filter cleared");
    session.expect("wm", "layer-focus None");

    session.expect("client", "utf8: 'z'");
    assert!(
        !session.read("client").contains("utf8: 'e'"),
        "menu input leaked"
    );
    session.area(1024, 532);
    drop(panel);
    session.area(1024, 576);
}
