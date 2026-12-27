// SPDX-License-Identifier: GPL-3.0-or-later
//! Run only trusted programs inside the private launcher. Never use an
//! inherited display or signal a process outside the test's own child tree.
use evergreen_test_support::pointer::{Mouse, click, virtual_pointer};
use rustix::process::{Pid, Signal, kill_process};
use std::{
    ffi::OsStr,
    fs::{self, File},
    os::unix::fs::{FileTypeExt, PermissionsExt, symlink},
    os::unix::net::{UnixDatagram, UnixListener},
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::OnceLock,
    thread::sleep,
    time::{Duration, Instant},
};

fn binaries() -> &'static [PathBuf; 4] {
    static BINS: OnceLock<[PathBuf; 4]> = OnceLock::new();
    BINS.get_or_init(|| {
        evergreen_test_support::build([
            "evergreen-session",
            "evergreen-wm",
            "evergreen-panel",
            "evergreen-settings",
        ])
    })
}

/// Without a display, a bus or a login session, so nothing can start.
#[test]
fn every_program_explains_itself_without_starting() {
    let own = [
        env!("CARGO_BIN_EXE_evergreen-agent"),
        env!("CARGO_BIN_EXE_evergreen-appearance"),
    ];
    for program in binaries().iter().cloned().chain(own.map(PathBuf::from)) {
        let result = Command::new(&program)
            .env_clear()
            .arg("--help")
            .output()
            .unwrap();
        let name = program.display();
        assert!(result.status.success(), "{name}: {result:?}");
        assert!(!result.stdout.is_empty(), "{name} says nothing");
        assert!(result.stderr.is_empty(), "{name}: {result:?}");
    }
}

/// Ends with the test, also with one that fails.
struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "requires dbus-daemon and dbus-send"]
fn a_second_appearance_service_leaves_the_first_alone() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("bus");
    let address = format!("unix:path={}", socket.display());
    let bus = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--nopidfile"])
        .arg(format!("--address={address}"))
        .spawn();
    let _bus = Helper(bus.unwrap());
    let until = Instant::now() + Duration::from_secs(10);
    let pause = |waiting_for: &str| {
        assert!(Instant::now() < until, "waited for {waiting_for}");
        sleep(Duration::from_millis(20));
    };
    while !socket.exists() {
        pause("the bus");
    }
    let service = || {
        let service = Command::new(env!("CARGO_BIN_EXE_evergreen-appearance"))
            .env_clear()
            .env("HOME", dir.path())
            .env("DBUS_SESSION_BUS_ADDRESS", &address)
            .spawn();
        Helper(service.unwrap())
    };
    let owner = || {
        let reply = Command::new("dbus-send")
            .arg(format!("--bus={address}"))
            .args(["--print-reply=literal", "--dest=org.freedesktop.DBus", "/"])
            .arg("org.freedesktop.DBus.GetNameOwner")
            .arg("string:org.freedesktop.impl.portal.desktop.evergreen")
            .output()
            .unwrap();
        reply.status.success().then_some(reply.stdout)
    };
    let _first = service();
    let before = loop {
        if let Some(owner) = owner() {
            break owner;
        }
        pause("the first service");
    };
    let mut second = service();
    let status = loop {
        if let Some(status) = second.0.try_wait().unwrap() {
            break status;
        }
        pause("the second service to end");
    };
    assert!(!status.success());
    assert_eq!(owner(), Some(before));
}

struct Run {
    dir: tempfile::TempDir,
    child: Child,
}

// Always resume the private launcher before Run's cleanup, even on panic.
struct Resume(Pid);
impl Drop for Resume {
    fn drop(&mut self) {
        let _ = kill_process(self.0, Signal::CONT);
    }
}

impl Run {
    fn pause_launcher(&self) -> Resume {
        let pid = Pid::from_child(&self.child);
        kill_process(pid, Signal::STOP).unwrap();
        Resume(pid)
    }

    fn start(exe: &Path, args: &[&str]) -> Self {
        Self::with_notify(exe, args, None)
    }

    fn with_notify(exe: &Path, args: &[&str], notify: Option<&OsStr>) -> Self {
        Self::configured(Command::new(exe), args, notify)
    }

    fn configured(mut command: Command, args: &[&str], notify: Option<&OsStr>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        command.env_remove("NOTIFY_SOCKET");
        if let Some(address) = notify {
            command.env("NOTIFY_SOCKET", address);
        }
        let child = command
            .arg("--private")
            .args(args)
            .env("DISPLAY", ":invalid")
            .env("EVERGREEN_TEST_TRACE_STATE", "1")
            .env("WAYLAND_DISPLAY", "unrelated-socket")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent-bus")
            .env("XDG_RUNTIME_DIR", dir.path())
            .env("HOME", dir.path())
            .stdout(File::create(dir.path().join("client")).unwrap())
            .stderr(File::create(dir.path().join("events")).unwrap())
            .spawn()
            .unwrap();
        Self { dir, child }
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap()
    }

    // What a client received last tells a lost key from a late one.
    fn end_of(&self, name: &str) -> String {
        let text = self.read(name);
        let lines: Vec<_> = text.lines().collect();
        lines[lines.len().saturating_sub(60)..].join("\n")
    }

    fn expect(&mut self, name: &str, text: &str) {
        self.expect_count(name, text, 1);
    }

    fn expect_count(&mut self, name: &str, text: &str, count: usize) {
        let until = Instant::now() + Duration::from_secs(15);
        while self.read(name).matches(text).count() < count {
            assert!(
                self.child.try_wait().unwrap().is_none() && Instant::now() < until,
                "missing {text}: {}\nEnd of {name}:\n{}",
                self.read("events"),
                self.end_of(name)
            );
            sleep(Duration::from_millis(20));
        }
    }

    // The first panel can receive more than one snapshot if a revision
    // was skipped. Only count snapshots after the replacement started.
    fn expect_replacement_snapshot(&mut self, count: usize, focus: usize) {
        self.expect_count("events", "started Panel ", 2);
        let events = self.read("events");
        let (old, _) = events.rsplit_once("started Panel ").unwrap();
        let state = format!("panel snapshot count={count} focus={focus} ");
        self.expect_count("events", &state, old.matches(&state).count() + 1);
    }

    // An earlier visit to the same window must not satisfy this wait.
    fn expect_new_event(&mut self, event: &str, action: impl FnOnce(&Self)) {
        let count = self.read("events").matches(event).count();
        action(self);
        self.expect_count("events", event, count + 1);
    }

    fn root(&self) -> PathBuf {
        let log = self.read("events");
        let path = log
            .lines()
            .find_map(|l| l.strip_prefix("session directory "))
            .expect("session path");
        assert!(path.starts_with("/tmp/evergreen-session-"));
        PathBuf::from(path)
    }

    fn pid(&self, role: &str) -> Pid {
        let log = self.read("events");
        let id = log
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix(&format!("started {role} ")))
            .unwrap()
            .parse()
            .unwrap();
        Pid::from_raw(id).unwrap()
    }

    fn stop_component(&self, role: &str) {
        self.signal_component(role, Signal::KILL);
    }

    fn signal_component(&self, role: &str, signal: Signal) {
        let pid = self.pid(role);
        let parent = self.child.id();
        let owned = fs::read_to_string(format!("/proc/{parent}/task/{parent}/children")).unwrap();
        assert!(
            owned
                .split_whitespace()
                .any(|id| id == pid.as_raw_pid().to_string())
        );
        kill_process(pid, signal).unwrap();
    }

    // Only this session's own clients, found by its private runtime path.
    fn signal_clients(&self, name: &str, signal: Signal) {
        let runtime = format!("XDG_RUNTIME_DIR={}/run", self.root().display());
        let mut count = 0;
        for entry in fs::read_dir("/proc").unwrap().flatten() {
            let dir = entry.path();
            let matches = |file: &str, test: &dyn Fn(&[u8]) -> bool| {
                fs::read(dir.join(file)).is_ok_and(|bytes| test(&bytes))
            };
            if matches("comm", &|b| b.trim_ascii_end() == name.as_bytes())
                && matches("environ", &|b| {
                    b.split(|&c| c == 0).any(|v| v == runtime.as_bytes())
                })
            {
                let id = entry.file_name().to_str().unwrap().parse().unwrap();
                kill_process(Pid::from_raw(id).unwrap(), signal).unwrap();
                count += 1;
            }
        }
        assert!(count > 0, "no {name} in this session");
    }

    fn socket(&self) -> PathBuf {
        let run = self.root().join("run");
        fs::read_dir(&run)
            .unwrap()
            .flatten()
            .find(|f| {
                f.file_name().as_encoded_bytes().starts_with(b"wayland-")
                    && f.file_type().unwrap().is_socket()
            })
            .unwrap()
            .path()
    }

    fn keys(&self, keys: &[&str]) {
        self.display_command("wtype", &["-s", "150"], keys);
    }

    fn display_command(&self, program: &str, options: &[&str], args: &[&str]) {
        let socket = self.socket();
        let result = Command::new(program)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("XDG_RUNTIME_DIR", socket.parent().unwrap())
            .env("WAYLAND_DISPLAY", &socket)
            .args(options)
            .args(args)
            .status()
            .unwrap();
        assert!(result.success(), "{program}: {}", self.read("events"));
    }

    // A panel update can precede the Wayland keyboard enter. Require a
    // fresh enter on the intended client after the popup has taken focus.
    fn expect_keyboard_return(&mut self, client: &str, dismiss: impl FnOnce(&Self)) {
        let log = self.root().join("home").join(client);
        let log = log.to_str().unwrap();
        let enter = "wl_keyboard] enter:";
        let before = self.read(log).matches(enter).count();
        dismiss(self);
        self.expect_count(log, enter, before + 1);
    }

    // wtype can exit before the receiving client has logged its key.
    // Send once, then wait for the target and reject wrong-focus delivery.
    fn type_in(&mut self, key: &str, target: &str, others: &[&str]) {
        self.keys(&["-k", key]);
        self.expect_key(key, target, others);
    }

    fn expect_key(&mut self, key: &str, target: &str, others: &[&str]) {
        let home = self.root().join("home");
        let typed = |name| {
            fs::read_to_string(home.join(name))
                .unwrap()
                .contains(&format!("utf8: '{key}'"))
        };
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            let received = typed(target);
            for other in others {
                assert!(!typed(other), "key {key} reached {other}");
            }
            if received {
                return;
            }
            assert!(
                Instant::now() < until && self.child.try_wait().unwrap().is_none(),
                "key {key} missing in {target}: {}",
                self.read("events")
            );
            sleep(Duration::from_millis(15));
        }
    }

    fn key(&mut self, name: &str) {
        self.keys(&["-k", name]);
        self.expect("client", &format!("utf8: '{name}'"));
    }

    fn finish(mut self, success: bool) -> String {
        let until = Instant::now() + Duration::from_secs(15);
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(
                Instant::now() < until,
                "shutdown timed out: {}",
                self.read("events")
            );
            sleep(Duration::from_millis(20));
        };
        let log = self.read("events");
        assert_eq!(status.success(), success, "{status}: {log}");
        // The session replaces a lost panel, which would hide its crash.
        assert!(!log.contains("panicked at"), "{log}");
        assert!(!self.root().exists(), "session directory survived: {log}");
        for line in log.lines().filter(|l| l.starts_with("started ")) {
            let id: u32 = line.split_whitespace().last().unwrap().parse().unwrap();
            assert!(
                !Path::new(&format!("/proc/{id}")).exists(),
                "process survived: {line}"
            );
        }
        log
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = kill_process(Pid::from_child(&self.child), Signal::TERM);
            let _ = self.child.wait();
        }
    }
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn smoke_reserves_one_bar_and_stops() {
    let log = Run::start(&binaries()[0], &["--smoke"]).finish(true);
    assert_eq!(
        log.matches("ready 1280x720 work=1280x676 panel=44 restart=0")
            .count(),
        1
    );
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn missing_panel_unwinds_partial_startup() {
    let [launcher, manager, ..] = binaries();
    // A concurrent fork can inherit a writable descriptor from fs::copy
    // and make exec fail with ETXTBSY. Give the built inode a fresh path
    // on the same filesystem without ever opening it for writing.
    let copy = tempfile::tempdir_in(launcher.parent().unwrap()).unwrap();
    let exe = copy.path().join("evergreen-session");
    fs::hard_link(launcher, &exe).unwrap();
    symlink(manager, copy.path().join("evergreen-wm")).unwrap();
    let log = Run::start(&exe, &["--smoke"]).finish(false);
    assert!(
        log.contains("started Manager") && log.contains("cannot start Panel"),
        "{log}"
    );
    assert!(!log.contains("ready "));
}

#[test]
#[ignore = "requires private River, D-Bus, stdbuf, wev and wtype"]
fn client_survives_panel_failure_and_interrupt_stops_session() {
    let mut run = Run::start(&binaries()[0], &["--", "stdbuf", "-oL", "wev"]);
    run.expect("client", "activated");
    assert_eq!(
        run.root()
            .join("run")
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    run.key("a");
    let client = run.pid("Client");
    let manager = run.pid("Manager");
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    run.key("z");
    assert_eq!(run.pid("Manager"), manager);
    assert_eq!(run.pid("Client"), client);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    let log = run.finish(true);
    assert_eq!(log.matches("started Panel").count(), 2);
}

#[test]
#[ignore = "requires private River, wev, wtype and wlr-randr"]
fn display_changes_preserve_the_client_and_panel_restarts() {
    let mut run = Run::start(&binaries()[0], &["--", "stdbuf", "-oL", "wev"]);
    run.expect("client", "activated");
    let client = run.pid("Client");
    let manager = run.pid("Manager");
    for (change, expected, key) in [
        (
            ["--scale", "1.25"],
            "ready 1024x576 work=1024x532 panel=44 restart=1",
            "a",
        ),
        (
            ["--custom-mode", "1000x750"],
            "ready 800x600 work=800x556 panel=44 restart=2",
            "b",
        ),
    ] {
        run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &change);
        run.key(key);
        run.stop_component("Panel");
        run.expect("events", expected);
        assert_eq!(run.pid("Client"), client);
        assert_eq!(run.pid("Manager"), manager);
    }
    run.key("c");
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, wtype and wlr-randr"]
fn display_changes_do_not_overflow_or_restart_the_panel() {
    let mut run = Run::start(&binaries()[0], &["--", "stdbuf", "-oL", "wev"]);
    run.expect("client", "activated");
    let panel = run.pid("Panel");
    // Without this the seat gets its only keyboard anew for each letter.
    let _keyboard = evergreen_test_support::keyboard::Keys::new(&run.socket());
    for (key, scale) in ('a'..='l').zip(["1.25", "1"].into_iter().cycle()) {
        run.display_command(
            "wlr-randr",
            &["--output", "HEADLESS-1"],
            &["--scale", scale],
        );
        run.key(&key.to_string());
        assert_eq!(run.pid("Panel"), panel);
    }
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn repeated_panel_failure_stops_after_two_restarts() {
    let mut run = Run::start(&binaries()[0], &[]);
    for attempt in 0..=2 {
        run.expect("events", &format!("panel=44 restart={attempt}"));
        run.stop_component("Panel");
    }
    let log = run.finish(false);
    assert_eq!(log.matches("started Panel").count(), 3);
    assert!(log.contains("Panel exited"), "{log}");
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn core_service_loss_stops_session() {
    for role in ["Manager", "River", "Bus"] {
        let mut run = Run::start(&binaries()[0], &["--", "sleep", "60"]);
        run.expect("events", "started Client");
        run.stop_component(role);
        run.finish(false);
    }
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn foreground_command_uses_only_the_private_environment() {
    let run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"
        test -z "${DISPLAY+x}"
        test -z "${PIPEWIRE_RUNTIME_DIR+x}${PULSE_SERVER+x}"
        grep -Eq '^CapAmb:[[:space:]]+0+$' /proc/self/status
        test "$PWD" = "$HOME"
        test "$HOME" = "${XDG_RUNTIME_DIR%/run}/home"
        test "$DBUS_SESSION_BUS_ADDRESS" = "unix:path=$XDG_RUNTIME_DIR/bus"
        test -S "$XDG_RUNTIME_DIR/bus"
        test -S "$WAYLAND_DISPLAY"
        test "${WAYLAND_DISPLAY%/*}" = "$XDG_RUNTIME_DIR"
        test "$1" = 'two words'

        # A D-Bus activated helper must see the same display as a direct client.
        services="$XDG_RUNTIME_DIR/dbus-1/services"
        mkdir -p "$services"
        cat > "$services/org.evergreen.Probe.service" <<EOF
[D-BUS Service]
Name=org.evergreen.Probe
Exec=/bin/sh $HOME/probe
EOF
        cat > probe <<'EOF'
grep -Eq '^CapAmb:[[:space:]]+0+$' /proc/self/status || exit 1
printf '%s\n' "$WAYLAND_DISPLAY" "$XDG_SESSION_TYPE" > "$HOME/seen.tmp"
mv "$HOME/seen.tmp" "$HOME/seen"
EOF
        dbus-send --session --print-reply --dest=org.freedesktop.DBus \
            /org/freedesktop/DBus org.freedesktop.DBus.ReloadConfig >/dev/null
        dbus-send --session --type=method_call --dest=org.evergreen.Probe \
            / org.freedesktop.DBus.Peer.Ping
        for i in $(seq 1 100); do
            if test -f seen; then break; fi
            sleep 0.03
        done
        test -f seen || { echo 'activation failed' >&2; exit 1; }
        test "$(cat seen)" = "$(printf '%s\n' "$WAYLAND_DISPLAY" wayland)" ||
            { echo 'wrong activated display' >&2; exit 1; }
    "#,
            "check",
            "two words",
        ],
    );
    run.finish(true);
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn termination_reaps_even_a_stubborn_grandchild() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"
        trap '' TERM
        sleep 60 &
        echo "helper $!"
        wait
    "#,
        ],
    );
    run.expect("client", "helper ");
    let helper: u32 = run
        .read("client")
        .trim()
        .strip_prefix("helper ")
        .unwrap()
        .parse()
        .unwrap();
    kill_process(Pid::from_child(&run.child), Signal::TERM).unwrap();
    let log = run.finish(true);
    assert!(log.contains("forcing shutdown"), "{log}");
    assert!(!Path::new(&format!("/proc/{helper}")).exists());
}

const EXIT_KEYS: &[&str] = &[
    "-M", "ctrl", "-M", "logo", "-k", "Escape", "-m", "logo", "-m", "ctrl",
];

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn confirmed_exit_closes_the_window_under_the_menu_and_reaps_helpers() {
    // Keep the foreground command alive after wev exits. Only a manager
    // request can finish this session successfully.
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            "sleep infinity | wtype - & stdbuf -oL wev; exec sleep infinity",
        ],
    );
    run.expect("client", "activated");
    run.key("a");

    let (conn, pointer) = virtual_pointer(&run.socket());
    pointer.motion_absolute(0, 640, 360, 1280, 720);
    pointer.frame();
    conn.roundtrip().unwrap();
    run.expect("client", "wl_pointer] enter:");
    pointer.motion_absolute(1, 36, 698, 1280, 720);
    pointer.frame();
    conn.roundtrip().unwrap();
    run.expect("client", "wl_pointer] leave:");
    // Leaving wev alone doesn't tell us that the launcher has processed
    // the pointer enter. Wait for the hover fill before sending the click.
    expect_launcher_hover(&run);
    click(&conn, &pointer, 2);
    run.expect("client", "wl_keyboard] leave:");

    run.keys(EXIT_KEYS);
    run.expect("events", "Press Ctrl+Super+Escape again");
    assert!(!run.read("client").contains("xdg_toplevel] close"));
    run.keys(EXIT_KEYS);
    run.expect("client", "xdg_toplevel] close");
    let log = run.finish(true);
    assert!(log.contains("Private session exit confirmed."), "{log}");
}

#[test]
#[ignore = "requires private River and wtype"]
fn expired_exit_needs_fresh_confirmation_even_with_a_frozen_panel() {
    let mut run = Run::start(&binaries()[0], &[]);
    run.expect("events", "restart=0");
    run.keys(EXIT_KEYS);
    run.expect("events", "Press Ctrl+Super+Escape again");
    sleep(Duration::from_millis(3100));
    run.stop_component("Panel");
    run.expect("events", "restart=1");
    run.signal_component("Panel", Signal::STOP);
    run.keys(EXIT_KEYS);
    run.expect_count("events", "Press Ctrl+Super+Escape again", 2);
    run.keys(EXIT_KEYS);
    let log = run.finish(true);
    assert_eq!(
        log.matches("Press Ctrl+Super+Escape again").count(),
        2,
        "{log}"
    );
    assert!(log.contains("Private session exit confirmed."), "{log}");
}

// Up selects Power, the last control on the card. The extra Return arrives
// with its menu, where nothing is selected yet.
const POWER_KEYS: &[&str] = &["-k", "Up", "-k", "Return", "-k", "Return"];

