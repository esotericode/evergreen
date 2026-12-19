# SPDX-License-Identifier: GPL-3.0-or-later
"""Real applications, only inside scripts/check-apps' disposable namespace."""
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess as sp
import sys
import time


EVENTS = Path("/tmp/session.log")
PROTOCOL = Path("/tmp/river.log")
DONE = Path("/tmp/completed")
LAUNCHER = Path("/check/evergreen-session")
READY = "panel=44 restart="
FAILURES = {"manager": "Manager", "recover": "Manager", "river": "River",
            "bus": "Bus", "panel-limit": "Panel"}
RESTARTS = {"panel": 1, "panel125": 1, "panel-limit": 2, "recover": 1}


def wait(label, test, timeout=10):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if value := test():
            return value
        time.sleep(0.05)
    raise AssertionError(f"timeout waiting for {label}")


def events():
    return EVENTS.read_text(errors="replace")


def pid(role):
    return int(re.findall(rf"^started {role} (\d+)$", events(), re.M)[-1])


def crash(role):
    # Pin the exact process before checking that our own launcher owns it.
    parent = os.getppid()
    assert Path(f"/proc/{parent}/exe").samefile(LAUNCHER)
    child = pid(role)
    fd = os.pidfd_open(child)
    try:
        owned = Path(f"/proc/{parent}/task/{parent}/children").read_text().split()
        assert str(child) in owned and child != os.getpid()
        signal.pidfd_send_signal(fd, signal.SIGKILL)
    finally:
        os.close(fd)


def run(*args):
    sp.run(args, check=True, timeout=8, stdout=sp.DEVNULL)


def rendered(role, node):
    proc = Path(f"/proc/{pid(role)}")
    for fd in (proc / "fd").iterdir():
        try:
            if fd.stat().st_rdev != node:
                continue
            info = (proc / "fdinfo" / fd.name).read_text()
        except FileNotFoundError:
            continue
        if re.search(r"^drm-engine-\S+:\s+[1-9]\d* ns", info, re.M):
            return True
    return False


def pointer(mouse, x, y, scale, dx=0, dy=0):
    coords = [round(v * scale) for v in (x, y, x + dx, y + dy)]
    print(*coords, file=mouse.stdin, flush=True)
    assert mouse.stdout.readline() == "sent\n"


def enters(log):
    return len(re.findall(rb"wl_keyboard#\d+\.enter\(", log.read_bytes()))


def open_window(log, args, **extra):
    env = dict(os.environ, WAYLAND_DEBUG="client", **extra)
    with log.open("wb") as trace:
        app = sp.Popen(args, env=env, stdout=sp.DEVNULL, stderr=trace)
    wait(f"{args[0]} keyboard focus", lambda: enters(log), 22)
    return app


def windows():
    # A replacement manager can reuse protocol IDs. Read only its own binding.
    text = re.split(r'wl_registry#\d+\.bind\(\d+, "river_window_manager_v1"',
                    PROTOCOL.read_text(errors="replace"))[-1]
    nodes = re.findall(r"(river_window_v1#\d+)\.get_node\(new id (river_node_v1#\d+)\)", text)
    result = {}
    for window, node in nodes[-2:]:
        names = re.findall(window + r'\.app_id\("([^"]+)"', text)
        rects = re.findall(window + r"\.dimensions\((\d+), (\d+)\)", text)
        coords = re.findall(node + r"\.set_position\((-?\d+), (-?\d+)\)", text)
        if not names or not rects or not coords:
            continue
        name = names[-1].lower().split(".")[-1]
        result[name] = (window + ".use_ssd()" in text, *map(int, coords[-1] + rects[-1]))
    return result


def frames():
    rects = windows()
    assert set(rects) == {"firefox", "kwrite"}, rects
    assert not rects["firefox"][0] and rects["kwrite"][0], rects
    return rects


def buttons(scale, active):
    # As in private.rs, wait for visible task fills before sending input.
    shot = sp.check_output(["grim", "-t", "ppm", "-"], timeout=5)
    header = b"P6\n1280 720\n255\n"
    assert shot.startswith(header) and len(shot) == len(header) + 1280 * 720 * 3
    for i, x in enumerate((200, 380)):
        offset = len(header) + 3 * (round(720 - 33 * scale) * 1280 + round(x * scale))
        tone = 62 if i == active else 43
        if any(abs(channel - tone) > 2 for channel in shot[offset:offset + 3]):
            return False
    return True


