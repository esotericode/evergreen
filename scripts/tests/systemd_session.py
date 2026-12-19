# SPDX-License-Identifier: GPL-3.0-or-later
"""Run only via scripts/check-systemd, with a private /run and PID namespace."""
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess as sp
import time


UNIT = "evergreen-private.service"
UNITS = Path("/run/units")
RUNTIME = Path(os.environ["XDG_RUNTIME_DIR"])
BIN = Path.home() / ".local/lib/evergreen"
READY = "ready 1280x720 work=1280x676 panel=44 restart="
GPU = os.getenv("EVERGREEN_TEST_RENDER_NODE")


def wait(label, check):
    until = time.monotonic() + 12
    while time.monotonic() < until:
        if value := check():
            return value
        time.sleep(0.04)
    raise AssertionError(f"timed out waiting for {label}")


def manager():
    if (not __debug__ or Path(__file__) != Path("/check/test.py")
            or os.getuid() == 0 or os.getpid() > 10
            or Path("/proc/self/cgroup").read_text().strip() != "0::/"
            or RUNTIME.exists() or "DBUS_SESSION_BUS_ADDRESS" in os.environ):
        raise SystemExit("Expected scripts/check-systemd isolation")
    RUNTIME.mkdir(mode=0o700, parents=True)
    (UNITS / "sockets.target.wants").mkdir(parents=True)
    # Use a short allowlist instead of importing the distribution's default
    # user services. The test has no login session, system bus or journal.
    for name in ("default.target", "basic.target", "sockets.target", "timers.target",
                 "paths.target", "app.slice", "session.slice", "dbus.socket",
                 "shutdown.target", "exit.target", "systemd-exit.service"):
        shutil.copyfile(Path("/usr/lib/systemd/user") / name, UNITS / name)
    (UNITS / "sockets.target.wants/dbus.socket").symlink_to("../dbus.socket")
    (UNITS / "dbus.service").write_text("""[Unit]
DefaultDependencies=no
Requires=dbus.socket
After=dbus.socket
[Service]
ExecStart=/usr/bin/dbus-daemon --session --address=systemd: --nofork --nopidfile --systemd-activation
""")
    shutil.copyfile("/check/" + UNIT, UNITS / UNIT)
    Path("/run/no-generators").mkdir()
    os.environ.update(SYSTEMD_UNIT_PATH=str(UNITS), SYSTEMD_LOG_TARGET="console",
                      SYSTEMD_GENERATOR_PATH="/run/no-generators",
                      SYSTEMD_ENVIRONMENT_GENERATOR_PATH="/run/no-generators",
                      DBUS_SESSION_BUS_ADDRESS=f"unix:path={RUNTIME}/bus")
    return sp.Popen(["/usr/lib/systemd/systemd", "--user",
                     "--default-standard-output=inherit", "--default-standard-error=inherit"])


def ctl(*args, check=True):
    return sp.run(["systemctl", "--user", *args], check=check, text=True,
                  stdout=sp.PIPE, timeout=25).stdout.strip()


def properties():
    keys = "MainPID,InvocationID,ActiveState,StatusText,NRestarts,Result,ControlGroup"
    return dict(line.split("=", 1) for line in ctl("show", UNIT, "-p", keys).splitlines())


def children(pid):
    pids = Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
    result = {}
    for child in pids:
        name = Path(f"/proc/{child}/comm").read_text().strip()
        assert name not in result, f"duplicate {name}"
        result[name] = int(child)
        assert b"NOTIFY_SOCKET=" not in Path(f"/proc/{child}/environ").read_bytes()
    return result


def check_render(roles):
    if not GPU:
        return

    def rendered(pid):
        for link in Path(f"/proc/{pid}/fd").iterdir():
            try:
                if str(link.readlink()) != GPU:
                    continue
                info = Path(f"/proc/{pid}/fdinfo/{link.name}").read_text()
                # Driver statistics are optional. On i915, also require work.
                if not re.search(r"drm-driver:\s+i915\b", info):
                    return "render node open"
                if re.search(r"drm-engine-render:\s+[1-9][0-9]* ns", info):
                    return "i915 render activity"
            except FileNotFoundError:
                continue
        return None

    for name in ("river", "evergreen-panel"):
        evidence = wait(f"{name} on {GPU}", lambda: rendered(roles[name]))
        print(f"{name} on {GPU} ({evidence})", flush=True)