fn expect_notice(run: &Run, shown: bool) {
    expect_frame(run, "notice above the taskbar", |pixels| {
        let p = (608 * 1280 + 430) * 3;
        (pixels[p..p + 3] == [35; 3]) == shown
    });
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim and wtype"]
fn gtk_power_menu_sign_out_yields_to_a_save_prompt() {
    let mut run = unsaved_document();
    expect_buttons(&run, 0, 1);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(POWER_KEYS);
    // Without a login service, Sign out is the only action.
    run.keys(&["-k", "Down"]);
    expect_card_row(&run, start::LAST_ACTION);
    assert!(!run.read("client").contains("close request"));
    run.keys(&["-k", "Return"]);
    run.expect("client", "dialog focused 1");
    run.expect("events", "Private session exit cancelled.");
    expect_notice(&run, true);
    run.keys(&["-k", "Escape"]);
    run.expect("client", "cancelled 1");
    expect_buttons(&run, 0, 1);
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 1");
    expect_notice(&run, false);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

fn two_windows_behind_a_lasting_command() -> Run {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            "sleep infinity | wtype - & stdbuf -oL wev & stdbuf -oL wev & exec sleep infinity",
        ],
    );
    run.expect("events", "count=2 focus=");
    run
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn power_menu_signs_out_by_pointer_after_every_window_closed() {
    let mut run = two_windows_behind_a_lasting_command();
    run.keys(&["-M", "logo", "-k", "Down", "-m", "logo"]);
    run.expect("events", "count=2 focus=");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(640, 100);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    // A double click on Power opens and closes its menu.
    let (x, y) = start::POWER;
    let action = start::LAST_ACTION as u32;
    let menu = |open: bool| {
        expect_frame(&run, "menu above Power", |pixels| {
            // Below the last action. The card has another color here.
            let p = (614 * 1280 + start::CARD) * 3;
            let tone = if open { [35; 3] } else { [45; 3] };
            pixels[p..p + 3] == tone
        });
    };
    press_at(&mut mouse, x, y, 0x110);
    press_at(&mut mouse, x, y, 0x110);
    // Only closing the menu selects Power. No menu alone could also mean that
    // neither click has been handled yet.
    expect_settings_pixel(
        &run,
        "Power after its menu",
        x as usize - 60,
        y as usize,
        CHOSEN,
    );
    menu(false);
    press_at(&mut mouse, x, y, 0x110);
    menu(true);
    mouse.move_to(x, action);
    expect_frame(&run, "hovered Sign out", |pixels| {
        let p = (start::LAST_ACTION * 1280 + start::CARD) * 3;
        pixels[p..p + 3].iter().all(|v| v.abs_diff(57) <= 2)
    });
    sleep(Duration::from_millis(500));
    // Releasing outside the row cancels the press.
    mouse.button(0x110, true);
    mouse.move_to(380, action);
    mouse.button(0x110, false);
    sleep(Duration::from_millis(200));
    assert!(!run.read("client").contains("xdg_toplevel] close"));
    press_at(&mut mouse, x, action, 0x110);
    run.expect_count("client", "xdg_toplevel] close", 2);
    let log = run.finish(true);
    assert!(log.contains("Private session exit confirmed."), "{log}");
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn exit_gives_up_on_a_silent_window_and_never_ends_later() {
    let mut run = two_windows_behind_a_lasting_command();
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.signal_clients("wev", Signal::STOP);
    run.keys(&["sign out"]);
    expect_app_selection(&run, 0, 1);
    run.keys(&["-k", "Return"]);
    // Neither window reports anything. The manager needs its own deadline.
    run.expect("events", "Private session exit cancelled.");
    expect_notice(&run, true);
    run.signal_clients("wev", Signal::CONT);
    run.expect("events", "count=0 focus=");
    sleep(Duration::from_millis(300));
    assert!(run.child.try_wait().unwrap().is_none());
    assert!(!run.read("events").contains("exit confirmed"));
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

fn unsaved_document() -> Run {
    // Keep a keyboard attached so focus changes cannot come from hotplug.
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"sleep infinity | wtype - & exec python3 -u -c "$1""#,
            "gtk",
            include_str!("fixtures/document.py"),
        ],
    );
    run.expect("client", "owner focused 0");
    run
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim and wtype"]
fn gtk_task_menu_close_allows_save_cancellation() {
    let mut run = unsaved_document();
    let mut mouse = Mouse::new(&run.socket());
    expect_buttons(&run, 0, 1);
    for n in 1..=2 {
        if n == 2 {
            press_at(&mut mouse, 320, 698, 0x110);
            expect_tasks(&run, None, 1, &[0]);
        }
        press_at(&mut mouse, 320, 698, 0x111);
        expect_task_menu(&run, 320, true);
        press_at(&mut mouse, 320, 645, 0x110);
        run.expect("client", &format!("dialog focused {n}"));
        run.keys(&["-k", "Escape"]);
        run.expect("client", &format!("cancelled {n}"));
        run.keys(&["-k", "z"]);
        run.expect("client", &format!("owner received key {n}"));
        expect_buttons(&run, 0, 1);
    }
    assert_eq!(run.read("client").matches("close request").count(), 2);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

// Start the other task only after the document has been minimized. Keep
// both orders of the close and the dialog mapping under test.
fn exit_with_minimized_document(slow: bool) -> Run {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"
                sleep infinity | wtype - &
                (
                    while [ ! -f open ]; do sleep 0.05; done
                    if [ -n "$2" ]; then exec python3 -u -c "$2"; fi
                    exec stdbuf -oL wev
                ) &
                exec python3 -u -c "$1"
            "#,
            "gtk",
            include_str!("fixtures/document.py"),
            if slow {
                include_str!("fixtures/slow-close.py")
            } else {
                ""
            },
        ],
    );
    run.expect("client", "owner focused 0");
    let mut mouse = Mouse::new(&run.socket());
    expect_buttons(&run, 0, 1);
    press_at(&mut mouse, 320, 698, 0x110);
    expect_tasks(&run, None, 1, &[0]);
    File::create(run.root().join("home/open")).unwrap();
    run.expect("client", "activated");
    run.expect("events", "count=2 focus=2");
    run.keys(EXIT_KEYS);
    run.expect("events", "Press Ctrl+Super+Escape again");
    run.keys(EXIT_KEYS);
    run.expect("events", "Private session exit cancelled.");
    run
}

fn cancel_save_and_type(mut run: Run) {
    run.expect("client", "dialog focused 1");
    run.keys(&["-k", "Escape"]);
    run.expect("client", "cancelled 1");
    expect_buttons(&run, 0, 1);
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 1");
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, wev, grim and wtype"]
fn gtk_cancel_returns_to_restored_document_after_other_task_exits() {
    cancel_save_and_type(exit_with_minimized_document(false));
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim and wtype"]
fn gtk_exit_prompt_takes_focus_while_other_task_is_still_closing() {
    let mut run = exit_with_minimized_document(true);
    run.expect("client", "slow close request");
    run.expect("client", "dialog focused 1");
    run.expect("events", "count=3 focus=3");
    run.expect_new_event("count=2 focus=2", |run| {
        File::create(run.root().join("home/finish-close")).unwrap();
    });
    run.expect("client", "slow closed");
    cancel_save_and_type(run);
}

// Sample Daybreak's green hillside where a second, unwanted bar would be.
fn meadow(pixels: &[u8], width: usize, x: usize, y: usize) -> bool {
    let p = (y * width + x) * 3;
    let [r, g, b] = pixels[p..p + 3] else {
        return false;
    };
    g > r && r > b && g - b > 20
}

fn two_displays(args: &[&str]) -> Run {
    let mut command = Command::new(&binaries()[0]);
    command.env("EVERGREEN_TEST_OUTPUTS", "2");
    let mut run = Run::configured(command, args, None);
    run.expect("events", "panel=44 restart=0");
    // Give the bar a known home regardless of registry enumeration order.
    run.display_command(
        "wlr-randr",
        &[],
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
    expect_capture(&run, "one output with bar", |width, height, pixels| {
        (width, height) == (1280, 720) && pixels[(687 * 1280 + 900) * 3].abs_diff(26) <= 2
    });
    run.display_command(
        "wlr-randr",
        &[],
        &[
            "--output",
            "HEADLESS-1",
            "--on",
            "--scale",
            "1.25",
            "--pos",
            "0,0",
            "--output",
            "HEADLESS-2",
            "--pos",
            "1024,0",
        ],
    );
    expect_capture(&run, "bar on the right", |width, height, pixels| {
        (width, height) == (2880, 900) && pixels[(859 * width + 2400) * 3].abs_diff(26) <= 2
    });
    run
}

fn transfer(run: &Run, direction: &str) {
    run.keys(&[
        "-M", "logo", "-M", "shift", "-k", direction, "-m", "shift", "-m", "logo",
    ]);
}

#[test]
#[ignore = "requires private River, wev, grim, wtype and wlr-randr"]
fn display_reordered_bar_restarts_and_maximized_window_follows_its_output() {
    let mut run = two_displays(&["--", "stdbuf", "-oL", "wev"]);
    run.expect("client", "activated");
    run.keys(&["-M", "logo", "-k", "Up", "-m", "logo"]);
    run.expect("client", "width: 1280; height: 676");
    let manager = run.pid("Manager");
    run.stop_component("Panel");
    run.expect("events", "ready 1280x720 work=1280x676 panel=44 restart=1");
    run.key("j");
    transfer(&run, "Left");
    run.expect("client", "width: 1024; height: 576");
    run.keys(&["-M", "logo", "-k", "Right", "-m", "logo"]);
    run.expect("client", "width: 512; height: 576");
    run.display_command(
        "wlr-randr",
        &[],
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
    run.expect("client", "width: 640; height: 676");
    run.key("k");
    assert_eq!(run.pid("Manager"), manager);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

fn display_document(recover: bool) -> Run {
    let mut args = vec![
        "--",
        "sh",
        "-ec",
        r#"sleep infinity | wtype - & exec python3 -u -c "$1" displays"#,
        "gtk",
        include_str!("fixtures/document.py"),
    ];
    if recover {
        args.insert(0, "--recover-manager");
    }
    let mut run = two_displays(&args);
    run.expect("client", "owner focused 0");
    run
}

// Solid fills unique to the GTK document and its save prompt.
fn visible_document(run: &Run, left: bool, alone: bool, dialog: bool) {
    expect_capture(
        run,
        "owner and prompt on the requested output",
        |width, height, pixels| {
            if (width, height) != if alone { (1280, 720) } else { (2880, 900) } {
                return false;
            }
            let mut document = [false; 2];
            let mut prompt = [false; 2];
            for y in (0..height).step_by(8) {
                for x in (0..width).step_by(8) {
                    let i = usize::from(x >= 1280);
                    let offset = (y * width + x) * 3;
                    let pixel = &pixels[offset..offset + 3];
                    document[i] |= pixel == [40, 120, 160];
                    prompt[i] |= pixel == [180, 90, 40];
                }
            }
            let target = [left, !left];
            document == target && prompt == if dialog { target } else { [false; 2] }
        },
    );
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim, wtype and wlr-randr"]
fn gtk_display_new_document_uses_pointer_but_prompt_stays_with_owner() {
    // Wait for both displays and the pointer before mapping the first window.
    let mut run = two_displays(&[
        "--",
        "sh",
        "-ec",
        r#"sleep infinity | wtype - &
           until test -e open-document; do sleep .02; done
           exec python3 -u -c "$1" displays"#,
        "gtk",
        include_str!("fixtures/document.py"),
    ]);
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(220, 290); // Left of the bar's output.
    File::create(run.root().join("home/open-document")).unwrap();
    run.expect("client", "owner focused 0");
    visible_document(&run, true, false, false);
    mouse.move_to(1000, 290);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.expect("client", "dialog focused 1");
    visible_document(&run, true, false, true);
    run.keys(&["-k", "Escape"]);
    run.expect("client", "owner focused 1");
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 1");
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

fn recover_display_document(remove: bool) {
    let mut run = display_document(true);
    let manager = run.pid("Manager");
    let panel = run.pid("Panel");
    let owner = run.pid("Client");
    transfer(&run, "Left");
    visible_document(&run, true, false, false);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.expect("client", "dialog focused 1");
    visible_document(&run, true, false, true);
    run.expect("events", "checkpoint count=2 focused=true");

    if remove {
        // Remove the document's display after the old manager has stopped
        // and before the launcher can start its replacement.
        let resume = run.pause_launcher();
        run.stop_component("Manager");
        run.display_command(
            "wlr-randr",
            &[],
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
        drop(resume);
    } else {
        run.stop_component("Manager");
    }
    run.expect("events", "manager recovery matched=2 live=2 focus=true");
    run.expect_count("events", "panel=44 restart=0", 2);
    visible_document(&run, true, remove, true);
    expect_capture(
        &run,
        "one bar with the prompt selected",
        |width, height, pixels| {
            let active = |x: usize, y: usize| pixels[(y * width + x) * 3].abs_diff(62) <= 2;
            if remove {
                (width, height) == (1280, 720) && active(500, 687)
            } else {
                (width, height) == (2880, 900)
                    && active(1905, 859)
                    && meadow(pixels, width, 625, 679)
            }
        },
    );
    assert_eq!(run.pid("Client"), owner);
    assert_ne!(run.pid("Manager"), manager);
    assert_ne!(run.pid("Panel"), panel);
    run.keys(&["-k", "Escape"]);
    run.expect("client", "cancelled 1");
    run.expect("client", "owner focused 1");
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 1");
    assert_eq!(run.read("client").matches("close request").count(), 1);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim, wtype and wlr-randr"]
fn gtk_display_manager_recovery_tracks_a_parked_snap_through_reorder_and_rescale() {
    let mut run = two_displays(&[
        "--recover-manager",
        "--",
        "python3",
        "-u",
        "-c",
        include_str!("fixtures/drag.py"),
    ]);
    run.expect("client", "size 400 260");
    // The original offset on the 1280-wide bar output is (440, 208).
    transfer(&run, "Left");
    run.keys(&["-M", "logo", "-k", "Right", "-m", "logo"]);
    run.expect("client", "size 512 576");
    run.keys(MOVE_WORKSPACE);
    run.expect(
        "events",
        "checkpoint count=1 focused=false maximized=0 left=0 right=1 outputs=2",
    );
    let resume = run.pause_launcher();
    run.stop_component("Manager");
    // Move the 125% display to the right and change it to 100%. A match
    // by position would now put the window on the display with the bar.
    run.display_command(
        "wlr-randr",
        &[],
        &[
            "--output",
            "HEADLESS-1",
            "--pos",
            "1280,0",
            "--scale",
            "1",
            "--output",
            "HEADLESS-2",
            "--pos",
            "0,0",
        ],
    );
    drop(resume);
    run.expect("events", "manager recovery matched=1 live=1 focus=false");
    run.expect_count("events", "panel=44 restart=0", 2);
    run.expect_replacement_snapshot(0, 0);
    run.expect_new_event("count=1 focus=1", |r| r.keys(NEXT_WORKSPACE));
    run.expect("client", "size 640 720");
    let mut mouse = Mouse::new(&run.socket());
    // Absolute mouse coordinates now span a 2560 × 720 desktop.
    mouse.move_to(1100, 135);
    run.expect("client", "pointer 280 135");
    let sizes = run.read("client").matches("size 400 260").count();
    run.keys(&["-M", "logo", "-k", "Down", "-m", "logo"]);
    run.expect_count("client", "size 400 260", sizes + 1);
    mouse.move_to(960, 338);
    run.expect("client", "pointer 200 130");
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim, wtype and wlr-randr"]
fn gtk_display_manager_recovery_keeps_prompt_and_document_on_secondary() {
    recover_display_document(false);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim, wtype and wlr-randr"]
fn gtk_display_manager_recovery_brings_back_prompt_from_missing_output() {
    recover_display_document(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim, wtype and wlr-randr"]
fn gtk_display_unplug_keeps_prompt_with_owner_and_transfers_one_bar() {
    let mut run = display_document(false);
    let panel = run.pid("Panel");
    let manager = run.pid("Manager");
    transfer(&run, "Left");
    visible_document(&run, true, false, false);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.expect("client", "dialog focused 1");
    visible_document(&run, true, false, true);
    transfer(&run, "Right");
    visible_document(&run, false, false, true);
    run.display_command("wlr-randr", &["--output", "HEADLESS-2"], &["--off"]);
    visible_document(&run, true, true, true);
    expect_capture(
        &run,
        "save prompt active on surviving bar",
        |width, height, pixels| {
            (width, height) == (1280, 720) && pixels[(679 * width + 625) * 3].abs_diff(62) <= 2
        },
    );
    run.display_command(
        "wlr-randr",
        &[],
        &["--output", "HEADLESS-2", "--on", "--pos", "1024,0"],
    );
    visible_document(&run, true, false, true);
    expect_capture(
        &run,
        "one bar after reconnection",
        |width, height, pixels| {
            (width, height) == (2880, 900)
                && pixels[(679 * width + 625) * 3].abs_diff(62) <= 2
                && meadow(pixels, width, 2400, 859)
        },
    );
    run.keys(&["-k", "Escape"]);
    run.expect("client", "owner focused 1");
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 1");
    assert_eq!(run.pid("Panel"), panel);
    assert_eq!(run.pid("Manager"), manager);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim, wtype and wlr-randr"]
fn gtk_display_drag_crosses_shared_edge_and_fullscreen_uses_destination() {
    let mut run = two_displays(&[
        "--",
        "python3",
        "-u",
        "-c",
        include_str!("fixtures/drag.py"),
    ]);
    run.expect("client", "size 400 260");
    let mut mouse = Mouse::new(&run.socket());
    // Mouse absolute units span the combined 2304×720 logical desktop.
    // x=920/1280 is at 1656, eight pixels left of the document's center.
    mouse.move_to(920, 338);
    run.expect("client", "pointer 192 130");
    let leaves = run.read("client").matches("pointer left").count();
    mouse.button(0x110, true);
    run.expect("client", "move requested");
    run.expect_count("client", "pointer left", leaves + 1);
    mouse.drag_by(-632, 0);
    mouse.drag_by(-448, 0);
    mouse.button(0x110, false);
    run.expect_count("client", "pointer 192 130", 2);
    run.keys(&["-k", "F11"]);
    run.expect("client", "size 1024 576");
    let sizes = run.read("client").matches("size 400 260").count();
    run.display_command(
        "wlr-randr",
        &[],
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
    run.expect_count("client", "size 400 260", sizes + 1);
    run.keys(&["-M", "logo", "-k", "Up", "-m", "logo"]);
    run.expect("client", "size 1280 676");
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim, wtype and wlr-randr"]
fn gtk_display_drop_across_seam_retains_grip_and_unplug_recovers_whole_window() {
    let mut run = two_displays(&[
        "--",
        "python3",
        "-u",
        "-c",
        include_str!("fixtures/drag.py"),
    ]);
    run.expect("client", "size 400 260");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(920, 338);
    run.expect("client", "pointer 192 130");
    let leaves = run.read("client").matches("pointer left").count();
    let entries = run.read("client").matches("pointer 192 130").count();
    mouse.button(0x110, true);
    run.expect("client", "move requested");
    run.expect_count("client", "pointer left", leaves + 1);
    // The pointer is 24 pixels inside the left display. The rightmost
    // 184 pixels of the window should stay on the neighboring display.
    mouse.drag_by(-656, 0);
    mouse.button(0x110, false);
    run.expect_count("client", "pointer 192 130", entries + 1);
    mouse.move_to(640, 338);
    run.expect("client", "pointer 344 130");
    run.display_command("wlr-randr", &["--output", "HEADLESS-2"], &["--off"]);
    // With only 1024 pixels left, the rightmost valid origin is now 624.
    expect_capture(&run, "bar on surviving display", |w, h, p| {
        (w, h) == (1280, 720) && p[(679 * w + 400) * 3].abs_diff(62) <= 2
    });
    mouse.move_to(1000, 422);
    run.expect("client", "pointer 176 130");
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim, wtype and wlr-randr"]
fn gtk_display_outer_edge_snaps_but_shared_edge_allows_transit_and_cancel() {
    let mut run = two_displays(&[
        "--",
        "python3",
        "-u",
        "-c",
        include_str!("fixtures/drag.py"),
    ]);
    run.expect("client", "size 400 260");
    let mut mouse = Mouse::new(&run.socket());
    for attempt in 1..=2 {
        let shift = if attempt == 1 { 0 } else { 40 };
        mouse.move_to(920 + shift, 338);
        run.expect(
            "client",
            if attempt == 1 {
                "pointer 192 130"
            } else {
                "pointer 264 130"
            },
        );
        let leaves = run.read("client").matches("pointer left").count();
        mouse.button(0x110, true);
        run.expect_count("client", "move requested", attempt);
        run.expect_count("client", "pointer left", leaves + 1);
        mouse.drag_by(if attempt == 1 { -1656 } else { -1728 }, 0);
        let accent = |pixels: &[u8], x: usize| {
            let at = (175 * 2880 + x) * 3;
            pixels[at..at + 3] == [136, 202, 255]
        };
        expect_capture(&run, "outer left preview", |w, h, p| {
            (w, h) == (2880, 900) && accent(p, 0)
        });
        if attempt == 1 {
            // Return to the seam. Both halves must lose the outline.
            mouse.drag_by(1024, 0);
            expect_capture(&run, "no shared edge preview", |w, h, p| {
                (w, h) == (2880, 900) && !accent(p, 0) && !accent(p, 1279) && !accent(p, 1280)
            });
            run.keys(&["-k", "Escape"]);
        }
        mouse.button(0x110, false);
    }
    run.expect("client", "size 512 576");
    let sizes = run.read("client").matches("size 400 260").count();
    run.keys(&["-M", "logo", "-k", "Down", "-m", "logo"]);
    run.expect_count("client", "size 400 260", sizes + 1);
    // Restore on the destination with the same offset as on the right.
    mouse.move_to(350, 338);
    run.expect("client", "pointer 190 130");
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

fn document_and_other_task() -> Run {
    document_and_other_task_with("")
}

fn document_and_other_task_with(option: &str) -> Run {
    let mut run = Run::start(
        &binaries()[0],
        &[
            // It reports the placement of windows too.
            "--recover-manager",
            "--",
            "sh",
            "-ec",
            r#"
                sleep infinity | wtype - &
                stdbuf -oL wev >first &
                while ! grep -q activated first; do sleep .02; done
                exec python3 -u -c "$1" $2
            "#,
            "gtk",
            include_str!("fixtures/document.py"),
            option,
        ],
    );
    run.expect("events", "count=2 focus=2");
    run
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, wev, grim and wtype"]
fn gtk_dialog_of_an_inactive_document_opens_on_it_without_taking_the_keyboard() {
    let mut run = side_by_side_document();
    ask_in_background(&mut run);
    expect_background_prompt(run);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, wev, grim and wtype"]
fn gtk_dialog_opened_during_start_is_above_its_inactive_owner_after_escape() {
    let mut run = side_by_side_document();
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    ask_in_background(&mut run);
    expect_launcher(&run, true);
    run.expect_keyboard_return("first", |r| r.keys(&["-k", "Escape"]));
    expect_background_prompt(run);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, wev, grim and wtype"]
fn gtk_dialog_opened_while_away_is_above_its_inactive_owner_on_return() {
    let mut run = side_by_side_document();
    run.keys(NEXT_WORKSPACE);
    expect_tasks(&run, None, 0, &[]);
    ask_in_background(&mut run);
    expect_tasks(&run, None, 0, &[]);
    run.expect_keyboard_return("first", |r| r.keys(PREVIOUS_WORKSPACE));
    expect_background_prompt(run);
}

fn side_by_side_document() -> Run {
    let mut run = document_and_other_task_with("asks");
    let mut mouse = Mouse::new(&run.socket());
    run.keys(&["-M", "logo", "-k", "Left", "-m", "logo"]);
    run.expect("events", "left=1");
    run.expect_new_event("count=2 focus=1", |_| press_at(&mut mouse, 320, 698, 0x110));
    run.keys(&["-M", "logo", "-k", "Right", "-m", "logo"]);
    run.expect("events", "right=1");
    run
}

fn ask_in_background(run: &mut Run) {
    let ask = run.root().join("home/ask");
    // A checkpoint includes placed windows even on the other workspace.
    run.expect_new_event("checkpoint count=3 ", |_| fs::write(ask, "").unwrap());
}

fn expect_background_prompt(mut run: Run) {
    run.expect("events", "count=3 focus=1");
    expect_frame(&run, "a prompt over the left document", |pixels| {
        let rows = pixels.as_chunks::<3>().0.as_chunks::<1280>().0;
        let [mut on, mut off] = [0, 0];
        for row in rows {
            let count = |part: &[[u8; 3]]| part.iter().filter(|&&p| p == [180, 90, 40]).count();
            // Half a screen-centered prompt could peek out behind the
            // right task. Require pixels near the left document's center.
            on += count(&row[240..400]);
            off += count(&row[640..]);
        }
        on > 1000 && off == 0
    });
    run.type_in("z", "first", &[]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, wev, grim and wtype"]
fn gtk_selecting_an_owner_task_resumes_the_save_prompt_then_returns_to_the_document() {
    let mut run = document_and_other_task();
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    for attempt in 1..=2 {
        run.expect_new_event("count=3 focus=3", |r| {
            r.keys(&["-M", "alt", "-k", "F4", "-m", "alt"])
        });
        run.expect("client", &format!("dialog focused {attempt}"));
        // The new window can take focus before the taskbar has repainted.
        expect_frame(&run, "active save prompt", |pixels| {
            let at = (687 * 1280 + 685) * 3;
            pixels[at..at + 3].iter().all(|v| v.abs_diff(62) <= 2)
        });
        run.expect_new_event("count=3 focus=1", |_| press_at(&mut mouse, 320, 698, 0x110));
        run.type_in(if attempt == 1 { "j" } else { "k" }, "first", &[]);
        if attempt == 1 {
            run.expect_new_event("count=3 focus=3", |_| press_at(&mut mouse, 500, 698, 0x110));
        } else {
            run.keys(TASK_KEYS);
            expect_selection(&run, Some(320));
            run.keys(&["-k", "Right"]);
            expect_selection(&run, Some(500));
            run.expect_new_event("count=3 focus=3", |r| r.keys(&["-k", "Return"]));
        }
        run.expect_count("client", &format!("dialog focused {attempt}"), 2);
        run.expect_new_event("count=2 focus=2", |r| r.keys(&["-k", "Escape"]));
        run.expect("client", &format!("cancelled {attempt}"));
        run.expect("client", &format!("owner focused {attempt}"));
        run.keys(&["-k", "z"]);
        run.expect("client", &format!("owner received key {attempt}"));
    }
    assert!(
        !fs::read_to_string(run.root().join("home/first"))
            .unwrap()
            .contains("utf8: 'z'")
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, wev, grim and wtype"]
fn gtk_task_menu_close_of_inactive_document_focuses_its_prompt() {
    let mut run = document_and_other_task();
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    press_at(&mut mouse, 320, 698, 0x110);
    run.expect("events", "count=2 focus=1");
    expect_frame(&run, "inactive document button", |pixels| {
        let at = (687 * 1280 + 500) * 3;
        pixels[at..at + 3] == [43; 3]
    });
    press_at(&mut mouse, 500, 698, 0x111);
    expect_task_menu(&run, 500, true);
    press_at(&mut mouse, 540, 654, 0x110);
    run.expect("client", "dialog focused 1");
    run.expect("events", "count=3 focus=3");
    run.expect_new_event("count=2 focus=1", |run| run.keys(&["-k", "Escape"]));
    run.expect("client", "cancelled 1");
    run.type_in("z", "first", &[]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject and wtype"]
fn gtk_unsaved_prompt_can_veto_close_and_exit() {
    let mut run = unsaved_document();
    let close = ["-M", "alt", "-k", "F4", "-m", "alt"];
    run.keys(&close);
    run.expect("client", "dialog focused 1");
    run.keys(&["-k", "Escape"]);
    run.expect("client", "cancelled 1");
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 1");

    let mut mouse = Mouse::new(&run.socket());
    expect_buttons(&run, 0, 1);
    press_at(&mut mouse, 320, 698, 0x110);
    expect_tasks(&run, None, 1, &[0]);
    run.keys(EXIT_KEYS);
    run.expect("events", "Press Ctrl+Super+Escape again");
    run.keys(EXIT_KEYS);
    run.expect("client", "dialog focused 2");
    run.expect("events", "Private session exit cancelled.");
    run.keys(&close);
    run.expect("client", "cancelled 2");
    expect_buttons(&run, 0, 1);
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 2");
    assert_eq!(run.read("client").matches("close request").count(), 2);

    // This time the application silently declines. Its later, unrelated
    // close must not revive the abandoned request to leave the session.
    run.keys(EXIT_KEYS);
    run.keys(EXIT_KEYS);
    run.expect("client", "close request 3");
    sleep(Duration::from_millis(3100));
    run.keys(&["-k", "x"]);
    run.expect("client", "document closed");
    run.keys(EXIT_KEYS);
    run.expect_count("events", "Press Ctrl+Super+Escape again", 3);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    let log = run.finish(true);
    assert!(!log.contains("Private session exit confirmed."));
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim and wtype"]
fn gtk_fullscreen_yields_to_launcher_and_recovery_restores_the_snapped_window() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--recover-manager",
            "--",
            "python3",
            "-u",
            "-c",
            include_str!("fixtures/drag.py"),
        ],
    );
    run.expect("client", "size 400 260");
    expect_buttons(&run, 0, 1);
    // Keep a keyboard on the seat between wtype invocations. Hotplugging
    // the only keyboard can change focus while the launcher is opening.
    let _keyboard = evergreen_test_support::keyboard::Keys::new(&run.socket());
    run.keys(&["-k", "F11"]);
    run.expect("client", "size 1280 720");
    // GTK reports layout before the new buffer covers the bar. The
    // undecorated, empty window has one fill across the whole screen.
    expect_frame(&run, "fullscreen GTK content over the bar", |pixels| {
        let at = |x: usize, y: usize| (y * 1280 + x) * 3;
        let middle = at(640, 360);
        [320, 500].into_iter().all(|x| {
            let bar = at(x, 687);
            pixels[bar..bar + 3] == pixels[middle..middle + 3]
        })
    });
    run.expect_new_event("count=1 focus=0", |run| {
        run.keys(&["-M", "alt", "-k", "F1", "-m", "alt"]);
    });
    expect_launcher(&run, true);
    run.expect_count("client", "size 400 260", 2);
    run.expect_new_event("count=1 focus=1", |run| run.keys(&["-k", "Escape"]));
    expect_buttons(&run, 0, 1);
    run.keys(&["-M", "logo", "-k", "Right", "-m", "logo"]);
    run.expect("client", "size 640 676");
    run.expect("events", "right=1");
    run.keys(&["-k", "F11"]);
    run.expect_count("client", "size 1280 720", 2);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=1 live=1 focus=true");
    expect_buttons(&run, 0, 1);
    run.expect_count("client", "size 640 676", 2);
    run.keys(&["-M", "logo", "-k", "Down", "-m", "logo"]);
    run.expect_count("client", "size 400 260", 3);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject and wtype"]
fn gtk_floating_client_requests_move_and_resize() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "python3",
            "-u",
            "-c",
            include_str!("fixtures/drag.py"),
        ],
    );
    run.expect("client", "size 400 260");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(640, 338);
    run.expect("client", "pointer 200 130");
    let leaves = run.read("client").matches("pointer left").count();
    mouse.button(0x110, true);
    run.expect("client", "move requested");
    run.expect_count("client", "pointer left", leaves + 1);
    mouse.drag_by(120, 60);
    mouse.button(0x110, false);
    run.expect_count("client", "pointer 200 130", 2);
    mouse.move_to(640, 338);
    run.expect("client", "pointer 80 70");
    mouse.button(0x111, true);
    run.expect("client", "resize requested");
    run.expect_count("client", "pointer left", leaves + 2);
    mouse.drag_by(70, 30);
    run.expect("client", "size 470 290");
    mouse.drag_by(-320, -180);
    run.expect("client", "size 220 160");
    mouse.button(0x111, false);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

// Receipt of a state packet can precede the first Iced paint. Wait for the
// displayed focus treatment before clicking, including after replacement.
#[track_caller]
fn expect_buttons(run: &Run, active: usize, count: usize) {
    expect_tasks(run, Some(active), count, &[]);
}

#[track_caller]
fn expect_frame(run: &Run, description: &str, matches: impl Fn(&[u8]) -> bool) {
    expect_capture(run, description, |width, height, pixels| {
        assert_eq!((width, height), (1280, 720));
        matches(pixels)
    });
}

#[track_caller]
fn expect_capture(run: &Run, description: &str, matches: impl Fn(usize, usize, &[u8]) -> bool) {
    let socket = run.socket();
    let end = Instant::now() + Duration::from_secs(8);
    loop {
        let shot = Command::new("grim")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("XDG_RUNTIME_DIR", socket.parent().unwrap())
            .env("WAYLAND_DISPLAY", &socket)
            .args(["-t", "ppm", "-"])
            .output()
            .unwrap();
        assert!(shot.status.success(), "grim: {:?}", shot.stderr);
        // Fractional scales can round a headless capture by one pixel.
        let mut parts = shot.stdout.splitn(4, |&c| c == b'\n');
        assert_eq!(parts.next().unwrap(), b"P6");
        let (width, height) = std::str::from_utf8(parts.next().unwrap())
            .unwrap()
            .split_once(' ')
            .unwrap();
        let (width, height) = (
            width.parse::<usize>().unwrap(),
            height.parse::<usize>().unwrap(),
        );
        assert_eq!(parts.next().unwrap(), b"255");
        let pixels = parts.next().unwrap();
        assert_eq!(pixels.len(), width * height * 3);
        if matches(width, height, pixels) {
            return;
        }
        if Instant::now() >= end {
            panic!("expected {description}: {}", run.read("events"));
        }
        sleep(Duration::from_millis(25));
    }
}

#[track_caller]
fn expect_tasks(run: &Run, active: Option<usize>, count: usize, minimized: &[usize]) {
    let description = format!(
        "{count} tasks, active {active:?}, minimized {minimized:?}, numbers only for duplicates"
    );
    expect_frame(run, &description, |pixels| {
        // Both test windows are called "wev". Find the trailing number
        // from the button edge so this also works with a wider launcher font.
        [320, 500].into_iter().enumerate().all(|(i, x)| {
            let pixel = |x: usize, y: usize| {
                let at = (y * 1280 + x) * 3;
                &pixels[at..at + 3]
            };
            let tone = if Some(i) == active {
                62
            } else if minimized.contains(&i) {
                34
            } else if i < count {
                43
            } else {
                26
            };
            let fill = |x| pixel(x, 687).iter().all(|v| v.abs_diff(tone) <= 2);
            if !fill(x) {
                return false;
            }
            if i >= count {
                return true;
            }
            let Some(edge) = (x..x + 188).find(|&x| !fill(x)) else {
                return false;
            };
            // Check the horizontal dash as well as the darker fill. It
            // must fit before the label without displacing the number.
            if minimized.contains(&i)
                && !(696..701).any(|y| {
                    (edge - 178..edge - 166)
                        .filter(|&x| pixel(x, y).iter().all(|v| v.abs_diff(190) <= 3))
                        .count()
                        >= 8
                })
            {
                return false;
            }
            let numbered = (edge - 34..edge - 5)
                .any(|x| (690..706).any(|y| pixel(x, y).iter().all(|&channel| channel > 160)));
            numbered == (count == 2)
        })
    });
}

fn two_clients(recover: bool) -> Run {
    let mut args = Vec::new();
    if recover {
        args.push("--recover-manager");
    }
    args.extend([
        "--",
        "sh",
        "-ec",
        r#"
        test "$(readlink /proc/$$/fd/0)" = /dev/null
        for fd in /proc/$$/fd/*; do
            case "$(readlink "$fd" || true)" in socket:*) exit 3 ;; esac
        done
        echo 'no inherited sockets'
        sleep infinity | wtype - &
        stdbuf -oL wev >first &
        first=$!
        while ! grep -q activated first; do sleep .02; done
        stdbuf -oL wev >second &
        wait "$first"
    "#,
    ]);
    let mut run = Run::start(&binaries()[0], &args);
    run.expect("client", "no inherited sockets");
    // Same app ID, two independent windows. A new window must receive
    // typing immediately, without a taskbar click to bring it forward.
    run.expect("events", "count=2 focus=2");
    expect_buttons(&run, 1, 2);
    run.type_in("u", "second", &["first"]);
    run
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn letter_shortcuts_follow_the_same_positions_on_non_latin_keyboards() {
    let mut run = two_clients(false);
    let mut keys = evergreen_test_support::keyboard::Keys::new(&run.socket());
    for (layout, group) in [
        ("rs", 0),
        ("ru", 0),
        ("gr", 0),
        ("jp(kana)", 0),
        ("de", 0),
        ("fr", 0),
        ("cz", 0),
        ("us,ru", 1),
        ("ru,us", 0),
        ("rs,ru", 1),
    ] {
        keys.layout(layout);
        keys.group(group);
        for code in [20, 48, 49] {
            // Super+T, B and N
            run.expect_new_event("count=2 focus=0 ", |_| keys.chord(64, code));
            match code {
                20 => expect_selection(&run, Some(500)),
                48 => expect_tray_focus(&run, 1195, 1),
                _ => expect_frame(&run, "notification list margin", |pixels| {
                    let at = (590 * 1280 + 890) * 3;
                    pixels[at..at + 3] == [35; 3]
                }),
            }
            run.expect_keyboard_return("second", |_| keys.chord(0, 1));
        }
        keys.chord(64, 32); // Super+D
        expect_tasks(&run, None, 2, &[0, 1]);
        keys.chord(64, 32);
        expect_buttons(&run, 1, 2);
    }
    keys.layout("us");
    run.type_in("z", "second", &["first"]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn number_row_launches_the_three_distinct_slots() {
    check_number_row("fr");
    check_number_row("cz");
    check_number_row("jp(kana)");
}

fn check_number_row(layout: &str) {
    let mut run = application_session();
    for id in ["quick", "second", "absent"] {
        install_app(&run, id, id);
    }
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(158, 698);
    expect_quick(&run, 158, 1, 57);
    let mut keys = evergreen_test_support::keyboard::Keys::new(&run.socket());
    keys.layout(layout);
    for index in 1..=3 {
        keys.chord(64, index + 1);
        run.expect("events", &format!("count={index} focus={index}"));
    }
    assert_eq!(
        fs::read_to_string(run.root().join("home/launches")).unwrap(),
        "quick\nsecond\nabsent\n"
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

const NEXT_WORKSPACE: &[&str] = &["-M", "logo", "-k", "Page_Down", "-m", "logo"];
const PREVIOUS_WORKSPACE: &[&str] = &["-M", "logo", "-k", "Page_Up", "-m", "logo"];

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn workspace_switch_clears_focus_and_preserves_minimized_tasks() {
    let mut run = two_clients(true);
    run.keys(&["-M", "logo", "-k", "Down", "-m", "logo"]);
    expect_tasks(&run, Some(0), 2, &[1]);
    run.keys(NEXT_WORKSPACE);
    expect_tasks(&run, None, 0, &[]);
    run.keys(&["-k", "z", "-M", "alt", "-k", "Tab", "-m", "alt"]);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, None, 0, &[]);
    run.keys(PREVIOUS_WORKSPACE);
    expect_tasks(&run, Some(0), 2, &[1]);
    run.type_in("x", "first", &["second"]);
    for name in ["first", "second"] {
        let client = fs::read_to_string(run.root().join("home").join(name)).unwrap();
        assert!(!client.contains("utf8: 'z'"));
    }
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

const MOVE_WORKSPACE: &[&str] = &[
    "-M",
    "logo",
    "-M",
    "shift",
    "-k",
    "Page_Down",
    "-m",
    "shift",
    "-m",
    "logo",
];

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn workspace_move_keeps_desktop_groups_separate_across_recovery() {
    let mut run = two_clients(true);
    run.keys(MOVE_WORKSPACE);
    expect_tasks(&run, Some(0), 1, &[]);
    run.type_in("j", "first", &["second"]);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, None, 1, &[0]);
    run.keys(NEXT_WORKSPACE);
    expect_tasks(&run, Some(0), 1, &[]);
    run.type_in("k", "second", &["first"]);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, None, 1, &[0]);
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    expect_tasks(&run, None, 1, &[0]);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=2 live=2 focus=false");
    run.expect_count("events", "panel=44 restart=1", 2);
    expect_tasks(&run, None, 1, &[0]);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, Some(0), 1, &[]);
    run.type_in("l", "second", &["first"]);
    run.keys(PREVIOUS_WORKSPACE);
    expect_tasks(&run, None, 1, &[0]);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, Some(0), 1, &[]);
    run.type_in("m", "first", &["second"]);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

/// The left edge of the button for the current workspace. It has the fill of
/// the active window button, which ends further left.
#[track_caller]
fn workspace_button(run: &Run, not: Option<usize>) -> usize {
    let found = std::cell::Cell::new(0);
    expect_frame(run, "the current workspace button", |pixels| {
        let row = &pixels[688 * 1280 * 3..689 * 1280 * 3];
        // The rounded edge of the other one can pass through the same gray.
        let first = (900..1260).find(|x| row[x * 3..(x + 16) * 3].iter().all(|&v| v == 62));
        found.set(first.unwrap_or_default());
        first.is_some() && first != not
    });
    found.get()
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn workspace_buttons_switch_with_one_click_and_mark_the_current_one() {
    let mut run = two_clients(false);
    let mut mouse = Mouse::new(&run.socket());
    let mut click = |x: usize| {
        mouse.move_to(x as _, 698);
        mouse.button(0x110, true);
        mouse.button(0x110, false);
    };
    let one = workspace_button(&run, None);
    // The current one does nothing, so a double click cannot switch back.
    click(one + 12);
    click(one + 12);
    run.type_in("a", "second", &["first"]);
    click(one + 28 + 12);
    expect_tasks(&run, None, 0, &[]);
    let two = workspace_button(&run, Some(one));
    assert_eq!(two - one, 28);
    click(two + 12);
    click(one + 12);
    expect_tasks(&run, Some(1), 2, &[]);
    assert_eq!(workspace_button(&run, Some(two)), one);
    run.type_in("b", "second", &["first"]);
    // The shortcuts move the mark too.
    run.keys(NEXT_WORKSPACE);
    assert_eq!(workspace_button(&run, Some(one)), two);
    run.keys(PREVIOUS_WORKSPACE);
    expect_tasks(&run, Some(1), 2, &[]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn workspace_menus_can_send_a_minimized_task_and_return_from_an_empty_desktop() {
    let choose_workspace = |run: &Run| {
        run.keys(LAUNCHER_KEYS);
        expect_launcher(run, true);
        run.keys(&["workspaces"]);
        expect_app_selection(run, 0, 1);
        run.keys(&["-k", "Return"]);
    };
    let mut run = two_clients(false);
    run.keys(&["-M", "logo", "-k", "Down", "-m", "logo"]);
    expect_tasks(&run, Some(0), 2, &[1]);
    run.keys(TASK_KEYS);
    expect_selection(&run, Some(320));
    run.keys(&[
        "-k", "Right", "-k", "Menu", "-k", "Down", "-k", "Down", "-k", "Return",
    ]);
    expect_tasks(&run, Some(0), 1, &[]);
    choose_workspace(&run);
    expect_tasks(&run, None, 1, &[0]);
    run.keys(&["-M", "alt", "-k", "Tab", "-m", "alt"]);
    expect_tasks(&run, Some(0), 1, &[]);
    run.type_in("k", "second", &["first"]);
    run.keys(MOVE_WORKSPACE);
    expect_tasks(&run, None, 0, &[]);
    choose_workspace(&run);
    expect_tasks(&run, Some(1), 2, &[]);
    run.type_in("j", "second", &["first"]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, wev, grim and wtype"]
fn gtk_workspace_move_sends_the_prompt_with_its_owner() {
    let mut run = document_and_other_task();
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.expect("client", "dialog focused 1");
    run.expect_new_event("count=1 focus=1", |r| r.keys(MOVE_WORKSPACE));
    run.type_in("j", "first", &[]);
    run.keys(&["-M", "alt", "-k", "Tab", "-m", "alt"]);
    run.type_in("k", "first", &[]);
    run.expect_new_event("count=2 focus=2", |r| r.keys(NEXT_WORKSPACE));
    run.expect_count("client", "dialog focused 1", 2);
    run.keys(&["-k", "Escape"]);
    run.expect("client", "owner focused 1");
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 1");
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn workspace_replacement_restores_both_focus_histories_and_discards_closed_tasks() {
    let mut run = two_clients(true);
    run.keys(MOVE_WORKSPACE);
    expect_tasks(&run, Some(0), 1, &[]);
    run.keys(NEXT_WORKSPACE);
    run.expect("events", "workspace=Two");
    run.type_in("k", "second", &["first"]);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=2 live=2 focus=true");
    run.expect_count("events", "workspace=Two", 2);
    expect_tasks(&run, Some(0), 1, &[]);
    run.type_in("j", "second", &["first"]);
    run.keys(PREVIOUS_WORKSPACE);
    run.type_in("l", "first", &["second"]);
    run.keys(NEXT_WORKSPACE);
    run.type_in("m", "second", &["first"]);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    expect_tasks(&run, None, 0, &[]);
    run.keys(PREVIOUS_WORKSPACE);
    run.type_in("n", "first", &["second"]);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, grim and wtype"]
fn gtk_workspace_confirmed_exit_exposes_an_unsaved_document_on_the_other_workspace() {
    let mut run = unsaved_document();
    run.keys(MOVE_WORKSPACE);
    expect_tasks(&run, None, 0, &[]);
    run.keys(EXIT_KEYS);
    run.expect("events", "Press Ctrl+Super+Escape again");
    run.keys(EXIT_KEYS);
    run.expect("events", "Private session exit cancelled.");
    cancel_save_and_type(run);
}

fn expect_switcher(run: &Run, choice: Option<usize>, total: usize) {
    expect_frame(run, &format!("switcher row {choice:?}"), |pixels| {
        let top = 360 - (88 + 52 * total) / 2;
        (0..total).all(|i| {
            let y = top + 44 + 52 * i + 26;
            let at = (y * 1280 + 420) * 3;
            (pixels[at..at + 3]
                .iter()
                .zip(APPLY_ON)
                .all(|(p, tone)| p.abs_diff(tone) <= 2))
                == (choice == Some(i))
        })
    });
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn alt_tab_traverses_recent_windows_without_moving_focus_until_release() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"
        sleep infinity | wtype - &
        for app in first second third; do
            stdbuf -oL wev >"$app" &
            while ! grep -q activated "$app"; do sleep .02; done
        done
        third=$!
        while ! test -f dismiss; do sleep .02; done
        kill "$third"
        wait
    "#,
        ],
    );
    run.expect("events", "count=3 focus=3");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    run.expect_new_event("count=3 focus=1", |_| press_at(&mut mouse, 320, 698, 0x110));
    run.type_in("g", "first", &["second", "third"]);
    let before = run.read("events").len();
    // Button order 1, 2, 3. Recent order 1, 3, 2.
    let mut keys = evergreen_test_support::keyboard::Keys::new(&run.socket());
    for (reverse, choice) in [(false, 1), (false, 2), (true, 1), (true, 0), (true, 2)] {
        run.expect_new_event(&format!("switcher choice={} total=3", choice + 1), |_| {
            keys.tab(reverse)
        });
        expect_switcher(&run, Some(choice), 3);
    }
    keys.escape();
    expect_switcher(&run, None, 3);
    keys.release();
    run.type_in("j", "first", &["second", "third"]);
    for line in run.read("events")[before..]
        .lines()
        .filter(|l| l.starts_with("panel update ") || l.starts_with("panel snapshot "))
    {
        assert!(
            line.contains("count=3 focus=1 "),
            "focus moved during preview: {line}"
        );
    }
    let first = fs::read_to_string(run.root().join("home/first")).unwrap();
    assert!(
        !first.contains("Escape") && !first.contains("Tab"),
        "switch keys leaked"
    );
    keys.tab(true);
    expect_switcher(&run, Some(2), 3);
    keys.release();
    run.expect("events", "count=3 focus=2");
    run.type_in("k", "second", &["first", "third"]);

    // The most recently used window now precedes the third. If that
    // highlighted third window vanishes, release must never pick a neighbor.
    keys.tab(true);
    expect_switcher(&run, Some(2), 3);
    fs::write(run.root().join("home/dismiss"), "").unwrap();
    run.expect("events", "count=2 focus=2");
    keys.release();
    run.type_in("p", "second", &["first", "third"]);
    drop(keys);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn alt_tab_commit_and_cancel_survive_panel_interruption() {
    let mut run = two_clients(false);
    let mut keys = evergreen_test_support::keyboard::Keys::new(&run.socket());
    keys.tab(false);
    expect_switcher(&run, Some(1), 2);
    run.signal_component("Panel", Signal::STOP);
    keys.release();
    run.type_in("c", "first", &["second"]);
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    expect_buttons(&run, 0, 2);
    expect_switcher(&run, None, 2);
    keys.tab(false);
    expect_switcher(&run, Some(1), 2);
    run.stop_component("Panel");
    keys.escape();
    keys.release();
    run.type_in("f", "first", &["second"]);
    run.expect("events", "panel=44 restart=2");
    expect_buttons(&run, 0, 2);
    expect_switcher(&run, None, 2);
    drop(keys);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn alt_tab_can_cancel_over_the_desktop_or_restore_one_hidden_task() {
    let mut run = two_clients(false);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, None, 2, &[0, 1]);
    let mut keys = evergreen_test_support::keyboard::Keys::new(&run.socket());
    keys.tab(true);
    expect_switcher(&run, Some(1), 2);
    keys.escape();
    keys.release();
    expect_switcher(&run, None, 2);
    expect_tasks(&run, None, 2, &[0, 1]);
    keys.tab(false);
    expect_switcher(&run, Some(0), 2);
    keys.release();
    expect_tasks(&run, Some(0), 2, &[1]);
    run.type_in("d", "first", &["second"]);
    drop(keys);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn alt_tab_commits_on_alt_release_and_escape_keeps_focus() {
    let mut run = two_clients(false);
    run.keys(&["-M", "alt", "-k", "Tab", "-m", "alt"]);
    run.type_in("q", "first", &["second"]);
    run.keys(&["-M", "alt", "-k", "Tab", "-k", "Escape", "-m", "alt"]);
    run.type_in("r", "first", &["second"]);
    // A fast switch can release Alt before lifting Tab.
    run.keys(&["-M", "alt", "-P", "Tab", "-m", "alt", "-p", "Tab"]);
    run.type_in("s", "second", &["first"]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn new_window_is_on_top_and_closing_it_returns_typing_to_the_first() {
    let mut run = two_clients(false);
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    // Both windows cover the center. Pointer entry without a click tests
    // stacking independently of the keyboard focus and the panel's view.
    let second = run.root().join("home/second");
    let entries = || {
        fs::read_to_string(&second)
            .unwrap()
            .matches("wl_pointer] enter:")
            .count()
    };
    let before = entries();
    mouse.move_to(640, 338);
    let until = Instant::now() + Duration::from_secs(3);
    while entries() == before {
        assert!(Instant::now() < until, "new window did not cover the first");
        sleep(Duration::from_millis(20));
    }
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    expect_buttons(&run, 0, 1);
    run.type_in("v", "first", &["second"]);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

fn press_at(mouse: &mut Mouse, x: u32, y: u32, button: u32) {
    mouse.move_to(x, y);
    mouse.button(button, true);
    mouse.button(button, false);
}

const TASK_KEYS: &[&str] = &["-M", "logo", "-k", "t", "-m", "logo"];

const LAUNCHER_KEYS: &[&str] = &["-M", "alt", "-k", "F1", "-m", "alt"];

fn application_session() -> Run {
    application_session_with_layout(false)
}

fn application_session_with_layout(rtl: bool) -> Run {
    let mut command = Command::new(&binaries()[0]);
    command.env("EVERGREEN_TEST_RTL", if rtl { "1" } else { "0" });
    command.env(
        "EVERGREEN_QUICK_LAUNCH",
        "quick.desktop:second.desktop:absent.desktop",
    );
    let mut run = Run::configured(
        command,
        &[
            "--",
            "sh",
            "-ec",
            "sleep infinity | wtype - & echo ready; exec sleep infinity",
        ],
        None,
    );
    run.expect("client", "ready");
    let home = run.root().join("home");
    fs::write(
        home.join("record"),
        r#"set -eu
test "$#" = 1 && test -S "$WAYLAND_DISPLAY" && test -z "${EVERGREEN_QUICK_LAUNCH-}" || exit 1
echo "$1" >> launches
exec stdbuf -oL wev >"launch-$(wc -l < launches)"
"#,
    )
    .unwrap();
    run
}

fn install_app(run: &Run, id: &str, label: &str) -> PathBuf {
    let apps = run.root().join("home/.local/share/applications");
    fs::create_dir_all(&apps).unwrap();
    let path = apps.join(format!("{id}.desktop"));
    fs::write(
        &path,
        format!("[Desktop Entry]\nType=Application\nName={label}\nExec=sh record {id} %U\n"),
    )
    .unwrap();
    path
}

/// What a shortcut shows under the pointer, once it is as expected. Without an
/// icon that is the first letter of the application.
#[track_caller]
fn quick_mark(run: &Run, x: usize, expected: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    let mark = std::cell::RefCell::default();
    expect_frame(run, &format!("mark of the shortcut at {x}"), |pixels| {
        let row = |y: usize| &pixels[(y * 1280 + x - 12) * 3..(y * 1280 + x + 12) * 3];
        mark.replace((686..710).flat_map(row).copied().collect::<Vec<_>>());
        row(686)[..3] == [57; 3] && expected(&mark.borrow())
    });
    mark.into_inner()
}

/// Where Start puts things on the 1280×720 fixture, in output pixels. Keep it
/// in step with `Layout` in the panel and `start_row` in applications.py.
mod start {
    /// Inside the left edge of a row, before its icon.
    pub const CARD: usize = 21;
    pub const LIST: usize = 258;
    pub const NAME: usize = 298;
    /// The middle of the star at the end of a favorite.
    pub const STAR: usize = 198;
    /// Power at the foot of the card.
    pub const POWER: (u32, u32) = (100, 644);
    /// The last session action. Without a login service it is Sign out.
    pub const LAST_ACTION: usize = 600;

    pub fn rows(scale: usize) -> usize {
        ((720 / scale - 152) / 36).clamp(4, 10)
    }

    /// The center of a row. The card and the list share their heights.
    pub fn row(index: usize, scale: usize) -> usize {
        (720 / scale - 88 + 36 * index - 36 * rows(scale)) * scale
    }
}

#[track_caller]
fn expect_app_selection(run: &Run, row: usize, scale: usize) {
    expect_frame(run, "highlighted application", |pixels| {
        let at = (start::row(row, scale) * 1280 + start::LIST * scale) * 3;
        // The list can scroll this row under a pointer that has not moved.
        pixels[at..at + 3] == CHOSEN || pixels[at..at + 3] == CHOSEN_POINTED
    });
}

const QUICK_ONE: &[&str] = &["-M", "logo", "-k", "1", "-m", "logo"];
const QUICK_TWO: &[&str] = &["-M", "logo", "-k", "2", "-m", "logo"];

#[track_caller]
fn expect_quick(run: &Run, x: usize, scale: usize, tone: u8) {
    expect_frame(
        run,
        &format!("shortcut at {x} with tone {tone}"),
        |pixels| {
            let at = ((720 - 34 * scale) * 1280 + x * scale) * 3;
            pixels[at..at + 3] == [tone; 3]
        },
    );
}

#[test]
#[ignore = "requires private River, grim and wlr-randr"]
fn wallpaper_covers_both_outputs_and_follows_the_profile_on_restart() {
    let mut run = two_displays(&[]);
    let dir = run.root().join("home/.config/evergreen");
    let path = dir.join("settings.toml");
    assert!(!path.exists());
    // The same patch of open sky on the 125% and 100% outputs.
    let check = |run: &Run, rgb: [u8; 3]| {
        expect_capture(
            run,
            &format!("both backgrounds near {rgb:?}"),
            |w, h, pixels| {
                (w, h) == (2880, 900)
                    && [(320, 135), (1680, 169)].into_iter().all(|(x, y)| {
                        let offset = (y * w + x) * 3;
                        pixels[offset..offset + 3]
                            .iter()
                            .zip(rgb)
                            .all(|(&a, b)| a.abs_diff(b) <= 15)
                    })
            },
        );
    };
    let sky = [40, 113, 220];
    check(&run, sky);
    let panel = run.pid("Panel");
    fs::create_dir_all(&dir).unwrap();
    for (name, rgb) in [
        ("drift", [13, 24, 91]),
        ("lagoon", [1, 172, 227]),
        ("canopy", [24, 26, 13]),
    ] {
        let config = format!("# keep me\nquick_launch = []\nwallpaper = '{name}'\n");
        fs::write(dir.join("new"), &config).unwrap();
        fs::rename(dir.join("new"), &path).unwrap();
        check(&run, rgb);
        assert_eq!(fs::read_to_string(&path).unwrap(), config);
    }
    assert_eq!(run.pid("Panel"), panel);
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    check(&run, [24, 26, 13]);
    fs::remove_file(&path).unwrap();
    check(&run, sky);
    // Change just the left output to portrait. A centred crop leaves sky
    // on the left here. Stretching the whole picture would show grass.
    run.display_command(
        "wlr-randr",
        &[],
        &[
            "--output",
            "HEADLESS-1",
            "--custom-mode",
            "720x1280",
            "--scale",
            "1",
            "--output",
            "HEADLESS-2",
            "--pos",
            "720,0",
        ],
    );
    expect_capture(&run, "independent portrait crop", |w, h, pixels| {
        (w, h) == (2000, 1280)
            && pixels[(800 * w + 22) * 3 + 2] > 195
            && meadow(pixels, w, 720 + 22, 450)
    });
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

// Tones shared by the shell and Settings. See `evergreen_settings::theme`.
const CHOSEN: [u8; 3] = [45, 58, 72];
const POINTED: [u8; 3] = [57; 3];
const HELD: [u8; 3] = [64, 75, 86];
const CHOSEN_POINTED: [u8; 3] = [52, 67, 83];
const APPLY_ON: [u8; 3] = [136, 202, 255];
const APPLY_OFF: [u8; 3] = [45; 3];

// Apply can be disabled both before the draft renders and during the write.
// Wait for the expected line in the test file as well as the disabled button.
// Apply is disabled while the file is being written too.
fn expect_file(path: &Path, what: &str, matches: impl Fn(&str) -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let text = fs::read_to_string(path).unwrap_or_default();
        if matches(&text) {
            return;
        }
        assert!(Instant::now() < until, "{what} not saved:\n{text}");
        sleep(Duration::from_millis(20));
    }
}

fn expect_applied_setting(run: &Run, path: &Path, expected: &str) {
    expect_frame(run, &format!("Apply disabled and {expected} saved"), |p| {
        let at = (618 * 1280 + 940) * 3;
        p[at..at + 3] == APPLY_OFF
            && fs::read_to_string(path).is_ok_and(|s| s.lines().any(|line| line == expected))
    });
}

fn open_settings(run: &Run) {
    run.keys(LAUNCHER_KEYS);
    expect_launcher(run, true);
    run.keys(&["evergreen settings"]);
    expect_app_selection(run, 0, 1);
    run.keys(&["-k", "Return"]);
    expect_settings(run);
}

fn expect_settings(run: &Run) {
    expect_launcher(run, false);
    // The Settings title can extend into the area where expect_buttons
    // looks for a duplicate number on the short "wev" test labels.
    expect_frame(run, "one active Settings task and Customization tab", |p| {
        let pixel = |x: usize, y: usize| {
            let i = (y * 1280 + x) * 3;
            &p[i..i + 3]
        };
        pixel(320, 687) == [62; 3] && pixel(500, 687) == [26; 3] && pixel(396, 92) == CHOSEN
    });
}

#[test]
#[ignore = "requires private River, grim, wev and wtype"]
fn power_settings_follow_the_charger_without_losing_edits_or_changing_lock() {
    let run = application_session();
    let dir = run.root().join("home/.config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.toml");
    let original = "automatic_lock = false # keep\nidle_lock_minutes = 15\n";
    fs::write(&file, original).unwrap();
    let status = run.root().join("run/evergreen-dimming");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(1100, 570);
    open_settings(&run);
    mouse.move_to(270, page_row("Power") as _);
    expect_settings_pixel(&run, "Power hover", 247, page_row("Power"), POINTED);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    expect_settings_pixel(&run, "Power selected", 247, page_row("Power"), CHOSEN);
    let apply = |label, color| expect_settings_pixel(&run, label, 940, 618, color);
    let saved = || fs::read_to_string(&file).unwrap();
    let off = run.root().join("run/evergreen-screen-off");
    let source = |plugged| {
        let name = if plugged { "plugged" } else { "battery" };
        fs::write(&status, name).unwrap();
        fs::write(&off, name).unwrap();
        expect_frame(&run, "active power source", |p| {
            let left = if plugged { 893 } else { 716 };
            (148..166).any(|y| {
                (left..left + 65).any(|x| {
                    let i = (y * 1280 + x) * 3;
                    p[i + 2] > 210 && p[i + 2].saturating_sub(p[i]) > 60
                })
            })
        })
    };
    // A disabled Apply looks the same before and after these keys. Observe
    // the next keyboard action before making the power controls available.
    run.keys(&[
        "-k", "Home", "-k", "Return", "-M", "ctrl", "-k", "Tab", "-m", "ctrl",
    ]);
    expect_settings_pixel(
        &run,
        "About after unavailable controls",
        247,
        page_row("Shortcuts"),
        CHOSEN,
    );
    run.keys(&[
        "-M", "ctrl", "-M", "shift", "-k", "Tab", "-m", "shift", "-m", "ctrl",
    ]);
    expect_settings_pixel(&run, "back on Power", 247, page_row("Power"), CHOSEN);
    apply("unavailable", APPLY_OFF);
    assert_eq!(saved(), original);
    source(true);
    mouse.move_to(745, 235);
    expect_settings_pixel(&run, "battery interval", 670, 235, POINTED);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    expect_settings_pixel(&run, "dim interval menu", 802, 399, APPLY_OFF);
    mouse.move_to(745, 267);
    expect_settings_pixel(&run, "30 seconds", 670, 267, CHOSEN);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    apply("battery draft", APPLY_ON);
    mouse.move_to(1100, 570);
    source(false);
    expect_settings_pixel(&run, "draft retained", 670, 235, CHOSEN);
    mouse.move_to(916, 302);
    expect_settings_pixel(&run, "off interval", 942, 302, POINTED);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    expect_settings_pixel(&run, "off interval menu", 973, 442, APPLY_OFF);
    run.keys(&["-k", "Escape"]);
    expect_settings_pixel(&run, "just the menu closed", 973, 442, [35; 3]);
    apply("draft retained after dismissal", APPLY_ON);
    run.keys(&["-k", "Escape"]);
    apply("after undo", APPLY_OFF);
    assert_eq!(saved(), original);
    run.keys(&[
        "-k", "Up", "-k", "Left", "-k", "Tab", "-k", "Home", "-k", "Right", "-k", "Tab", "-k",
        "Left", "-k", "Tab", "-k", "Home", "-k", "Return",
    ]);
    expect_applied_setting(&run, &file, "off_plugged_seconds = 3600");
    assert!(saved().starts_with(original) && saved().contains("dim_battery_seconds = 30"));
    assert!(
        saved().contains("dim_plugged_seconds = 600")
            && saved().contains("off_battery_seconds = 60")
    );
    run.keys(&["-k", "End"]);
    apply("draft before external change", APPLY_ON);
    fs::write(&file, saved().replace("seconds = 600", "seconds = 60")).unwrap();
    apply("external change", APPLY_OFF);
    fs::write(&status, "no-backlight").unwrap();
    // The message below is red before, too. Sleep is not available here.
    expect_settings_pixel(&run, "no dimming control", 670, 235, [45; 3]);
    run.keys(&["-k", "End", "-k", "Return"]);
    apply("after removal", APPLY_OFF);
    assert!(saved().contains("dim_battery_seconds = 30"));
    run.keys(&["-k", "Down", "-k", "End"]);
    apply("screen off remains available", APPLY_ON);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim, wev and wtype"]
fn screen_lock_settings_separate_idle_from_manual_and_keep_other_drafts() {
    let run = application_session();
    let dir = run.root().join("home/.config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.toml");
    let original = "tap_to_click = true # keep\nwallpaper = 'daybreak'\n";
    fs::write(&file, original).unwrap();
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(1100, 570);
    open_settings(&run);
    run.keys(&["-k", "Down"]);
    let apply = |color| expect_settings_pixel(&run, "Apply", 940, 618, color);
    apply(APPLY_ON);
    let mut click = |x, y, sample| {
        mouse.move_to(x, y);
        expect_settings_pixel(&run, "pointer over control", sample, y as usize, POINTED);
        mouse.button(0x110, true);
        mouse.button(0x110, false);
    };
    click(270, page_row("Screen Lock") as _, 247);
    expect_settings_pixel(&run, "Screen Lock", 247, page_row("Screen Lock"), CHOSEN);
    apply(APPLY_OFF);
    expect_settings_pixel(&run, "saved delay", 940, 237, [35; 3]);
    click(870, 237, 940);
    // Escape closes just the open list. The next one would undo the draft.
    expect_settings_pixel(&run, "delay list", 940, 406, APPLY_OFF);
    run.keys(&["-k", "Escape"]);
    expect_settings_pixel(&run, "list closed", 940, 406, [35; 3]);
    click(870, 237, 940);
    expect_settings_pixel(&run, "delay list again", 940, 406, APPLY_OFF);
    mouse.move_to(870, 509);
    expect_settings_pixel(&run, "pointer over Never", 940, 509, CHOSEN);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    apply(APPLY_ON);
    mouse.move_to(1100, 570);
    expect_settings_pixel(&run, "Never", 940, 237, CHOSEN);
    apply(APPLY_ON);
    run.keys(&["-k", "Escape"]);
    apply(APPLY_OFF);
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    run.keys(&["-k", "End", "-k", "Return"]);
    apply(APPLY_OFF);
    let saved = || fs::read_to_string(&file).unwrap();
    let has = |automatic, minutes| {
        let text = saved();
        text.starts_with(original)
            && text.contains(&format!("automatic_lock = {automatic}"))
            && text.contains(&format!("idle_lock_minutes = {minutes}"))
    };
    let wait_saved = |automatic, minutes| {
        let end = Instant::now() + Duration::from_secs(5);
        while !has(automatic, minutes) {
            assert!(Instant::now() < end, "lock options still {}", saved());
            std::thread::sleep(Duration::from_millis(15));
        }
    };
    wait_saved(true, 0);
    mouse.move_to(500, 157);
    expect_settings_pixel(&run, "Lock automatically hover", 475, 157, POINTED);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    apply(APPLY_ON);
    run.keys(&["-M", "ctrl", "-k", "Tab", "-m", "ctrl"]);
    expect_settings_pixel(&run, "Power", 247, page_row("Power"), CHOSEN);
    run.keys(&[
        "-M", "ctrl", "-M", "shift", "-k", "Tab", "-m", "shift", "-m", "ctrl",
    ]);
    expect_settings_pixel(&run, "back to draft", 247, page_row("Screen Lock"), CHOSEN);
    apply(APPLY_ON);
    assert!(has(true, 0));
    run.keys(&["-k", "Return"]);
    wait_saved(false, 0);
    apply(APPLY_OFF);
    run.keys(&["-k", "space", "-k", "Home", "-k", "Return"]);
    wait_saved(true, 1);
    apply(APPLY_OFF);
    let text = saved();
    fs::write(&file, "automatic_lock = false\nidle_lock_minutes = 99").unwrap();
    expect_frame(&run, "invalid lock setting warning", |p| {
        (600..636).any(|y| {
            (464..715).any(|x| {
                let at = (y * 1280 + x) * 3;
                p[at] > 200 && p[at].saturating_sub(p[at + 1]) > 50
            })
        })
    });
    expect_settings_pixel(&run, "no editor for a broken file", 940, 237, APPLY_OFF);
    run.keys(&["-k", "End", "-k", "Return"]);
    assert!(saved().contains("99"));
    fs::write(&file, text.replace("minutes = 1", "minutes = 10")).unwrap();
    expect_settings_pixel(&run, "external repair", 940, 237, [35; 3]);
    run.keys(&["-k", "Down", "-k", "Return"]);
    wait_saved(true, 15);
    apply(APPLY_OFF);
    mouse.move_to(270, 92);
    expect_settings_pixel(&run, "Customization hover", 247, 92, POINTED);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    expect_settings_pixel(&run, "Customization", 247, 92, CHOSEN);
    apply(APPLY_ON);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim, wev and wtype"]
fn touchpad_settings_without_a_device_leave_preferences_and_other_drafts_alone() {
    let run = application_session();
    let dir = run.root().join("home/.config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.toml");
    let original = "tap_to_click = true # keep\nwallpaper = 'daybreak'\n";
    fs::write(&file, original).unwrap();
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(1100, 570);
    open_settings(&run);
    run.keys(&["-k", "Down"]);
    expect_settings_pixel(&run, "pending wallpaper", 940, 618, APPLY_ON);
    mouse.move_to(270, page_row("Mouse & Touchpad") as _);
    expect_settings_pixel(
        &run,
        "pointer over Touchpad",
        247,
        page_row("Mouse & Touchpad"),
        POINTED,
    );
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    expect_settings_pixel(
        &run,
        "Touchpad selected",
        247,
        page_row("Mouse & Touchpad"),
        CHOSEN,
    );
    mouse.move_to(1100, 570);
    expect_settings_pixel(&run, "no Apply without a device", 940, 618, [35; 3]);
    run.keys(&[
        "-k", "space", "-k", "Return", "-M", "ctrl", "-k", "Tab", "-m", "ctrl",
    ]);
    expect_settings_pixel(
        &run,
        "Screen Lock follows Touchpad",
        247,
        page_row("Screen Lock"),
        CHOSEN,
    );
    run.keys(&["-M", "ctrl", "-k", "Tab", "-m", "ctrl"]);
    expect_settings_pixel(
        &run,
        "Power follows Screen Lock",
        247,
        page_row("Power"),
        CHOSEN,
    );
    run.keys(&["-M", "ctrl", "-k", "Tab", "-m", "ctrl"]);
    expect_settings_pixel(
        &run,
        "Keyboard Shortcuts follow Power",
        247,
        page_row("Shortcuts"),
        CHOSEN,
    );
    run.keys(&["-M", "ctrl", "-k", "Tab", "-m", "ctrl"]);
    expect_settings_pixel(
        &run,
        "About remains reachable",
        247,
        page_row("About"),
        CHOSEN,
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    run.keys(&["-M", "ctrl", "-k", "Tab", "-m", "ctrl"]);
    expect_settings_pixel(&run, "wallpaper draft retained", 940, 618, APPLY_ON);
    run.keys(&["-k", "Return"]);
    expect_settings_pixel(&run, "wallpaper saved", 940, 618, APPLY_OFF);
    expect_file(&file, "wallpaper", |text| {
        text.starts_with("tap_to_click = true # keep\nwallpaper = \"drift\"")
    });
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim, wev and wtype"]
fn terminal_settings_restore_automatic_after_a_missing_quick_launch_target() {
    let mut run = application_session();
    let home = run.root().join("home");
    let dir = home.join(".config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.toml");
    let original = "schema_version = 1\nquick_launch = ['@terminal'] # keep\n";
    fs::write(&file, original).unwrap();
    for (id, name) in [("000-a", "0 Ash"), ("000-b", "1 Birch")] {
        install_app(&run, id, &format!("{name}\nCategories=TerminalEmulator;"));
    }
    open_settings(&run);
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(330, 130);
    expect_frame(&run, "Applications tab hover", |p| {
        let at = (130 * 1280 + 396) * 3;
        p[at..at + 3] == POINTED
    });
    press_at(&mut mouse, 330, 130, 0x110);
    let apply = |enabled: bool| {
        expect_frame(&run, &format!("Terminal Apply enabled={enabled}"), |p| {
            let at = (618 * 1280 + 940) * 3;
            p[at..at + 3] == if enabled { APPLY_ON } else { APPLY_OFF }
        })
    };
    expect_frame(&run, "Automatic selected", |p| {
        let at = (185 * 1280 + 900) * 3;
        p[at..at + 3] == CHOSEN
    });
    press_at(&mut mouse, 700, 281, 0x110);
    apply(true);
    run.keys(&["-k", "Escape"]);
    apply(false);
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    run.keys(&["-k", "Down", "-k", "Down"]);
    apply(true);

    mouse.move_to(86, 698);
    let automatic = quick_mark(&run, 86, |_| true);
    mouse.move_to(976, 618);
    expect_frame(&run, "Apply hover", |p| {
        let i = (618 * 1280 + 940) * 3;
        p[i..i + 3] == [166, 215, 255]
    });
    press_at(&mut mouse, 976, 618, 0x110);
    apply(false);
    mouse.move_to(86, 698);
    let chosen = format!("{original}terminal = \"000-b.desktop\"\n");
    assert_eq!(fs::read_to_string(&file).unwrap(), chosen);
    // Apply is disabled during the write too. This is what the panel read.
    quick_mark(&run, 86, |mark| mark != automatic);
    // Remove the chosen app. The other one stands in, but the choice stays
    // in the file until somebody makes a new one in Settings.
    fs::remove_file(home.join(".local/share/applications/000-b.desktop")).unwrap();
    quick_mark(&run, 86, |mark| mark == automatic);
    apply(false);
    assert_eq!(fs::read_to_string(&file).unwrap(), chosen);
    run.keys(&["-k", "Home"]);
    apply(true);
    run.keys(&["-k", "Return"]);
    apply(false);
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    expect_quick(&run, 86, 1, 57);
    run.keys(QUICK_ONE);
    run.expect("events", "count=2 focus=");
    assert_eq!(
        fs::read_to_string(home.join("launches")).unwrap(),
        "000-a\n"
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim, wev and wtype"]
fn terminal_settings_follow_external_edits_and_preserve_a_pending_wallpaper() {
    let mut run = application_session();
    let home = run.root().join("home");
    let dir = home.join(".config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.toml");
    for id in ["000-a", "000-b"] {
        install_app(&run, id, &format!("{id}\nCategories=TerminalEmulator;"));
    }
    open_settings(&run);
    run.keys(&["-k", "Down", "-M", "ctrl", "-k", "Tab", "-m", "ctrl"]);
    let automatic = |selected: bool| {
        expect_frame(&run, "Terminal selection after live edit", |p| {
            let tab = (130 * 1280 + 396) * 3;
            let first = (185 * 1280 + 900) * 3;
            p[tab..tab + 3] == CHOSEN && (p[first..first + 3] == CHOSEN) == selected
        })
    };
    automatic(true);
    fs::write(&file, "terminal = '000-a.desktop'\n").unwrap();
    automatic(false);
    run.keys(&["-k", "Down", "-k", "Return"]);
    expect_frame(&run, "Saved alternate terminal", |p| {
        let at = (618 * 1280 + 940) * 3;
        p[at..at + 3] == APPLY_OFF
            && fs::read_to_string(&file).unwrap()
                == "terminal = \"000-b.desktop\"\nschema_version = 1\n"
    });
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["terminal"]);
    expect_terminal_selection(&run, true);
    run.keys(&["-k", "Return"]);
    run.expect("events", "count=2 focus=");
    assert_eq!(
        fs::read_to_string(home.join("launches")).unwrap(),
        "000-b\n"
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn power_settings_apply_and_cancel_sleep_independently_of_display_and_lock() {
    let run = application_session();
    let dir = run.root().join("home/.config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.toml");
    let original = "automatic_lock = false # keep\noff_plugged_seconds = 120\n";
    fs::write(&file, original).unwrap();
    for status in [
        "evergreen-dimming",
        "evergreen-screen-off",
        "evergreen-automatic-sleep",
    ] {
        fs::write(run.root().join("run").join(status), "plugged").unwrap();
    }
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(1100, 570);
    open_settings(&run);
    press_at(&mut mouse, 270, page_row("Power") as _, 0x110);
    expect_settings_pixel(&run, "Power page", 247, page_row("Power"), CHOSEN);
    let apply = |color| expect_settings_pixel(&run, "sleep Apply", 940, 618, color);
    mouse.move_to(745, 367);
    expect_settings_pixel(&run, "sleep on battery", 670, 367, POINTED);
    press_at(&mut mouse, 745, 367, 0x110);
    // Sample above the card. The card and the open list share a background.
    expect_settings_pixel(&run, "sleep interval menu", 800, 96, APPLY_OFF);
    mouse.move_to(745, 96);
    expect_settings_pixel(&run, "one minute", 670, 96, CHOSEN);
    press_at(&mut mouse, 745, 96, 0x110);
    apply(APPLY_ON);
    run.keys(&["-k", "Escape"]);
    apply(APPLY_OFF);
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let save = |plugged| {
        apply(APPLY_ON);
        run.keys(&["-k", "Return"]);
        expect_applied_setting(&run, &file, &format!("sleep_plugged_seconds = {plugged}"));
        let saved = fs::read_to_string(&file).unwrap();
        assert!(
            saved.starts_with(original)
                && saved
                    .lines()
                    .any(|line| line == "sleep_battery_seconds = 60"),
            "{saved}"
        );
    };
    run.keys(&["-k", "Home", "-k", "Tab", "-k", "Left"]);
    save(3600);
    run.keys(&["-k", "End"]);
    save(0);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn app_colors_keep_wallpaper_and_color_drafts_separate() {
    let run = application_session();
    let path = run.root().join("home/.config/evergreen/settings.toml");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(1100, 570);
    open_settings(&run);
    let apply = |color| expect_settings_pixel(&run, "Apply state", 940, 618, color);
    run.keys(&["-k", "Right"]);
    apply(APPLY_ON);
    press_at(&mut mouse, 780, 103, 0x110);
    apply(APPLY_OFF);
    press_at(&mut mouse, 863, 232, 0x110);
    apply(APPLY_ON);
    run.keys(&["-k", "Escape"]);
    apply(APPLY_OFF);
    assert!(!path.exists());
    run.keys(&["-k", "Right", "-k", "Tab"]);
    // Sample the padding above both labels, where a wider font for the page
    // name still leaves each tab.
    expect_settings_pixel(&run, "wallpaper draft", 680, 93, CHOSEN);
    apply(APPLY_ON);
    run.keys(&["-k", "Tab"]);
    expect_settings_pixel(&run, "color draft", 780, 93, CHOSEN);
    apply(APPLY_ON);
    run.keys(&["-k", "Return"]);
    expect_applied_setting(&run, &path, "app_color_scheme = \"light\"");
    let saved = fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("wallpaper"), "{saved}");
    run.keys(&["-k", "Home"]);
    apply(APPLY_ON);
    fs::remove_file(&path).unwrap();
    apply(APPLY_OFF);
    run.keys(&["-k", "Tab"]);
    apply(APPLY_ON);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim and wtype"]
fn wallpaper_settings_is_a_separate_application_and_previews_before_apply() {
    let mut run = application_session();
    let dir = run.root().join("home/.config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.toml");
    let original = "# my shortcuts\nquick_launch = [ '', '@terminal' ] # keep\nwallpaper = 'daybreak' # hill\n";
    fs::write(&path, original).unwrap();
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(1100, 570);
    open_settings(&run);
    let selected = |run: &Run, i: usize| {
        expect_frame(run, "picture selected", |p| {
            // The tab header can round a pixel differently across renderers.
            // Check the selected thumbnail's top edge, away from the image.
            (458..=460).any(|y| {
                let at = (y * 1280 + 515 + i * 113) * 3;
                p[at..at + 3] == [136, 202, 255]
            })
        });
    };
    selected(&run, 0);
    run.keys(&["-k", "Down"]);
    selected(&run, 1);
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    run.keys(&["-k", "Escape"]);
    selected(&run, 0);
    press_at(&mut mouse, 966, 500, 0x110);
    selected(&run, 4);
    mouse.move_to(976, 618);
    mouse.button(0x110, true);
    mouse.move_to(1080, 600);
    mouse.button(0x110, false);
    run.keys(&["-M", "ctrl", "-k", "Tab", "-m", "ctrl"]);
    expect_frame(&run, "Applications page", |p| {
        let at = (130 * 1280 + 396) * 3;
        p[at..at + 3] == CHOSEN
    });
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    run.keys(&[
        "-M", "ctrl", "-M", "shift", "-k", "Tab", "-m", "shift", "-m", "ctrl",
    ]);
    selected(&run, 4);
    press_at(&mut mouse, 976, 618, 0x110);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    let summit = |run: &Run| {
        expect_frame(run, "Summit after closing Settings", |p| {
            let at = (360 * 1280 + 640) * 3;
            p[at..at + 3].iter().all(|c| c.abs_diff(95) < 12)
        })
    };
    summit(&run);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        original.replace("'daybreak'", "\"summit\"") + "schema_version = 1\n"
    );
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    summit(&run);
    // The last row of the card opens the same application.
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    press_at(
        &mut mouse,
        100,
        start::row(start::rows(1) - 1, 1) as u32,
        0x110,
    );
    expect_settings(&run);
    selected(&run, 4);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    summit(&run);
    // One of its pages can also open directly.
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["keyboard shortcuts"]);
    expect_app_selection(&run, 0, 1);
    run.keys(&["-k", "Return"]);
    expect_settings_pixel(
        &run,
        "Keyboard Shortcuts page",
        247,
        page_row("Shortcuts"),
        CHOSEN,
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim, wtype and wlr-randr"]
fn wallpaper_settings_recover_from_invalid_edits_and_apply_fast_keys_at_double_scale() {
    let run = application_session();
    let path = run.root().join("home/.config/evergreen/settings.toml");
    open_settings(&run);
    run.keys(&["-k", "Down", "-k", "Return"]);
    let sky = |rgb: [u8; 3]| {
        expect_frame(&run, "new wallpaper in uncovered corner", |p| {
            let at = (135 * 1280 + 100) * 3;
            p[at..at + 3]
                .iter()
                .zip(rgb)
                .all(|(&a, b)| a.abs_diff(b) < 20)
        })
    };
    sky([5, 19, 77]);
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("wallpaper = \"drift\"")
    );
    let bad = "wallpaper = 'broken'";
    fs::write(&path, bad).unwrap();
    let error = |visible: bool| {
        expect_frame(&run, "Settings reports invalid edits", |p| {
            let count = (600..636)
                .flat_map(|y| (444..830).map(move |x| (y * 1280 + x) * 3))
                .filter(|&i| {
                    p[i] > 190 && p[i].saturating_sub(p[i + 1]) > 50 && p[i + 2] < p[i + 1]
                })
                .count();
            (count > 10) == visible
        })
    };
    error(true);
    run.keys(&["-k", "Down", "-k", "Return"]);
    error(true);
    assert_eq!(fs::read_to_string(&path).unwrap(), bad);
    fs::write(&path, "# repaired\nwallpaper = 'drift'").unwrap();
    error(false);
    run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "2"]);
    expect_frame(&run, "compact Settings", |p| {
        let at = (112 * 1280 + 30) * 3;
        p[at..at + 3] == CHOSEN
    });
    run.keys(&["-k", "Home", "-k", "Down", "-k", "Down", "-k", "Return"]);
    let until = Instant::now() + Duration::from_secs(5);
    while !fs::read_to_string(&path)
        .unwrap()
        .starts_with("# repaired\nwallpaper = \"canopy\"")
    {
        assert!(Instant::now() < until, "missing selection");
        sleep(Duration::from_millis(30));
    }
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    expect_frame(&run, "Canopy after exit", |p| {
        let at = (135 * 1280 + 320) * 3;
        p[at..at + 3]
            .iter()
            .zip([24, 26, 13])
            .all(|(&a, b)| a.abs_diff(b) < 18)
    });
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn wallpaper_change_preserves_search_selection_and_neutral_controls() {
    let run = application_session();
    install_app(&run, "quick", "Garden wallpaper test");
    let dir = run.root().join("home/.config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    mouse.move_to(1000, 500);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["garden"]);
    expect_app_selection(&run, 0, 1);
    let check = |summit: bool| {
        expect_frame(
            &run,
            "wallpaper, bar, menu and focused first result together",
            |pixels| {
                let at = |x: usize, y: usize| &pixels[(y * 1280 + x) * 3..(y * 1280 + x + 1) * 3];
                let sky = at(640, 360);
                let background = if summit {
                    sky.iter().all(|v| v.abs_diff(95) < 12)
                } else {
                    sky[2] > 210 && sky[0] < 130
                };
                background
                    && at(900, 687) == [26; 3]
                    && at(10, 440) == [35; 3]
                    && at(start::LIST, start::row(0, 1)) == CHOSEN
            },
        );
    };
    check(false);
    fs::write(dir.join("settings.toml"), "wallpaper = 'summit'").unwrap();
    check(true);
    // The wallpaper takes clicks while a menu is open, also after the image
    // changes, and without another motion once the pointer rests on it.
    mouse.move_to(950, 450);
    for _ in 0..2 {
        mouse.button(0x110, true);
        mouse.button(0x110, false);
        expect_launcher(&run, false);
        run.keys(LAUNCHER_KEYS);
        expect_launcher(&run, true);
    }
    run.keys(&["garden"]);
    check(true);
    run.keys(&["-k", "Return"]);
    expect_app(run, "quick");
}

fn web_settings() -> Run {
    let run = application_session();
    for id in ["000-a", "000-b"] {
        install_app(
            &run,
            id,
            &format!(
                "{id}\nCategories=WebBrowser;\nMimeType=x-scheme-handler/http;x-scheme-handler/https;"
            ),
        );
    }
    install_app(&run, "000-term", "000-term\nCategories=TerminalEmulator;");
    let dir = run.root().join("home/.config");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("mimeapps.list"), WEB_DEFAULTS).unwrap();
    open_settings(&run);
    run
}

const WEB_DEFAULTS: &str = "[Default Applications]\n# Keep\ntext/html=local.desktop\n\
    x-scheme-handler/http=000-a.desktop;\nx-scheme-handler/https=000-a.desktop;\n";

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn web_settings_apply_only_the_visible_role_and_escape_cancels() {
    let run = web_settings();
    let dir = run.root().join("home/.config");
    let links = dir.join("mimeapps.list");
    let settings = dir.join("evergreen/settings.toml");
    let apply = |color| expect_settings_pixel(&run, "Apply state", 940, 618, color);
    let mut mouse = Mouse::new(&run.socket());
    run.keys(&["-M", "ctrl", "-k", "Tab", "-m", "ctrl"]);
    // Nothing can be chosen before the list of programs is there.
    expect_settings_pixel(&run, "Automatic terminal", 900, 186, CHOSEN);
    expect_settings_pixel(&run, "first terminal below it", 900, 250, [45; 3]);
    run.keys(&["-k", "Down"]);
    apply(APPLY_ON);
    press_at(&mut mouse, 810, 103, 0x110);
    expect_settings_pixel(&run, "Web links tab", 810, 93, CHOSEN);
    expect_settings_pixel(&run, "Current browser", 900, 233, CHOSEN);
    apply(APPLY_OFF);
    press_at(&mut mouse, 700, 281, 0x110);
    apply(APPLY_ON);
    run.keys(&["-k", "Escape"]);
    apply(APPLY_OFF);
    assert_eq!(fs::read_to_string(&links).unwrap(), WEB_DEFAULTS);
    run.keys(&["-k", "Down"]);
    apply(APPLY_ON);
    let external = WEB_DEFAULTS.replace("local.desktop", "new.desktop");
    fs::write(&links, &external).unwrap();
    press_at(&mut mouse, 976, 618, 0x110);
    apply(APPLY_OFF);
    let saved = external.replace("000-a", "000-b");
    expect_file(&links, "browser", |text| text == saved);
    assert!(!settings.exists());
    mouse.move_to(100, 600);
    run.keys(&["-k", "Tab"]);
    apply(APPLY_ON);
    run.keys(&["-k", "Return"]);
    expect_applied_setting(&run, &settings, "terminal = \"000-term.desktop\"");
    assert_eq!(fs::read_to_string(links).unwrap(), saved);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim, wtype and wlr-randr"]
fn web_settings_reject_conflicts_lost_apps_and_reset_at_double_scale() {
    let run = web_settings();
    let home = run.root().join("home");
    let file = home.join(".config/mimeapps.list");
    let apply = |color| expect_settings_pixel(&run, "Apply state", 940, 618, color);
    run.keys(&[
        "-M", "ctrl", "-k", "Tab", "-m", "ctrl", "-k", "Tab", "-k", "Down",
    ]);
    apply(APPLY_ON);
    let split = WEB_DEFAULTS.replacen("000-a", "000-b", 1);
    fs::write(&file, &split).unwrap();
    apply(APPLY_OFF);
    run.keys(&["-k", "Return", "-k", "Home", "-k", "Down"]);
    apply(APPLY_ON);
    fs::remove_file(home.join(".local/share/applications/000-a.desktop")).unwrap();
    apply(APPLY_OFF);
    run.keys(&["-k", "Return"]);
    assert_eq!(fs::read_to_string(&file).unwrap(), split);

    run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "2"]);
    expect_settings_pixel(&run, "compact web links", 520, 174, CHOSEN);
    run.keys(&["-k", "Home", "-k", "Return"]);
    let until = Instant::now() + Duration::from_secs(5);
    while fs::read_to_string(&file).unwrap()
        != "[Default Applications]\n# Keep\ntext/html=local.desktop\n"
    {
        assert!(
            Instant::now() < until,
            "Automatic did not restore inherited links"
        );
        sleep(Duration::from_millis(25));
    }
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

/// The height of a page's name in the list of pages in Settings.
fn page_row(name: &str) -> usize {
    let pages = [
        "Customization",
        "Applications",
        "Startup",
        "Taskbar",
        "Mouse & Touchpad",
        "Screen Lock",
        "Power",
        "Shortcuts",
        "About",
    ];
    92 + 38 * pages.iter().position(|page| *page == name).unwrap()
}

#[track_caller]
fn expect_settings_pixel(run: &Run, what: &str, x: usize, y: usize, color: [u8; 3]) {
    expect_frame(run, what, |pixels| {
        let at = (y * 1280 + x) * 3;
        pixels[at..at + 3] == color
    });
}

/// The search field only exists while choosing an application. The page behind
/// it has the same tone where the first result appears.
fn expect_chooser(run: &Run, what: &str, first_selected: bool) {
    expect_frame(run, what, |p| {
        let pixel = |x: usize, y: usize| {
            let i = (y * 1280 + x) * 3;
            &p[i..i + 3]
        };
        pixel(900, 150) == [25; 3]
            && pixel(900, 220) == if first_selected { CHOSEN } else { [45; 3] }
    });
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn quick_settings_keyboard_preserves_gaps_and_follows_a_changed_terminal() {
    let mut run = application_session();
    let home = run.root().join("home");
    let dir = home.join(".config/evergreen");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("settings.toml");
    let original = "schema_version = 1\nterminal = '000-fir.desktop'\nquick_launch = [\n  'absent.desktop', # one\n  'oak.desktop', # two\n  '', # three\n]\n";
    fs::write(&file, original).unwrap();
    install_app(&run, "oak", "Everoak");
    install_app(&run, "000-fir", "Fir\nCategories=TerminalEmulator;");
    install_app(&run, "000-pine", "Pine\nCategories=TerminalEmulator;");
    open_settings(&run);
    run.keys(&[
        "-M", "ctrl", "-k", "Tab", "-k", "Tab", "-k", "Tab", "-m", "ctrl",
    ]);
    expect_settings_pixel(&run, "Taskbar page", 396, page_row("Taskbar"), CHOSEN);
    run.keys(&["-k", "Return"]);
    expect_chooser(&run, "shortcut choices", false);
    run.keys(&["everoak"]);
    expect_chooser(&run, "filtered application", true);
    run.keys(&["-k", "Return"]);
    expect_settings_pixel(&run, "first draft", 940, 618, APPLY_ON);
    run.keys(&["-k", "Down", "-k", "Delete", "-k", "Down", "-k", "Return"]);
    expect_chooser(&run, "last shortcut choices", false);
    run.keys(&["default terminal"]);
    expect_chooser(&run, "terminal role", true);
    run.keys(&["-k", "Return"]);
    expect_settings_pixel(&run, "draft has three positions", 900, 297, [53; 3]);
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    run.keys(&["-M", "ctrl", "-k", "Return", "-m", "ctrl"]);
    // Apply is disabled during the write too. Wait for panel confirmation.
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    expect_settings_pixel(&run, "saved shortcuts", 940, 618, APPLY_OFF);
    let saved = fs::read_to_string(&file).unwrap();
    assert_eq!(
        saved,
        "schema_version = 1\nterminal = '000-fir.desktop'\nquick_launch = [\n  \"oak.desktop\", # one\n  \"\", # two\n  \"@terminal\", # three\n]\n"
    );
    run.keys(QUICK_ONE);
    run.expect("events", "count=2 focus=2");
    run.keys(QUICK_TWO);
    // An enabled slot before pointer enter has the same tone as a disabled
    // one. Observe the old hover first so neither wait can use stale frames.
    mouse.move_to(158, 698);
    expect_quick(&run, 158, 1, 57);
    // Another choice, then one that is not installed. The first one stands in.
    let fir = quick_mark(&run, 158, |_| true);
    for (chosen, count) in [("000-pine", 3), ("absent", 4)] {
        fs::write(&file, saved.replace("000-fir", chosen)).unwrap();
        quick_mark(&run, 158, |mark| (mark == fir) == (chosen == "absent"));
        run.keys(&["-M", "logo", "-k", "3", "-m", "logo"]);
        run.expect("events", &format!("count={count} focus={count}"));
    }
    assert_eq!(
        fs::read_to_string(home.join("launches")).unwrap(),
        "oak\n000-pine\n000-fir\n"
    );
    run.type_in("z", "launch-3", &["launch-1", "launch-2"]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, grim, wev and wtype"]
fn quick_settings_pointer_cancel_removal_and_conflicting_edit() {
    let run = application_session();
    let home = run.root().join("home");
    let file = home.join(".config/evergreen/settings.toml");
    let entry = install_app(&run, "new", "BirchFixture");
    install_app(&run, "second", "Second");
    let mut mouse = Mouse::new(&run.socket());
    open_settings(&run);
    let click = |mouse: &mut Mouse, x: u32, y: u32, sample, hover| {
        mouse.move_to(x, y);
        expect_settings_pixel(
            &run,
            &format!("pointer ready at {x},{y}"),
            sample,
            y as usize,
            hover,
        );
        press_at(mouse, x, y, 0x110);
    };
    click(&mut mouse, 330, page_row("Taskbar") as u32, 396, POINTED);
    expect_settings_pixel(&run, "first shortcut", 900, 181, [53; 3]);
    click(&mut mouse, 700, 239, 900, POINTED);
    expect_chooser(&run, "choose second position", false);
    run.keys(&["birchfixture"]);
    expect_chooser(&run, "one candidate", true);
    click(&mut mouse, 700, 209, 900, CHOSEN_POINTED);
    expect_settings_pixel(&run, "ready to save", 940, 618, APPLY_ON);
    fs::remove_file(&entry).unwrap();
    expect_settings_pixel(&run, "cannot pin a vanished app", 940, 618, APPLY_OFF);
    run.keys(&["-M", "ctrl", "-k", "Return", "-m", "ctrl", "-k", "Escape"]);
    assert!(!file.exists());
    click(&mut mouse, 700, 239, 900, POINTED);
    expect_chooser(&run, "open chooser", false);
    mouse.move_to(1100, 590);
    run.keys(&["no-such-app-101", "-k", "Return", "-k", "Escape"]);
    expect_settings_pixel(&run, "cancelled chooser", 900, 239, [53; 3]);
    assert!(!file.exists());
    run.keys(&["-k", "Delete"]);
    expect_settings_pixel(&run, "cleared shortcut", 940, 618, APPLY_ON);
    click(&mut mouse, 888, 618, 862, POINTED);
    expect_settings_pixel(&run, "Undo reverted the draft", 940, 618, APPLY_OFF);
    assert!(!file.exists());
    run.keys(&["-k", "Delete"]);
    expect_settings_pixel(&run, "draft before external edit", 940, 618, APPLY_ON);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let external = "quick_launch = ['new.desktop','second.desktop','absent.desktop']\n";
    fs::write(&file, external).unwrap();
    expect_settings_pixel(&run, "external change cancelled draft", 940, 618, APPLY_OFF);
    click(&mut mouse, 700, 239, 900, POINTED);
    expect_chooser(&run, "open after conflict", false);
    click(&mut mouse, 700, 209, 900, POINTED);
    expect_settings_pixel(&run, "clear position two", 940, 618, APPLY_ON);
    click(&mut mouse, 976, 618, 940, [166, 215, 255]);
    expect_frame(&run, "position cleared and saved", |p| {
        let at = (618 * 1280 + 940) * 3;
        p[at..at + 3] == APPLY_OFF && fs::read_to_string(&file).is_ok_and(|s| s != external)
    });
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        external.replace("'second.desktop'", "\"\"") + "schema_version = 1\n"
    );
    assert!(!home.join("launches").exists());
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn quick_launch_live_settings_retain_last_valid_entry_and_recover() {
    let mut run = application_session();
    install_app(&run, "quick", "Original");
    install_app(&run, "editor", "New terminal\nCategories=TerminalEmulator;");
    let home = run.root().join("home");
    let dir = home.join(".config/evergreen");
    let file = dir.join("settings.toml");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        &file,
        "terminal = 'editor.desktop'\nquick_launch = ['', '@terminal']",
    )
    .unwrap();
    expect_quick(&run, 86, 1, 26);
    mouse.move_to(122, 698);
    expect_quick(&run, 122, 1, 57);
    let error = |run: &Run, present| {
        expect_frame(run, "settings validation", |pixels| {
            let count = pixels[676 * 1280 * 3..]
                .as_chunks::<{ 1280 * 3 }>()
                .0
                .iter()
                .flat_map(|line| line[640 * 3..].as_chunks::<3>().0)
                .filter(|c| c[0] > 180 && c[0].saturating_sub(c[1]) > 55 && c[2] < c[1])
                .count();
            (count > 20) == present
        })
    };
    fs::write(&file, "quick_launch = [").unwrap();
    error(&run, true);
    run.keys(QUICK_TWO);
    run.expect("events", "count=1 focus=1");
    assert_eq!(
        fs::read_to_string(home.join("launches")).unwrap(),
        "editor\n"
    );
    fs::write(dir.join("new"), "quick_launch = ['editor.desktop']").unwrap();
    fs::rename(dir.join("new"), &file).unwrap();
    error(&run, false);
    expect_quick(&run, 122, 1, 26);
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    run.keys(QUICK_ONE);
    run.expect("events", "count=2 focus=");
    assert_eq!(
        fs::read_to_string(home.join("launches")).unwrap(),
        "editor\neditor\n"
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

/// What the display shows, without a word about it to the session.
fn display(run: &Run) -> image::RgbImage {
    let shot = std::cell::RefCell::new(None);
    expect_capture(run, "a picture of the display", |width, height, pixels| {
        *shot.borrow_mut() =
            image::RgbImage::from_raw(width as u32, height as u32, pixels.to_vec());
        true
    });
    shot.take().unwrap()
}

#[test]
#[ignore = "requires private River, wev, grim, wl-clipboard and wtype"]
fn print_saves_and_copies_an_area_or_the_whole_display() {
    const PRINT: &[&str] = &["-k", "Print"];
    let run = application_session();
    let home = run.root().join("home");
    let folder = home.join("Bilder/Screenshots");
    fs::create_dir_all(home.join(".config")).unwrap();
    fs::write(
        home.join(".config/user-dirs.dirs"),
        "XDG_PICTURES_DIR=\"$HOME/Bilder\"\n",
    )
    .unwrap();
    // Folders open in this application.
    fs::write(home.join("open"), "echo \"$1\" >> opened\n").unwrap();
    fs::create_dir_all(home.join(".local/share/applications")).unwrap();
    fs::write(
        home.join(".local/share/applications/cabinet.desktop"),
        "[Desktop Entry]\nType=Application\nName=Cabinet\nCategories=FileManager;\nMimeType=inode/directory;\nExec=sh open %U\n",
    )
    .unwrap();
    let saved = || {
        let files = fs::read_dir(&folder).into_iter().flatten();
        let mut files: Vec<_> = files.map(|file| file.unwrap().path()).collect();
        files.sort_by_key(|file| fs::metadata(file).unwrap().modified().unwrap());
        files
    };
    let next = |count: usize| {
        // A debug build on a busy computer takes seconds for the file.
        let until = Instant::now() + Duration::from_secs(20);
        while saved().len() < count {
            assert!(Instant::now() < until, "no screenshot number {count}");
            sleep(Duration::from_millis(20));
        }
        assert_eq!(saved().len(), count);
        // The name appears before the last byte does.
        loop {
            let png = fs::read(saved().last().unwrap()).unwrap();
            if let Ok(picture) = image::load_from_memory(&png) {
                return (png, picture.into_rgb8());
            }
            assert!(Instant::now() < until, "incomplete screenshot");
            sleep(Duration::from_millis(20));
        }
    };
    let chooser = |run: &Run, open: bool| {
        expect_frame(run, "area chooser", |pixels| {
            // The bar is darker. The hint lies above it, as wide as its font.
            let at = |x: usize, y: usize| pixels[(y * 1280 + x) * 3];
            (at(1270 - 100, 680) < 20) == open && (at(640, 594) == 35) == open
        });
    };
    let paste = |run: &Run| {
        let socket = run.socket();
        let pasted = Command::new("wl-paste")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("XDG_RUNTIME_DIR", socket.parent().unwrap())
            .env("WAYLAND_DISPLAY", &socket)
            .args(["--no-newline", "--type", "image/png"])
            .output()
            .unwrap();
        assert!(pasted.status.success(), "{:?}", pasted.stderr);
        pasted.stdout
    };
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(300, 200);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    let shown = |x, y, width, height| {
        // Leave out what may change, such as the blinking text cursor.
        still(|| image::imageops::crop_imm(&display(&run), x, y, width, height).to_image())
    };
    let before = shown(200, 120, 300, 300);

    // The open menu stays in the picture.
    run.keys(PRINT);
    chooser(&run, true);
    assert!(saved().is_empty());
    mouse.move_to(500, 420);
    mouse.button(0x110, true);
    mouse.move_to(350, 300);
    mouse.move_to(200, 120);
    mouse.button(0x110, false);
    let (png, area) = next(1);
    assert_eq!(area.dimensions(), (300, 300));
    assert_same(&area, &before);
    chooser(&run, false);
    expect_launcher(&run, false);
    assert!(paste(&run) == png, "another picture on the clipboard");

    // The card opens the folder.
    let card = |run: &Run| {
        expect_frame(run, "card", |pixels| {
            // Clear of the text, near the upper edge.
            let at = (590 * 1280 + 1100) * 3;
            pixels[at..at + 3].iter().all(|v| v.abs_diff(35) <= 2)
        });
    };
    card(&run);
    sleep(Duration::from_millis(600));
    press_at(&mut mouse, 1000, 625, 0x110);
    let until = Instant::now() + Duration::from_secs(5);
    let opened = || fs::read_to_string(home.join("opened")).unwrap_or_default();
    while !opened().ends_with('\n') && Instant::now() < until {
        sleep(Duration::from_millis(20));
    }
    assert_eq!(opened(), format!("{}\n", folder.display()));

    // Start offers it too, and stays out of the picture.
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["screenshot", "-k", "Return"]);
    chooser(&run, true);
    expect_launcher(&run, false);
    run.keys(&["-k", "Escape"]);
    chooser(&run, false);

    // Escape leaves everything as it was.
    mouse.move_to(640, 300);
    run.keys(PRINT);
    chooser(&run, true);
    run.keys(&["-k", "Escape"]);
    chooser(&run, false);
    // The desktop ignores a tap until it knows that the keyboard is free.
    sleep(Duration::from_millis(600));
    run.keys(SUPER);
    expect_launcher(&run, true);
    run.keys(SUPER);
    expect_launcher(&run, false);
    // A second press takes the whole display, and so does a click.
    // The card from before is on the right and can leave in the meantime.
    let before = shown(0, 0, 900, 720);
    run.keys(PRINT);
    chooser(&run, true);
    run.keys(PRINT);
    let (_, whole) = next(2);
    assert_eq!(whole.dimensions(), (1280, 720));
    let left = image::imageops::crop_imm(&whole, 0, 0, 900, 720).to_image();
    assert_same(&left, &before);
    chooser(&run, false);
    card(&run);
    run.keys(PRINT);
    chooser(&run, true);
    press_at(&mut mouse, 640, 300, 0x110);
    let (png, whole) = next(3);
    assert_eq!(whole.dimensions(), (1280, 720));
    assert!(paste(&run) == png);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

/// Icons and hover colors can arrive after the menu itself.
fn still(look: impl Fn() -> image::RgbImage) -> image::RgbImage {
    let until = Instant::now() + Duration::from_secs(20);
    let (mut last, mut since) = (look(), Instant::now());
    while since.elapsed() < Duration::from_secs(1) {
        assert!(Instant::now() < until, "the display keeps changing");
        sleep(Duration::from_millis(150));
        let next = look();
        if !same(&next, &last) {
            (last, since) = (next, Instant::now());
        }
    }
    last
}

/// The GPU can round a color differently in the next frame. The software
/// renderer can draw the smooth edge of an icon twice, which makes single
/// pixels a little brighter each time.
fn same(picture: &image::RgbImage, expected: &image::RgbImage) -> bool {
    let colors = picture.pixels().zip(expected.pixels());
    let other = colors.filter(|(a, b)| (0..3).any(|i| a.0[i].abs_diff(b.0[i]) > 1));
    picture.dimensions() == expected.dimensions() && other.count() <= 4
}

#[track_caller]
fn assert_same(picture: &image::RgbImage, expected: &image::RgbImage) {
    assert_eq!(picture.dimensions(), expected.dimensions());
    assert!(same(picture, expected), "other pixels than on the display");
}

#[test]
#[ignore = "requires private River, wev, grim, wtype and wlr-randr"]
fn a_screenshot_of_a_turned_and_scaled_display_is_upright() {
    let run = two_displays(&[]);
    run.display_command(
        "wlr-randr",
        &[],
        &[
            "--output",
            "HEADLESS-1",
            "--transform",
            "90",
            "--output",
            "HEADLESS-2",
            "--pos",
            "576,0",
        ],
    );
    // 720×1280 pixels beside 1280×720 at another scale.
    expect_capture(&run, "one display on its side", |width, height, _| {
        (width, height) == (2320, 1280)
    });
    let folder = run.root().join("home/Pictures/Screenshots");
    let socket = run.socket();
    let before = || {
        let shot = Command::new("grim")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("XDG_RUNTIME_DIR", socket.parent().unwrap())
            .env("WAYLAND_DISPLAY", &socket)
            .args(["-o", "HEADLESS-1", "-t", "png", "-"])
            .output()
            .unwrap();
        image::load_from_memory(&shot.stdout).unwrap().into_rgb8()
    };
    // The turn takes the wallpaper away for a moment.
    let before = loop {
        let steady = still(before);
        if steady.get_pixel(100, 60).0[2] > 195 {
            break steady;
        }
    };
    assert_eq!(before.dimensions(), (720, 1280));
    // The virtual pointer spreads 1280×720 steps over all displays.
    let mut mouse = Mouse::new(&run.socket());
    // The second drag ends on the other display.
    for (count, end, width) in [(1, 240, 399), (2, 640, 684)] {
        mouse.move_to(100, 300);
        run.keys(&["-k", "Print"]);
        expect_capture(&run, "both displays darker", |width, _, pixels| {
            // Open sky on one, the bar on the other.
            let at = |x: usize, y: usize| pixels[(y * width + x) * 3 + 2];
            at(100, 60) < 150 && at(width - 200, 890) < 20
        });
        mouse.move_to(20, 45);
        mouse.button(0x110, true);
        mouse.move_to(60, 100);
        mouse.move_to(end, 450);
        expect_capture(&run, "the area as it was", |all, _, pixels| {
            // Leave out the line around it.
            (90..790).step_by(7).all(|y| {
                (46..width as usize + 26).step_by(7).all(|x| {
                    let at = (y * all + x) * 3;
                    let was = before.get_pixel(x as u32, y as u32).0;
                    (0..3).all(|i| pixels[at + i].abs_diff(was[i]) <= 1)
                })
            })
        });
        mouse.button(0x110, false);
        let until = Instant::now() + Duration::from_secs(20);
        let picture = loop {
            let files: Vec<_> = fs::read_dir(&folder)
                .into_iter()
                .flatten()
                .map(|file| file.unwrap().path())
                .collect();
            let newest = files
                .iter()
                .max_by_key(|file| fs::metadata(file).unwrap().modified().unwrap());
            if files.len() == count
                && let Ok(picture) = image::load_from_memory(&fs::read(newest.unwrap()).unwrap())
            {
                break picture.into_rgb8();
            }
            assert!(Instant::now() < until, "no screenshot number {count}");
            sleep(Duration::from_millis(20));
        };
        assert_eq!(picture.dimensions(), (width, 720));
        let expected = image::imageops::crop_imm(&before, 36, 80, width, 720).to_image();
        assert_same(&picture, &expected);
        sleep(Duration::from_millis(300));
    }
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

type Calls = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

/// A music player as the panel sees it.
struct Player {
    name: &'static str,
    status: &'static str,
    calls: Calls,
}

impl Player {
    fn note(&self, method: &str) {
        let call = format!("{} {method}", self.name);
        self.calls.lock().unwrap().push(call);
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    #[zbus(property)]
    fn playback_status(&self) -> &str {
        self.status
    }
    async fn play_pause(
        &mut self,
        #[zbus(signal_emitter)] emitter: zbus::object_server::SignalEmitter<'_>,
    ) {
        self.note("PlayPause");
        self.status = if self.status == "Playing" {
            "Paused"
        } else {
            "Playing"
        };
        self.playback_status_changed(&emitter).await.unwrap();
    }
    fn pause(&self) {
        self.note("Pause");
    }
    fn stop(&self) {
        self.note("Stop");
    }
    fn next(&self) {
        self.note("Next");
    }
    fn previous(&self) {
        self.note("Previous");
    }
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn media_keys_go_to_the_player_that_played_last() {
    let run = application_session();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let calls = Calls::default();
    let address = format!(
        "unix:path={}",
        run.socket().parent().unwrap().join("bus").display()
    );
    let join = |name: &'static str, status| {
        let player = Player {
            name,
            status,
            calls: calls.clone(),
        };
        runtime.block_on(async {
            zbus::connection::Builder::address(address.as_str())
                .serve_at("/org/mpris/MediaPlayer2", player)
                .name(format!("org.mpris.MediaPlayer2.{name}"))
                .build()
                .await
                .unwrap()
        })
    };
    let press = |run: &Run, key: &str| run.keys(&["-k", key]);
    let expect = |expected: &[&str]| {
        let until = Instant::now() + Duration::from_secs(3);
        while calls.lock().unwrap().len() < expected.len() && Instant::now() < until {
            sleep(Duration::from_millis(20));
        }
        assert_eq!(*calls.lock().unwrap(), expected);
        calls.lock().unwrap().clear();
    };
    let notice = |run: &Run, shown: bool| {
        expect_frame(run, "media notice", |pixels| {
            // The left end of the notice, above the bar.
            let at = (608 * 1280 + 520) * 3;
            pixels[at..at + 3].iter().all(|v| v.abs_diff(35) <= 2) == shown
        });
    };
    press(&run, "XF86AudioPlay");
    notice(&run, true);
    notice(&run, false);

    let film = join("film", "Paused");
    let music = join("music", "Playing");
    press(&run, "XF86AudioNext");
    expect(&["music Next"]);
    // Pause and go on. Both are paused in between.
    press(&run, "XF86AudioPlay");
    press(&run, "XF86AudioPlay");
    press(&run, "XF86AudioPlay");
    expect(&["music PlayPause"; 3]);
    press(&run, "XF86AudioPrev");
    expect(&["music Previous"]);
    // A menu does not take the key.
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    press(&run, "XF86AudioStop");
    expect(&["music Stop"]);
    expect_launcher(&run, true);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, false);
    runtime.block_on(music.close()).unwrap();
    press(&run, "XF86AudioPause");
    expect(&["film Pause"]);
    runtime.block_on(film.close()).unwrap();
    press(&run, "XF86AudioPlay");
    notice(&run, true);
    expect(&[]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

/// A real Super key counts as a modifier only after its own press.
const SUPER: &[&str] = &["-P", "Super_L", "-p", "Super_L"];

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn super_alone_toggles_start_and_leaves_its_combinations_alone() {
    let mut run = application_session();
    install_app(&run, "quick", "Quick test");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(900, 300);
    for key in ["Super_L", "Super_R"] {
        run.keys(&["-P", key, "-p", key]);
        expect_launcher(&run, true);
        run.keys(&["quick"]);
        run.keys(&["-P", key, "-p", key]);
        expect_launcher(&run, false);
    }
    run.keys(QUICK_ONE);
    run.expect("events", "count=1 focus=1");
    // After each of these, one tap must open Start. It would close it if the
    // combination had opened it before.
    let toggles = |run: &Run| {
        run.keys(SUPER);
        expect_launcher(run, true);
        run.keys(SUPER);
        expect_launcher(run, false);
    };
    // A key of the application, and one of the desktop.
    run.keys(&[
        "-P", "Super_L", "-M", "logo", "-k", "x", "-m", "logo", "-p", "Super_L",
    ]);
    toggles(&run);
    run.keys(&[
        "-P", "Super_L", "-M", "logo", "-k", "t", "-m", "logo", "-p", "Super_L",
    ]);
    // The tap closes the window menu that Super+T opened.
    run.keys(SUPER);
    toggles(&run);
    // Another modifier belongs to a combination too, before and after.
    run.keys(&[
        "-P",
        "Super_L",
        "-P",
        "Control_L",
        "-p",
        "Control_L",
        "-p",
        "Super_L",
    ]);
    run.keys(&["-M", "ctrl", "-P", "Super_L", "-p", "Super_L", "-m", "ctrl"]);
    toggles(&run);
    // Moving a window.
    let socket = run.socket();
    let mut held = Command::new("wtype")
        .env("XDG_RUNTIME_DIR", socket.parent().unwrap())
        .env("WAYLAND_DISPLAY", &socket)
        .args(["-s", "150", "-P", "Super_L", "-M", "logo", "-s", "900"])
        .args(["-m", "logo", "-p", "Super_L"])
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(450));
    mouse.move_to(640, 380);
    mouse.button(0x110, true);
    mouse.move_to(700, 420);
    mouse.button(0x110, false);
    assert!(held.wait().unwrap().success());
    toggles(&run);
    run.type_in("f", "launch-1", &[]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn quick_launch_twice_keeps_one_shortcut_and_two_independent_tasks() {
    let mut run = application_session();
    install_app(&run, "quick", "Quick test");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    run.expect("events", "count=1 focus=1");
    expect_buttons(&run, 0, 1);
    // A delayed hint belongs above the bar. It must neither obscure the
    // first task nor take focus from the application.
    mouse.move_to(800, 698);
    expect_quick(&run, 86, 1, 26);
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    expect_frame(&run, "shortcut hint above the taskbar", |pixels| {
        let at = (640 * 1280 + 78) * 3;
        pixels[at..at + 3] == [35; 3]
    });
    expect_buttons(&run, 0, 1);
    assert!(!run.read("events").contains("count=1 focus=0"));
    run.keys(QUICK_ONE);
    run.expect("events", "count=2 focus=2");
    expect_buttons(&run, 1, 2);
    run.type_in("f", "launch-2", &["launch-1"]);
    press_at(&mut mouse, 320, 698, 0x110);
    expect_buttons(&run, 0, 2);
    assert_eq!(
        fs::read_to_string(run.root().join("home/launches")).unwrap(),
        "quick\nquick\n"
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn quick_launch_replacement_during_a_press_requires_a_new_click() {
    let run = application_session();
    let first = install_app(&run, "quick", "Original");
    install_app(&run, "second", "Second");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    mouse.button(0x110, true);
    expect_settings_pixel(&run, "held quick launch", 86, 686, HELD);
    fs::write(
        &first,
        "[Desktop Entry]\nType=Application\nName=Original\nExec=sh record replacement\n",
    )
    .unwrap();
    expect_quick(&run, 86, 1, 57);
    mouse.button(0x110, false);
    // Removing the first shortcut must leave the second in its own slot.
    fs::remove_file(first).unwrap();
    expect_quick(&run, 86, 1, 26);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    run.keys(QUICK_ONE);
    run.keys(QUICK_TWO);
    expect_app(run, "second");
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn quick_launch_respects_menu_focus_and_expired_key_presses() {
    let run = application_session();
    install_app(&run, "quick", "Original");
    install_app(&run, "second", "Second");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(QUICK_ONE);
    press_at(&mut mouse, 86, 698, 0x110);
    expect_launcher(&run, false);
    run.signal_component("Panel", Signal::STOP);
    run.keys(QUICK_ONE);
    sleep(Duration::from_millis(1200));
    run.signal_component("Panel", Signal::CONT);
    run.keys(QUICK_TWO);
    expect_app(run, "second");
}

#[test]
#[ignore = "requires private River, wev, grim, wtype and wlr-randr"]
fn quick_launch_narrow_recovers_without_moving_the_second_slot() {
    let mut run = application_session();
    install_app(&run, "second", "Second");
    run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "2"]);
    expect_frame(&run, "compact launcher", |pixels| {
        let at = (654 * 1280 + 32) * 3;
        pixels[at..at + 3] == [50; 3]
    });
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(216, 676);
    expect_quick(&run, 108, 2, 57);
    run.keys(QUICK_TWO);
    run.expect("events", "count=1 focus=1");
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    mouse.move_to(144, 676);
    mouse.move_to(216, 676);
    expect_quick(&run, 108, 2, 57);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    run.expect("events", "count=2 focus=2");
    expect_frame(&run, "two complete tasks beside the shortcuts", |pixels| {
        [(190, 43), (350, 43), (372, 62), (532, 62)]
            .into_iter()
            .all(|(x, tone): (usize, u8)| {
                let at = ((720 - 66) * 1280 + 2 * x) * 3;
                pixels[at..at + 3] == [tone; 3]
            })
    });
    assert_eq!(
        fs::read_to_string(run.root().join("home/launches")).unwrap(),
        "second\nsecond\n"
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

fn hover_app(run: &Run, mouse: &mut Mouse, y: usize, scale: usize) {
    // Wait for the new pointer to enter the surface before pressing.
    mouse.move_to(400 * scale as u32, y as u32);
    expect_frame(run, "application row hover", |pixels| {
        let at = (y * 1280 + start::LIST * scale) * 3;
        pixels[at..at + 3] == POINTED || pixels[at..at + 3] == CHOSEN_POINTED
    });
}

fn click_app(run: &Run, mouse: &mut Mouse, y: usize) {
    hover_app(run, mouse, y, 2);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
}

fn expect_app(mut run: Run, id: &str) {
    run.expect("events", "count=1 focus=1");
    expect_launcher(&run, false);
    assert_eq!(
        fs::read_to_string(run.root().join("home/launches")).unwrap(),
        format!("{id}\n")
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    let log = run.finish(true);
    assert_eq!(log.matches("started Panel ").count(), 1);
}

#[test]
#[ignore = "requires private River, wev, wtype, wlr-randr and grim"]
fn mirrored_launcher_stays_at_the_start_edge_and_keeps_shortcut_ids() {
    let mut run = application_session_with_layout(true);
    install_app(&run, "quick", "Garden B13");
    install_app(&run, "second", "تقرير المشروع للربع الأخير من العام — B13");
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(1194, 698);
    expect_quick(&run, 1194, 1, 57);
    expect_frame(&run, "hint over rightmost shortcut", |pixels| {
        let at = (640 * 1280 + 1202) * 3;
        pixels[at..at + 3] == [35; 3]
    });
    for (scale, name) in [(1., "1"), (1.25, "1.25"), (2., "2")] {
        run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", name]);
        let x = 1280 - (25. * scale) as u32;
        let y = 720 - (22. * scale) as u32;
        // Wait for the scaled bar before injecting a new absolute motion.
        mouse.move_to(640, 360);
        expect_capture(&run, "rescaled bar", |w, h, pixels| {
            let y = |above: f32| h - (above * scale).round() as usize;
            pixels[(y(42.) * w + w - 3) * 3] == 26 && meadow(pixels, w, w - 3, y(47.))
        });
        mouse.move_to(x, y);
        let check = |label: &str, open: bool, selected: bool| {
            expect_capture(&run, &format!("{label} at {scale}x"), |w, h, pixels| {
                let at = |right: f32, above: f32| {
                    let x = w - (right * scale).round() as usize;
                    let y = h - (above * scale).round() as usize;
                    &pixels[(y * w + x) * 3..(y * w + x + 1) * 3]
                };
                // The first row, away from its letter and the scrollbar.
                let row = if scale == 2. { 268. } else { 448. };
                if !open {
                    let sky = at(500., row);
                    return at(14., 33.) == [72; 3] && sky[2] > 200 && sky[0] < sky[1];
                }
                // The margin, the card and the search field stay in place.
                at(10., 200.) == [35; 3]
                    && at(230., 200.) == [35; 3]
                    && at(200., 200.) == [45; 3]
                    && at(460., 80.) == [25; 3]
                    && at(500., row) == if selected { CHOSEN } else { [35; 3] }
            });
        };
        check("mirrored launcher hover", false, false);
        press_at(&mut mouse, x, y, 0x110);
        check("home columns", true, false);
        run.keys(&["garden b13"]);
        check("selected match", true, true);
        run.keys(&["-k", "Escape"]);
        check("home after clearing", true, false);
        run.keys(&["-k", "Escape"]);
        check("launcher after dismissal", false, false);
    }
    // The first slot stays Super+1, even though it is now on the right.
    press_at(&mut mouse, 1140, 676, 0x110);
    run.expect("events", "count=1 focus=1");
    run.keys(QUICK_TWO);
    run.expect("events", "count=2 focus=2");
    assert_eq!(
        fs::read_to_string(run.root().join("home/launches")).unwrap(),
        "quick\nsecond\n"
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn a_folder_opens_by_name_in_the_chosen_file_manager() {
    let mut run = application_session();
    let home = run.root().join("home");
    let folder = home.join("Papers of 2026");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("secretplan.txt"), "").unwrap();
    fs::write(
        home.join("open"),
        "set -eu\ntest \"$#\" = 1\necho \"$1\" >> opened\nexec stdbuf -oL wev >folder\n",
    )
    .unwrap();
    let config = home.join(".config");
    fs::create_dir_all(&config).unwrap();
    fs::write(
        config.join("user-dirs.dirs"),
        "XDG_DOCUMENTS_DIR=\"$HOME/Papers of 2026\"\nXDG_MUSIC_DIR=\"$HOME/Phonogram\"\n",
    )
    .unwrap();
    fs::write(
        config.join("mimeapps.list"),
        "[Default Applications]\ninode/directory=cabinet.desktop;\n",
    )
    .unwrap();
    let apps = home.join(".local/share/applications");
    fs::create_dir_all(&apps).unwrap();
    fs::write(
        apps.join("cabinet.desktop"),
        "[Desktop Entry]\nType=Application\nName=Cabinet\nExec=sh open %U\n",
    )
    .unwrap();
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["papers"]);
    expect_frame(&run, "the renamed folder", result_label);
    // Neither a folder that does not exist nor anything inside one.
    for absent in ["phonogram", "secretplan"] {
        run.keys(&["-k", "Escape", absent]);
        expect_no_matches(&run);
    }
    run.keys(&["-k", "Escape", "documents"]);
    expect_app_selection(&run, 0, 1);
    run.keys(&["-k", "Return"]);
    run.expect("events", "count=1 focus=1");
    assert_eq!(
        fs::read_to_string(home.join("opened")).unwrap(),
        format!("{}\n", folder.display())
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject, wev, grim and wtype"]
fn gtk_launcher_search_excludes_open_documents_recent_items_and_urls() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"
                sleep infinity | wtype - &
                python3 -u -c "$1" &
                exec python3 -u -c "$2"
            "#,
            "search",
            include_str!("fixtures/tray.py"),
            include_str!("fixtures/search.py"),
        ],
    );
    run.expect("client", "document registered");
    run.expect("client", "property stalled");
    run.expect("events", "count=1 focus=1");
    let home = run.root().join("home");
    fs::write(
        home.join("record"),
        "echo \"$1\" >> launches\nexec wev >/dev/null\n",
    )
    .unwrap();
    let app = install_app(&run, "b12", "B12 Garden");
    install_app(&run, "absent", "B12 Gone\nTryExec=/missing/b12");
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    // Wait for the catalog before the edit that selects the only row.
    run.keys(&["b12 garde"]);
    expect_frame(&run, "installed result", result_label);
    run.keys(&["n"]);
    expect_app_selection(&run, 0, 1);
    // A miss must replace the previous selection, leave the menu open
    // on Enter and accept another query without a click.
    for query in ["b12orchid", "b12cobalt", "b12 gone", "https://b12.invalid"] {
        run.keys(&["-k", "Escape", query]);
        expect_no_matches(&run);
        run.keys(&["-k", "Return", "-k", "Escape", "b12 garden"]);
        expect_app_selection(&run, 0, 1);
        assert!(!home.join("launches").exists());
    }
    fs::remove_file(app).unwrap();
    expect_no_matches(&run);
    run.keys(&["-k", "Return", "-k", "Escape", "about evergreen"]);
    expect_app_selection(&run, 0, 1);
    run.keys(&["-k", "Escape", "b12 pond"]);
    expect_no_matches(&run);
    install_app(&run, "pond", "B12 Pond");
    // A new entry under the cursor must wait for a deliberate choice.
    expect_frame(&run, "new unselected result", |pixels| {
        let at = (start::row(0, 1) * 1280 + start::LIST) * 3;
        pixels[at..at + 3] == [35; 3] && result_label(pixels)
    });
    run.keys(&["-k", "Return", "-k", "Down"]);
    expect_app_selection(&run, 0, 1);
    run.keys(&["-k", "Return"]);
    run.expect("events", "count=2 focus=");
    assert_eq!(fs::read_to_string(home.join("launches")).unwrap(), "pond\n");
    run.expect("events", "tray items=2 unavailable=1");
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    let log = run.finish(true);
    assert_eq!(log.matches("started Panel ").count(), 1);
    assert!(!log.contains("b12orchid") && !log.contains("b12.invalid"));
}

fn bright(pixels: &[u8], x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> usize {
    y.flat_map(|y| {
        pixels[(y * 1280 + x.start) * 3..(y * 1280 + x.end) * 3]
            .as_chunks::<3>()
            .0
    })
    .filter(|p| p[0] > 150)
    .count()
}

/// A miss has a second line of text between the first two rows, where a list
/// has nothing.
fn second_line(pixels: &[u8]) -> bool {
    let y = start::row(0, 1);
    bright(pixels, 262..400, y + 13..y + 23) > 0
}

/// Exactly one result.
fn result_label(pixels: &[u8]) -> bool {
    let row = |i| {
        let y = start::row(i, 1);
        bright(pixels, start::NAME..start::NAME + 120, y - 8..y + 8)
    };
    row(0) > 20 && row(1) == 0 && !second_line(pixels)
}

#[track_caller]
fn expect_no_matches(run: &Run) {
    expect_frame(run, "no matches", |pixels| {
        let y = start::row(0, 1);
        second_line(pixels) && bright(pixels, 262..510, y + 30..y + 320) == 0
    });
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn a_star_is_undone_by_the_same_click_and_typing_goes_on() {
    let run = application_session();
    install_app(&run, "early", "000 Early");
    install_app(&run, "later", "000 Later");
    let file = run.root().join("home/.config/evergreen/start.toml");
    let mut mouse = Mouse::new(&run.socket());
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["000"]);
    expect_frame(&run, "both results", |pixels| {
        let row = |i| {
            let y = start::row(i, 1);
            bright(pixels, start::NAME..start::NAME + 80, y - 8..y + 8) > 20
        };
        row(0) && row(1) && !row(2)
    });
    // A favorite ranks before the application above it. The row under the
    // pointer has to stay while Start is open, also after the file changed.
    let y = start::row(1, 1) as u32;
    hover_app(&run, &mut mouse, y as usize, 1);
    mouse.move_to(506, y);
    let saved = |kept: bool| {
        expect_frame(&run, &format!("saved favorite {kept}"), |_| {
            fs::read_to_string(&file).is_ok_and(|text| text.contains("\"later.desktop\"") == kept)
        });
    };
    for kept in [true, false, true] {
        mouse.button(0x110, true);
        mouse.button(0x110, false);
        saved(kept);
        // Long enough for the panel to read the file again.
        sleep(Duration::from_millis(500));
    }
    expect_launcher(&run, true);
    assert!(!run.root().join("home/launches").exists());
    // No click is needed before typing. Now the favorite is the best match.
    run.keys(&["-k", "BackSpace", "0", "-k", "Return"]);
    expect_app(run, "later");
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn a_removed_favorite_leaves_at_once_and_a_double_click_takes_only_one() {
    let mut run = application_session();
    for id in ["one", "two", "three", "four"] {
        install_app(&run, id, &format!("MMMM {id}"));
    }
    let settings = run.root().join("home/.config/evergreen");
    fs::create_dir_all(&settings).unwrap();
    let file = settings.join("start.toml");
    fs::write(
        &file,
        "favorites = ['one.desktop', 'two.desktop', 'three.desktop', 'four.desktop']\n",
    )
    .unwrap();
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    let mut mouse = Mouse::new(&run.socket());
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    // The second row stays under the pointer, with its star lit up.
    let card = |label: &str, count: usize| {
        expect_frame(&run, label, |pixels| {
            let named = |i| {
                let y = start::row(i, 1);
                bright(pixels, 60..120, y - 8..y + 8) > 20
            };
            let star = (start::row(1, 1) * 1280 + start::STAR - 9) * 3;
            (0..5).all(|i| named(i) == (i < count))
                && (pixels[star..star + 3] == [72; 3]) == (count > 1)
        });
    };
    let saved = |ids: &[&str]| {
        expect_frame(&run, &format!("saved favorites {ids:?}"), |_| {
            let text = fs::read_to_string(&file).unwrap();
            ["one", "two", "three", "four"]
                .iter()
                .all(|id| text.contains(&format!("{id}.desktop")) == ids.contains(id))
        });
    };
    let click = |mouse: &mut Mouse| {
        mouse.button(0x110, true);
        mouse.button(0x110, false);
    };
    mouse.move_to(100, start::row(1, 1) as u32);
    mouse.move_to(start::STAR as u32, start::row(1, 1) as u32);
    card("four favorites", 4);
    click(&mut mouse);
    click(&mut mouse);
    card("the next favorite moved up", 3);
    saved(&["one", "three", "four"]);
    sleep(Duration::from_millis(500));
    saved(&["one", "three", "four"]);
    click(&mut mouse);
    card("another one is gone", 2);
    saved(&["one", "four"]);
    sleep(Duration::from_millis(500));
    click(&mut mouse);
    card("only the first is left", 1);
    saved(&["one"]);
    expect_launcher(&run, true);
    assert!(!run.root().join("home/launches").exists());
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn launcher_applications_keep_selected_duplicate_on_insert() {
    let run = application_session();
    install_app(&run, "test-a", "Zebra B06");
    install_app(&run, "test-b", "Zebra B06");
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["zebra", "-k", "Down"]);
    expect_app_selection(&run, 1, 1);
    install_app(&run, "test-first", "Zebra A");
    expect_app_selection(&run, 2, 1);
    run.keys(&["-k", "Return"]);
    expect_app(run, "test-b");
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn launcher_applications_reorder_cancels_a_held_click() {
    let run = application_session();
    install_app(&run, "a", "Zebra B");
    install_app(&run, "b", "Zebra C");
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["zebra", "-k", "Down"]);
    expect_app_selection(&run, 1, 1);
    let mut mouse = Mouse::new(&run.socket());
    hover_app(&run, &mut mouse, start::row(1, 1), 1);
    mouse.button(0x110, true);
    expect_frame(&run, "pressed application", |pixels| {
        let at = (start::row(1, 1) * 1280 + start::LIST) * 3;
        pixels[at..at + 3] == [64, 75, 86]
    });
    install_app(&run, "first", "Zebra A");
    expect_app_selection(&run, 2, 1);
    mouse.button(0x110, false);
    // The ends hold. Going down from the last result stays there.
    run.keys(&["-k", "Down"]);
    expect_app_selection(&run, 2, 1);
    run.keys(&["-k", "Up", "-k", "Up"]);
    expect_app_selection(&run, 0, 1);
    run.keys(&["-k", "Return"]);
    expect_app(run, "first");
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn launcher_applications_removing_selection_never_arms_survivor() {
    let run = application_session();
    install_app(&run, "survivor", "Zebra A");
    let path = install_app(&run, "removed", "Zebra B");
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["zebra", "-k", "Down"]);
    expect_app_selection(&run, 1, 1);
    fs::remove_file(path).unwrap();
    expect_frame(
        &run,
        "removed selection and no automatic replacement",
        |pixels| {
            [0, 1].into_iter().all(|i| {
                let at = (start::row(i, 1) * 1280 + start::LIST) * 3;
                pixels[at..at + 3] == [35; 3]
            })
        },
    );
    run.keys(&["-k", "Return"]);
    run.keys(&["-k", "Down"]);
    expect_app_selection(&run, 0, 1);
    run.keys(&["-k", "Return"]);
    expect_app(run, "survivor");
}

#[test]
#[ignore = "requires private River, wev, grim, wlr-randr and wtype"]
fn launcher_applications_narrow_scroll_back_and_open() {
    let run = application_session();
    for i in 0..14 {
        install_app(&run, &format!("entry-{i}"), &format!("000 B06 {i:02}"));
    }
    run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "2"]);
    run.keys(LAUNCHER_KEYS);
    expect_start(&run, true, 2);
    let mut mouse = Mouse::new(&run.socket());
    // Travel past the first page of the whole list, then of the results.
    run.keys(&["-k", "Home", "-k", "Page_Down", "-k", "Page_Down"]);
    expect_app_selection(&run, 4, 2);
    run.keys(&["-k", "Escape"]);
    expect_start(&run, false, 2);
    assert!(!run.root().join("home/launches").exists());

    run.keys(LAUNCHER_KEYS);
    expect_start(&run, true, 2);
    run.keys(&["000 b06", "-k", "Page_Down", "-k", "Page_Down"]);
    expect_app_selection(&run, 4, 2);
    click_app(&run, &mut mouse, start::row(4, 2));
    expect_app(run, "entry-8");
}

fn terminal_session() -> Run {
    let mut command = Command::new(&binaries()[0]);
    command.env(
        "EVERGREEN_TERMINAL_DESKTOP",
        "evergreen-test-terminal.desktop",
    );
    let mut run = Run::configured(
        command,
        &[
            "--",
            "sh",
            "-ec",
            "sleep infinity | wtype - & echo ready; exec sleep infinity",
        ],
        None,
    );
    run.expect("client", "ready");
    let home = run.root().join("home");
    let applications = home.join(".local/share/applications");
    fs::create_dir_all(&applications).unwrap();
    let program = home.join("test-terminal");
    fs::write(
        &program,
        r#"#!/bin/sh
set -eu
test "$#" = 1 && test "$1" = "one argument" || exit 1
test "$PWD" = "$HOME" && test -S "$WAYLAND_DISPLAY" || exit 1
test "$DBUS_SESSION_BUS_ADDRESS" = "unix:path=$XDG_RUNTIME_DIR/bus" || exit 1
test -z "${ICED_BACKEND-}${WGPU_BACKEND-}${EVERGREEN_TERMINAL_DESKTOP-}" || exit 1
for fd in /proc/self/fd/*; do
    case "$(readlink "$fd" || true)" in socket:*) exit 1 ;; esac
done
echo "$$" >> launches
exec wev >/dev/null
"#,
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(applications.join("evergreen-test-terminal.desktop"), format!(
        "[Desktop Entry]\nType=Application\nName=TestConsoleB05\nCategories=System;TerminalEmulator;\nExec={} \"one argument\" %U\n",
        program.display()
    )).unwrap();
    let settings = home.join(".config/evergreen");
    fs::create_dir_all(&settings).unwrap();
    fs::write(
        settings.join("start.toml"),
        "favorites = ['evergreen-test-terminal.desktop']\n",
    )
    .unwrap();
    // Discover this session's new entry in a fresh panel.
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    run
}

fn expect_launcher_hover(run: &Run) {
    expect_frame(run, "launcher hover", |pixels| {
        // Beside the symbol, and its middle line.
        let near = |x: usize, y: usize, color: [u8; 3]| {
            let at = (y * 1280 + x) * 3;
            pixels[at..at + 3]
                .iter()
                .zip(color)
                .all(|(v, c)| v.abs_diff(c) <= 6)
        };
        near(14, 698, [72; 3]) && near(30, 697, [237, 241, 246])
    });
}

#[track_caller]
fn expect_launcher(run: &Run, open: bool) {
    expect_start(run, open, 1);
}

#[track_caller]
fn expect_start(run: &Run, open: bool, scale: usize) {
    expect_frame(run, "launcher visibility", |pixels| {
        // The margin beside the card.
        let at = (440 * 1280 + 10 * scale) * 3;
        pixels[at..at + 3].iter().all(|v| v.abs_diff(35) <= 2) == open
    });
}

#[track_caller]
fn expect_terminal_selection(run: &Run, filtered: bool) {
    if filtered {
        expect_app_selection(run, 0, 1);
    } else {
        expect_card_row(run, start::row(0, 1));
    }
}

#[track_caller]
fn expect_card_row(run: &Run, y: usize) {
    expect_frame(
        run,
        &format!("highlighted row beside the list at y={y}"),
        |pixels| {
            // Sample the gutter so glyphs in a translated name cannot mask the fill.
            let at = (y * 1280 + start::CARD) * 3;
            pixels[at..at + 3] == CHOSEN
        },
    );
}

fn expect_launch_failure(run: &Run) {
    expect_launcher(run, false);
    expect_frame(run, "terminal failure message on the bar", |pixels| {
        pixels[676 * 1280 * 3..]
            .as_chunks::<{ 1280 * 3 }>()
            .0
            .iter()
            .flat_map(|line| line[640 * 3..].as_chunks::<3>().0)
            .filter(|c| c[0] > 180 && c[0].saturating_sub(c[1]) > 55 && c[2] < c[1])
            .count()
            > 20
    });
}

#[test]
#[ignore = "requires private River, wev, wtype and grim"]
fn launcher_terminal_navigation_cancellation_and_no_match() {
    let mut run = terminal_session();
    let home = run.root().join("home");
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["-k", "Down"]);
    expect_terminal_selection(&run, false);
    run.keys(&["-k", "Escape"]);
    expect_launcher(&run, false);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["consoleb05"]);
    expect_terminal_selection(&run, true);
    run.keys(&["-k", "Escape", "touch querymarker", "-k", "Return"]);
    expect_launcher(&run, true);
    // The next query must replace the miss even if Escape and the first
    // character reach the field in the same batch.
    run.keys(&["-k", "Escape", "term"]);
    expect_terminal_selection(&run, true);
    run.keys(&["-k", "Escape", "-k", "Escape"]);
    expect_launcher(&run, false);
    assert!(!home.join("launches").exists());
    assert!(!home.join("querymarker").exists());
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["-k", "Down", "-k", "Down", "-k", "Up"]);
    expect_terminal_selection(&run, false);
    run.keys(&["-k", "Return"]);
    run.expect("events", "count=1 focus=1");
    assert_eq!(
        fs::read_to_string(home.join("launches"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    let log = run.finish(true);
    assert!(!log.contains("querymarker"));
}

#[test]
#[ignore = "requires private River, wev, wtype and grim"]
fn launcher_terminal_rechecks_entry_and_reports_failed_spawn() {
    let mut run = terminal_session();
    let home = run.root().join("home");
    let program = home.join("test-terminal");
    let entry = home.join(".local/share/applications/evergreen-test-terminal.desktop");
    let saved = fs::read_to_string(&entry).unwrap();
    // Keep the file open through activation so CLOSE_WRITE cannot refresh
    // the menu before the launch worker rechecks the changed command.
    let mut writer = File::options().write(true).open(&entry).unwrap();
    let script = fs::read(&program).unwrap();
    for change in ["changed", "missing", "broken"] {
        run.keys(LAUNCHER_KEYS);
        expect_launcher(&run, true);
        run.keys(&["term"]);
        expect_terminal_selection(&run, true);
        match change {
            "changed" => {
                use std::io::Write;
                writer.set_len(0).unwrap();
                writeln!(
                    writer,
                    "{}Exec=touch redirected",
                    saved.split_once("Exec=").unwrap().0
                )
                .unwrap();
            }
            "missing" => fs::rename(&program, home.join("saved")).unwrap(),
            _ => fs::write(&program, "#!/missing-evergreen-interpreter\n").unwrap(),
        }
        run.keys(&["-k", "Return"]);
        expect_launch_failure(&run);
        assert!(!home.join("redirected").exists() && !home.join("launches").exists());
        match change {
            "changed" => fs::write(&entry, &saved).unwrap(),
            "missing" => fs::rename(home.join("saved"), &program).unwrap(),
            _ => fs::write(&program, &script).unwrap(),
        }
    }
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["term", "-k", "Return"]);
    run.expect("events", "count=1 focus=1");
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, wtype and grim"]
fn launcher_terminal_by_keyboard_and_pointer() {
    let mut run = terminal_session();
    let launches = run.root().join("home/launches");
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    // Send a burst immediately after the first visible menu frame.
    run.display_command("wtype", &[], &["term", "-k", "Return", "-k", "Return"]);
    run.expect("events", "count=1 focus=1");
    expect_launcher(&run, false);
    expect_buttons(&run, 0, 1);
    let first = fs::read_to_string(&launches).unwrap();
    assert_eq!(first.lines().count(), 1);

    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=2");
    expect_buttons(&run, 0, 1);
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    expect_launcher(&run, true);
    mouse.move_to(75, start::row(0, 1) as u32);
    expect_frame(&run, "terminal row hover", |pixels| {
        let at = (start::row(0, 1) * 1280 + start::CARD) * 3;
        pixels[at..at + 3].iter().all(|v| v.abs_diff(57) <= 2)
    });
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    run.expect("events", "count=2 focus=2");
    let both = fs::read_to_string(&launches).unwrap();
    assert!(both.starts_with(&first));
    assert_eq!(both.lines().count(), 2);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    let log = run.finish(true);
    assert!(!log.contains("one argument"));
    for pid in both.lines() {
        assert!(!Path::new(&format!("/proc/{pid}")).exists());
    }
}

#[track_caller]
fn expect_selection(run: &Run, x: Option<usize>) {
    expect_frame(run, &format!("keyboard selection at {x:?}"), |pixels| {
        let ring = |column| {
            (681_usize..686).any(|y| {
                let at: usize = (y * 1280 + column) * 3;
                pixels[at..at + 3]
                    .iter()
                    .zip([136, 202, 255])
                    .all(|(v, color)| v.abs_diff(color) <= 3)
            })
        };
        [320, 500]
            .into_iter()
            .all(|column| ring(column) == (x == Some(column)))
    });
}

fn expect_keyboard_popup(run: &Run, scale: f32, commands: bool) {
    expect_popup_with_ring(run, scale, commands, 160.);
}

fn expect_popup_with_ring(run: &Run, scale: f32, commands: bool, min_span: f32) {
    let description = format!("task selection at {scale}x, commands={commands}");
    expect_capture(run, &description, |width, height, pixels| {
        let pixel = |x: usize, above: usize| {
            let at = ((height - above) * width + x) * 3;
            &pixels[at..at + 3]
        };
        // Resampling can blend the thin outline with the dark fill. Check
        // its blue tint and full width, distinct from the ordinary border.
        let blue = ((36. * scale) as usize..=(39. * scale) as usize).any(|y| {
            (0..width)
                .filter(|&x| {
                    let rgb = pixel(x, y);
                    rgb[2].saturating_sub(rgb[0]) > 60 && rgb[1].saturating_sub(rgb[0]) > 30
                })
                .count()
                > (min_span * scale) as usize
        });
        let row = |y: f32| {
            (0..width)
                .filter(|&x| {
                    pixel(x, (y * scale).round() as usize)
                        .iter()
                        .all(|v| v.abs_diff(35) <= 4)
                })
                .count()
                > (180. * scale) as usize
        };
        blue && row(55.) && row(149.) == commands
    });
}

#[test]
#[ignore = "requires private River, wev, grim, wlr-randr and wtype"]
fn panel_state_keyboard_tasks_scale_and_menu() {
    let mut run = two_clients(false);
    expect_buttons(&run, 1, 2);
    // Keep the wider sweep in software CI and available for GPU diagnostics.
    // See L25 for the known Meteor Lake restart at 110% and 112.5%.
    let scales: &[f32] = if std::env::var_os("EVERGREEN_TEST_RENDER_NODE").is_some()
        && std::env::var("EVERGREEN_TEST_ALL_SCALES").as_deref() != Ok("1")
    {
        &[1., 1.25, 1.5, 1.75, 2.]
    } else {
        &[
            1.,
            1.1,
            1.125,
            1.2,
            1.25,
            1.3,
            4. / 3.,
            1.4,
            1.5,
            1.6,
            1.75,
            1.8,
            1.9,
            2.,
        ]
    };
    for &scale in scales {
        run.display_command(
            "wlr-randr",
            &["--output", "HEADLESS-1"],
            &["--scale", &scale.to_string()],
        );
        // Check the current task and the other task at every scale.
        for keys in [
            &["-M", "shift", "-k", "F10", "-m", "shift"][..],
            &["-k", "Home", "-k", "Menu"][..],
        ] {
            run.keys(TASK_KEYS);
            expect_keyboard_popup(&run, scale, false);
            run.keys(keys);
            expect_keyboard_popup(&run, scale, true);
            // Wait for this dismissal even if a scale change published
            // several revisions with the same active task.
            run.expect_keyboard_return("second", |run| run.keys(&["-k", "Escape"]));
        }
    }
    assert!(!run.read("events").contains("panel action"));
    assert_eq!(run.read("events").matches("started Panel ").count(), 1);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

// Five rows at scale 2. The selected row and task ring appear only once
// the layer has taken focus. Locate the rendered row for pointer tests too.
fn expect_task_list(run: &Run, row: usize) -> (u32, u32) {
    let position = std::cell::Cell::new((0, 0));
    expect_frame(run, &format!("overflow selection in row {row}"), |pixels| {
        let y = 204 + row * 64;
        let line = |y: usize| pixels[y * 3840..(y + 1) * 3840].as_chunks::<3>().0;
        // The pointer may still rest on the row that the keyboard selects.
        let fill = |rgb: &[u8; 3]| [CHOSEN, CHOSEN_POINTED].contains(rgb);
        let selected = line(y);
        let Some(x) = selected.iter().position(fill) else {
            return false;
        };
        position.set(((x + 120) as u32, y as u32));
        selected.iter().filter(|&rgb| fill(rgb)).count() > 260
            && (643..648).any(|y| {
                line(y)
                    .iter()
                    .filter(|&&rgb| rgb == [136, 202, 255])
                    .count()
                    > 185
            })
    });
    position.get()
}

#[test]
#[ignore = "requires private River, wev, grim, wlr-randr and wtype"]
fn panel_state_keyboard_tasks_overflow_and_target_loss() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"
        sleep infinity | wtype - &
        for i in 1 2 3 4 5; do
            stdbuf -oL wev >"window$i" &
            if test "$i" = 1; then first=$!; fi
            while ! grep -q configure: "window$i"; do sleep .02; done
        done
        while ! test -e remove; do sleep .02; done
        kill "$first"
        wait "$first" || true
        sleep infinity
    "#,
        ],
    );
    run.expect("events", "count=5 focus=5");
    run.keys(TASK_KEYS);
    expect_keyboard_popup(&run, 1., false);
    run.keys(&["-k", "Home", "-k", "Return"]);
    run.expect("events", "count=5 focus=1");
    run.keys(TASK_KEYS);
    expect_keyboard_popup(&run, 1., false);
    run.expect_new_event("count=5 focus=5", |run| {
        run.keys(&["-k", "End", "-k", "Return"])
    });
    run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "2"]);
    run.keys(TASK_KEYS);
    expect_task_list(&run, 4);
    run.keys(&["-k", "Home"]);
    expect_task_list(&run, 0);
    run.expect_new_event("count=5 focus=1", |run| run.keys(&["-k", "Return"]));
    run.keys(TASK_KEYS);
    expect_task_list(&run, 0);
    run.keys(&["-k", "End"]);
    expect_task_list(&run, 4);
    run.expect_new_event("count=5 focus=5", |run| run.keys(&["-k", "Return"]));

    run.keys(TASK_KEYS);
    expect_task_list(&run, 4);
    run.keys(&["-k", "Home"]);
    expect_task_list(&run, 0);
    run.keys(&["-k", "Escape"]);
    expect_frame(
        &run,
        "active fifth task visible again after Escape",
        |pixels| {
            let at = 654 * 1280 * 3;
            let bar = pixels[at..at + 3840].as_chunks::<3>().0;
            // The final task must be active immediately before the count.
            bar.windows(290).any(|w| {
                w[..200].iter().all(|&rgb| rgb == [62; 3])
                    && w[228..].iter().all(|&rgb| rgb == [50; 3])
            })
        },
    );

    // The active fifth task can move into the preceding slot and back
    // from the list. Both moves keep keyboard focus on the same client.
    for (start, end, key) in [(4, 3, "p"), (3, 4, "q")] {
        let focus = format!("count=5 focus={}", end + 1);
        let previous = run.read("events").matches(&focus).count();
        run.keys(TASK_KEYS);
        expect_task_list(&run, start);
        run.keys(&["-k", "Menu"]);
        expect_popup_with_ring(&run, 2., true, 100.);
        run.expect_keyboard_return("window5", |run| {
            run.keys(&["-k", "Up", "-k", "Up", "-k", "Return"]);
        });
        run.expect_count("events", &focus, previous + 1);
        run.type_in(
            key,
            "window5",
            &["window1", "window2", "window3", "window4"],
        );
    }

    run.keys(TASK_KEYS);
    expect_task_list(&run, 4);
    run.keys(&["-k", "Home", "-k", "Menu"]);
    // Compressed buttons are at least 112 logical pixels wide before rounding.
    expect_popup_with_ring(&run, 2., true, 100.);
    run.keys(&["-k", "Up"]); // highlight Close, without confirming
    run.expect_keyboard_return("window5", |run| {
        fs::write(run.root().join("home/remove"), "").unwrap();
    });
    run.expect("events", "count=4 focus=4");
    run.keys(&["-k", "Return", "-k", "z"]);
    run.expect_key("z", "window5", &["window2", "window3", "window4"]);
    assert_eq!(run.read("events").matches("panel action").count(), 6);
    assert_eq!(run.read("events").matches("started Panel ").count(), 1);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn panel_state_keyboard_tasks_expire_and_reset_on_restart() {
    let mut run = two_clients(false);
    let mut mouse = Mouse::new(&run.socket());
    expect_buttons(&run, 1, 2);
    run.signal_component("Panel", Signal::STOP);
    run.keys(TASK_KEYS);
    sleep(Duration::from_millis(1200));
    run.signal_component("Panel", Signal::CONT);
    // Wait for proof the panel is processing input again before checking
    // that the expired shortcut never took focus.
    press_at(&mut mouse, 320, 698, 0x110);
    expect_buttons(&run, 0, 2);
    assert!(!run.read("events").contains("count=2 focus=0"));
    run.keys(TASK_KEYS);
    expect_selection(&run, Some(320));
    run.keys(&["-k", "Right"]);
    expect_selection(&run, Some(500));
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    expect_buttons(&run, 0, 2);
    expect_selection(&run, None);
    run.type_in("z", "first", &["second"]);
    run.keys(TASK_KEYS);
    expect_selection(&run, Some(320));
    run.keys(&["-k", "Right", "-k", "Return"]);
    expect_buttons(&run, 1, 2);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn panel_state_keyboard_tasks_activate_and_cancel() {
    let mut run = two_clients(false);
    expect_buttons(&run, 1, 2);
    run.keys(TASK_KEYS);
    run.expect("events", "count=2 focus=0");
    expect_selection(&run, Some(500));
    run.keys(&["-k", "Return"]);
    expect_buttons(&run, 1, 2);
    assert!(!run.read("events").contains("panel action"));
    run.keys(TASK_KEYS);
    expect_selection(&run, Some(500));
    run.keys(&["-k", "Left"]);
    expect_selection(&run, Some(320));
    run.keys(&["-k", "Escape"]);
    expect_selection(&run, None);
    expect_buttons(&run, 1, 2);
    run.type_in("z", "second", &["first"]);

    run.keys(TASK_KEYS);
    expect_selection(&run, Some(500));
    run.keys(&["-k", "Right"]);
    expect_selection(&run, Some(320));
    run.keys(&["-k", "Return"]);
    expect_selection(&run, None);
    expect_buttons(&run, 0, 2);
    run.type_in("y", "first", &["second"]);
    run.keys(TASK_KEYS);
    expect_selection(&run, Some(320));
    run.keys(&["-k", "Menu", "-k", "Down", "-k", "Return"]);
    expect_tasks(&run, Some(1), 2, &[0]);
    run.keys(TASK_KEYS);
    expect_selection(&run, Some(500));
    run.keys(&["-k", "Left", "-k", "Return"]);
    expect_buttons(&run, 0, 2);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

fn expect_task_menu(run: &Run, x: usize, open: bool) {
    expect_frame(
        run,
        if open {
            "task menu"
        } else {
            "task menu dismissed"
        },
        |pixels| {
            let gray = |x, y| {
                let offset: usize = (y * 1280 + x) * 3;
                pixels[offset..offset + 3]
                    .iter()
                    .all(|v| v.abs_diff(35) <= 2)
            };
            (gray(x + 41, 652_usize) && gray(x + 41, 620)) == open
        },
    );
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn panel_state_task_menu_tracks_one_window() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"
        sleep infinity | wtype - &
        stdbuf -oL wev >first &
        first=$!
        while ! grep -q activated first; do sleep .02; done
        stdbuf -oL wev >second &
        second=$!
        while ! test -e replace; do sleep .02; done
        kill "$second"
        wait "$second" || true
        while ! test -e reopen; do sleep .02; done
        stdbuf -oL wev >third &
        wait "$first"
    "#,
        ],
    );
    run.expect("events", "count=2 focus=2");
    let mut mouse = Mouse::new(&run.socket());
    expect_buttons(&run, 1, 2);
    press_at(&mut mouse, 500, 698, 0x111);
    expect_task_menu(&run, 500, true);
    run.keys(&["-k", "Escape"]);
    expect_task_menu(&run, 500, false);
    expect_buttons(&run, 1, 2);
    for (x, y) in [(800, 698), (100, 50)] {
        press_at(&mut mouse, 500, 698, 0x111);
        expect_task_menu(&run, 500, true);
        press_at(&mut mouse, x, y, 0x110);
        expect_task_menu(&run, 500, false);
        expect_buttons(&run, 1, 2);
    }
    press_at(&mut mouse, 500, 698, 0x111);
    expect_task_menu(&run, 500, true);
    // Enter alone must never run an implicit default action.
    run.keys(&["-k", "Return"]);
    expect_task_menu(&run, 500, true);
    let home = run.root().join("home");
    fs::write(home.join("replace"), "").unwrap();
    expect_buttons(&run, 0, 1);
    expect_task_menu(&run, 500, false);
    fs::write(home.join("reopen"), "").unwrap();
    expect_buttons(&run, 1, 2);
    assert!(!run.read("events").contains("panel action"));
    press_at(&mut mouse, 320, 698, 0x111);
    expect_task_menu(&run, 320, true);
    run.keys(&["-k", "Down"]);
    run.keys(&["-k", "Return"]);
    expect_buttons(&run, 0, 2);
    press_at(&mut mouse, 500, 698, 0x111);
    expect_task_menu(&run, 500, true);
    press_at(&mut mouse, 540, 551, 0x110);
    expect_tasks(&run, Some(0), 2, &[1]);
    press_at(&mut mouse, 500, 698, 0x111);
    expect_task_menu(&run, 500, true);
    press_at(&mut mouse, 540, 551, 0x110);
    expect_buttons(&run, 1, 2);
    press_at(&mut mouse, 500, 698, 0x111);
    expect_task_menu(&run, 500, true);
    press_at(&mut mouse, 540, 654, 0x110);
    expect_buttons(&run, 0, 1);
    assert!(
        fs::read_to_string(home.join("third"))
            .unwrap()
            .contains("xdg_toplevel] close")
    );
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK, grim, wlr-randr and wtype"]
fn gtk_duplicate_menu_rename_and_replacement_during_close() {
    for scale in [1_usize, 2] {
        let mut run = Run::start(
            &binaries()[0],
            &[
                "--",
                "sh",
                "-ec",
                r#"sleep infinity | wtype - & exec python3 -u -c "$1" 2 --duplicates"#,
                "duplicates",
                include_str!("fixtures/tasks.py"),
            ],
        );
        run.expect("events", "count=2 focus=2");
        let home = run.root().join("home");
        if scale == 2 {
            run.display_command(
                "wlr-randr",
                &["--output", "HEADLESS-1", "--scale", "2"],
                &[],
            );
        }
        #[derive(Debug)]
        enum Frame {
            NewPair,
            Pair,
            CloseHeld,
            Renamed,
            Survivor,
        }
        use Frame::*;

        let check = |frame| {
            expect_frame(&run, &format!("{frame:?} at {scale}x"), |pixels| {
                let rgb = |x: usize, above: usize| {
                    let pos = ((720 - above * scale) * 1280 + x * scale) * 3;
                    &pixels[pos..pos + 3]
                };
                // Scan above the digits, between the short titles. A
                // rename must remove both badges before we release Close.
                let badge =
                    |xs: std::ops::Range<usize>| xs.filter(|&x| rgb(x, 29) == [83; 3]).count() >= 8;
                let numbered = matches!(frame, NewPair | Pair | CloseHeld);
                let second = match frame {
                    Survivor => 26,
                    NewPair => 62,
                    _ => 43,
                };
                badge(320..470) == numbered
                    && badge(500..640) == numbered
                    && rgb(500, 33) == [second; 3]
                    && match frame {
                        CloseHeld | Renamed => rgb(320, 70) == HELD,
                        NewPair => rgb(320, 33) == [43; 3],
                        Pair | Survivor => rgb(320, 33) == [62; 3],
                    }
            });
        };
        let mut mouse = Mouse::new(&run.socket());
        check(NewPair);
        let x = 320 * scale as u32;
        let hold_close = |mouse: &mut Mouse| {
            let bar = 720 - 22 * scale as u32;
            // A painted pair can precede pointer entry on a new or rescaled
            // bar. Wait for the first button's hover border before pressing.
            mouse.move_to(x, bar);
            expect_frame(&run, "first duplicate task hovered", |pixels| {
                (5 * scale..9 * scale).any(|above| {
                    let pos = ((720 - above) * 1280 + x as usize) * 3;
                    pixels[pos..pos + 3] == [138, 146, 156]
                })
            });
            mouse.button(0x110, true);
            mouse.button(0x110, false);
            check(Pair);
            press_at(mouse, x, bar, 0x111);
            expect_frame(&run, "first task menu", |pixels| {
                let pos = ((720 - 74 * scale) * 1280 + 320 * scale) * 3;
                pixels[pos..pos + 3] == [35; 3]
            });
            mouse.move_to(x, 720 - 70 * scale as u32);
            mouse.button(0x110, true);
            check(CloseHeld);
        };
        hold_close(&mut mouse);
        fs::write(home.join("rename"), "").unwrap();
        check(Renamed);
        mouse.button(0x110, false);
        check(Survivor);
        assert!(run.read("client").contains("close request 1"));
        fs::write(home.join("reopen"), "").unwrap();
        check(NewPair);

        // Document two now occupies the first slot. Remove it while
        // Close is held, then reuse the title and slot before releasing.
        hold_close(&mut mouse);
        let actions = run.read("events").matches("panel action").count();
        fs::write(home.join("remove"), "").unwrap();
        check(Survivor);
        fs::write(home.join("reopen"), "").unwrap();
        check(NewPair);
        mouse.button(0x110, false);
        run.keys(&["-k", "z"]);
        run.expect("client", "typed in document 4");
        assert_eq!(run.read("client").matches("close request").count(), 1);
        assert_eq!(run.read("events").matches("panel action").count(), actions);
        kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
        run.finish(true);
    }
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn panel_state_recovers_current_windows_and_clicks_by_handle() {
    let mut run = two_clients(false);
    let mut mouse = Mouse::new(&run.socket());
    let mut click = |x| {
        mouse.move_to(x, 698);
        mouse.button(0x110, true);
        mouse.button(0x110, false);
    };
    let home = run.root().join("home");
    let expect = |name: &str, text: &str| {
        let end = Instant::now() + Duration::from_secs(8);
        while !fs::read_to_string(home.join(name)).unwrap().contains(text) {
            assert!(Instant::now() < end, "missing {text} in {name}");
            sleep(Duration::from_millis(20));
        }
    };
    expect_buttons(&run, 1, 2);
    click(320);
    run.expect_count("events", "panel action accepted=true", 1);
    run.expect("events", "count=2 focus=1");
    run.keys(&["-k", "a"]);
    expect("first", "utf8: 'a'");
    expect_buttons(&run, 0, 2);
    click(500);
    run.expect_count("events", "panel action accepted=true", 2);
    run.keys(&["-k", "z"]);
    expect("second", "utf8: 'z'");

    let resume = run.pause_launcher();
    run.stop_component("Panel");
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    expect("second", "xdg_toplevel] close");
    run.keys(&["-k", "q"]);
    expect("first", "utf8: 'q'");
    drop(resume);
    run.expect("events", "panel=44 restart=1");
    run.expect_replacement_snapshot(1, 1);
    expect_buttons(&run, 0, 1);
    click(320);
    run.expect_count("events", "panel action accepted=true", 3);
    expect_tasks(&run, None, 1, &[0]);
    click(320);
    expect_buttons(&run, 0, 1);
    run.keys(&["-k", "x"]);
    expect("first", "utf8: 'x'");
    assert!(
        !fs::read_to_string(home.join("first"))
            .unwrap()
            .contains("utf8: 'z'")
    );
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

fn tray_icon(run: &Run, color: [u8; 3]) -> u32 {
    let center = std::cell::Cell::new(0);
    expect_frame(run, "one status icon before the clock", |pixels| {
        let xs: Vec<_> = (960..1210)
            .filter(|x| {
                let i = (698 * 1280 + x) * 3;
                pixels[i..i + 3]
                    .iter()
                    .zip(color)
                    .all(|(a, b)| a.abs_diff(b) <= 2)
            })
            .collect();
        if !(14..=24).contains(&xs.len()) {
            return false;
        }
        center.set(xs[xs.len() / 2] as u32);
        true
    });
    center.get()
}

#[test]
#[ignore = "requires private River, Gio, wev, wtype and grim"]
fn gtk_tray_asks_a_slow_program_again() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"exec python3 -u -c "$1""#,
            "tray",
            include_str!("fixtures/tray.py"),
        ],
    );
    run.expect("events", "tray items=2 unavailable=1");
    // It answers from now on, but does not say so.
    fs::write(run.root().join("home/recover-quietly"), "").unwrap();
    run.expect("client", "item answers again");
    expect_frame(&run, "both status icons", |pixels| {
        let row = &pixels[(698 * 1280 + 960) * 3..(698 * 1280 + 1210) * 3];
        let green = row
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|p| **p == [20, 190, 90]);
        green.count() == 40
    });
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, Gio, wev, wtype and grim"]
fn gtk_tray_registration_timeout_owner_loss_and_panel_restart() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"sleep infinity | wtype - & exec python3 -u -c "$1""#,
            "tray",
            include_str!("fixtures/tray.py"),
        ],
    );
    run.expect("client", "tray fixture ready");
    let home = run.root().join("home");
    install_app(&run, "demo", "Evergreen fixture");
    fs::write(home.join("record"), "exec wev >/dev/null\n").unwrap();
    let mut mouse = Mouse::new(&run.socket());
    for attempt in 1..=2 {
        run.expect_count("client", "registered two", attempt);
        run.expect_count("client", "property stalled", attempt);
        // Launch by keyboard even though the property request never returns.
        run.keys(LAUNCHER_KEYS);
        expect_launcher(&run, true);
        run.expect_new_event(&format!("count={attempt} focus={attempt} "), |r| {
            r.keys(&["evergreen fixture", "-k", "Return"])
        });
        expect_launcher(&run, false);
        run.expect_count("events", "tray items=2 unavailable=1", attempt);
        if attempt == 1 {
            mouse.move_to(52, 698);
            expect_launcher_hover(&run);
            let x = tray_icon(&run, [20, 190, 90]);
            press_at(&mut mouse, x, 698, 0x110);
            run.expect("client", "activated");
            tray_icon(&run, [35, 125, 235]);
            run.stop_component("Panel");
            run.expect("events", "panel=44 restart=1");
        } else {
            // Like a quick launcher, the first press outside the menu
            // dismisses it without activating the item under the pointer.
            let x = tray_icon(&run, [35, 125, 235]);
            run.keys(LAUNCHER_KEYS);
            expect_launcher(&run, true);
            press_at(&mut mouse, x, 698, 0x110);
            expect_launcher(&run, false);
        }
    }
    fs::write(home.join("drop-service"), "").unwrap();
    run.expect("client", "service released");
    run.expect("events", "tray items=1 unavailable=1");
    expect_frame(&run, "healthy service removed", |pixels| {
        let row = &pixels[(698 * 1280 + 960) * 3..(698 * 1280 + 1210) * 3];
        !row.as_chunks::<3>().0.contains(&[35, 125, 235])
    });
    // Only this item remains. Its signal must replace the error indicator
    // with a real icon, without relying on the original unanswered request.
    fs::write(home.join("recover-item"), "").unwrap();
    run.expect("client", "item recovered");
    tray_icon(&run, [35, 125, 235]);
    fs::write(home.join("drop-owner"), "").unwrap();
    run.expect("client", "owner gone");
    run.expect("events", "tray items=0 unavailable=0");
    assert_eq!(run.read("client").matches("activated").count(), 1);
    expect_buttons(&run, 1, 2);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

const TRAY_KEYS: &[&str] = &["-M", "logo", "-k", "b", "-m", "logo"];

fn crowded_session(rtl: bool) -> Run {
    let mut command = Command::new(&binaries()[0]);
    command.env("EVERGREEN_TEST_RTL", if rtl { "1" } else { "0" });
    let mut run = Run::configured(
        command,
        &[
            "--",
            "sh",
            "-ec",
            r#"
        sleep infinity | wtype - &
        python3 -u -c "$1" --many &
        exec python3 -u -c "$2" 8 "$3"
        "#,
            "crowded",
            include_str!("fixtures/tray.py"),
            include_str!("fixtures/tasks.py"),
            if rtl { "--short" } else { "" },
        ],
        None,
    );
    run.expect("events", "count=8 focus=8");
    run.expect("events", "tray items=10 unavailable=1");
    run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "2"]);
    expect_compact_tray(&run);
    run.keys(TASK_KEYS);
    expect_task_list(&run, 4);
    run.keys(&["-k", "Home", "-k", "Return"]);
    run.expect("events", "count=8 focus=1");
    run
}

#[test]
#[ignore = "requires private River, GTK, Gio, wtype, wlr-randr and grim"]
fn gtk_mirrored_tasks_tray_and_desktop_follow_the_visible_controls() {
    let mut run = crowded_session(true);
    let mut mouse = Mouse::new(&run.socket());
    expect_compact_tray(&run);
    let (x, _) = find_status(&run, 0, 2, true);
    assert!(x < 320);
    open_tray_by_keyboard(&mut run, 8);
    expect_tray_focus(&run, x + 56, 2);
    run.keys(&["-k", "Up"]);
    let (first, _) = find_status(&run, 1, 2, false);
    let (second, _) = find_status(&run, 2, 2, false);
    assert!(second < first && first < 472);
    run.expect_new_event("count=8 focus=1", |run| {
        run.keys(&["-k", "Left", "-k", "Return"])
    });
    run.expect("client", "activated /Icon2");

    run.keys(TASK_KEYS);
    let (row_x, _) = expect_task_list(&run, 0);
    assert!(row_x < 640);
    run.keys(&["-k", "Left"]);
    expect_task_list(&run, 1);
    run.keys(&["-k", "Return"]);
    run.expect("events", "count=8 focus=2");
    run.keys(&["-k", "z"]);
    run.expect("client", "typed in document 2");

    // The second document has a short Arabic title. A double right
    // alignment used to push the entire word out of the button.
    expect_frame(
        &run,
        "short title at the active button's right edge",
        |pixels| {
            let line = |y: usize| pixels[y * 3840..(y + 1) * 3840].as_chunks::<3>().0;
            let Some(x) = line(654)
                .windows(180)
                .rposition(|w| w.iter().all(|p| *p == [62; 3]))
            else {
                return false;
            };
            let ink = |x: usize| (660..692).any(|y| line(y)[x][0] > 160);
            (x + 95..x + 170).filter(|&i| ink(i)).count() >= 14 && !(x..x + 75).any(ink)
        },
    );

    // The first button starts just after the compact launcher and shortcuts.
    press_at(&mut mouse, 840, 676, 0x111);
    expect_frame(&run, "task commands aligned above first button", |pixels| {
        let at = (590 * 1280 + 900) * 3;
        pixels[at..at + 3] == [35; 3]
    });
    run.expect_new_event("count=8 focus=2", |run| run.keys(&["-k", "Escape"]));
    mouse.move_to(0, 719);
    expect_frame(&run, "left desktop corner hover", |pixels| {
        let at = 719 * 1280 * 3;
        pixels[at..at + 3] == POINTED
    });
    run.expect_new_event("count=8 focus=0", |_| press_at(&mut mouse, 0, 719, 0x110));
    run.expect_new_event("count=8 focus=2", |run| run.keys(SHOW_DESKTOP));
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    run.expect_count("events", "tray items=10 unavailable=1", 2);
    expect_compact_tray(&run);
    assert_eq!(find_status(&run, 0, 2, true).0, x);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, GTK, Gio, wtype, wlr-randr and grim"]
fn gtk_task_overflow_with_tray_and_mixed_titles() {
    let mut run = crowded_session(false);
    let y = 676;
    // Locate the count by its fill and label between the active task and
    // the chevron. Wait out the intermediate five-icon frame on rescale.
    let more = std::cell::Cell::new(0);
    let first_hidden = std::cell::Cell::new(0);
    expect_frame(&run, "compact bar with labeled overflow button", |pixels| {
        let line = |y: usize| pixels[y * 3840..(y + 1) * 3840].as_chunks::<3>().0;
        let bar = line(654);
        let icons = line(676);
        if !icons.contains(&[32, 155, 213]) || icons.contains(&[80, 155, 213]) {
            return false;
        }
        let Some(x) = bar
            .windows(86)
            .rposition(|w| w.iter().all(|&rgb| rgb == [50; 3]))
        else {
            return false;
        };
        more.set((x + 34) as u32);
        first_hidden.set(
            1 + usize::from(
                bar[..x]
                    .windows(200)
                    .any(|w| w.iter().all(|&rgb| rgb == [43; 3])),
            ),
        );
        x > 400
            && icons[x + 86..].contains(&[32, 155, 213])
            && (665..687).any(|y| line(y)[x..x + 82].iter().filter(|rgb| rgb[0] > 190).count() > 5)
    });
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(more.get(), y);
    expect_frame(&run, "overflow hover", |pixels| {
        let at = (654 * 1280 + more.get() as usize) * 3;
        pixels[at..at + 3] == [72; 3]
    });
    press_at(&mut mouse, more.get(), y, 0x110);
    let (row_x, row_y) = expect_task_list(&run, first_hidden.get());
    // The same coordinates refer to a different document on the last page.
    mouse.move_to(row_x, row_y);
    mouse.button(0x110, true);
    expect_frame(&run, "held overflow row", |pixels| {
        let start = ((row_y - 20) * 1280 + row_x) as usize * 3;
        pixels[start..start + 3] == HELD
    });
    run.keys(&["-k", "End"]);
    let (x, y) = expect_task_list(&run, 4);
    mouse.button(0x110, false);
    run.keys(&["-k", "Home"]);
    expect_task_list(&run, 0);
    run.keys(&["-k", "End"]);
    expect_task_list(&run, 4);
    // Select the row above the highlighted last one by pointer.
    press_at(&mut mouse, x, y - 64, 0x110);
    run.expect("events", "count=8 focus=7");
    run.keys(&["-k", "z"]);
    run.expect("client", "typed in document 7");
    // Keep the same device through selection and confirmation. Complete
    // the Page Up release before checking the highlighted row.
    let mut keys = evergreen_test_support::keyboard::Keys::new(&run.socket());
    keys.chord(64, 20); // Super+T
    expect_task_list(&run, 3);
    keys.chord(0, 104); // Page Up
    expect_task_list(&run, 1);
    keys.chord(0, 28); // Enter
    run.expect("events", "count=8 focus=2");
    run.keys(&["-k", "z"]);
    run.expect("client", "typed in document 2");
    drop(keys);
    let (x, y) = find_status(&run, 0, 2, true);
    press_at(&mut mouse, x, y, 0x110);
    run.expect("client", "activated /Icon0");
    assert_eq!(run.read("events").matches("panel action").count(), 3);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

fn many_items(scale: usize) -> Run {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"
        sleep infinity | wtype - &
        stdbuf -oL wev >first &
        exec python3 -u -c "$1" --many
        "#,
            "tray",
            include_str!("fixtures/tray.py"),
        ],
    );
    run.expect("client", "registered many");
    run.expect("client", "property stalled");
    run.expect("events", "count=1 focus=1");
    run.expect("events", "tray items=10 unavailable=1");
    if scale == 2 {
        run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "2"]);
    }
    run
}

fn expect_compact_tray(run: &Run) {
    // At 2x the first scaled frame may still use the five-slot layout.
    // Wait for exactly the first non-passive item before measuring.
    expect_frame(run, "one inline tray icon", |pixels| {
        let row = &pixels[676 * 1280 * 3..677 * 1280 * 3].as_chunks::<3>().0;
        row.contains(&[32, 155, 213]) && !row.contains(&[80, 155, 213])
    });
}

fn find_status(run: &Run, index: u8, scale: usize, in_bar: bool) -> (u32, u32) {
    let center = std::cell::Cell::new((0, 0));
    let color = [32 + 24 * index, 155, 213];
    expect_frame(
        run,
        &format!("status icon {index} on bar={in_bar} at scale {scale}"),
        |pixels| {
            let ys = if in_bar {
                720 - 22 * scale..721 - 22 * scale
            } else {
                64..720 - 48 * scale
            };
            for y in ys.step_by(3) {
                let row = &pixels[y * 1280 * 3..(y + 1) * 1280 * 3];
                if let Some(x) = row
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .rposition(|pixel| *pixel == color)
                {
                    center.set((
                        (x - 9 * scale) as u32,
                        if in_bar {
                            y as u32
                        } else {
                            (y + 7 * scale) as u32
                        },
                    ));
                    return true;
                }
            }
            false
        },
    );
    center.get()
}

fn open_tray_by_keyboard(run: &mut Run, tasks: usize) {
    // The bar can highlight its chevron before the new keyboard layer
    // receives focus. Wait for River's handoff before sending another key.
    run.expect_new_event(&format!("count={tasks} focus=0 "), |r| r.keys(TRAY_KEYS));
}

fn expect_tray_focus(run: &Run, x: u32, scale: usize) {
    expect_frame(run, &format!("keyboard focus on tray at x={x}"), |pixels| {
        (720 - 39 * scale..720 - 35 * scale).any(|y| {
            let at = (y * 1280 + x as usize) * 3;
            pixels[at..at + 3] == [136, 202, 255]
        })
    });
}

#[test]
#[ignore = "requires private River, Gio, wev, wtype and grim"]
fn gtk_tray_keyboard_attention_and_lost_selection() {
    let mut run = many_items(1);
    // Registration can finish before the five-slot bar has painted. A
    // position measured while icons are arriving can move by a whole slot.
    expect_frame(&run, "five inline tray icons", |pixels| {
        let row = &pixels[698 * 1280 * 3..699 * 1280 * 3].as_chunks::<3>().0;
        [0, 2, 3, 4, 5]
            .iter()
            .all(|index| row.contains(&[32 + 24 * index, 155, 213]))
    });
    let home = run.root().join("home");
    let (x, _) = find_status(&run, 0, 1, true);
    open_tray_by_keyboard(&mut run, 1);
    expect_tray_focus(&run, x - 28, 1);
    run.keys(&["-k", "Right"]);
    expect_tray_focus(&run, x, 1);
    run.keys(&["-k", "Return"]);
    run.expect("client", "activated /Icon0");
    expect_buttons(&run, 0, 1);

    open_tray_by_keyboard(&mut run, 1);
    expect_tray_focus(&run, x - 28, 1);
    run.keys(&["-k", "Return"]);
    find_status(&run, 1, 1, false);
    run.keys(&["-k", "Right"]);
    // The selected /Icon6 stays selected even when /Icon1 becomes active.
    fs::write(home.join("NeedsAttention"), "").unwrap();
    let (attention, _) = find_status(&run, 1, 1, true);
    expect_frame(&run, "attention border", |pixels| {
        (681..685).any(|y| {
            let at = (y * 1280 + attention as usize) * 3;
            pixels[at..at + 3] == [255, 196, 122]
        })
    });
    run.keys(&["-k", "Return"]);
    run.expect("client", "activated /Icon6");
    expect_buttons(&run, 0, 1);

    open_tray_by_keyboard(&mut run, 1);
    expect_tray_focus(&run, x - 28, 1);
    run.keys(&["-k", "Return"]);
    find_status(&run, 7, 1, false);
    run.keys(&["-k", "End"]);
    fs::write(home.join("drop-service"), "").unwrap();
    run.expect("client", "service released");
    run.expect("events", "tray items=9 unavailable=1");
    expect_buttons(&run, 0, 1);
    run.keys(&["-k", "Return", "-k", "z"]);
    run.expect_key("z", "first", &[]);
    assert_eq!(run.read("client").matches("activated /").count(), 2);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, Gio, wev, wtype, wlr-randr and grim"]
fn gtk_tray_narrow_pointer_escape_and_restart() {
    let mut run = many_items(2);
    expect_compact_tray(&run);
    let (x, y) = find_status(&run, 0, 2, true);
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(x - 56, y);
    expect_frame(&run, "hidden icons hover", |pixels| {
        let at = ((720 - 34 * 2) * 1280 + (x - 56) as usize) * 3;
        pixels[at..at + 3] == [57; 3]
    });
    press_at(&mut mouse, x - 56, y, 0x110);
    let (left, top) = find_status(&run, 1, 2, false);
    press_at(&mut mouse, left, top, 0x110);
    run.expect("client", "activated /Icon1");
    open_tray_by_keyboard(&mut run, 1);
    expect_tray_focus(&run, x - 56, 2);
    run.keys(&["-k", "Up"]);
    find_status(&run, 7, 2, false);
    run.keys(&["-k", "Escape"]);
    expect_tray_focus(&run, x - 56, 2);
    run.expect_new_event("count=1 focus=1", |run| run.keys(&["-k", "Escape"]));
    run.type_in("w", "first", &[]);
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    run.expect_count("client", "registered many", 2);
    run.expect_count("events", "tray items=10 unavailable=1", 2);
    open_tray_by_keyboard(&mut run, 1);
    expect_tray_focus(&run, x - 56, 2);
    run.keys(&["-k", "Return"]);
    find_status(&run, 1, 2, false);
    run.keys(&["-k", "Down", "-k", "Return"]);
    run.expect("client", "activated /Icon6");
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

const SHOW_DESKTOP: &[&str] = &["-M", "logo", "-k", "d", "-m", "logo"];

#[test]
#[ignore = "requires private River, wev, grim, wlr-randr and wtype"]
fn show_desktop_at_the_narrow_corner_respects_keyboard_selection() {
    let run = two_clients(false);
    run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "2"]);
    let edge = |color: [u8; 3]| {
        expect_frame(&run, "Show Desktop edge at 640 logical pixels", |pixels| {
            // The left border is one logical pixel wide and spans the bar.
            [634, 718].into_iter().all(|y| {
                let at = (1280 * y + 1256) * 3;
                pixels[at..at + 3] == color
            })
        });
    };
    let inactive = [88; 3];
    edge(inactive);
    run.keys(TASK_KEYS);
    expect_keyboard_popup(&run, 2., false);
    run.keys(SHOW_DESKTOP);
    run.keys(&["-k", "Escape"]);
    edge(inactive);
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(1279, 719);
    expect_frame(&run, "corner hover", |pixels| {
        let at = (1280 * 719 + 1279) * 3;
        pixels[at..at + 3] == POINTED
    });
    press_at(&mut mouse, 1279, 719, 0x110);
    edge([136, 202, 255]);
    run.keys(SHOW_DESKTOP);
    edge(inactive);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.display_command("wlr-randr", &["--output", "HEADLESS-1"], &["--scale", "1"]);
    expect_buttons(&run, 0, 1);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn launcher_desktop_actions_restore_the_previous_task() {
    let mut run = two_clients(false);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["exit panel", "-k", "Return"]);
    expect_launcher(&run, true);
    run.keys(&["-k", "Escape", "show desktop", "-k", "Return"]);
    expect_launcher(&run, false);
    expect_tasks(&run, None, 2, &[0, 1]);
    run.keys(LAUNCHER_KEYS);
    expect_launcher(&run, true);
    run.keys(&["restore windows", "-k", "Return"]);
    expect_launcher(&run, false);
    expect_tasks(&run, Some(1), 2, &[]);
    run.type_in("z", "second", &["first"]);
    assert_eq!(run.read("events").matches("started Panel ").count(), 1);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn show_desktop_restores_focus_and_respects_manual_minimize() {
    let run = two_clients(false);
    let mut mouse = Mouse::new(&run.socket());
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, None, 2, &[0, 1]);
    run.keys(SHOW_DESKTOP);
    expect_buttons(&run, 1, 2);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, None, 2, &[0, 1]);
    // Manually restore, then minimize the second window. The next
    // global restore must leave that explicit choice alone.
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    press_at(&mut mouse, 500, 698, 0x110);
    expect_tasks(&run, Some(1), 2, &[0]);
    press_at(&mut mouse, 500, 698, 0x110);
    expect_tasks(&run, None, 2, &[0, 1]);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, Some(0), 2, &[1]);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn show_desktop_keeps_minimized_tasks_and_survives_restarts() {
    let mut run = two_clients(true);
    let mut mouse = Mouse::new(&run.socket());
    expect_buttons(&run, 1, 2);
    // A fresh virtual pointer can arrive after the panel rendered the tasks.
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    press_at(&mut mouse, 500, 698, 0x110);
    expect_tasks(&run, Some(0), 2, &[1]);
    run.keys(SHOW_DESKTOP);
    expect_tasks(&run, None, 2, &[0, 1]);
    run.expect("events", "checkpoint count=2 focused=false");
    run.keys(&["-k", "z", "-M", "alt", "-k", "F4", "-m", "alt"]);
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    expect_tasks(&run, None, 2, &[0, 1]);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=2 live=2 focus=false");
    run.expect_count("events", "panel=44 restart=1", 2);
    expect_tasks(&run, None, 2, &[0, 1]);
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    press_at(&mut mouse, 1279, 698, 0x110);
    expect_tasks(&run, Some(0), 2, &[1]);
    run.type_in("k", "first", &["second"]);
    for name in ["first", "second"] {
        let client = fs::read_to_string(run.root().join("home").join(name)).unwrap();
        assert!(!client.contains("utf8: 'z'"));
    }
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn show_desktop_preserves_new_work_when_a_hidden_window_closes() {
    let mut run = application_session();
    install_app(&run, "quick", "New window");
    let home = run.root().join("home");
    fs::write(
        home.join("record"),
        r#"set -eu
if [ ! -e first ]; then
    exec stdbuf -oL wev >first
elif [ ! -e second ]; then
    stdbuf -oL wev >second &
    pid=$!
    while [ ! -e close-second ]; do sleep .02; done
    kill "$pid"
    wait "$pid" || :
else
    exec stdbuf -oL wev >third
fi
"#,
    )
    .unwrap();
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(86, 698);
    expect_quick(&run, 86, 1, 57);
    run.keys(QUICK_ONE);
    expect_buttons(&run, 0, 1);
    run.keys(QUICK_ONE);
    expect_buttons(&run, 1, 2);
    press_at(&mut mouse, 1279, 698, 0x110);
    expect_tasks(&run, None, 2, &[0, 1]);
    run.keys(QUICK_ONE);
    run.expect("events", "count=3 focus=3");
    fs::write(home.join("close-second"), "").unwrap();
    expect_tasks(&run, Some(1), 2, &[0]);
    run.keys(SHOW_DESKTOP);
    expect_buttons(&run, 1, 2);
    run.type_in("y", "third", &["first"]);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    expect_buttons(&run, 0, 1);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

fn placement_session() -> Run {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--recover-manager",
            "--",
            "sh",
            "-ec",
            "sleep infinity | wtype - & exec stdbuf -oL wev",
        ],
    );
    run.expect("client", "activated");
    run.expect("events", "checkpoint count=1 focused=true maximized=0");
    run
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn snap_survives_minimize_manager_replacement_and_rescaling() {
    let mut run = placement_session();
    let mut mouse = Mouse::new(&run.socket());
    run.keys(&["-M", "logo", "-k", "Left", "-m", "logo"]);
    run.expect("events", "maximized=0 left=1 right=0");
    run.expect("client", "width: 640; height: 676");
    run.keys(&["-M", "logo", "-k", "Right", "-m", "logo"]);
    run.expect("events", "maximized=0 left=0 right=1");
    expect_buttons(&run, 0, 1);
    press_at(&mut mouse, 320, 698, 0x110);
    run.expect(
        "events",
        "checkpoint count=1 focused=false maximized=0 left=0 right=1",
    );
    // Leave the old button so returning to it generates a real enter.
    mouse.move_to(640, 360);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=1 live=1 focus=false");
    run.expect_count("events", "ready 1280x720 work=1280x676 panel=44", 2);
    expect_tasks(&run, None, 1, &[0]);
    // The replacement panel can show its first frame before it has
    // received the pointer. Verify the new button sees the hover.
    mouse.move_to(320, 698);
    expect_frame(&run, "restored task hover", |pixels| {
        (681..685).any(|y| {
            let at = (y * 1280 + 320) * 3;
            pixels[at..at + 3] == [138, 146, 156]
        })
    });
    mouse.button(0x110, true);
    mouse.button(0x110, false);
    expect_buttons(&run, 0, 1);
    // Position matters even though both halves have the same size.
    let enter = "wl_pointer] enter:";
    let count = run.read("client").matches(enter).count();
    mouse.move_to(1160, 140);
    run.expect_count("client", enter, count + 1);
    run.display_command(
        "wlr-randr",
        &[],
        &["--output", "HEADLESS-1", "--scale", "1.25"],
    );
    run.expect("client", "width: 512; height: 532");
    let normal = "width: 640; height: 480";
    let count = run.read("client").matches(normal).count();
    run.keys(&["-M", "logo", "-k", "Down", "-m", "logo"]);
    run.expect_count("client", normal, count + 1);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn maximize_follows_work_area_and_survives_manager_replacement() {
    let mut run = placement_session();
    // Give the replacement panel a pointer from startup. Hotplugging one
    // just before the click races its wl_seat.get_pointer request.
    let mut mouse = Mouse::new(&run.socket());
    let up = &["-M", "logo", "-k", "Up", "-m", "logo"];
    let down = &["-M", "logo", "-k", "Down", "-m", "logo"];
    run.keys(up);
    run.expect("client", "maximized");
    run.expect("client", "width: 1280; height: 676");
    run.expect("events", "checkpoint count=1 focused=true maximized=1");
    run.display_command(
        "wlr-randr",
        &[],
        &["--output", "HEADLESS-1", "--scale", "1.25"],
    );
    run.expect("client", "width: 1024; height: 532");
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=1 live=1 focus=true");
    run.expect("events", "ready 1024x576 work=1024x532 panel=44");
    let normal = "width: 640; height: 480";
    let count = run.read("client").matches(normal).count();
    run.keys(down);
    run.expect_count("client", normal, count + 1);
    run.expect_new_event("count=1 focus=0 ", |r| r.keys(down));
    run.display_command(
        "wlr-randr",
        &[],
        &["--output", "HEADLESS-1", "--scale", "1"],
    );
    expect_tasks(&run, None, 1, &[0]);
    press_at(&mut mouse, 320, 698, 0x110);
    expect_buttons(&run, 0, 1);
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn panel_state_minimize_and_restore_across_restarts() {
    let mut run = two_clients(true);
    let mut mouse = Mouse::new(&run.socket());
    let mut click = |x| {
        mouse.move_to(x, 698);
        mouse.button(0x110, true);
        mouse.button(0x110, false);
    };
    expect_buttons(&run, 1, 2);
    click(500);
    expect_tasks(&run, Some(0), 2, &[1]);
    run.keys(&["-k", "a"]);
    click(320);
    expect_tasks(&run, None, 2, &[0, 1]);
    run.expect("events", "checkpoint count=2 focused=false");
    run.keys(&["-k", "b", "-M", "alt", "-k", "F4", "-m", "alt"]);

    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    expect_tasks(&run, None, 2, &[0, 1]);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=2 live=2 focus=false");
    run.expect_count("events", "panel=44 restart=1", 2);
    expect_tasks(&run, None, 2, &[0, 1]);
    // With no visible focus, start at the first task and allow cancellation.
    run.keys(TASK_KEYS);
    expect_selection(&run, Some(320));
    run.keys(&["-k", "Escape"]);
    expect_selection(&run, None);
    expect_tasks(&run, None, 2, &[0, 1]);
    click(500);
    expect_tasks(&run, Some(1), 2, &[0]);
    run.keys(&["-k", "c"]);
    click(320);
    expect_buttons(&run, 0, 2);
    run.keys(&["-k", "d"]);
    let home = run.root().join("home");
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let first = fs::read_to_string(home.join("first")).unwrap();
        let second = fs::read_to_string(home.join("second")).unwrap();
        for log in [&first, &second] {
            assert!(!log.contains("utf8: 'b'") && !log.contains("xdg_toplevel] close"));
        }
        if first.contains("utf8: 'a'")
            && first.contains("utf8: 'd'")
            && second.contains("utf8: 'c'")
        {
            break;
        }
        assert!(
            Instant::now() < end,
            "wrong focus after minimize or restore"
        );
        sleep(Duration::from_millis(20));
    }
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn panel_state_task_order_survives_panel_and_manager_replacement() {
    let mut run = two_clients(true);
    let mut mouse = Mouse::new(&run.socket());
    mouse.move_to(52, 698);
    expect_launcher_hover(&run);
    let hold_left = |run: &Run, mouse: &mut Mouse| {
        mouse.move_to(500, 698);
        mouse.button(0x110, true);
        mouse.move_to(320, 698);
        expect_frame(run, "left insertion mark and held second task", |pixels| {
            let row = pixels[687 * 3840..688 * 3840].as_chunks::<3>().0;
            row[500] == HELD
                && row[166..320]
                    .windows(3)
                    .any(|w| w.iter().all(|px| *px == [136, 202, 255]))
        });
    };
    hold_left(&run, &mut mouse);
    mouse.button(0x110, false);
    expect_buttons(&run, 0, 2);
    run.type_in("j", "second", &["first"]);
    // Minimize the current task, move it back by keyboard while it is
    // hidden, then drag it left again. Neither move may restore it.
    press_at(&mut mouse, 320, 698, 0x110);
    expect_tasks(&run, Some(1), 2, &[0]);
    run.keys(TASK_KEYS);
    expect_selection(&run, Some(500));
    run.keys(&["-k", "Home", "-k", "Menu"]);
    expect_keyboard_popup(&run, 1., true);
    run.keys(&["-k", "Up", "-k", "Up", "-k", "Return"]);
    expect_tasks(&run, Some(0), 2, &[1]);
    run.type_in("k", "first", &["second"]);
    hold_left(&run, &mut mouse);
    mouse.button(0x110, false);
    expect_tasks(&run, Some(1), 2, &[0]);
    run.stop_component("Panel");
    run.expect("events", "panel=44 restart=1");
    expect_tasks(&run, Some(1), 2, &[0]);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=2 live=2 focus=true");
    run.expect_count("events", "panel=44 restart=1", 2);
    expect_tasks(&run, Some(1), 2, &[0]);
    run.type_in("l", "first", &["second"]);
    press_at(&mut mouse, 320, 698, 0x110);
    expect_buttons(&run, 0, 2);
    run.type_in("m", "second", &["first"]);
    // The destination closes while the button is still held. The source
    // inherits its slot but must never receive the release as a click.
    hold_left(&run, &mut mouse);
    let actions = run.read("events").matches("panel action").count();
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    expect_buttons(&run, 0, 1);
    mouse.button(0x110, false);
    run.type_in("n", "first", &["second"]);
    assert_eq!(run.read("events").matches("panel action").count(), actions);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn manager_recovery_keeps_clients_and_focus_and_stops_after_one_attempt() {
    let mut run = two_clients(true);
    let client = run.pid("Client");
    let server = run.pid("River");
    let bus = run.pid("Bus");
    let manager = run.pid("Manager");
    let panel = run.pid("Panel");
    let mut mouse = Mouse::new(&run.socket());
    let mut click_task = |x| {
        mouse.move_to(x, 698);
        mouse.button(0x110, true);
        mouse.button(0x110, false);
    };
    expect_buttons(&run, 1, 2);
    run.expect("events", "checkpoint count=2 focused=true");
    click_task(320);
    expect_buttons(&run, 0, 2);
    run.expect_count("events", "checkpoint count=2 focused=true", 2);
    run.keys(EXIT_KEYS);
    run.expect("events", "Press Ctrl+Super+Escape again");

    // Even a stopped panel must not hold the replacement manager up.
    run.signal_component("Panel", Signal::STOP);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=2 live=2 focus=true");
    run.expect_count("events", "panel=44 restart=0", 2);
    run.expect_replacement_snapshot(2, 1);
    assert_ne!(manager, run.pid("Manager"));
    assert_ne!(panel, run.pid("Panel"));
    for (role, original) in [("Client", client), ("River", server), ("Bus", bus)] {
        assert_eq!(original, run.pid(role));
        assert_eq!(
            run.read("events")
                .matches(&format!("started {role} "))
                .count(),
            1
        );
    }

    // An armed exit is not part of a saved layout.
    run.keys(EXIT_KEYS);
    run.expect_count("events", "Press Ctrl+Super+Escape again", 2);
    expect_buttons(&run, 0, 2);
    run.keys(&["-k", "x"]);
    click_task(500);
    run.expect_count("events", "panel action accepted=true", 2);
    expect_buttons(&run, 1, 2);
    run.keys(&["-k", "y"]);
    let home = run.root().join("home");
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let first = fs::read_to_string(home.join("first")).unwrap();
        let second = fs::read_to_string(home.join("second")).unwrap();
        if first.contains("utf8: 'x'") && second.contains("utf8: 'y'") {
            assert!(!first.contains("utf8: 'y'") && !second.contains("utf8: 'x'"));
            break;
        }
        assert!(Instant::now() < until, "lost input after replacing manager");
        sleep(Duration::from_millis(20));
    }
    run.stop_component("Manager");
    let log = run.finish(false);
    assert_eq!(log.matches("started Manager ").count(), 2, "{log}");
    assert_eq!(log.matches("started Panel ").count(), 2, "{log}");
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn manager_recovery_accepts_an_empty_desktop_once() {
    let mut run = Run::start(&binaries()[0], &["--recover-manager", "--", "sleep", "60"]);
    run.expect("events", "started Client");
    run.expect("events", "checkpoint count=0 focused=false");
    let river = run.pid("River");
    let client = run.pid("Client");
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=0 live=0 focus=false");
    run.expect_count("events", "panel=44 restart=0", 2);
    assert_eq!(run.pid("River"), river);
    assert_eq!(run.pid("Client"), client);
    run.stop_component("Manager");
    assert_eq!(run.finish(false).matches("started Manager ").count(), 2);
}

#[test]
#[ignore = "requires private River, D-Bus and wev"]
fn manager_recovery_does_not_replace_a_crashed_compositor() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let path = dir.path().join("notify");
    let socket = UnixDatagram::bind(&path).unwrap();
    let mut run = Run::with_notify(
        &binaries()[0],
        &["--recover-manager", "--", "stdbuf", "-oL", "wev"],
        Some(path.as_os_str()),
    );
    run.expect("events", "checkpoint count=1 focused=true");
    run.stop_component("River");
    let log = run.finish(false);
    assert!(log.contains("River exited"), "{log}");
    assert!(!log.contains("manager lost"), "{log}");
    assert_eq!(log.matches("started Manager ").count(), 1, "{log}");
    socket.set_nonblocking(true).unwrap();
    let mut packet = [0; 256];
    let mut messages = String::new();
    while let Ok(n) = socket.recv(&mut packet) {
        messages.push_str(std::str::from_utf8(&packet[..n]).unwrap());
    }
    assert!(
        messages.contains("READY=1") && messages.contains("STOPPING=1"),
        "{messages}"
    );
    assert!(!messages.contains("Replacing"), "{messages}");
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn recovery_requires_a_responsive_compositor_before_replacement() {
    for role in ["Manager", "Panel"] {
        let mut run = Run::start(&binaries()[0], &["--recover-manager"]);
        run.expect("events", "panel=44 restart=0");
        // Model the gap between losing the display and reaping River.
        // Existing connections remain alive. Even a successful connect to
        // the private socket cannot prove that River can process a request.
        let path = run.socket();
        fs::remove_file(&path).unwrap();
        let _silent = UnixListener::bind(&path).unwrap();
        run.stop_component(role);
        let log = run.finish(false);
        assert!(log.contains("River did not respond"), "{log}");
        for message in ["manager lost", "restarting"] {
            assert!(!log.contains(message), "{log}");
        }
        for child in ["Manager", "Panel"] {
            assert_eq!(
                log.matches(&format!("started {child} ")).count(),
                1,
                "{log}"
            );
        }
    }
}

#[test]
#[ignore = "requires private River, GTK 4, PyGObject and wtype"]
fn gtk_manager_recovery_returns_from_save_prompt_to_document() {
    let mut run = Run::start(
        &binaries()[0],
        &[
            "--recover-manager",
            "--",
            "sh",
            "-ec",
            r#"sleep infinity | wtype - & exec python3 -u -c "$1""#,
            "gtk",
            include_str!("fixtures/document.py"),
        ],
    );
    run.expect("client", "owner focused 0");
    run.keys(&["-M", "alt", "-k", "F4", "-m", "alt"]);
    run.expect("client", "dialog focused 1");
    run.expect("events", "checkpoint count=2 focused=true");
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=2 live=2 focus=true");
    run.expect_replacement_snapshot(2, 2);
    run.keys(&["-k", "Escape"]);
    run.expect("client", "cancelled 1");
    run.keys(&["-k", "z"]);
    run.expect("client", "owner received key 1");
    assert_eq!(run.read("client").matches("close request").count(), 1);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}

// Exercise both address forms without a systemd dependency in the direct
// session suite. The optional unit itself is covered by check-systemd.
#[test]
#[ignore = "requires private River, D-Bus and wlr-randr"]
fn service_notifications_are_private_and_only_announce_startup_once() {
    use std::os::{linux::net::SocketAddrExt, unix::net::SocketAddr};
    let name = format!("evergreen-private-test-{}", std::process::id());
    let socket = UnixDatagram::bind_addr(&SocketAddr::from_abstract_name(&name).unwrap()).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(12)))
        .unwrap();
    let receive = || {
        let mut packet = [0; 256];
        let n = socket.recv(&mut packet).unwrap();
        String::from_utf8(packet[..n].to_owned()).unwrap()
    };
    let mut run = Run::with_notify(
        &binaries()[0],
        &[
            "--",
            "sh",
            "-ec",
            r#"test -z "${NOTIFY_SOCKET+x}"; echo private; exec sleep 60"#,
        ],
        Some(OsStr::new(&format!("@{name}"))),
    );
    let ready = "STATUS=ready 1280x720 work=1280x676 panel=44 restart=";
    assert_eq!(receive(), format!("READY=1\n{ready}0"));
    run.expect("client", "private");
    run.display_command(
        "wlr-randr",
        &["--output", "HEADLESS-1"],
        &["--scale", "1.25"],
    );
    let scaled = "STATUS=ready 1024x576 work=1024x532 panel=44 restart=";
    assert_eq!(receive(), format!("{scaled}0"));
    run.stop_component("Panel");
    assert_eq!(receive(), "STATUS=Replacing panel");
    assert_eq!(receive(), format!("{scaled}1"));
    kill_process(Pid::from_child(&run.child), Signal::TERM).unwrap();
    assert!(receive().starts_with("STOPPING=1\n"));
    run.finish(true);
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn service_notifications_do_not_announce_a_failed_client_start() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let path = dir.path().join("notify");
    let socket = UnixDatagram::bind(&path).unwrap();
    let log = Run::with_notify(
        &binaries()[0],
        &["--", "/no/such/client"],
        Some(path.as_os_str()),
    )
    .finish(false);
    assert!(log.contains("cannot start Client"), "{log}");
    socket.set_nonblocking(true).unwrap();
    assert_eq!(
        socket.recv(&mut [0; 256]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
#[ignore = "requires private River and D-Bus"]
fn service_notifications_unwind_the_session_if_the_listener_disappears() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let path = dir.path().join("notify");
    drop(UnixDatagram::bind(&path).unwrap());
    let log = Run::with_notify(
        &binaries()[0],
        &["--", "sleep", "60"],
        Some(path.as_os_str()),
    )
    .finish(false);
    assert!(log.contains("started Client "), "{log}");
    assert!(log.contains("cannot send readiness"), "{log}");
    assert!(!log.contains("ready 1280x720"), "{log}");
}

#[test]
#[ignore = "requires private River, wev, grim and wtype"]
fn manager_replacement_during_start_returns_to_the_previous_window() {
    let mut run = two_clients(true);
    run.keys(LAUNCHER_KEYS);
    run.expect("events", "count=2 focus=0");
    expect_launcher(&run, true);
    run.stop_component("Manager");
    run.expect("events", "manager recovery matched=2 live=2 focus=true");
    run.expect_count("events", "panel=44 restart=0", 2);
    expect_launcher(&run, false);
    run.type_in("z", "second", &["first"]);
    kill_process(Pid::from_child(&run.child), Signal::INT).unwrap();
    run.finish(true);
}