def warnings():
    return PROTOCOL.read_bytes().count(b"imperfect frames")


def switch(mouse, logs, scale):
    wait("initial task buttons", lambda: buttons(scale, 1))
    initial = warnings()
    for i, (x, log) in enumerate(zip((200, 380), logs)):
        previous = enters(log)
        pointer(mouse, x, (720 / scale) - 22, scale)
        wait(f"new focus in {log}", lambda: enters(log) > previous)
        wait(f"active button {i}", lambda: buttons(scale, i))
    print(f"Cumulative frame warnings before switches={initial} after={warnings()}", flush=True)


def scale_output(scale):
    run("wlr-randr", "--output", "HEADLESS-1", "--scale", str(scale))
    dimensions = "1280, 720" if scale == 1 else "1024, 576"
    wait("scale", lambda: re.findall(r"river_output_v1#\d+\.dimensions\(([^)]+)\)",
                                     PROTOCOL.read_text(errors="replace"))[-1] == dimensions)


def exercise(case, gpu):
    runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    display = Path(os.environ["WAYLAND_DISPLAY"])
    assert (runtime.parent.parent == Path("/tmp")
            and runtime.parent.name.startswith("evergreen-session-")
            and display.parent == runtime and display.is_socket()
            and Path.cwd() == runtime.parent / "home" and "DISPLAY" not in os.environ)
    wait("initial reservation", lambda: READY in events())
    scale = 1.25 if case == "panel125" else 1
    keyboard = sp.Popen(["wtype", "-"], stdin=sp.PIPE)
    mouse = sp.Popen(["/check/pointer"], stdin=sp.PIPE, stdout=sp.PIPE, text=True)
    logs = [Path("firefox.log"), Path("kwrite.log")]
    profile = Path("profile").absolute()
    profile.mkdir()
    (profile / "user.js").write_text(
        'user_pref("browser.shell.checkDefaultBrowser", false);\n'
        'user_pref("browser.aboutwelcome.enabled", false);\n'
        'user_pref("browser.startup.homepage_override.mstone", "ignore");\n')
    firefox = open_window(logs[0], ["firefox", "-offline", "-no-remote", "-new-instance",
                                    "-profile", profile, "about:blank"],
                          GDK_BACKEND="wayland", MOZ_ENABLE_WAYLAND="1")
    wait("Firefox window", lambda: "firefox" in windows())
    document = Path("sample.txt").absolute()
    document.write_text("Evergreen recovery test\n")
    editor = open_window(logs[1], ["kwrite", document], QT_QPA_PLATFORM="wayland")
    wait("two visible clients", lambda: len(windows()) == 2 and "count=2 focus=2" in events())
    original = frames()
    print(f"Frame warnings at second window={warnings()}", flush=True)

    def live():
        assert all(p.poll() is None for p in (firefox, editor, keyboard, mouse))
        if gpu:
            for role in ("River", "Panel"):
                wait(f"{role} GPU use", lambda: rendered(role, os.stat(gpu).st_rdev))

    if case in ("panel", "panel125"):
        _, x, y, w, h = original["kwrite"]
        pointer(mouse, x + w + 2, y + h + 2, 1, -64, -48)
        wait("frame resize", lambda: windows()["kwrite"][3:] == (w - 64, h - 48))
        pointer(mouse, x + w // 2, y - 18, 1, -100, -36)
        wait("title drag", lambda: windows()["kwrite"][1:3] == (x - 100, y - 36))
        for step in range(12 if scale == 1 else 11):
            current = 1 if step % 2 else 1.25
            scale_output(current)
            wait("scaled task buttons", lambda: buttons(current, 1))
    switch(mouse, logs, scale)
    live()
    before = frames()
    print("before loss", before, flush=True)

    # Test recovery with both clients running. Then check the restart bound.
    for attempt in range(RESTARTS.get(case, 0)):
        old_panel, old_manager = pid("Panel"), pid("Manager")
        count = events().count(READY)
        if case == "recover":
            wait("two-window checkpoint", lambda: "checkpoint count=2 focused=true" in events())
            crash("Manager")
            wait("matching layout", lambda: "manager recovery matched=2 live=2 focus=true" in events())
        else:
            crash("Panel")
        wait("replacement reservation", lambda: events().count(READY) > count)
        assert pid("Panel") != old_panel
        assert (pid("Manager") != old_manager) == (case == "recover")
        work = "1280x676" if scale == 1 else "1024x532"
        assert f"work={work} {READY}" in events().rsplit("started Panel ", 1)[1]
        wait("restored frames", lambda: windows() == before)
        switch(mouse, logs, scale)
        live()
        print("recovered", attempt + 1, flush=True)

    if case in FAILURES:
        # The launcher may terminate its client as soon as it detects the loss.
        # Record success only after actually sending the requested signal.
        signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGTERM})
        crash(FAILURES[case])
        DONE.touch()
        signal.pthread_sigmask(signal.SIG_UNBLOCK, {signal.SIGTERM})
        # A fatal failure must end the session even with a waiting client.
        time.sleep(15)
        DONE.unlink()
        raise AssertionError("session still running")

    _, x, y, w, _ = frames()["kwrite"]
    previous = enters(logs[0])
    pointer(mouse, x + w - 18, y - 18, scale)
    assert editor.wait(timeout=10) == 0
    wait("focus return to Firefox", lambda: enters(logs[0]) > previous)
    run("wtype", "-s", "100", "-M", "alt", "-k", "F4", "-m", "alt")
    assert firefox.wait(timeout=10) == 0
    for log in logs:
        assert re.search(rb"xdg_toplevel#\d+\.close\(\)", log.read_bytes()), log
    for device in (mouse, keyboard):
        device.stdin.close()
        assert device.wait(timeout=5) == 0
    DONE.touch()


