// SPDX-License-Identifier: GPL-3.0-or-later
//! Live panel checks confined to the disposable compositor in support.
#[path = "support/frames.rs"]
mod frames;
#[path = "support/scale.rs"]
mod scale;
#[path = "support/state.rs"]
mod state;
mod support;
use evergreen_test_support::{
    keyboard::Keys,
    pointer::{Mouse, Pointer, click, virtual_pointer},
};
use rustix::process::{Pid, Signal, kill_process};
use std::{fs, process::Stdio, thread::sleep, time::Duration};
use support::{Process, Session, wait_for, with_river};
use wayland_client::Connection;

fn launcher_pointer(
    session: &Session,
    client: &str,
    width: u32,
    height: u32,
) -> (Connection, Pointer) {
    point_at_launcher(
        session,
        client,
        width,
        height,
        virtual_pointer(&session.socket),
    )
}

fn point_at_launcher(
    session: &Session,
    client: &str,
    width: u32,
    height: u32,
    (conn, pointer): (Connection, Pointer),
) -> (Connection, Pointer) {
    // The work area can change before clients have acquired the new pointer.
    // Start over the centered test window and wait for actual seat delivery.
    pointer.motion_absolute(0, width / 2, height / 2, width, height);
    pointer.frame();
    conn.roundtrip().unwrap();
    session.expect(client, "wl_pointer] enter:");

    pointer.motion_absolute(1, 36, height - 22, width, height);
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
#[ignore = "requires river, dbus-daemon, grim, wlr-randr, stdbuf, wev and wtype"]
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

fn panel_command(session: &Session) -> std::process::Command {
    let mut panel = session.cmd(env!("CARGO_BIN_EXE_evergreen-panel"));
    if std::env::var_os("EVERGREEN_TEST_RENDER_NODE").is_some() {
        panel
            .env("ICED_BACKEND", "wgpu")
            .env("WGPU_BACKEND", "vulkan");
    } else {
        panel.env("ICED_BACKEND", "tiny-skia");
    }
    panel.arg("--trace");
    panel
}

fn start_panel(session: &Session) -> Process {
    let panel = session.start(&mut panel_command(session), "panel");
    session.area(1280, 676);
    panel
}

fn open_menu(session: &Session, conn: &Connection, pointer: &Pointer, time: u32) {
    let start = session.read("wm").len();
    click(conn, pointer, time);
    session.expect_after("wm", start, "layer-focus OnDemand");
}

fn check_menu(session: &Session, input: Input) {
    // Keep both devices connected. Changing seat capabilities mid-test can
    // make wev bind a second keyboard and report the same press twice.
    let pointer = virtual_pointer(&session.socket);
    let _keyboard = keep_keyboard(session);
    let _client = session.start(session.cmd("stdbuf").args(["-oL", "wev"]), "client");
    session.expect("client", "activated");
    session.expect("client", "wl_keyboard] repeat_info:");
    session.run("wtype", &["-s", "150", "-k", "a"]);
    session.expect("client", "utf8: 'a'");
    let _ime = match input {
        Input::Plain => None,
        Input::Hangul => Some(session.start_hangul()),
    };
    let panel = start_panel(session);
    session.run("wlr-randr", &["--output", "HEADLESS-1", "--scale", "1.25"]);
    session.area(1024, 532);
    // The work area can change before the resized surface is on screen.
    // At 125% the bar starts at physical row 665 instead of 676. Wait for
    // its left margin in that newly covered strip before moving the pointer.
    wait_for("scaled panel frame", || {
        let shot = session
            .cmd("grim")
            .args(["-s", "1", "-g", "1,534 3x3", "-t", "ppm", "-"])
            .output()
            .unwrap();
        assert!(shot.status.success(), "grim: {:?}", shot.stderr);
        shot.stdout.ends_with(&[26; 3 * 3 * 3])
    });
    let (conn, pointer) = point_at_launcher(session, "client", 1024, 576, pointer);
    // Reopen on the same seat. A stale text input context can break the next popup.
    for time in [2, 4] {
        let wm_start = session.read("wm").len();
        let panel_start = session.read("panel").len();
        let client_start = session.read("client").len();
        open_menu(session, &conn, &pointer, time);
        session.area(1024, 532);

        session.expect_after("client", client_start, "wl_keyboard] leave:");
        let unfocused = session.read("client").len();
        type_in_menu(session, &input, panel_start, time == 4);
        session.expect_after("wm", wm_start, "layer-focus None");
        // Focus returns only after River reports focus_none and the manager
        // refocuses the window in a later manage sequence. Type after that.
        session.expect_after("client", unfocused, "wl_keyboard] enter:");
        session.run("wtype", &["-k", "z"]);
        session.expect_after("client", client_start, "utf8: 'z'");
        let client = session.read("client");
        let presses = client[client_start..]
            .lines()
            .filter(|line| line.contains("wl_keyboard") && line.contains("(pressed)"))
            .collect::<Vec<_>>();
        let panel_events = &session.read("panel")[panel_start..];
        assert_eq!(
            presses.len(),
            1,
            "only the key after dismissal should reach the client: {presses:?}\n{panel_events}\n--- client since menu opened ---\n{}\n--- wm since menu opened ---\n{}",
            &client[client_start..],
            &session.read("wm")[wm_start..]
        );
        check_edits(panel_events, &input);
        session.area(1024, 532);
    }
    drop(panel);
    session.area(1024, 576);
}

fn type_in_menu(session: &Session, input: &Input, panel_start: usize, reopened: bool) {
    // keep_keyboard maintains the seat between commands. Send each key
    // once and require the edit or composition event before continuing.
    let step = |key: &str, event: &str| {
        let start = session.read("panel").len();
        session.run("wtype", &["-k", key]);
        session.expect_after("panel", start, event);
    };
    match input {
        Input::Plain => {
            session.run("wtype", &["-s", "200", "-k", "e"]);
            session.expect_after("panel", panel_start, "menu input accepted");
            if reopened {
                // Preserve the immediate edit after Escape in one input batch.
                let start = session.read("panel").len();
                session.run("wtype", &["-k", "Escape", "-k", "e"]);
                session.expect_after("panel", start, "menu input accepted");
            } else {
                step("Escape", "menu filter cleared");
                step("e", "menu input accepted");
            }
            step("Escape", "menu filter cleared");
        }
        Input::Hangul => {
            session.expect_after("panel", panel_start, "preedit cleared");
            session.run("fcitx5-remote", &["-s", "hangul"]);
            wait_for("Hangul engine (install fcitx5-hangul)", || {
                session.run("fcitx5-remote", &["-n"]);
                session.read("fcitx5-remote").trim() == "hangul"
            });
            // Observe the cancelled consonant and both stages of each
            // syllable independently, including on a busy compositor.
            step("r", "preedit updated");
            step("BackSpace", "preedit cleared");
            for _ in 0..2 {
                step("r", "preedit updated");
                step("k", "preedit updated");
                step("Return", "menu input accepted");
                step("Escape", "menu filter cleared");
            }
        }
    }
    session.run("wtype", &["-k", "Escape"]);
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
        assert_eq!(restarted.matches("preedit updated").count(), 2, "{trace}");
        assert_eq!(trace.matches("composition committed").count(), 2, "{trace}");
    }
}

