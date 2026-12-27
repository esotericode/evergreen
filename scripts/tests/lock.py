# SPDX-License-Identifier: GPL-3.0-or-later
"""L01 through L04. Loaded only by check-apps in a private, offline River session."""

from contextlib import contextmanager
import os
from pathlib import Path
import re
import runpy
import select
import shutil
import signal
import socket
import subprocess as sp
import time

latest_panel = runpy.run_path(str(Path(__file__).with_name("panel_state.py")))["matches"]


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


@contextmanager
def cycle():
    # This test client owns only its own lock in an isolated headless session.
    # No password prompt or attempt to authenticate a real user.
    proc = sp.Popen(["/check/lock-cycle"], stdin=sp.PIPE, stdout=sp.PIPE, text=True)
    try:
        assert select.select([proc.stdout], [], [], 5)[0] and proc.stdout.readline() == "locked\n"
        yield
        print("finish", file=proc.stdin, flush=True)
        assert proc.wait(timeout=5) == 0
    finally:
        if proc.poll() is None:
            proc.kill()
        proc.wait(timeout=5)


def replace_locked(wait, events, trace, crash, outputs):
    wait("tasks hidden", lambda: latest_panel(events(), count=0, focus=0))
    wait("frozen checkpoint", lambda: f"outputs={outputs} locked=true" in
         events().rsplit("checkpoint count=", 1)[-1])
    offset = trace.stat().st_size
    crash("Manager")
    wait("replacement while locked", lambda: events().count("panel=44 restart=0") == 2)
    wait("new panel empty", lambda: "panel snapshot count=0 focus=0" in events().rsplit("started Panel ", 1)[1])

    def passive():
        assert "manager recovery matched=" not in events()
        panel = events().rsplit("started Panel ", 1)[1]
        assert not re.search(r"panel (?:snapshot|update) count=[1-9]", panel)
        with trace.open("rb") as stream:
            stream.seek(offset)
            assert not re.search(rb"\.(?:focus_window|session_unlocked)\(", stream.read())

    passive()
    return passive


def prepare(case):
    # PATH is private to this disposable namespace. The regular supervised
    # case and the second half of the delayed case run the real swaylock.
    if case == "lock-supervised":
        return
    wrapper = Path("/tmp/swaylock")
    if case == "lock-early":
        body = f"""#!/bin/sh
while [ ! -f /tmp/proceed ]; do sleep .02; done
exec {shutil.which('swaylock')} "$@"
"""
    elif case == "lock-failure":
        body = """#!/bin/sh
if [ ! -e /tmp/tried ]; then
    touch /tmp/tried
    printf '?'
fi
exec sleep 30
"""
    else:
        assert case in ("lock-normal", "lock-menu", "lock-menu-rtl", "lock-menu-keys", "lock-menu-search", "lock-retry")
        # Exercise the launcher's real readiness pipe and exit handling.
        # This synthetic locker releases only its own lock in check-apps.
        body = """#!/usr/bin/python3 -I
import subprocess as sp
import time
from pathlib import Path
n = 1
while Path(f'/tmp/finished-{n}').exists():
    n += 1
with sp.Popen(['/check/lock-cycle'], stdin=sp.PIPE, stdout=sp.PIPE) as p:
    assert p.stdout.readline() == b'locked\\n'
    print(flush=True)
    while not Path(f'/tmp/release-{n}').exists():
        time.sleep(.02)
    p.communicate(b'finish\\n', timeout=5)
    assert p.returncode == 0
Path(f'/tmp/finished-{n}').touch()
"""
    wrapper.write_text(body)
    wrapper.chmod(0o700)


def request():
    sp.run(["wtype", "-M", "logo", "-k", "l", "-m", "logo"], timeout=5, check=True)


