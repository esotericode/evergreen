# SPDX-License-Identifier: GPL-3.0-or-later
"""L01. Loaded only by check-apps in a private, offline River session."""

from contextlib import contextmanager
import os
from pathlib import Path
import re
import select
import signal
import subprocess as sp


PRIMARY = "HEADLESS-1"
EXTERNAL = "HEADLESS-2"
BUILTIN = (1280, 720)
BLACK = bytes(3)
FIRST = bytes.fromhex("216954")
REPLACEMENT = bytes.fromhex("114477")


@contextmanager
def locker(color, *, denied=False):
    # A process, a readable pipe (EOF included) and a confirmed lock are
    # three different states. Keep swaylock in the foreground throughout.
    read, write = os.pipe()
    with os.fdopen(read, "rb", buffering=0) as ready:
        with os.fdopen(write, "wb") as pipe:
            proc = sp.Popen(["swaylock", "--config", "/dev/null", "--no-unlock-indicator",
                             "--color", color.hex(), "--ready-fd", str(write)],
                            pass_fds=(pipe.fileno(),))
        try:
            assert select.select([ready], [], [], 5)[0], "locker readiness timed out"
            message = ready.read(1)
            if denied:
                assert message == b"" and proc.wait(timeout=5) != 0, "duplicate lock accepted"
            else:
                assert message == b"\n" and proc.poll() is None, "locker did not confirm"
            yield proc
        finally:
            if proc.poll() is None:
                proc.kill()
            proc.wait(timeout=5)


def frame(output, size):
    # Match the whole output, including where the panel and window were.
    ppm = sp.check_output(["grim", "-t", "ppm", "-o", output, "-"], timeout=5)
    width, height = size
    header = f"P6\n{width} {height}\n255\n".encode()
    assert ppm.startswith(header) and len(ppm) == len(header) + width * height * 3, output
    return ppm[len(header):]


def covered(output, size, color, previous=None):
    pixels = frame(output, size)
    if previous is not None and pixels == previous * (len(pixels) // 3):
        return False
    # Never retry unexpected pixels. Only the known previous cover may linger.
    assert pixels == color * (len(pixels) // 3), f"unexpected pixels on {output}"
    return True


def exercise(wait, open_window, events, trace, crash, *, lose_manager):
    assert os.environ["WAYLAND_DISPLAY"].startswith("/tmp/evergreen-session-")
    log = Path("observer.log")
    app = open_window(log, ["wev"])

    def send_probe():
        # Synthetic function key only. Never type a password or submit to PAM.
        offset = trace.stat().st_size
        sp.run(["wtype", "-k", "F8"], check=True, timeout=5)
        with trace.open("rb") as stream:
            stream.seek(offset)
            assert re.search(rb"zwp_virtual_keyboard_v1#\d+\.key\(\d+, \d+, 0\)", stream.read()), "probe missing"

    def change(*args):
        sp.run(["wlr-randr", "--output", EXTERNAL, *args], check=True, timeout=5)

    def history():
        with trace.open("rb") as stream:
            stream.seek(start)
            return stream.read()

    def isolated():
        send_probe()
        assert app.poll() is None, "observer exited"
        lines = log.read_bytes()[before_lock:]
        assert not re.search(rb"wl_keyboard#\d+\.(enter|key)\(", lines), "input returned to app"
        assert b".session_unlocked()" not in history(), "manager saw unlock"

    try:
        wait("observer focus", lambda: re.search(rb"wl_keyboard#\d+\.enter\(", log.read_bytes()))
        send_probe()
        wait("observer received key release", lambda: re.search(
            rb"wl_keyboard#\d+\.key\(\d+, \d+, \d+, 0\)", log.read_bytes()))
        assert len(set(frame(PRIMARY, BUILTIN))) > 1, "missing visible desktop"
        if lose_manager:
            wait("unlocked checkpoint", lambda: "checkpoint count=1 focused=true" in events())
        start = trace.stat().st_size
        before_lock = log.stat().st_size
        with locker(FIRST) as active:
            assert re.search(rb"ext_session_lock_v1#\d+\.locked\(\)", history())
            wait("manager lock", lambda: b".session_locked()" in history())
            wait("observer lost focus", lambda: re.search(
                rb"wl_keyboard#\d+\.leave\(", log.read_bytes()[before_lock:]))
            wait("primary covered", lambda: covered(PRIMARY, BUILTIN, FIRST, BLACK))
            isolated()
            if lose_manager:
                # Reproduce the launcher limit separately with one display,
                # a live locker and no prior panel or output changes.
                wait("tasks hidden", lambda: "panel update count=0 focus=0" in events())
                assert active.poll() is None
                lose_manager("Manager")
                raise AssertionError("expected launcher shutdown")

            # Hold the client still so the compositor has to cover the added
            # output itself. Resume it only after checking both displays.
            active.send_signal(signal.SIGSTOP)
            status = Path(f"/proc/{active.pid}/status")
            wait("paused locker", lambda: "T (stopped)" in status.read_text())
            change("--on", "--custom-mode", "960x600@75Hz", "--scale", "1.25", "--pos", "1280,0")
            covered(PRIMARY, BUILTIN, FIRST)
            covered(EXTERNAL, (960, 600), BLACK)
            active.send_signal(signal.SIGCONT)
            wait("new lock surface", lambda: covered(EXTERNAL, (960, 600), FIRST, BLACK))
            crash("Panel")
            wait("panel restarted", lambda: "panel=44 restart=1" in events())
            with locker(REPLACEMENT, denied=True):
                assert re.search(rb"ext_session_lock_v1#\d+\.finished\(\)", history())
            covered(PRIMARY, BUILTIN, FIRST)
            covered(EXTERNAL, (960, 600), FIRST)
            isolated()
            print("Confirmed lock, late display, panel restart and duplicate denial", flush=True)
            active.kill()
            assert active.wait(timeout=5) == -signal.SIGKILL

        wait("primary blank", lambda: covered(PRIMARY, BUILTIN, BLACK, FIRST))
        wait("secondary blank", lambda: covered(EXTERNAL, (960, 600), BLACK, FIRST))
        isolated()
        change("--off")
        change("--on", "--custom-mode", "1280x720@120Hz", "--scale", "2", "--pos", "1280,0")
        covered(EXTERNAL, BUILTIN, BLACK)
        covered(PRIMARY, BUILTIN, BLACK)
        with locker(REPLACEMENT) as replacement:
            assert len(re.findall(rb"ext_session_lock_v1#\d+\.locked\(\)", history())) == 2
            for output in (PRIMARY, EXTERNAL):
                wait("replacement cover", lambda: covered(output, BUILTIN, REPLACEMENT, BLACK))
            isolated()
            assert replacement.poll() is None
            print("Blank after locker death, reconnect covered, replacement confirmed", flush=True)
    finally:
        app.kill()
        app.wait(timeout=5)
