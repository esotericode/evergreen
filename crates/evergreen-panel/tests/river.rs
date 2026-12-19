// SPDX-License-Identifier: GPL-3.0-or-later
//! Live panel checks confined to the disposable compositor in support.
mod support;
use std::{fs, os::unix::net::UnixStream};
use support::{Driver, Process, Session, wait_for, with_river};
use wayland_client::{
    Connection, delegate_noop, globals::registry_queue_init, protocol::wl_pointer::ButtonState,
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1 as PointerManager,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1 as Pointer,
};

delegate_noop!(Driver: ignore PointerManager);
delegate_noop!(Driver: ignore Pointer);

fn launcher_pointer(
    session: &Session,
    client: &str,
    width: u32,
    height: u32,
) -> (Connection, Pointer) {
    let conn = Connection::from_socket(UnixStream::connect(&session.socket).unwrap()).unwrap();
    let (globals, queue) = registry_queue_init::<Driver>(&conn).unwrap();
    let manager: PointerManager = globals.bind(&queue.handle(), 1..=2, ()).unwrap();
    let pointer = manager.create_virtual_pointer(None, &queue.handle(), ());
    conn.roundtrip().unwrap();

    // The work area can change before clients have acquired the new pointer.
    // Start over the centered test window and wait for actual seat delivery.
    pointer.motion_absolute(0, width / 2, height / 2, width, height);
    pointer.frame();
    conn.roundtrip().unwrap();
    session.expect(client, "wl_pointer] enter:");

    pointer.motion_absolute(1, 62, height - 22, width, height);
    pointer.frame();
    conn.roundtrip().unwrap();
    session.expect("panel", "pointer entered");
    // Keep the device connected until the session ends. Removing it after a
    // click could race button processing with a seat capability change.
    (conn, pointer)
}

impl Session {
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
}

#[test]
#[ignore = "requires river, dbus-daemon, wlr-randr, stdbuf, wev and wtype"]
fn panel_reservation_and_focus() {
    with_river(|session| check_menu(session, Input::Plain));
}

#[test]
#[ignore = "requires the River test tools plus fcitx5 and fcitx5-hangul"]
fn panel_composition_and_focus() {
    with_river(|session| check_menu(session, Input::Hangul));
}

enum Input {
    Plain,
    Hangul,
}

fn start_panel(session: &Session) -> Process {
    let mut panel = session.cmd(env!("CARGO_BIN_EXE_evergreen-panel"));
    if std::env::var_os("EVERGREEN_TEST_RENDER_NODE").is_some() {
        panel
            .env("ICED_BACKEND", "wgpu")
            .env("WGPU_BACKEND", "vulkan");
    } else {
        panel.env("ICED_BACKEND", "tiny-skia");
    }
    let panel = session.start(panel.arg("--trace"), "panel");
    session.area(1280, 676);
    panel
}

fn click(conn: &Connection, pointer: &Pointer, time: u32) {
    pointer.button(time, 0x110, ButtonState::Pressed);
    pointer.frame();
    pointer.button(time + 1, 0x110, ButtonState::Released);
    pointer.frame();
    conn.roundtrip().unwrap();
}

fn open_menu(session: &Session, conn: &Connection, pointer: &Pointer, time: u32) {
    let start = session.read("wm").len();
    click(conn, pointer, time);
    session.expect_after("wm", start, "layer-focus Exclusive");
}