def supervised(case, wait, events, crash):
    color = bytes.fromhex("14332d")
    confirmed = "swaylock confirmed compositor lock"
    with sp.Popen(["wev"], stdout=sp.DEVNULL, stderr=sp.DEVNULL) as observer:
        try:
            wait("stable desktop", lambda: "checkpoint count=1 focused=true" in events())
            request()
            wait("supervised locker", lambda: "started Locker " in events())
            if case == "lock-failure":
                wait("bounded attempts", lambda: "automatic locker retry exhausted" in events())
                assert events().count("started Locker ") == 2
                assert events().count("missing readiness byte") == 2
                assert confirmed not in events() and "River reported lock" not in events()
                # The failed locker is now usable. A replacement manager holds
                # the desktop pending an unlock and cannot take Super+L.
                prepare("lock-retry")
                crash("Manager")
                wait("inherited hold", lambda: "locked=true" in events().rsplit("started Manager ", 1)[1])
                wait("replacement panel", lambda: events().count("started Panel ") == 2)

                def replacement():
                    return events().rsplit("started Panel ", 1)[1]

                with supervised_cycle(wait, events, 1, shortcut=False):
                    wait("confirmed by River", lambda: "River reported lock" in events())
                    wait("held tasks", lambda: "panel snapshot count=0" in replacement())
                    assert not re.search(r"panel (?:snapshot|update) count=[1-9]", replacement())
                    assert events().count("started Locker ") == 3
                    assert "River reported unlock" not in events()
                wait("fresh unlock", lambda: "River reported unlock" in events())
                wait("task restored", lambda: latest_panel(replacement(), count=1))
                assert observer.poll() is None
                return
            if case == "lock-early":
                request()
                assert "locked=true" not in events() and confirmed not in events()
            else:
                wait("ready", lambda: confirmed in events() and "locked=true" in events())
                wait("first cover", lambda: covered(PRIMARY, BUILTIN, color, BLACK))
            crash("Manager")
            wait("replacement panel", lambda: events().count("panel=44 restart=0") == 2)
            wait("tasks hidden", lambda: "panel snapshot count=0 focus=0" in
                 events().rsplit("started Panel ", 1)[1])
            if case == "lock-early":
                # A pending request freezes the successor's checkpoint even
                # though the delayed locker has not yet contacted River.
                wait("inherited hold", lambda: "locked=true" in events().rsplit("started Manager ", 1)[1])
                assert "River reported lock" not in events() and confirmed not in events()
                Path("/tmp/proceed").touch()
            wait("confirmed cover", lambda: confirmed in events() and covered(PRIMARY, BUILTIN, color, BLACK))
            assert events().count("started Locker ") == 1
            crash("Locker")
            wait("River blanked", lambda: covered(PRIMARY, BUILTIN, BLACK, color))
            wait("locker replaced", lambda: events().count(confirmed) == 2)
            wait("cover restored", lambda: covered(PRIMARY, BUILTIN, color, BLACK))
            if case == "lock-supervised":
                # River suppresses shortcuts while locked. Recovery must
                # work with no user input even after the first replacement.
                crash("Locker")
                wait("blank again", lambda: covered(PRIMARY, BUILTIN, BLACK, color))
                wait("second replacement", lambda: events().count(confirmed) == 3)
                wait("cover restored again", lambda: covered(PRIMARY, BUILTIN, color, BLACK))
            assert observer.poll() is None
            assert events().count("started Locker ") == (3 if case == "lock-supervised" else 2)
            assert "River reported unlock" not in events()
            assert "manager recovery matched=" not in events()
            panel = events().rsplit("started Panel ", 1)[1]
            assert not re.search(r"panel (?:snapshot|update) count=[1-9]", panel)
        finally:
            observer.terminate()


@contextmanager
def supervised_cycle(wait, events, n, *, shortcut=True):
    if n == 1 and shortcut:
        request()
    wait("managed readiness", lambda: events().count("swaylock confirmed compositor lock") == n)
    yield
    Path(f"/tmp/release-{n}").touch()
    wait("test lock released", lambda: Path(f"/tmp/finished-{n}").exists())


def missed_unlock(wait, events, trace, crash, launcher, manager, *, managed):
    # Pause only this offline session's supervisor. Let River process
    # unlock after losing the manager but before it can be replaced.
    parent = os.getppid()
    assert Path(f"/proc/{parent}/exe").samefile(launcher)
    fd = os.pidfd_open(parent)
    try:
        with (supervised_cycle(wait, events, 1) if managed else cycle()):
            wait("frozen checkpoint", lambda: "outputs=1 locked=true" in events())
            signal.pidfd_send_signal(fd, signal.SIGSTOP)
            wait("paused launcher", lambda: "T (stopped)" in Path(f"/proc/{parent}/status").read_text())
            crash("Manager")
            wait("manager exit", lambda: "Z (zombie)" in Path(f"/proc/{manager}/status").read_text())
            sp.check_output(["wlr-randr", "--json"], timeout=5)
            offset = trace.stat().st_size
    finally:
        signal.pidfd_send_signal(fd, signal.SIGCONT)
        os.close(fd)
    wait("replacement after unlock", lambda: events().count("panel=44 restart=0") == 2)
    with trace.open("rb") as stream:
        stream.seek(offset)
        if b".session_unlocked(" in stream.read():
            return
    assert "manager recovery matched=" not in events()
    assert "panel snapshot count=0 focus=0" in events().rsplit("started Panel ", 1)[1]
    if not managed:
        print("DEGRADED Missed unlock between managers. Repeating the lock cycle.", flush=True)
    with (supervised_cycle(wait, events, 2) if managed else cycle()):
        wait("new lock event", lambda: b".session_locked(" in trace.read_bytes()[offset:])
        covered(PRIMARY, BUILTIN, BLACK)