fn open_client(session: &Session, name: &str) -> Process {
    let client = session.start(session.cmd("stdbuf").args(["-oL", "wev"]), name);
    session.expect(name, "configure:");
    client
}

// Keep a keyboard on the seat between short wtype commands. Detaching the
// last device can send a keyboard leave and dismiss the menu before a click.
fn keep_keyboard(session: &Session) -> Process {
    session.start(
        session.cmd("wtype").arg("-").stdin(Stdio::piped()),
        "keyboard",
    )
}

fn assert_menu_active(session: &Session) {
    let trace = session.read("wm");
    assert_eq!(
        trace.lines().rev().find(|s| s.starts_with("layer-focus ")),
        Some("layer-focus OnDemand")
    );
}

#[test]
#[ignore = "requires the private River test tools"]
fn a_key_repeats_only_while_it_is_down() {
    let (e, escape, backspace) = (18, 1, 14);
    // Longer than the delay before a held key repeats.
    let hold = || sleep(Duration::from_millis(1000));
    with_river(|session| {
        let pointer = virtual_pointer(&session.socket);
        let keys = Keys::new(&session.socket);
        let _client = open_client(session, "client");
        let panel = start_panel(session);
        let (conn, pointer) = point_at_launcher(session, "client", 1280, 720, pointer);
        open_menu(session, &conn, &pointer, 2);
        // Only the first letter of an empty search field is reported.
        let first_letter = || {
            let start = session.read("panel").len();
            keys.press(e);
            session.expect_after("panel", start, "menu input accepted");
        };

        // The panel is busy when the key goes up. It then finds the end of the
        // delay and the release at the same time.
        first_letter();
        let id = Pid::from_child(&panel.0);
        kill_process(id, Signal::STOP).unwrap();
        hold();
        keys.let_go(e);
        kill_process(id, Signal::CONT).unwrap();
        keys.tap(backspace);
        first_letter();
        keys.let_go(e);

        // Held keys do repeat. A busy computer needs longer to show it.
        keys.tap(e);
        keys.press(backspace);
        hold();
        hold();
        keys.let_go(backspace);
        first_letter();
        keys.let_go(e);

        // Escape first clears the search and then closes the menu. That takes
        // two presses, however long the first one is.
        let start = session.read("panel").len();
        keys.press(escape);
        session.expect_after("panel", start, "menu filter cleared");
        hold();
        keys.let_go(escape);
        assert_menu_active(session);
        first_letter();
        keys.let_go(e);
    });
}