fn check_menu(session: &Session, input: Input) {
    let _client = session.start(session.cmd("stdbuf").args(["-oL", "wev"]), "client");
    session.expect("client", "activated");
    session.run("wtype", &["-s", "150", "-k", "a"]);
    session.expect("client", "utf8: 'a'");
    let _ime = match input {
        Input::Plain => None,
        Input::Hangul => Some(session.start_hangul()),
    };
    let panel = start_panel(session);
    session.run("wlr-randr", &["--output", "HEADLESS-1", "--scale", "1.25"]);
    session.area(1024, 532);
    let (conn, pointer) = launcher_pointer(session, "client", 1024, 576);
    // Reopen on the same seat. A stale text input context can break the next popup.
    for time in [2, 4] {
        let wm_start = session.read("wm").len();
        let panel_start = session.read("panel").len();
        let client_start = session.read("client").len();
        open_menu(session, &conn, &pointer, time);
        session.area(1024, 532);

        type_in_menu(session, &input, panel_start);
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

fn open_client(session: &Session, name: &str) -> Process {
    let client = session.start(session.cmd("stdbuf").args(["-oL", "wev"]), name);
    session.expect(name, "configure:");
    client
}

fn press(session: &Session, key: &str) {
    session.run("wtype", &["-s", "150", "-k", key]);
}

#[test]
#[ignore = "requires the private River test tools"]
fn focus_recovery_when_menu_target_closes() {
    with_river(|session| {
        let _first = open_client(session, "first");
        session.expect("first", "activated");
        press(session, "a");
        session.expect("first", "utf8: 'a'");

        let original = open_client(session, "original");
        session.expect("original", "activated");
        press(session, "b");
        session.expect("original", "utf8: 'b'");

        let _panel = start_panel(session);
        let (conn, pointer) = launcher_pointer(session, "original", 1280, 720);
        open_menu(session, &conn, &pointer, 2);

        // All three windows have the same app identity. Only two had focus.
        let _late = open_client(session, "late");
        drop(original);
        session.expect("wm", "window closed");
        session.run(
            "wtype",
            &["-s", "180", "-k", "Escape", "-s", "200", "-k", "z"],
        );
        session.expect("wm", "layer-focus None");
        wait_for("key following menu dismissal", || {
            ["first", "late"]
                .iter()
                .any(|name| session.read(name).contains("utf8: 'z'"))
        });
        assert!(
            !session.read("late").contains("utf8: 'z'"),
            "an unfocused newcomer got the next key"
        );
        session.expect("first", "utf8: 'z'");
    });
}

#[test]
#[ignore = "requires the private River test tools"]
fn focus_recovery_without_a_survivor_waits_for_a_click() {
    with_river(|session| {
        let original = open_client(session, "original");
        session.expect("original", "activated");
        let _panel = start_panel(session);
        let (conn, pointer) = launcher_pointer(session, "original", 1280, 720);
        open_menu(session, &conn, &pointer, 2);
        let _late = open_client(session, "late");
        drop(original);
        session.expect("wm", "window closed");
        session.run(
            "wtype",
            &["-s", "180", "-k", "Escape", "-s", "200", "-k", "x"],
        );
        session.expect("wm", "layer-focus None");

        // Use a positive control on the very same window before checking for leaks.
        pointer.motion_absolute(4, 640, 360, 1280, 720);
        pointer.frame();
        conn.roundtrip().unwrap();
        session.expect("late", "wl_pointer] enter:");
        click(&conn, &pointer, 5);
        session.expect("late", "activated");
        press(session, "z");
        session.expect("late", "utf8: 'z'");
        assert!(!session.read("late").contains("utf8: 'x'"));
    });
}

#[test]
#[ignore = "requires the private River test tools"]
fn focus_recovery_after_panel_loss() {
    with_river(|session| {
        let _original = open_client(session, "original");
        session.expect("original", "activated");
        let panel = start_panel(session);
        let (conn, pointer) = launcher_pointer(session, "original", 1280, 720);
        open_menu(session, &conn, &pointer, 2);
        let _late = open_client(session, "late");
        press(session, "e");
        session.expect("panel", "menu input accepted");
        drop(panel);
        session.expect("wm", "layer-focus None");
        session.area(1280, 720);
        press(session, "z");
        session.expect("original", "utf8: 'z'");

        let _replacement = start_panel(session);
        press(session, "q");
        session.expect("original", "utf8: 'q'");
        assert!(!session.read("original").contains("utf8: 'e'"));
        assert!(!session.read("late").contains("(pressed)"));
    });
}

#[test]
#[ignore = "requires the private River test tools and wlr-randr"]
fn panel_recovery_on_display_removal() {
    support::with_outputs(2, |session| {
        session.run(
            "wlr-randr",
            &[
                "--output",
                "HEADLESS-2",
                "--off",
                "--output",
                "HEADLESS-1",
                "--pos",
                "0,0",
            ],
        );
        let _client = open_client(session, "client");
        session.expect("client", "activated");
        let mut panel = start_panel(session);
        let (conn, pointer) = launcher_pointer(session, "client", 1280, 720);
        open_menu(session, &conn, &pointer, 2);

        session.run(
            "wlr-randr",
            &[
                "--output",
                "HEADLESS-2",
                "--on",
                "--custom-mode",
                "1024x768",
                "--pos",
                "1280,0",
            ],
        );
        session.expect("wm", " 1280 0 1024 768");
        session.run(
            "wlr-randr",
            &[
                "--output",
                "HEADLESS-1",
                "--off",
                "--output",
                "HEADLESS-2",
                "--pos",
                "0,0",
            ],
        );
        session.expect("wm", "layer-focus None");
        session.area(1024, 724);
        assert!(panel.0.try_wait().unwrap().is_none());
        press(session, "z");
        session.expect("client", "utf8: 'z'");

        let start = session.read("panel").len();
        pointer.motion_absolute(4, 62, 746, 1024, 768);
        pointer.frame();
        conn.roundtrip().unwrap();
        session.expect_after("panel", start, "pointer entered");
        open_menu(session, &conn, &pointer, 5);
        // Reattaching the original screen must not steal or duplicate the bar.
        session.run(
            "wlr-randr",
            &["--output", "HEADLESS-1", "--on", "--pos", "1024,0"],
        );
        session.expect("wm", " 1024 0 1280 720");
        session.run("wtype", &["-s", "200", "exit", "-s", "180", "-k", "Return"]);
        wait_for("normal panel exit", || {
            let Some(status) = panel.0.try_wait().unwrap() else {
                return false;
            };
            assert!(status.success());
            true
        });
        session.area(1024, 768);
        assert!(!session.read("wm").contains(" 1024 0 1280 676"));
    });
}
