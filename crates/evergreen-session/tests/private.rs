// SPDX-License-Identifier: GPL-3.0-or-later
//! Run only trusted programs inside the private launcher. Never use an
//! inherited display or signal a process outside the test's own child tree.
use rustix::process::{Pid, Signal, kill_process};
use std::{
    fs::{self, File},
    os::unix::fs::{FileTypeExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::OnceLock,
    thread::sleep,
    time::{Duration, Instant},
};

fn binaries() -> &'static [PathBuf; 3] {
    static BINS: OnceLock<[PathBuf; 3]> = OnceLock::new();
    BINS.get_or_init(|| {
        evergreen_test_support::build(["evergreen-session", "evergreen-wm", "evergreen-panel"])
    })
}

struct Run {
    dir: tempfile::TempDir,
    child: Child,
}

impl Run {
    fn start(exe: &Path, args: &[&str]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let child = Command::new(exe)
            .arg("--private")
            .args(args)
            .env("DISPLAY", ":invalid")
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

    fn expect(&mut self, name: &str, text: &str) {
        let until = Instant::now() + Duration::from_secs(15);
        while !self.read(name).contains(text) {
            assert!(
                self.child.try_wait().unwrap().is_none() && Instant::now() < until,
                "missing {text}: {}",
                self.read("events")
            );
            sleep(Duration::from_millis(20));
        }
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
        let pid = self.pid(role);
        let parent = self.child.id();
        let owned = fs::read_to_string(format!("/proc/{parent}/task/{parent}/children")).unwrap();
        assert!(
            owned
                .split_whitespace()
                .any(|id| id == pid.as_raw_pid().to_string())
        );
        kill_process(pid, Signal::KILL).unwrap();
    }

    fn key(&mut self, name: &str) {
        let run = self.root().join("run");
        let socket = fs::read_dir(&run)
            .unwrap()
            .flatten()
            .find(|f| {
                f.file_name().as_encoded_bytes().starts_with(b"wayland-")
                    && f.file_type().unwrap().is_socket()
            })
            .unwrap()
            .path();
        let result = Command::new("wtype")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("XDG_RUNTIME_DIR", run)
            .env("WAYLAND_DISPLAY", socket)
            .args(["-s", "150", "-k", name])
            .status()
            .unwrap();
        assert!(result.success());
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
    let [launcher, manager, _] = binaries();
    let copy = tempfile::tempdir().unwrap();
    let exe = copy.path().join("evergreen-session");
    fs::copy(launcher, &exe).unwrap();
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