fn press(session: &Session, key: &str) {
    session.run("wtype", &["-s", "150", "-k", key]);
}

#[test]
#[ignore = "requires the private River test tools"]
fn focus_recovery_when_menu_target_closes() {
    with_river(|session| {
        let _keyboard = keep_keyboard(session);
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
        // River can restore keyboard focus in a later manage sequence.
        // Require a fresh enter on the survivor before sending a single key.
        let start = session.read("first").len();
        assert_menu_active(session);
        session.run("wtype", &["-k", "Escape"]);
        session.expect("wm", "layer-focus None");
        session.expect_after("first", start, "wl_keyboard] enter:");
        session.run("wtype", &["-k", "z"]);
        session.expect_after("first", start, "utf8: 'z'");
        assert!(
            !session.read("late").contains("wl_keyboard] enter:"),
            "an unfocused newcomer took keyboard focus"
        );
        assert!(!session.read("late").contains("utf8: 'z'"));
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
        let _keyboard = keep_keyboard(session);
        let _original = open_client(session, "original");
        session.expect("original", "activated");
        let panel = start_panel(session);
        let (conn, pointer) = launcher_pointer(session, "original", 1280, 720);
        open_menu(session, &conn, &pointer, 2);
        let _late = open_client(session, "late");
        press(session, "e");
        session.expect("panel", "menu input accepted");
        assert_menu_active(session);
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
        pointer.motion_absolute(4, 36, 746, 1024, 768);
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

#[test]
#[ignore = "requires the private River test tools"]
fn outside_click_dismisses_menu_and_focuses_clicked_window() {
    with_river(|session| {
        let _keyboard = keep_keyboard(session);
        let _original = open_client(session, "original");
        session.expect("original", "activated");
        let panel = start_panel(session);
        let (conn, pointer) = launcher_pointer(session, "original", 1280, 720);
        open_menu(session, &conn, &pointer, 2);
        press(session, "e");
        session.expect("panel", "menu input accepted");

        // This second window has never had focus. Restoring the first would be wrong.
        let _second = open_client(session, "second");
        pointer.motion_absolute(4, 640, 360, 1280, 720);
        pointer.frame();
        conn.roundtrip().unwrap();
        session.expect("second", "wl_pointer] enter:");
        assert_menu_active(session);
        // Queue the outside press and the next launcher click in one
        // dispatch, as when the panel falls behind under load.
        use rustix::process::{Pid, Signal, kill_process};
        let pid = Pid::from_child(&panel.0);
        kill_process(pid, Signal::STOP).unwrap();
        click(&conn, &pointer, 5);
        session.expect("second", "wl_pointer] button:");
        session.expect("second", "wl_keyboard] enter:");
        press(session, "z");
        session.expect("second", "utf8: 'z'");
        session.expect("wm", "layer-focus None");
        assert!(!session.read("original").contains("utf8: 'z'"));
        let second = session.read("second");
        assert_eq!(second.matches("wl_pointer] button:").count(), 2);
        assert!(!second.contains("utf8: 'e'"));
        // Reopening with one click also checks that the old menu really closed.
        pointer.motion_absolute(7, 36, 698, 1280, 720);
        pointer.frame();
        conn.roundtrip().unwrap();
        let start = session.read("wm").len();
        click(&conn, &pointer, 8);
        let reopened = session.read("panel").len();
        kill_process(pid, Signal::CONT).unwrap();
        session.expect_after("wm", start, "layer-focus OnDemand");
        press(session, "r");
        session.expect_after("panel", reopened, "menu input accepted");
        // A deliberate toggle must still close the newly focused menu.
        let start = session.read("wm").len();
        click(&conn, &pointer, 10);
        session.expect_after("wm", start, "layer-focus None");
    });
}

#[test]
#[ignore = "requires the private River test tools"]
fn outside_click_on_desktop_or_bar_preserves_previous_focus() {
    with_river(|session| {
        let _keyboard = keep_keyboard(session);
        let _original = open_client(session, "original");
        session.expect("original", "activated");
        let _panel = start_panel(session);
        let (conn, pointer) = launcher_pointer(session, "original", 1280, 720);
        for (time, x, y, key) in [(2, 1100, 180, "z"), (8, 800, 698, "q"), (14, 36, 698, "b")] {
            let start = session.read("wm").len();
            let panel = session.read("panel").len();
            open_menu(session, &conn, &pointer, time);
            press(session, "e");
            session.expect_after("panel", panel, "menu input accepted");
            pointer.motion_absolute(time + 2, x, y, 1280, 720);
            pointer.frame();
            conn.roundtrip().unwrap();
            assert_menu_active(session);
            click(&conn, &pointer, time + 3);
            session.expect_after("wm", start, "layer-focus None");
            press(session, key);
            session.expect("original", &format!("utf8: '{key}'"));
            pointer.motion_absolute(time + 5, 36, 698, 1280, 720);
            pointer.frame();
            conn.roundtrip().unwrap();
        }
    });
}

#[test]
#[ignore = "requires the private River test tools"]
fn alt_f4_respects_menu_focus_and_closes_only_the_active_window() {
    with_river(|session| {
        let _keyboard = keep_keyboard(session);
        let _first = open_client(session, "first");
        session.expect("first", "activated");
        let _second = open_client(session, "second");
        session.expect("second", "activated");
        // A standalone manager must not reserve the private launcher chord.
        session.run(
            "wtype",
            &[
                "-s", "150", "-M", "ctrl", "-M", "logo", "-k", "Escape", "-m", "logo", "-m", "ctrl",
            ],
        );
        session.expect("second", "sym: Escape");
        press(session, "a");
        session.expect("second", "utf8: 'a'");

        let _panel = start_panel(session);
        let (conn, pointer) = launcher_pointer(session, "second", 1280, 720);
        open_menu(session, &conn, &pointer, 2);
        let close = ["-s", "150", "-M", "alt", "-k", "F4", "-m", "alt"];
        session.run("wtype", &close);
        assert_menu_active(session);
        press(session, "Escape");
        session.expect("wm", "layer-focus None");
        press(session, "b");
        session.expect("second", "utf8: 'b'");

        session.run("wtype", &close);
        session.expect("second", "xdg_toplevel] close");
        session.expect("wm", "window closed");
        press(session, "z");
        session.expect("first", "utf8: 'z'");
        assert!(!session.read("first").contains("xdg_toplevel] close"));
        assert!(!session.read("second").contains("sym: F4"));
    });
}

fn begin_drag(session: &Session, mouse: &mut Mouse, focused: &str, button: u32) {
    let offset = session.read(focused).len();
    let mut modifier = session.start(
        session
            .cmd("wtype")
            .args(["-M", "logo", "-", "-m", "logo"])
            .stdin(Stdio::piped()),
        "modifier",
    );
    session.expect_after(focused, offset, "Mod4");
    let mark = session.read("wm").len();
    mouse.button(button, true);
    let action = if button == 0x110 { "move" } else { "resize" };
    session.expect_after("wm", mark, &format!("drag begin {action}"));
    // Releasing Super during a drag should not end the pointer operation.
    drop(modifier.0.stdin.take());
    wait_for("release of Super", || {
        modifier.0.try_wait().unwrap().is_some()
    });
}

#[test]
#[ignore = "requires private River, wev and wtype"]
fn floating_move_resize_and_cancel() {
    with_river(|session| {
        let mut mouse = Mouse::new(&session.socket);
        let _keyboard = keep_keyboard(session);
        let _panel = start_panel(session);
        let _first = open_client(session, "first");
        session.expect("first", "activated");
        let _second = open_client(session, "second");
        session.expect("second", "activated");
        mouse.move_to(640, 338);
        session.expect("second", "wl_pointer] enter:");
        let frames = session.read("wm");
        let mapped = |bounds: &str| {
            frames
                .lines()
                .find_map(|l| l.strip_prefix("frame ")?.strip_suffix(bounds))
                .unwrap_or_else(|| panic!("missing {bounds} in {frames}"))
        };
        let first_id = mapped(" 320 98 640 480");
        assert_ne!(first_id, mapped(" 332 134 640 480"));
        let first = format!("frame {first_id} ");

        begin_drag(session, &mut mouse, "second", 0x110);
        mouse.drag_by(58, -4);
        session.expect("wm", " 390 130 640 480");
        mouse.drag_by(50, 8);
        session.expect("wm", " 440 138 640 480");
        mouse.button(0x110, false);
        session.expect("wm", "drag commit");

        // Check the compositor's hit test, independently of the manager trace.
        let offset = session.read("first").len();
        mouse.move_to(380, 310);
        session.expect_after("first", offset, "wl_pointer] enter:");
        let offset = session.read("second").len();
        mouse.move_to(450, 150);
        session.expect_after("second", offset, "wl_pointer] enter:");

        begin_drag(session, &mut mouse, "second", 0x111);
        mouse.drag_by(50, 30);
        session.expect("wm", " 490 168 590 450");
        let mark = session.read("wm").len();
        press(session, "Escape");
        session.expect_after("wm", mark, "drag cancel");
        session.expect_after("wm", mark, " 440 138 640 480");
        mouse.button(0x111, false);

        begin_drag(session, &mut mouse, "second", 0x110);
        mouse.drag_by(45, -30);
        session.expect("wm", " 485 108 640 480");
        let mark = session.read("wm").len();
        session.run(
            "wtype",
            &["-s", "150", "-M", "logo", "-k", "Escape", "-m", "logo"],
        );
        session.expect_after("wm", mark, "drag cancel");
        session.expect_after("wm", mark, " 440 138 640 480");
        mouse.button(0x110, false);
        assert!(
            session
                .read("wm")
                .lines()
                .filter(|line| line.starts_with(&first))
                .all(|line| line.ends_with(" 320 98 640 480"))
        );
        press(session, "z");
        session.expect("second", "utf8: 'z'");
        assert!(!session.read("second").contains("sym: Escape"));
        session.area(1280, 676);
    });
}

#[test]
#[ignore = "requires private River, wev and wtype"]
fn floating_resize_stops_at_the_panel_and_close_during_move_releases_the_seat() {
    with_river(|session| {
        let mut mouse = Mouse::new(&session.socket);
        let _keyboard = keep_keyboard(session);
        let _panel = start_panel(session);
        let _first = open_client(session, "first");
        session.expect("first", "activated");
        let _second = open_client(session, "second");
        session.expect("second", "activated");
        mouse.move_to(800, 430);
        session.expect("second", "wl_pointer] enter:");
        begin_drag(session, &mut mouse, "second", 0x111);
        mouse.drag_by(100, 200);
        session.expect("wm", " 332 134 740 542");
        mouse.button(0x111, false);
        session.expect("wm", "drag commit");
        session.expect("second", "width: 740; height: 542");

        // The expanded strip only belongs to the resized window.
        let at = session.read("second").len();
        mouse.move_to(1000, 620);
        session.expect_after("second", at, "wl_pointer]");
        begin_drag(session, &mut mouse, "second", 0x110);
        mouse.drag_by(-140, -60);
        session.expect("wm", " 192 74 740 542");
        let at = session.read("wm").len();
        session.run(
            "wtype",
            &["-s", "150", "-M", "alt", "-k", "F4", "-m", "alt"],
        );
        session.expect("second", "xdg_toplevel] close");
        session.expect_after("wm", at, "drag cancel");
        mouse.button(0x110, false);
        // River may have entered the survivor as soon as the other window
        // closed. Cross its boundary explicitly to require a fresh event.
        mouse.move_to(50, 50);
        let mark = session.read("first").len();
        mouse.move_to(640, 338);
        session.expect_after("first", mark, "wl_pointer] enter:");
        press(session, "Escape");
        session.expect("first", "sym: Escape");
        press(session, "z");
        session.expect("first", "utf8: 'z'");
        assert!(!session.read("first").contains("xdg_toplevel] close"));
        session.area(1280, 676);
    });
}

#[test]
#[ignore = "requires private River, wev and wlr-randr"]
fn work_area_shrink_refits_oversized_window_above_panel() {
    with_river(|session| {
        let _panel = start_panel(session);
        let _client = open_client(session, "client");
        session.expect("wm", " 320 98 640 480");
        session.run(
            "wlr-randr",
            &["--output", "HEADLESS-1", "--custom-mode", "800x450"],
        );
        session.area(800, 406);
        session.expect("client", "width: 640; height: 406");
        session.expect("wm", " 160 0 640 406");
    });
}
