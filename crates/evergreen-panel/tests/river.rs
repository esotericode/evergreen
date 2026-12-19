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

fn check_menu(session: &Session, input: Input) {
    let mut panel = session.cmd(env!("CARGO_BIN_EXE_evergreen-panel"));
    if std::env::var_os("EVERGREEN_TEST_RENDER_NODE").is_some() {
        panel
            .env("ICED_BACKEND", "wgpu")
            .env("WGPU_BACKEND", "vulkan");
    } else {
        panel.env("ICED_BACKEND", "tiny-skia");
    }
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
    let (conn, pointer) = launcher_pointer(session, 1024, 576);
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
