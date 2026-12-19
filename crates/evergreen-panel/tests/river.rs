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

fn launcher_pointer(session: &Session, width: u32, height: u32) -> (Connection, Pointer) {
    let conn = Connection::from_socket(UnixStream::connect(&session.socket).unwrap()).unwrap();
    let (globals, queue) = registry_queue_init::<Driver>(&conn).unwrap();
    let manager: PointerManager = globals.bind(&queue.handle(), 1..=2, ()).unwrap();
    let pointer = manager.create_virtual_pointer(None, &queue.handle(), ());
    conn.roundtrip().unwrap();

    pointer.motion_absolute(1, 62, height - 22, width, height);
    pointer.frame();
    conn.roundtrip().unwrap();
    session.expect("panel", "pointer entered");
    // Keep the device connected until the session ends. Removing it after a
    // click could race button processing with a seat capability change.
    (conn, pointer)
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
        self.expect_after(name, 0, event);
    }

    fn expect_after(&self, name: &str, offset: usize, event: &str) {
        wait_for(event, || self.read(name)[offset..].contains(event));
    }

    fn start_hangul(&self) -> Process {
        let config = self.dir.path().join(".config/fcitx5");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("profile"),
            include_str!("fixtures/fcitx5-profile"),
        )
        .unwrap();
        let mut ime = self.start(
            self.cmd("fcitx5").args([
                "-D",
                "--disable=all",
                "--enable=wayland,waylandim,dbus,keyboard,hangul",
                "--verbose=default=2",
            ]),
            "fcitx",
        );
        wait_for("private Fcitx bus name", || {
            assert!(ime.0.try_wait().unwrap().is_none(), "Fcitx exited early");
            self.cmd("fcitx5-remote")
                .arg("--check")
                .output()
                .unwrap()
                .status
                .success()
        });
        ime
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
    check_menu(Input::Plain);
}

#[test]
#[ignore = "requires the River test tools plus fcitx5 and fcitx5-hangul"]
fn panel_composition_and_focus() {
    check_menu(Input::Hangul);
}

enum Input {
    Plain,
    Hangul,
}

fn check_menu(input: Input) {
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
    let _ime = match input {
        Input::Plain => None,
        Input::Hangul => Some(session.start_hangul()),
    };
    let panel = session.start(panel.arg("--trace"), "panel");
    session.area(1280, 676);
    session.run("wlr-randr", &["--output", "HEADLESS-1", "--scale", "1.25"]);
    session.area(1024, 532);
    let (conn, pointer) = launcher_pointer(&session, 1024, 576);
    // Reopen on the same seat. A stale text input context can break the next popup.
    for time in [2, 4] {
        let wm_start = session.read("wm").len();
        let panel_start = session.read("panel").len();
        let client_start = session.read("client").len();
        pointer.button(time, 0x110, ButtonState::Pressed);
        pointer.frame();
        pointer.button(time + 1, 0x110, ButtonState::Released);
        pointer.frame();
        conn.roundtrip().unwrap();
        session.expect_after("wm", wm_start, "layer-focus Exclusive");
        session.area(1024, 532);

        type_in_menu(&session, &input, panel_start);
        session.expect_after("wm", wm_start, "layer-focus None");
        session.expect_after("client", client_start, "utf8: 'z'");
        let client = session.read("client");
        let presses = client[client_start..]
            .lines()
            .filter(|line| line.contains("wl_keyboard") && line.contains("(pressed)"))
            .count();
        assert_eq!(
            presses, 1,
            "only the key after dismissal should reach the client"
        );
        check_edits(&session.read("panel")[panel_start..], &input);
        session.area(1024, 532);
    }
    drop(panel);
    session.area(1024, 576);
}

fn type_in_menu(session: &Session, input: &Input, panel_start: usize) {
    let sequence: &[&str] = match input {
        Input::Plain => &["e", "Escape", "e"],
        Input::Hangul => {
            // Wait for the text input context before selecting the engine.
            session.expect_after("panel", panel_start, "preedit cleared");
            session.run("fcitx5-remote", &["-s", "hangul"]);
            wait_for("Hangul engine (install fcitx5-hangul)", || {
                session.run("fcitx5-remote", &["-n"]);
                session.read("fcitx5-remote").trim() == "hangul"
            });
            // Cancel a consonant, commit a syllable, clear and compose again.
            &[
                "r",
                "BackSpace",
                "r",
                "k",
                "Return",
                "Escape",
                "r",
                "k",
                "Return",
            ]
        }
    };
    // Keep one keyboard connected across dismissal. A reconnect could mask lost focus.
    let mut keys = vec!["-s", "200"];
    for key in sequence.iter().copied().chain(["Escape", "Escape"]) {
        keys.extend(["-k", key, "-s", "120"]);
    }
    keys.extend(["-s", "100", "-k", "z"]);
    session.run("wtype", &keys);
}

fn check_edits(trace: &str, input: &Input) {
    let edits: Vec<_> = trace
        .lines()
        .filter(|line| line.starts_with("menu "))
        .collect();
    assert_eq!(
        edits,
        ["menu input accepted", "menu filter cleared"].repeat(2),
        "clearing the filter must keep search focused"
    );
    if let Input::Hangul = input {
        // A cancelled preedit must leave the filter untouched. Raw keystrokes
        // reaching the widget would also fail this ordering check.
        let (_, editing) = trace.split_once("preedit updated").expect("no preedit");
        let (before_input, _) = editing.split_once("menu input accepted").unwrap();
        let (_, restarted) = before_input
            .split_once("preedit cleared")
            .expect("no cancellation");
        assert_eq!(restarted.matches("preedit updated").count(), 2);
        assert_eq!(trace.matches("composition committed").count(), 2);
    }
}