def exercise(wait, open_window, events, trace, crash, *, replace_manager):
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
        if replace_manager:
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
            if replace_manager:
                passive = replace_locked(wait, events, trace, crash, 1)
                assert active.poll() is None
                covered(PRIMARY, BUILTIN, FIRST)
                isolated()
                passive()
                return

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


def idle(case, wait, events, crash, trace):
    # Waits use monotonic time. Assert the absence of a request, not just
    # absence of a visible lock surface (which can take extra frames).
    wait("armed", lambda: "idle timer armed for 2000 ms" in events())
    started = "started Locker "
    ready = "swaylock confirmed compositor lock"

    def quiet(seconds, count=0):
        time.sleep(seconds)
        assert events().count(started) == count, "unexpected lock request"

    def activity():
        sp.run(["wtype", "-k", "F8"], check=True, timeout=5)

    def confirmed(count=1):
        wait("locker confirmation", lambda: events().count(ready) == count, 6)
        wait("River lock", lambda: events().count("River reported lock") == count)
        color = BLACK if case == "idle-rearm" else bytes.fromhex("14332d")
        wait("locked output", lambda: covered(PRIMARY, BUILTIN, color, BLACK if color != BLACK else None))
        assert events().count(started) == count

    def replace():
        crash("Manager")
        wait("replacement ready", lambda: events().count("panel=44 restart=0") == 2)

    activity()
    if case == "idle-failure":
        wait("bounded attempts", lambda: "automatic locker retry exhausted" in events(), 12)
        quiet(2.25, 2)
        assert events().count("missing readiness byte") == 2
        assert events().count("idle timeout reached") == 1
        # Only a new idle period can prompt another automatic request.
        activity()
        quiet(1.5, 2)
        wait("fresh request", lambda: events().count(started) == 3)
        assert events().count("idle timeout reached") == 2
        assert ready not in events() and "River reported lock" not in events()
        return

    if case in ("idle-video", "idle-manual"):
        path = Path("mpv.sock").absolute()
        with sp.Popen(["mpv", "--no-config", "--no-audio", "--vo=wlshm", "--stop-screensaver=yes",
                       "--input-ipc-server=" + str(path), "av://lavfi:testsrc=size=320x180:rate=12"],
                      stdout=sp.DEVNULL) as player:
            try:
                wait("visible player", lambda: latest_panel(events(), count=1, focus=1))
                wait("Wayland inhibition", lambda: b".create_inhibitor(" in trace.read_bytes())
                quiet(2.5)

                def released():
                    return re.search(rb"zwp_idle_inhibitor_v1#\d+\.destroy\(", trace.read_bytes())

                assert not released()
                if case == "idle-manual":
                    request()
                else:
                    with socket.socket(socket.AF_UNIX) as ipc:
                        ipc.settimeout(3)
                        ipc.connect(str(path))
                        ipc.sendall(b'{"command":["set_property","pause",true]}\n')
                    wait("inhibitor removed on pause", released)
                    quiet(1.5)
                confirmed()
                assert player.poll() is None
            finally:
                player.terminate()
    else:
        if case == "idle-activity":
            for _ in range(3):
                quiet(.8)
                activity()
            quiet(1.5)
        elif case == "idle-handoff":
            wait("empty checkpoint", lambda: "checkpoint count=0" in events())
            quiet(.8)
            replace()
            assert events().count("idle timer armed") == 1
        confirmed()
        if case == "idle-rearm":
            wait("frozen layout", lambda: "locked=true" in events())
            replace()
            quiet(2.25, 1)
            Path("/tmp/release-1").touch()
            wait("River unlock", lambda: "River reported unlock" in events())
            wait("rearmed", lambda: events().count("idle timer armed") == 2)
            quiet(1.5, 1)
            confirmed(2)
            Path("/tmp/release-2").touch()
            wait("second unlock", lambda: events().count("River reported unlock") == 2)
            wait("rearmed again", lambda: events().count("idle timer armed") == 3)
    expected = 0 if case == "idle-manual" else 2 if case == "idle-rearm" else 1
    assert events().count("idle timeout reached") == expected
    assert "idle locking unavailable" not in events()
    assert "unlock unobserved" not in events()