def stop_component(pid, role):
    child = children(pid)[role]
    fd = os.pidfd_open(child)
    try:
        assert Path(f"/proc/{child}/exe").samefile(BIN / role)
        assert children(pid)[role] == child
        signal.pidfd_send_signal(fd, signal.SIGKILL)
    finally:
        os.close(fd)


def cleaned(pids):
    for pid in pids:
        assert not Path(f"/proc/{pid}").exists(), f"surviving process {pid}"
    assert not list(Path("/tmp").glob("evergreen-session-*")), "session home survived"


def configure(args=""):
    dropin = UNITS / f"{UNIT}.d"
    dropin.mkdir(exist_ok=True)
    body = ("[Service]\nEnvironment=PATH=/tools/bin:/usr/bin\n"
            "StandardOutput=append:%t/client\nStandardError=append:%t/events\n")
    if GPU:
        body += f"Environment=EVERGREEN_TEST_RENDER_NODE={GPU}\n"
    if args:
        body += (f"ExecStart=\nExecStart=%h/.local/lib/evergreen/evergreen-session --private --systemd-scopes {args}\n"
                 "Environment=EVERGREEN_TEST_TRACE_STATE=1\n")
    (dropin / "fixture.conf").write_text(body)
    ctl("daemon-reload")


def start():
    ctl("start", UNIT)
    info = properties()
    assert info["ActiveState"] == "active" and info["StatusText"] == READY + "0", info
    pid = int(info["MainPID"])
    assert pid > 1 and Path(f"/proc/{pid}/exe").samefile(BIN / "evergreen-session")
    return pid


def failed():
    wait("failed unit", lambda: properties()["ActiveState"] == "failed")
    info = properties()
    assert info["NRestarts"] == "0" and info["Result"] == "exit-code", info
    ctl("reset-failed", UNIT)


def application_scopes():
    # The private manager has no journal. Use append files for its streams.
    configure()
    pid = start()
    root, = Path("/tmp").glob("evergreen-session-*")
    home = root / "home"
    socket, = [p for p in (root / "run").glob("wayland-*") if p.is_socket()]
    apps = home / ".local/share/applications"
    apps.mkdir(parents=True, exist_ok=True)
    config = home / ".config/evergreen"
    config.mkdir(parents=True, exist_ok=True)
    (config / "settings.toml").write_text("quick_launch = ['one.desktop', 'two.desktop']\n")
    (home / "probe").write_text(
        'set -eu\ntest "$2" = \'$HOME\'\n'
        'echo "output $1"\necho "diagnostic $1" >&2\n'
        'echo "$$" >"$1.pid"\nexec sleep infinity\n')
    for label in ("one", "two"):
        (apps / f"{label}.desktop").write_text(
            f"[Desktop Entry]\nType=Application\nName={label}\nExec=/bin/sh probe {label} \"\\\\$HOME\"\n")
    scopes = set()
    children_pids = []
    for index, label in enumerate(("one", "two"), 1):
        if index == 2:
            stop_component(pid, "evergreen-panel")
            wait("replacement panel", lambda: properties()["StatusText"] == READY + "1")
            assert Path(f"/proc/{children_pids[0]}").exists()
        sp.run(["wtype", "-s", "700", "-M", "logo", "-k", str(index), "-m", "logo"],
               check=True, timeout=5, env={"PATH": os.environ["PATH"],
               "XDG_RUNTIME_DIR": str(socket.parent), "WAYLAND_DISPLAY": str(socket)})
        marker = home / f"{label}.pid"
        try:
            wait(f"{label} launched", marker.exists)
        except AssertionError:
            print((RUNTIME / "events").read_text()[-1000:], flush=True)
            raise
        child = int(marker.read_text())
        children_pids.append(child)
        scope = Path(f"/proc/{child}/cgroup").read_text().strip().split("::")[1]
        assert scope.startswith("/app.slice/") and scope.endswith(".scope"), scope
        assert scope not in scopes and UNIT not in scope
        scopes.add(scope)
        env = Path(f"/proc/{child}/environ").read_bytes().split(b"\0")
        for setting in [f"DBUS_SESSION_BUS_ADDRESS=unix:path={socket.parent}/bus",
                        f"XDG_RUNTIME_DIR={socket.parent}", f"WAYLAND_DISPLAY={socket}", f"HOME={home}"]:
            assert setting.encode() in env, setting
        assert f"output {label}" in (RUNTIME / "client").read_text()
        assert f"diagnostic {label}" in (RUNTIME / "events").read_text()
    ctl("stop", UNIT)
    cleaned([pid, *children_pids])
    print("Distinct application scopes, private environments, output and cleanup passed", flush=True)