def main(case):
    assert os.getpid() <= 3 and Path.cwd() == Path("/home/test")
    for tool in ("river", "wtype", "grim", "firefox", "kwrite", "wlr-randr", "dbus-daemon"):
        if not shutil.which(tool):
            raise SystemExit(f"Missing {tool} inside test environment")
    wrapper = Path("/tmp/river")
    wrapper.write_text('#!/bin/sh\nexec env WAYLAND_DEBUG=server ' + shutil.which("river")
                       + ' "$@" 2>/tmp/river.log\n')
    wrapper.chmod(0o700)
    cmd = [LAUNCHER, "--private"]
    if case in ("recover", "river"):
        cmd.append("--recover-manager")
    gpu = os.environ.get("EVERGREEN_TEST_RENDER_NODE", "")
    cmd.extend(["--", sys.executable, "-I", __file__, case, "client", gpu])
    env = dict(os.environ, PATH="/tmp:" + os.environ["PATH"], EVERGREEN_TEST_TRACE_STATE="1")
    baseline = set(Path("/proc").glob("[0-9]*"))
    with EVENTS.open("w") as log:
        status = sp.run(cmd, env=env, stderr=log).returncode
    result = events()
    if not DONE.exists():
        print(result[-1900:], file=sys.stderr)
        raise AssertionError(f"{case} failed before completing the requested checks")
    assert status == int(case in FAILURES), (status, result[-300:])
    assert result.count("started Panel ") == 1 + RESTARTS.get(case, 0)
    assert result.count("started Manager ") == (2 if case == "recover" else 1)
    assert result.count("started River ") == result.count("started Bus ") == 1
    assert result.count("manager lost, starting one replacement") == int(case == "recover")
    if case in FAILURES:
        role = FAILURES[case]
        reason = result.splitlines()[-1]
        assert (f"{role} exited" in reason
                or (role == "Manager" and "manager report pipe closed" in reason)), reason
    root = Path(re.search(r"session directory (\S+)", result)[1])
    assert not root.exists()
    assert not set(Path("/proc").glob("[0-9]*")) - baseline
    print(f"PASS {case} status={status} renderer={gpu or 'software'} frame warnings={warnings()}")


if __name__ == "__main__":
    if not __debug__ or os.getuid() == 0 or Path(__file__) != Path("/check/test.py"):
        raise SystemExit("Run scripts/check-apps as an ordinary user")
    if len(sys.argv) == 2:
        main(sys.argv[1])
    else:
        exercise(sys.argv[1], sys.argv[3])