def exercise():
    wait("user bus", lambda: (RUNTIME / "bus").is_socket())
    assert ctl("is-system-running", "--wait") == "running"
    env = ["--setenv=PATH=/tools/bin:/usr/bin"]
    if GPU:
        env.append(f"--setenv=EVERGREEN_TEST_RENDER_NODE={GPU}")
    smoke = sp.run(["systemd-run", "--user", "--wait", "--pipe", "--property=Type=notify",
                    *env, str(BIN / "evergreen-session"), "--private", "--smoke"],
                   check=True, text=True, capture_output=True, timeout=25)
    assert (smoke.stdout + smoke.stderr).count(READY) == 1
    cleaned([])
    print("Smoke reserved one panel and exited", flush=True)

    sp.run(["systemd-analyze", "--user", "verify", "--man=no", "--generators=no",
            str(UNITS / UNIT)], check=True, timeout=10)
    configure()
    ctl("start", "--no-block", UNIT)
    pid = start()
    before = properties()
    roles = children(pid)
    assert set(roles) == {"river", "dbus-daemon", "evergreen-wm", "evergreen-panel"}, roles
    assert start() == pid and children(pid) == roles
    assert properties()["InvocationID"] == before["InvocationID"]
    assert len(list(Path("/tmp").glob("evergreen-session-*"))) == 1
    check_render(roles)
    stop_component(pid, "evergreen-wm")
    failed()
    cleaned([pid, *roles.values()])
    print("Repeated start reused one session. Default manager loss stopped it.", flush=True)

    configure("-- /no/such/client")
    result = sp.run(["systemctl", "--user", "start", UNIT], timeout=25)
    assert result.returncode != 0, "reported success without a foreground command"
    failed()
    cleaned([])
    print("Startup failure produced no successful start", flush=True)

    configure("--recover-manager -- stdbuf -oL wev")
    pid = start()
    events = RUNTIME / "events"
    wait("live layout", lambda: "checkpoint count=1 focused=true" in events.read_text())
    original = children(pid)
    stop_component(pid, "evergreen-panel")
    wait("panel replacement", lambda: properties()["StatusText"] == READY + "1")
    middle = children(pid)
    assert middle["evergreen-panel"] != original["evergreen-panel"]
    assert middle["evergreen-wm"] == original["evergreen-wm"]
    stop_component(pid, "evergreen-wm")
    wait("new manager", lambda: "manager recovery matched=1 live=1 focus=true" in events.read_text())
    wait("new panel", lambda: events.read_text().count(READY + "1") == 2)
    final = children(pid)
    assert final["evergreen-wm"] != middle["evergreen-wm"]
    assert final["evergreen-panel"] != middle["evergreen-panel"]
    check_render(final)
    for role in ("wev", "river", "dbus-daemon"):
        assert final[role] == original[role]
    assert properties()["MainPID"] == str(pid) and properties()["NRestarts"] == "0"
    root, = Path("/tmp").glob("evergreen-session-*")
    socket, = [p for p in (root / "run").glob("wayland-*") if p.is_socket()]
    sp.run(["wtype", "-s", "150", "-k", "x"], check=True, timeout=5,
           env={"PATH": os.environ["PATH"], "XDG_RUNTIME_DIR": str(socket.parent),
                "WAYLAND_DISPLAY": str(socket)})
    wait("input after recovery", lambda: "utf8: 'x'" in (RUNTIME / "client").read_text())
    group = Path("/sys/fs/cgroup" + properties()["ControlGroup"]) / "cgroup.procs"
    members = set(map(int, group.read_text().split()))
    assert {pid, *final.values()} <= members
    ctl("stop", UNIT)
    assert properties()["ActiveState"] == "inactive"
    cleaned({*members, *original.values(), *middle.values()})
    assert not group.exists() or not group.read_text().strip()
    print("Panel and manager recovered. Stop removed the live client and session.", flush=True)
    application_scopes()


if __name__ == "__main__":
    user = manager()
    try:
        exercise()
    finally:
        user.terminate()
        user.wait(timeout=5)
