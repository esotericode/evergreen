# SPDX-License-Identifier: GPL-3.0-or-later
"""Real applications, only inside scripts/check-apps' disposable namespace."""
from contextlib import contextmanager, nullcontext
import json
import math
import os
from pathlib import Path
import re
import runpy
import select
import shutil
import signal
import statistics
import subprocess as sp
import sys
import time


EVENTS = Path("/tmp/session.log")
PROTOCOL = Path("/tmp/river.log")
DONE = Path("/tmp/completed")
LAUNCHER = Path("/check/evergreen-session")
READY = "panel=44 restart="
TERMINALS = {"alacritty": "Alacritty.desktop", "konsole": "org.kde.konsole.desktop"}
LAUNCH = {"reuse": ("system monitor", "plasma-systemmonitor", "plasma-systemmonitor"),
          "launch-firefox": ("firefox", "firefox", "firefox"),
          "launch-kwrite": ("kwrite", "kwrite", "kwrite"),
          "launch-chrome": ("google chrome", "google-chrome-stable", "google-chrome")}
QUICK = {"quick-dolphin": ("dolphin", "dolphin", None),
         "quick-firefox": ("firefox", "firefox", None),
         "quick-chrome": ("google-chrome-stable", "google-chrome", ":google-chrome.desktop:"),
         "quick-kwrite": ("kwrite", "kwrite", ":org.kde.kwrite.desktop:")}
XWAYLAND = ("xwayland", "xwayland-unplug")
KEYBOARD_TABS = {"tabs-keyboard-firefox": "profiles", "tabs-keyboard-chrome": "chrome"}
DISPLAY_TABS = {"tabs-display-firefox": "profiles", "tabs-display-chrome": "chrome", **KEYBOARD_TABS}
TWO_OUTPUTS = ("sleep-screen-off", "lock", "lock-unplug", "sleep-lock", "sleep-prompt", "sleep-replug", "sleep-draft", "sleep-failure", "save-as-unplug", "save-as-devices", "xwayland-unplug", *DISPLAY_TABS)
TABS = {"tabs-firefox": "profiles", "tabs-chrome": "chrome", "tabs-restore-chrome": "chrome"}
WORKSPACE = {"workspace-firefox": "profiles", "workspace-chrome": "chrome"}
SWITCH = {"switch-firefox": "profiles", "switch-chrome": "chrome"}
NOTIFY = {"notifications-firefox": "profiles", "notifications-chrome": "chrome"}
AUTH = {"auth-firefox": "profiles", "auth-chrome": "chrome"}
FORMS = {"form-firefox": "profiles", "form-chrome": "chrome",
         "form-lxqt-firefox": "profiles", "form-lxqt-chrome": "chrome"}
DIALOGS = {"dialog-firefox": "profiles", "dialog-chrome": "chrome"}
FULLSCREEN = {"fullscreen-firefox": "profiles", "fullscreen-chrome": "chrome"}
SNAP = {"snap-firefox": "profiles", "snap-chrome": "chrome"}
MAXIMIZE = {"maximize-kwrite": "documents", "maximize-firefox": "profiles",
            "maximize-chrome": "chrome"}
TITLE_BUTTONS = {"buttons-kwrite": "documents", "buttons-chrome": "chrome",
                 "buttons-system-chrome": "chrome", "buttons-firefox": "profiles",
                 "buttons-breeze-firefox": "profiles"}
WALKTHROUGH = {"walkthrough-firefox": "profiles", "walkthrough-chrome": "chrome"}
LOGIN_EDITOR = ("sleep-settings", "seat-return", "seat-fast", "seat-relock", "sleep-save", "sleep-reauth", "sleep-draft")
SLEEP = (*LOGIN_EDITOR, "power-restart", "power-shutdown", "power-sleep", "power-failed", "sleep-brightness", "sleep-brightness-dim", "sleep-auto", "sleep-auto-policy", "sleep-dimming", "sleep-screen-off", "seat-locked", "seat-delayed", "seat-sleep", "sleep-lock", "sleep-replug", "sleep-renew",
         "sleep-prompt", "sleep-prompt-fallback",
         "sleep-deadline", "sleep-video", "sleep-delayed", "sleep-cycle",
         "sleep-failure", "sleep-early", "sleep-lost", "sleep-no-lock")
IDLE = ("idle-activity", "idle-video", "idle-manual", "idle-rearm", "idle-handoff", "idle-failure")
LOCKS = ("lock", "lock-manager")
LOCK_CYCLES = ("lock-resume", "lock-unplug", "lock-changed", "lock-gap", "lock-retry")
NORMAL_LOCK = ("lock-normal", "lock-menu", "lock-menu-rtl", "lock-menu-keys", "lock-menu-search")
SUPERVISED = (*NORMAL_LOCK, "lock-supervised", "lock-early", "lock-retry", "lock-failure")
FAILURES = {"manager": "Manager", "recover": "Manager", "river": "River",
            "bus": "Bus", "panel-limit": "Panel"}
RESTARTS = {"startup": 1, "recovery-window": 5, "notifications": 1, "notification-list": 1, "lock-manager": 1, "lock": 1, "panel": 1, "panel125": 1, "panel-limit": 2, "recover": 1,
            "documents": 1, "profiles": 1, "chrome": 1, "tray": 2, "reuse": 2,
            "launch-chrome": 1, "launch-firefox": 1, "launch-kwrite": 1}
RESTARTS.update(dict.fromkeys((*FORMS, *QUICK, *LOCK_CYCLES, "lock-supervised", "lock-early", "lock-failure"), 1))
RESTARTS.update(dict.fromkeys(WALKTHROUGH, 2))
RESTARTS.update(dict.fromkeys(("idle-rearm", "idle-handoff", "sleep-lock", "seat-locked"), 1))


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


def fatal_crash(role):
    # The launcher may terminate its client as soon as it detects the loss.
    # Record success only after actually sending the requested signal.
    signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGTERM})
    crash(role)
    DONE.touch()
    signal.pthread_sigmask(signal.SIG_UNBLOCK, {signal.SIGTERM})
    # A fatal failure must end the session even with a waiting client.
    time.sleep(15)
    DONE.unlink()
    raise AssertionError("session still running")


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


def pointer(mouse, x, y, scale, dx=0, dy=0, button="left"):
    coords = [round(v * scale) for v in (x, y, x + dx, y + dy)]
    print(*coords, button, file=mouse.stdin, flush=True)
    assert mouse.stdout.readline() == "sent\n"


def enters(log):
    return len(re.findall(rb"wl_keyboard#\d+\.enter\(", log.read_bytes()))


def open_window(log, args, **extra):
    env = dict(os.environ, WAYLAND_DEBUG="client", **extra)
    with log.open("wb") as trace:
        app = sp.Popen(args, env=env, stdout=sp.DEVNULL, stderr=trace)
    return app


def expect_new_window(log, scale):
    wait("new window received keyboard focus", lambda: enters(log), 22)
    wait("new task active without a click", lambda: buttons(scale, 1))


def windows(by_handle=False, start=0, *, handles=None):
    # Manager replacements and new windows can reuse protocol IDs.
    with PROTOCOL.open("rb") as stream:
        stream.seek(start)
        text = re.split(r'wl_registry#\d+\.bind\(\d+, "river_window_manager_v1"',
                        stream.read().decode(errors="replace"))[-1]
    nodes = re.findall(r"(river_window_v1#\d+)\.get_node\(new id (river_node_v1#\d+)\)", text)
    result = {}
    # A cancelled chooser can reuse its ID. For a dialog family take the
    # latest node for each requested window, including the original owner.
    if handles is None:
        nodes = nodes[-2:]
    else:
        nodes = [(w, n) for w, n in dict(nodes).items() if w in handles]
    for window, node in nodes:
        names = re.findall(window + r'\.app_id\("([^"]+)"', text)
        rects = re.findall(window + r"\.dimensions\((\d+), (\d+)\)", text)
        coords = re.findall(node + r"\.set_position\((-?\d+), (-?\d+)\)", text)
        if not names or not rects or not coords:
            continue
        name = names[-1].lower().split(".")[-1]
        key = window if by_handle else name
        result[key] = (window + ".use_ssd()" in text, *map(int, coords[-1] + rects[-1]))
    return result


def frames():
    rects = windows()
    assert set(rects) == {"firefox", "kwrite"}, rects
    assert not rects["firefox"][0] and rects["kwrite"][0], rects
    return rects


def screenshot(scale):
    shot = sp.check_output(["grim", "-t", "ppm", "-"], timeout=5)
    header = b"P6\n1280 720\n255\n"
    assert shot.startswith(header) and len(shot) == len(header) + 1280 * 720 * 3

    def matches(x, y, tone):
        offset = len(header) + 3 * (round(720 - y * scale) * 1280 + round(x * scale))
        color = (tone,) * 3 if isinstance(tone, int) else tone
        return all(abs(channel - target) <= 2
                   for channel, target in zip(shot[offset:offset + 3], color))

    return matches


def tray_selected():
    # A low-battery notification also covers the caption's background.
    # Wait for the actual keyboard selection on a taskbar button.
    match = screenshot(1)
    selected = (45, 58, 72)
    return match(1250, 75, 35) and any(match(x, 10, selected) for x in range(960, 1230, 4))


def buttons(scale, active, numbered=None, count=2, minimized=None):
    return task_targets(scale, active, numbered, count, minimized) is not None


def task_targets(scale, active, numbered, count=2, minimized=None):
    # As in private.rs, wait for visible task fills before sending input.
    matches = screenshot(scale)
    targets = []
    for i, x in enumerate((320, 470, 685)):
        if x >= 1280 / scale:
            return targets if i >= count else None
        tone = 43 if i < count else 26
        if i == active:
            tone = 62
        elif i == minimized:
            tone = 34
        if not matches(x, 33, tone):
            return None
        if i >= count:
            continue
        if numbered is not None:
            # Count pixels in the badge fill above the digit, away from the title.
            right = next((p for p in range(x, x + 188) if not matches(p, 33, tone)), None)
            if right is None:
                return None
            badge = [p for p in range(right - 32, right - 5) if matches(p, 29, 83)]
            if (len(badge) >= 8) != numbered:
                return None
            if numbered:
                x = badge[len(badge) // 2]
        targets.append(x)
    return targets


def warnings():
    return PROTOCOL.read_bytes().count(b"imperfect frames")


def switch(mouse, logs, scale, numbered=None):
    # The tray can shrink both buttons. Click the actual rendered badges.
    targets = wait("initial task buttons", lambda: task_targets(scale, 1, numbered))
    initial = warnings()
    for i, (x, log) in enumerate(zip(targets, logs)):
        previous = enters(log)
        pointer(mouse, x, (720 / scale) - 22, scale)
        wait(f"new focus in {log}", lambda: enters(log) > previous)
        wait(f"active button {i}", lambda: buttons(scale, i, numbered))
    print(f"Cumulative frame warnings before switches={initial} after={warnings()}", flush=True)


def keyboard_tasks(logs, scale):
    def selected(index):
        matches = screenshot(scale)
        return all(matches(x, 37, (136, 202, 255)) == (i == index)
                   for i, x in enumerate((320, 470)))

    for original, key, commit in [(1, "Left", False), (1, "Left", True), (0, "Right", True)]:
        target = 1 - original
        previous = [enters(log) for log in logs]
        run("wtype", "-M", "logo", "-k", "t", "-m", "logo")
        wait("keyboard selection on active task", lambda: selected(original))
        run("wtype", "-k", key)
        wait("only selected button outlined", lambda: selected(target))
        assert enters(logs[target]) == previous[target]
        run("wtype", "-k", "Return" if commit else "Escape")
        active = target if commit else original
        wait("application keyboard focus", lambda: enters(logs[active]) > previous[active])
        wait("active button after task selection", lambda: buttons(scale, active, True))
        if not commit:
            assert enters(logs[target]) == previous[target]


def reorder_tasks(mouse, logs, scale):
    initial = warnings()
    previous = [enters(log) for log in logs]
    pointer(mouse, 470, 720 / scale - 22, scale, dx=-180)
    wait("dragged active task to first slot", lambda: buttons(scale, 0, True))
    assert [enters(log) for log in logs] == previous

    # Undo with the keyboard. The only move at the first slot precedes Close.
    run("wtype", "-M", "logo", "-k", "t", "-m", "logo")
    wait("selection follows task", lambda: screenshot(scale)(320, 37, (136, 202, 255)))
    run("wtype", "-k", "Menu")
    wait("move menu", lambda: screenshot(scale)(361, 75, 35))
    run("wtype", "-k", "Up", "-k", "Up", "-k", "Return")
    wait("same application regains focus", lambda: enters(logs[1]) > previous[1])
    assert enters(logs[0]) == previous[0]
    print(f"Cumulative frame warnings before moves={initial} after={warnings()}", flush=True)
    switch(mouse, logs, scale, numbered=True)


def toggle_second(mouse, logs, scale, minimize, numbered=None):
    # Require the same River object to be hidden and shown, and check actual
    # keyboard delivery independently of the panel's view of focus.
    before = windows(by_handle=True)
    assert len(before) == 2
    target = next(reversed(before))
    request = target + (".hide()" if minimize else ".show()")
    initial = warnings()
    offset = PROTOCOL.stat().st_size
    active = 0 if minimize else 1
    previous = enters(logs[active])
    pointer(mouse, 470, (720 / scale) - 22, scale)
    wait(request, lambda: request.encode() in PROTOCOL.read_bytes()[offset:])
    wait("focus after task press", lambda: enters(logs[active]) > previous)
    wait("minimized task" if minimize else "restored task",
         lambda: buttons(scale, active, numbered, minimized=1 if minimize else None))
    assert windows(by_handle=True) == before, "press changed window geometry"
    print(f"Cumulative frame warnings before {request}={initial} after={warnings()}", flush=True)
    return before


def scale_output(scale):
    run("wlr-randr", "--output", "HEADLESS-1", "--scale", str(scale))
    dimensions = f"{round(1280 / scale)}, {round(720 / scale)}"
    wait("scale", lambda: re.findall(r"river_output_v1#\d+\.dimensions\(([^)]+)\)",
                                     PROTOCOL.read_text(errors="replace"))[-1] == dimensions)


def verify_gpu(gpu):
    if gpu:
        for role in ("River", "Panel"):
            wait(f"{role} GPU use", lambda: rendered(role, os.stat(gpu).st_rdev))


def open_firefox(profile, log, url="about:blank"):
    profile.mkdir(exist_ok=True)
    (profile / "user.js").write_text(
        'user_pref("browser.shell.checkDefaultBrowser", false);\n'
        'user_pref("browser.aboutwelcome.enabled", false);\n'
        'user_pref("browser.startup.homepage_override.mstone", "ignore");\n')
    return open_window(log, ["firefox", "-offline", "-no-remote", "-new-instance",
                             "-profile", profile, url],
                       GDK_BACKEND="wayland", MOZ_ENABLE_WAYLAND="1")


@contextmanager
def tray_fixture():
    log = Path("tray.log")
    with log.open("w") as output:
        tray = sp.Popen([sys.executable, "-u", "/check/tray.py"], stdout=output)
    try:
        wait("stalled tray owner", lambda: "property stalled" in log.read_text())
        yield tray, log
    finally:
        tray.terminate()
        tray.wait(timeout=5)


def tray_icon(log, scale, attempt, color):
    # The same owner re-registers with each watcher. Require one healthy icon
    # alongside the stalled item, without relying on a fixed clock width.
    wait("tray registration", lambda: log.read_text().count("registered two") == attempt)
    wait("tray timeout",
         lambda: "tray items=2 unavailable=1" in events().rsplit("started Panel ", 1)[1])

    def center():
        matches = screenshot(scale)
        width = round(1280 / scale)
        xs = [x for x in range(width - 220, width) if matches(x, 22, color)]
        if 14 <= len(xs) <= 24:
            return xs[len(xs) // 2]

    return wait(f"one status icon at {scale}x", center)


def open_browser(case, folder, log, url, *, chrome_flags=()):
    if case == "chrome":
        return open_window(log, ["google-chrome-stable", "--ozone-platform=wayland",
                                 f"--user-data-dir={folder}", "--no-first-run",
                                 "--no-default-browser-check", "--disable-background-networking",
                                 *chrome_flags, url])
    return open_firefox(folder, log, url)


def open_instance(case, folder, log, *, fullscreen=False):
    # Local key and blur handlers let the browser acknowledge focus changes
    # without racing a timer or a network.
    if case in ("profiles", "chrome"):
        page = Path("draft.html").absolute()
        page.write_text("""<title>Draft</title><script>
            window.onkeydown = event => {
                if (event.key === "z") document.title = "Draft ready";
                if (event.key === "r") document.title = "Draft";
            };
            window.onblur = () => {
                if (document.title === "Draft ready") document.title = "Draft paused";
            };
        </script>""")

        if fullscreen:
            with page.open("a") as markup:
                markup.write("<style>html{background:#2878a0}</style>")
        return open_browser(case, folder, log, page.as_uri())
    path = folder / "Draft.txt"
    if not path.exists():
        folder.mkdir()
        path.write_text("Original\n")
    return open_window(log, ["kwrite", path], QT_QPA_PLATFORM="wayland")


def attribute(log, name):
    values = re.findall(rf'xdg_toplevel#\d+\.set_{name}\("([^"]+)"\)',
                        log.read_text(errors="replace"))
    return values[-1] if values else None


def walkthrough(case, mouse, gpu, tray_log):
    # The two KWrite tasks look identical. Check the actual files and the
    # local browser page independently of the panel's idea of focus.
    first, second = Path("one").absolute(), Path("two").absolute()
    logs = {folder: folder.with_suffix(".log") for folder in (first, second)}
    editors = []
    for folder, log in logs.items():
        editors.append(open_instance("documents", folder, log))
        wait("new editor active", lambda: enters(log)
             and buttons(1, len(editors) - 1, count=len(editors)))
    title = wait("first editor title", lambda: attribute(logs[first], "title"))
    wait("duplicate titles", lambda: attribute(logs[second], "title") == title)
    browser_log = Path("browser.log")
    browser = open_instance(case, Path("profile").absolute(), browser_log)
    wait("local browser page", lambda: "Draft" in (attribute(browser_log, "title") or ""), 22)
    original_title = attribute(browser_log, "title")
    wait("browser active", lambda: enters(browser_log) and buttons(1, 2, count=3))
    pointer(mouse, 320, 698, 1)
    wait("first document selected", lambda: buttons(1, 0, count=3))
    expected = {folder: "Original\n" for folder in logs}

    def save(folder, key):
        expected[folder] = key + expected[folder]
        run("wtype", "-k", "Home", "-k", key, "-M", "ctrl", "-k", "s", "-m", "ctrl")
        wait("edit saved in the intended document", lambda: all(
            (f / "Draft.txt").read_text() == content for f, content in expected.items()))
        wait("matching titles after save", lambda: attribute(logs[folder], "title") == title)

    def task(key, recipient, restore=False):
        before = enters(recipient)
        run("wtype", "-M", "logo", "-k", "t", "-m", "logo")
        wait("visible keyboard selection", lambda: selected_task(scale))
        run("wtype", "-k", key)
        if restore and scale == 2:
            wait("minimized task in overflow list", lambda: minimized_row(scale))
        run("wtype", "-k", "Return")
        wait(f"keyboard focus in {recipient.name}", lambda: enters(recipient) > before)

    green, blue = (20, 190, 90), (35, 125, 235)
    for restart, scale in enumerate((1.25, 2), 1):
        scale_output(scale)
        color = green if restart == 1 else blue
        tray_icon(tray_log, scale, restart, color)
        left, right = (320, 500) if scale == 1.25 else (240, 380)
        y = 720 / scale - 22

        def pair(a, b):
            def visible():
                match = screenshot(scale)
                return match(left, 33, a) and match(right, 33, b)
            wait(f"document fills {a} and {b} at {scale}x", visible)

        pair(62, 43)
        before = enters(logs[first])
        run("wtype", "-M", "alt", "-k", "F1", "-m", "alt")
        wait("launcher with stalled tray", lambda: screenshot(scale)(10, 70, 35))
        run("wtype", "kwrite")
        wait("selected menu result", lambda: screenshot(scale)(FIRST_RESULT, first_result(scale), (45, 58, 72)))
        run("wtype", "-k", "Escape", "-k", "Escape")
        wait("focus after search", lambda: enters(logs[first]) > before)
        save(first, "a")
        task("End", browser_log)
        run("wtype", "-k", "z")
        wait("key reached browser", lambda: "Draft ready" in attribute(browser_log, "title"))
        run("wtype", "-k", "r")
        wait("browser title reset", lambda: attribute(browser_log, "title") == original_title)
        task("Home", logs[first])
        pair(62, 43)
        pointer(mouse, right, y, scale)
        pair(43, 62)
        pointer(mouse, right, y, scale)
        pair(62, 34)
        pointer(mouse, right, y, scale, dx=left - right)
        pair(34, 62)
        first, second = second, first
        crash("Panel")
        wait("panel replacement", lambda: f"panel=44 restart={restart}" in events())
        x = tray_icon(tray_log, scale, restart + 1, color)
        pair(34, 62)
        verify_gpu(gpu)
        pointer(mouse, x, y, scale)
        wait("one tray activation", lambda: tray_log.read_text().count("activated ") == restart)
        run("wtype", "-M", "logo", "-k", "d", "-m", "logo")
        pair(34, 34)
        run("wtype", "-M", "logo", "-k", "d", "-m", "logo")
        pair(34, 62)
        task("Home", logs[first], restore=True)
        pair(62, 43)
        save(first, "b")
        assert "count=4" not in events() and browser.poll() is None
        print(f"Walkthrough {case} scale={scale} restored={first.name} restart={restart}", flush=True)
    assert all(editor.poll() is None for editor in editors)
    assert tray_log.read_text().count("activated ") == 2


def selected_task(scale):
    match = screenshot(scale)
    return any(match(x, 37, (136, 202, 255)) for x in (240, 320, 380, 470, 685)
               if x < 1280 / scale)


def minimized_row(scale):
    # Three rows fit on a single page. Look for the short dash at the
    # leading edge of the first selected row, independent of the clock width.
    match = screenshot(scale)
    start = next((x for x in range(160, 420) if match(x, 194, (45, 58, 72))), None)
    # The Enter key hint replaces the page buttons on a one-page list.
    if start is None or not any(match(x, 226, 62) for x in range(start + 148, start + 196)):
        return False
    # The dash is centered on the text line, just above the row midpoint.
    return any(
        all(match(x, y, 190) for x in range(start + 10, start + 16))
        for y in range(193, 197))


def resize_title(mouse, scale, x, y, width, pointer_scale=None):
    # Capture the title while the pointer is still down. The right side of the
    # crop exposes the wallpaper as the window shrinks. Measure the run of
    # neutral title pixels above the lettering, independent of the desktop.
    region = f"{x},{y - 34} {width}x32"

    def sample():
        data = sp.check_output(["grim", "-g", region, "-s", str(scale), "-t", "ppm", "-"],
                               timeout=5)
        magic, size, depth, pixels = data.split(b"\n", 3)
        w, h = map(int, size.split())
        assert magic == b"P6" and depth == b"255" and len(pixels) == w * h * 3
        stride = w * 3
        ink = b"".join(pixels[row:row + round(200 * scale) * 3]
                       for row in range(0, len(pixels), stride))
        row = pixels[stride:2 * stride]
        span = next((x for x in range(200, w)
                     if row[x*3:x*3+3] != row[300:303]), w)
        return ink, span

    # Output geometry can change one frame before the new text raster arrives.
    # Establish the resting image before pressing, then compare every sample.
    def ready():
        ink, span = sample()
        if (max(ink) > 150 and span == round(width * scale)
                and sample() == (ink, span)):
            return ink, span

    original, full = wait("stable painted title", ready)
    assert width > 400, f"expected room to resize the editor, got {width}"
    factor = pointer_scale or scale
    right = x + width + 2
    start, end, row = (round(v * factor) for v in
                       (right, right - min(320, width - 280), y + 40))
    print(start, row, end, row, "sweep", file=mouse.stdin, flush=True)
    assert mouse.stdout.readline() == "held\n"
    widths = set()
    count = 0
    while not select.select([mouse.stdout], [], [], 0)[0]:
        ink, span = sample()
        assert ink == original, f"title changed during drag at {scale}x, span {span}"
        widths.add(span)
        count += 1
    assert mouse.stdout.readline() == "sent\n"
    assert len(widths) >= 5 and full - min(widths) > 80 * scale, (full, widths)
    wait("restored title and width", lambda: sample() == (original, full))
    print(f"Rapid resize {scale}x: {count} samples, {len(widths)} visible widths", flush=True)


def snap_pair(case, gpu):
    log = Path("editor.log")
    editor = open_instance("documents", Path("editor").absolute(), log)
    wait("editor focus", lambda: enters(log) and len(windows(True)) == 1)
    editor_id, = windows(True)
    original = windows(True)[editor_id]

    def shortcut(key):
        run("wtype", "-s", "150", "-M", "logo", "-k", key, "-m", "logo")

    shortcut("Left")
    wait("editor on left", lambda: windows(True)[editor_id] == (True, 4, 36, 632, 636))
    page = Path("browser.log")
    browser = open_instance(case, Path("browser").absolute(), page)
    expect_new_window(page, 1)
    wait("browser page", lambda: "Draft" in (attribute(page, "title") or ""))
    browser_id, = set(windows(True)) - {editor_id}
    verify_gpu(gpu)
    shortcut("Right")

    # Resizing the output while snapped must recompute both sides, including
    # at fractional scale. Each reported rectangle excludes any server frame.
    for width, height, options in [
        (1280, 676, []),
        (1279, 676, ["--custom-mode", "1279x720"]),
        (1023, 532, ["--scale", "1.25"]),
        (1280, 676, ["--custom-mode", "1280x720", "--scale", "1"]),
    ]:
        if options:
            run("wlr-randr", "--output", "HEADLESS-1", *options)
        middle = width // 2
        pair = {editor_id: (True, 4, 36, middle - 8, height - 40),
                browser_id: (False, middle, 0, width - middle, height)}
        wait(f"adjacent frames at {width}", lambda: windows(True) == pair)
        print("Joined", case, width, "at", middle, flush=True)
    shortcut("Left")
    wait("browser on left", lambda: windows(True)[browser_id] == (False, 0, 0, 640, 676))
    shortcut("Right")
    wait("browser on right again", lambda: windows(True) == pair)
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert browser.wait(timeout=10) == 0
    wait("editor refocused", lambda: enters(log) >= 2)
    shortcut("Up")
    wait("editor maximized", lambda: windows(True)[editor_id] == (True, 4, 36, 1272, 636))
    shortcut("Down")
    wait("original editor rectangle", lambda: windows(True)[editor_id] == original)
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert editor.wait(timeout=10) == 0


def document_and_browser(case, gpu, fullscreen=False):
    doc = Path("editor").absolute()
    editor_log, browser_log = Path("editor.log"), Path("browser.log")
    editor = open_instance("documents", doc, editor_log)
    wait("editor ready", lambda: enters(editor_log) and buttons(1, 0, count=1))
    browser = open_instance(case, Path("profile").absolute(), browser_log, fullscreen=fullscreen)
    wait("local browser page", lambda: "Draft" in (attribute(browser_log, "title") or ""), 22)
    wait("browser ready", lambda: enters(browser_log) and buttons(1, 1))
    verify_gpu(gpu)
    return doc, editor, browser, editor_log, browser_log


@contextmanager
def switch_keyboard(program="/check/switch"):
    with sp.Popen([program], stdin=sp.PIPE, stdout=sp.PIPE, text=True) as keyboard:
        def key(*names):
            for name in names:
                print(name, file=keyboard.stdin, flush=True)
                assert keyboard.stdout.readline() == "sent\n", name

        yield key
        keyboard.stdin.close()
        assert keyboard.wait(timeout=5) == 0


def switch_windows(case, mouse, gpu, key):
    doc, editor, browser, editor_log, browser_log = document_and_browser(case, gpu, True)
    _, browser_id = windows(True)

    def overlay(visible):
        # Two rows even with the document's save dialog open.
        matches = screenshot(1)
        return matches(420, 334, (136, 202, 255)) == visible

    def choose(reverse=False, cancel=None):
        key("back" if reverse else "next")
        wait("visible Alt+Tab selection", lambda: overlay(True))
        if cancel:
            if cancel == "Shift+Escape":
                key("alt-shift")
            key("cancel")
            wait("Escape removed the switcher before release", lambda: overlay(False))
        key("release")
        wait("switcher dismissed", lambda: overlay(False))

    def page_key():
        key("position-z")
        wait("page received typing", lambda: "Draft ready" in attribute(browser_log, "title"))
        reset_page()

    def reset_page():
        key("r")
        wait("page reset", lambda: "Draft ready" not in attribute(browser_log, "title"))

    run("wtype", "-k", "F11")
    wait("fullscreen page", lambda: windows(True)[browser_id][-2:] == (1280, 720)
         and screenshot(1)(640, 18, (40, 120, 160)))
    before = enters(browser_log)
    choose(cancel="Escape")
    assert screenshot(1)(640, 18, (40, 120, 160)) and enters(browser_log) == before
    page_key()
    choose()
    wait("editor after fullscreen", lambda: buttons(1, 0))
    run("wtype", "-k", "Home", "-k", "a")
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    wait("KWrite prompt", lambda: buttons(1, 2, count=3))
    choose(reverse=True)
    wait("browser above save prompt", lambda: buttons(1, 1, count=3))
    page_key()
    choose()
    wait("resumed save prompt", lambda: buttons(1, 2, count=3))
    before = enters(editor_log)
    run("wtype", "-k", "Escape")
    wait("prompt returned to document", lambda: enters(editor_log) > before and buttons(1, 0))
    pointer(mouse, 320, 698, 1)
    wait("editor minimized", lambda: buttons(1, 1, minimized=0))

    def page_top():
        _, x, y, width, height = windows(True)[browser_id]
        matches = screenshot(1)
        return next((row for row in range(min(height, 300))
                     if matches(x + width // 2, 720 - y - row, (40, 120, 160))), None)

    before = enters(browser_log)
    top = wait("windowed page", page_top)

    def delivered(start):
        # Firefox can bind multiple keyboards. Collapse duplicate reports of
        # one event by serial. Only inspect this disposable browser's trace.
        trace = browser_log.read_bytes()[start:]
        assert not re.search(rb"wl_keyboard#\d+\.leave\(", trace), "browser lost focus"
        events = re.findall(rb"wl_keyboard#\d+\.key\((\d+), \d+, (\d+), ([01])\)", trace)
        return [(int(code), int(down)) for _, code, down in dict.fromkeys(events)]

    # Calibrate against a real standalone Alt press and release. An
    # unresponsive page or arbitrary changed toolbar is not a menu result.
    start = browser_log.stat().st_size
    key("alt", "release")
    alt = [(56, 1), (56, 0)]  # Left Alt down and up.
    wait("standalone Alt reached browser", lambda: delivered(start) == alt)
    menu_top = None
    if case == "profiles":
        def menu():
            row = page_top()
            return row if row and row > top + 15 else None

        menu_top = wait("standalone Alt showed Firefox menu", menu)
        print(f"Standalone Alt moved the page from row {top} to {menu_top}", flush=True)
        key("cancel")
        wait("standalone Alt menu dismissed", lambda: page_top() == top)
    page_key()

    # Keep the same keyboard through the switch and the first page key.
    # A delivered Z can still be consumed by the browser's own menu.
    for reverse, cancel in [(False, "Escape"), (False, "Shift+Escape"), (True, "Escape")]:
        action = ("Alt+Shift+Tab" if reverse else "Alt+Tab") + " then " + cancel
        start = browser_log.stat().st_size
        choose(reverse=reverse, cancel=cancel)
        wait("editor still minimized", lambda: buttons(1, 1, minimized=0))
        key("position-z")
        wait("browser got Z release", lambda: (44, 0) in delivered(start))
        keys = delivered(start)
        # Linux keycodes for Escape, Tab and Z on the same US keyboard.
        assert not any(code in (1, 15) for code, _ in keys), (action, keys)
        assert keys[-2:] == [(44, 1), (44, 0)] and keys.count((44, 1)) == 1, (action, keys)

        def response():
            if "Draft ready" in attribute(browser_log, "title"):
                return "page"
            if menu_top is not None and page_top() == menu_top:
                return "menu"
            return None

        if wait("page key or visible Firefox menu bar", response) == "menu":
            assert not reverse and cancel == "Escape" and keys[:-2] == alt, (action, keys)
            print("DEGRADED Firefox menu bar after Alt+Tab cancellation, second Escape required", flush=True)
            key("cancel")
            wait("page after Escape", lambda: page_top() == top)
            page_key()
        else:
            print(f"{action} delivered the first page key", flush=True)
            reset_page()
        assert enters(browser_log) == before, "browser focus moved during cancellation"
    choose()
    wait("editor restored", lambda: buttons(1, 0))
    run("wtype", "-k", "b", "-M", "ctrl", "-k", "s", "-m", "ctrl")
    wait("edits before and after switching", lambda: (doc / "Draft.txt").read_text() == "abOriginal\n")
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert editor.wait(timeout=10) == 0
    wait("browser after editor closes", lambda: buttons(1, 0, count=1))
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert browser.wait(timeout=10) == 0


def panel_state(active, count, workspace="One"):
    states = re.findall(r"panel (?:update|snapshot) count=(\d+) focus=(\d+) "
                        r"revision=\d+ workspace=(\w+)", events())
    focus = 0 if active is None else active + 1
    return states and states[-1] == (str(count), str(focus), workspace)


def fits_frame(rect, left, right, bottom):
    ssd, x, y, w, h = rect
    return (ssd and w > 0 and h > 0 and x >= left + 4 and y >= 36
            and x + w + 4 <= right and y + h + 4 <= bottom)


def screen_tone(x, y, tone):
    # Use global logical coordinates even when the displays have different scales.
    region = f"{x},{y} 3x3"
    data = sp.check_output(["grim", "-g", region, "-s", "1", "-t", "ppm", "-"], timeout=5)
    assert data.startswith(b"P6\n3 3\n255\n")
    color = (tone,) * 3 if isinstance(tone, int) else tone
    return all(abs(channel - target) <= 2 for channel, target in zip(data[-15:-12], color))


def active_title(rect):
    # Center pixel of the RGB crop, just to the left of the close button.
    _, x, y, w, _ = rect
    return screen_tone(x + w - 44, y - 19, 26)


def unplug_dialogs(secondary, family, width, height, *, count, workspace, shrink=False,
                   cycle_keyboard=False):
    run("wlr-randr", "--output", secondary, "--on", "--custom-mode", "1280x720@75Hz",
        "--scale", "1.25", "--pos", f"{width},0")
    outputs = json.loads(sp.check_output(["wlr-randr", "--json"], timeout=5))
    modes = {o["name"]: (o["scale"], m["refresh"]) for o in outputs if o["enabled"]
             for m in o["modes"] if m["current"]}
    assert modes.get(secondary) == (1.25, 75), modes
    (scale, rate), = [mode for name, mode in modes.items() if name != secondary]
    assert round(rate) == 60, modes
    print(f"Moving dialog from {scale:g}x at {rate:g} Hz to 1.25x at 75 Hz", flush=True)

    def together(left, right, bottom):
        frames = windows(True, handles=family)
        # The last member of this family is the focused prompt. Wait for
        # a painted title on the destination before removing that output.
        if (frames.keys() == set(family) and panel_state(count - 1, count, workspace)
                and all(fits_frame(rect, left, right, bottom) for rect in frames.values())
                and active_title(frames[family[-1]])):
            return frames

    # The removable keyboard must be used successfully before it disappears.
    # Closing the helper destroys its Wayland keyboard and waits for River.
    with (switch_keyboard() if cycle_keyboard else nullcontext()) as external:
        if external:
            external("send-right")
        else:
            run("wtype", "-M", "logo", "-M", "shift", "-k", "Right", "-m", "shift", "-m", "logo")
        moved = wait("family on secondary", lambda: together(width, width + 1024, 576))
    remove = ["wlr-randr", "--output", secondary, "--off"]
    if shrink:
        # Force a second correction on unplug. Only change the other
        # headless output in the private runner, never a physical panel.
        assert modes.get("HEADLESS-1") == (1, 60) and secondary == "HEADLESS-2"
        remove.extend(["--output", "HEADLESS-1", "--scale", "1.25"])
        width, height = 1024, 576
    run(*remove)
    restored = wait("family above surviving taskbar", lambda: together(0, width, height - 44))
    if shrink:
        scale_output(1)
    return moved, restored


def reconnect_save_as(secondary, width, restored, confirmation):
    # The survivor's old frame and focus could pass every check before the
    # manager even sees the new output. Require a fresh render at the new size.
    assert secondary == "HEADLESS-2"
    start = PROTOCOL.stat().st_size
    run("wlr-randr", "--output", secondary, "--on", "--custom-mode", "1920x1080@120Hz",
        "--scale", "2", "--pos", f"{width},0")

    def rendered_pair():
        with PROTOCOL.open("rb") as stream:
            stream.seek(start)
            return re.search(rb"river_output_v1#\d+\.dimensions\(960, 540\).*?"
                             rb"river_window_manager_v1#\d+\.render_finish\(\)", stream.read(), re.S)

    wait("manager rendered the reconnected output", rendered_pair)
    outputs = json.loads(sp.check_output(["wlr-randr", "--json"], timeout=5))
    (output,) = [o for o in outputs if o["name"] == secondary and o["enabled"]]
    (mode,) = [m for m in output["modes"] if m["current"]]
    assert (mode["width"], mode["height"], mode["refresh"], output["scale"]) == (1920, 1080, 120, 2)
    assert output["position"] == {"x": width, "y": 0}
    # Fourth task highlighted on the surviving bar, and no bar at the same
    # height above the bottom of the newly attached output.
    wait("one bar with overwrite selected", lambda: screen_tone(875, 687, 62)
         and not screen_tone(width + 320, 540 - 33, 26))
    frames = windows(True, handles=restored)
    assert frames == restored, ("reconnect displaced Save As", restored, frames)
    assert panel_state(3, 4) and active_title(frames[confirmation]), "overwrite lost focus"
    print("Reconnect at 2x and 120 Hz preserved all three frames and overwrite focus", flush=True)


def save_as(mouse, gpu, key, width=1280, height=720, *, secondary=None, cycle_keyboard=False):
    # Identical basenames, different files and separate KWrite processes.
    other, source = Path("other").absolute(), Path("source").absolute()
    other_log, source_log = Path("other.log"), Path("source.log")
    other_editor = open_instance("documents", other, other_log)
    wait("other editor ready", lambda: enters(other_log) and buttons(1, 0, count=1))
    editor = open_instance("documents", source, source_log)
    expect_new_window(source_log, 1)
    verify_gpu(gpu)
    _, owner = windows(True)
    original, copy = source / "Draft.txt", source / "copy.txt"
    existing = source / "existing.txt"
    existing.write_text("Keep\n")

    def focus(label, active, count, action, *, reconnected=False):
        # The chooser and its confirmation share the editor's Wayland
        # connection. Require a new keyboard enter and the right active task.
        log = other_log if active == 0 else source_log
        before = enters(log)
        action()
        wait(label, lambda: enters(log) > before and panel_state(active, count))
        if reconnected:
            # The chooser must get the keyboard back while both outputs
            # are still active. Then return to the single-output capture.
            wait("chooser active after reconnect", lambda: screen_tone(685, 687, 62))
            run("wlr-randr", "--output", secondary, "--off")
        # The fixed pixel samples only cover the first three buttons.
        if count <= 3:
            wait(label + " on taskbar", lambda: buttons(1, active, count=count))

    def dialog(label, parent, count, shortcut):
        start = PROTOCOL.stat().st_size
        focus(label, count - 1, count, lambda: key(shortcut))
        (handle, rect), = wait(label + " frame", lambda: windows(True, start)).items()
        assert f"{handle}.parent({parent})".encode() in PROTOCOL.read_bytes()[start:], label
        assert fits_frame(rect, 0, width, height - 44), rect
        return handle

    def filename(name):
        run("wtype", "-M", "ctrl", "-k", "a", "-m", "ctrl", name)

    def switch():
        key("next", "release")

    def edit_other(letter, expected):
        key(letter, "save")
        wait("other edit saved", lambda: (other / "Draft.txt").read_text() == expected)

    final_other = "cbcOriginal\n" if cycle_keyboard else "ccOriginal\n"
    key("a")
    for cancel in (True, False):
        chooser = dialog("Save As", owner, 3, "save-as")
        if not cancel:
            filename(existing.name)
            confirmation = dialog("overwrite confirmation", chooser, 4, "enter")
            focus("away from overwrite", 0, 4, switch)
            focus("overwrite resumed", 3, 4, switch)
            if cycle_keyboard:
                assert secondary == "HEADLESS-2"
                start = PROTOCOL.stat().st_size
            if secondary:
                _, restored = unplug_dialogs(secondary, (owner, chooser, confirmation),
                                             width, height, count=4, workspace="One",
                                             cycle_keyboard=cycle_keyboard)
                if cycle_keyboard:
                    # Exercise the surviving keyboard while the other display is absent.
                    focus("other document after unplug", 0, 4, switch)
                    edit_other("b", "cbOriginal\n")
                    focus("overwrite after unplug", 3, 4, switch)
                reconnect_save_as(secondary, width, restored, confirmation)
            # One Escape from the replacement keyboard must dismiss the warning.
            with (switch_keyboard() if cycle_keyboard else nullcontext(key)) as dismiss:
                focus("overwrite declined", 2, 3, lambda: dismiss("cancel"),
                      reconnected=secondary is not None)
            if cycle_keyboard:
                # Count only the removable devices, between the two wtype filename edits.
                with PROTOCOL.open("rb") as stream:
                    stream.seek(start)
                    changes = re.findall(rb"zwp_virtual_keyboard(?:_manager)?_v1#\d+\."
                                         rb"(create_virtual_keyboard|destroy)\(", stream.read())
                assert changes == [b"create_virtual_keyboard", b"destroy"] * 2, changes
                print("Surviving keyboard saved the edit, replacement keyboard declined overwrite", flush=True)
            assert existing.read_text() == "Keep\n"

        # The pending filename must survive a switch and a real edit elsewhere.
        filename("cancel.txt" if cancel else copy.name)
        focus("other document", 0, 3, switch)
        edit_other("c", "cOriginal\n" if cancel else final_other)
        focus("owner resumed Save As", 2, 3, lambda: pointer(mouse, 500, 698, 1))
        focus("back in editor", 1, 2, lambda: key("cancel" if cancel else "enter"))
        assert original.read_text() == "Original\n"
        assert not (source / "cancel.txt").exists()
        if cancel:
            assert not copy.exists()
            key("b")

    wait("copy contains both edits", lambda: copy.is_file() and copy.read_text() == "abOriginal\n")
    key("c", "save")
    wait("further edit saved in copy", lambda: copy.read_text() == "abcOriginal\n")
    focus("other editor after close", 0, 1, lambda: key("close"))
    assert editor.wait(timeout=8) == 0
    key("close")
    assert other_editor.wait(timeout=8) == 0
    assert original.read_text() == "Original\n" and existing.read_text() == "Keep\n"
    assert (other / "Draft.txt").read_text() == final_other
    print("Save As resumed, overwrite declined, edits saved in the intended files", flush=True)


def authentication(case, mouse, gpu, key):
    # Use a real browser prompt with a fresh profile in the isolated network.
    import http.server
    import threading

    challenged = threading.Event()
    submitted = threading.Event()

    class Page(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            if "Authorization" in self.headers:
                submitted.set()
                self.send_error(403)
            elif self.path == "/protected":
                self.send_response(401)
                self.send_header("WWW-Authenticate", 'Basic realm="Evergreen test"')
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                challenged.set()
            elif self.path == "/":
                self.send_response(200)
                self.send_header("Content-Type", "text/html")
                self.end_headers()
                self.wfile.write(b"""<title>Auth pending</title>
                <style>html { background: #2878a0 }</style>
                <script>
                onload = async () => {
                    const reply = await fetch('/protected');
                    if (reply.status !== 401) return;
                    document.title = 'Auth cancelled';
                    onkeydown = e => {
                        document.title = 'Page key ' + e.key;
                        onkeydown = null;
                    };
                };
                </script>""")
            else:
                self.send_error(404)

    @contextmanager
    def site():
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                yield f"http://127.0.0.1:{server.server_port}/"
            finally:
                server.shutdown()

    doc = Path("editor").absolute()
    editor_log, browser_log = Path("editor.log"), Path("browser.log")
    editor = open_instance("documents", doc, editor_log)
    wait("editor ready", lambda: enters(editor_log) and buttons(1, 0, count=1))

    def title():
        return attribute(browser_log, "title") or ""

    def page_matches(*, prompt):
        # The prompt sits over the upper center and dims the blue page on
        # either side. Sample relative to the browser in logical pixels.
        rects = windows(True)
        if len(rects) != 2:
            return False
        _, x, y, width, _ = list(rects.values())[-1]
        region = f"{x + width // 2 - 300},{y + 200} 601x1"
        strip = sp.check_output(["grim", "-g", region, "-s", "1", "-t", "ppm", "-"], timeout=5)
        header = b"P6\n601 1\n255\n"
        assert strip.startswith(header) and len(strip) == len(header) + 601 * 3
        row = strip[len(header):]
        left, middle, right = row[:3], row[300 * 3:301 * 3], row[-3:]

        def difference(a, b):
            return max(abs(x - y) for x, y in zip(a, b))

        if prompt:
            return (difference(left, right) <= 2 and left[0] < left[1] < left[2] < 150
                    and difference(left, middle) > 40)
        return all(difference(pixel, (40, 120, 160)) <= 2 for pixel in (left, middle, right))

    with site() as url:
        start = PROTOCOL.stat().st_size
        browser = open_browser(case, Path("profile").absolute(), browser_log, url)
        assert challenged.wait(22), "browser did not request the protected resource"
        wait("browser ready", lambda: enters(browser_log) and buttons(1, 1))
        verify_gpu(gpu)
        wait("visible challenge", lambda: "Auth pending" in title() and page_matches(prompt=True))
        before = enters(editor_log)
        pointer(mouse, 320, 698, 1)
        wait("editor above prompt", lambda: enters(editor_log) > before and buttons(1, 0))
        key("c", "save")
        wait("editor received key", lambda: (doc / "Draft.txt").read_text() == "cOriginal\n")
        before = enters(browser_log)
        pointer(mouse, 500, 698, 1)
        wait("browser resumed", lambda: enters(browser_log) > before and buttons(1, 1))
        wait("challenge on return", lambda: "Auth pending" in title() and page_matches(prompt=True))
        key("cancel")
        wait("challenge cancelled", lambda: "Auth cancelled" in title() and page_matches(prompt=False))
        key("b")
        wait("page received next key", lambda: "Page key b" in title())
        # Catch even a short-lived extra task that could escape the bar samples.
        nodes = re.findall(rb"river_window_v1#\d+\.get_node\(", PROTOCOL.read_bytes()[start:])
        assert len(nodes) == 1, "expected one browser window including its prompt"
        key("close")
        assert browser.wait(timeout=10) == 0
    assert not submitted.is_set(), "unexpected authentication attempt"
    wait("editor after browser closes", lambda: buttons(1, 0, count=1))
    key("close")
    assert editor.wait(timeout=10) == 0


@contextmanager
def picker_calls():
    # Only method headers, on this launcher's disposable D-Bus.
    trace = Path("picker.log")
    with trace.open("w") as output:
        monitor = sp.Popen([
            "stdbuf", "-oL", "dbus-monitor", "--session", "--profile",
            "type=method_call,interface=org.freedesktop.portal.FileChooser,member=OpenFile",
            "type=method_call,interface=org.freedesktop.impl.portal.FileChooser,member=OpenFile",
        ], stdout=output)
    try:
        wait("picker monitor", lambda: "NameLost" in trace.read_text())
        yield trace
    finally:
        monitor.terminate()
        monitor.wait(timeout=5)


def browser_form(case, key, fixtures=Path("/check"), *, mouse=None, picker="gtk"):
    # The host and real users' clipboards stay outside this disposable session.
    private = mouse is not None  # Only the private 1280x720 case owns a lock fixture.
    home = Path.cwd()
    assert home.parent.parent == Path("/tmp") and home.parent.name.startswith("evergreen-session-")
    downloads = home / "Downloads"
    downloads.mkdir()
    config = home / ".config"
    config.mkdir(exist_ok=True)
    portals = config / "xdg-desktop-portal"
    portals.mkdir()
    (portals / "portals.conf").write_text(
        f"[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.FileChooser={picker}\n")
    (config / "user-dirs.dirs").write_text('XDG_DOWNLOAD_DIR="$HOME/Downloads"\n')
    with Path("/tmp/qqq").open("x") as attachment:
        attachment.write("Attachment ✓\n")
    doc = home / "editor"
    doc.mkdir()
    source = doc / "Draft.txt"
    source.write_text("Café — 東京 🌲\nSecond line")
    edit_log, log, picture_log = map(Path, ("editor.log", "browser.log", "image.log"))

    def stage(name):
        try:
            wait("form " + name, lambda: "Form " + name in (attribute(log, "title") or ""), 14)
        except AssertionError:
            print("Last form title", attribute(log, "title"), flush=True)
            raise
        print("Form", name, flush=True)

    def copy(trace):
        start = trace.stat().st_size
        key("copy")
        wait("clipboard offered", lambda: re.search(
            # Qt uses the protocol of clipboard managers.
            rb"data_(control_)?device(_v1)?#\d+\.set_selection\((wl|zwlr)_data_", trace.read_bytes()[start:]))

    editor = open_instance("documents", doc, edit_log)
    wait("editor ready", lambda: enters(edit_log) and panel_state(0, 1))
    key("all")
    copy(edit_log)
    browser = open_browser(case, home / "profile", log, (fixtures / "form.html").as_uri())
    stage("ready")
    wait("browser focused", lambda: enters(log) and panel_state(1, 2))
    if private:
        # Find the field itself. Browser toolbar heights vary by profile.
        def field():
            frame = sp.check_output(["grim", "-t", "ppm", "-"], timeout=5)
            pixels = frame.removeprefix(b"P6\n1280 720\n255\n")
            assert len(pixels) == 1280 * 720 * 3
            start = pixels.find(bytes.fromhex("216954") * 80)
            if start >= 0:
                y, x = divmod(start // 3, 1280)
                return x + 40, y + 25

        pointer(mouse, *wait("focused draft painted", field), 1)
        stage("clicked")
    key("a")
    stage("first letter")
    key("enter", "b")
    stage("typed")
    key("paste")
    stage("text")

    if private:
        _, browser_id = windows(True)
    picture = open_window(picture_log, [sys.executable, "-I", fixtures / "image-clipboard.py"],
                          GDK_BACKEND="wayland")
    wait("image source", lambda: enters(picture_log) and panel_state(2, 3))
    copy(picture_log)
    before = enters(log)
    key("next", "release")
    wait("back to form", lambda: enters(log) > before and panel_state(1, 3))
    wait("PNG offer", lambda: b'.offer("image/png")' in log.read_bytes())
    key("paste")
    stage("image")
    picture.terminate()
    picture.wait(timeout=5)
    wait("image source closed", lambda: panel_state(1, 2))

    with picker_calls() as calls:
        for cancel in (True, False):
            start = PROTOCOL.stat().st_size if private else 0
            before = enters(log)
            key("f8")
            wait("file picker", lambda: panel_state(2, 3))
            if private:
                wait("chooser parent", lambda: f".parent({browser_id})".encode() in PROTOCOL.read_bytes()[start:])
            if cancel:
                key("cancel")
            else:
                key("path", "slash", "t", "m", "p", "slash", "q", "q", "q", "enter")
            wait("focus back from picker", lambda: enters(log) > before and panel_state(1, 2))
            stage("cancelled" if cancel else "attached")
            if cancel:
                key("x")
                stage("returned")

        backend = "org.freedesktop.impl.portal.desktop." + picker
        owner = sp.check_output([
            "dbus-send", "--session", "--print-reply=literal", "--dest=org.freedesktop.DBus",
            "/org/freedesktop/DBus", "org.freedesktop.DBus.GetNameOwner", f"string:{backend}",
        ], text=True, timeout=5).strip()
        messages = [line.split() for line in calls.read_text().splitlines() if line.startswith("mc")]
        portal = "org.freedesktop.portal.FileChooser"
        implementation = "org.freedesktop.impl.portal.FileChooser"
        assert [m[-2] for m in messages] == [portal, implementation] * 2, messages
        assert owner.startswith(":") and all(m[4] in (backend, owner) for m in messages[1::2]), messages
        print("Verified both OpenFile calls via", picker, flush=True)
    if private:
        lock = runpy.run_path("/check/lock.py")
        before = enters(log)
        with lock["cycle"]():
            wait("locked", lambda: panel_state(None, 0))
            crash("Panel")
            wait("panel replacement", lambda: "panel=44 restart=1" in events())
            lock["covered"]("HEADLESS-1", (1280, 720), lock["BLACK"])
        wait("draft after unlock", lambda: enters(log) > before and panel_state(1, 2))
    key("position-z")
    stage("resumed")
    expected = ("a\nb" + source.read_text() + "xz").encode()
    key("all")
    copy(log)
    before = enters(edit_log)
    key("next", "release")
    wait("editor resumed", lambda: enters(edit_log) > before and panel_state(0, 2))
    key("all", "paste", "save")
    wait("round trip into KWrite", lambda: source.read_bytes() in (expected, expected + b"\n"))
    print("Verified clipboard round trip", flush=True)
    before = enters(log)
    key("close")
    assert editor.wait(timeout=8) == 0
    wait("browser surviving", lambda: enters(log) > before and panel_state(0, 1))
    key("f9")
    target = downloads / "Draft.txt"
    wait("exact saved download", lambda: target.exists() and target.read_bytes() == expected, 15)
    wait("only the finished download", lambda: list(downloads.iterdir()) == [target])
    print("Verified download", flush=True)
    # Dismiss transient download UI and prove the page can receive input
    # again before closing. A file can be complete before the UI settles.
    key("cancel", "r")
    stage("after download")
    key("close")
    assert browser.wait(timeout=10) == 0


def dialogs(case, mouse, gpu):
    doc, editor, browser, editor_log, browser_log = document_and_browser(case, gpu)
    editor_id, browser_id = windows(True)

    def task(x):
        pointer(mouse, x, 698, 1)

    def close():
        run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")

    def prompt(label, owner, action):
        start = PROTOCOL.stat().st_size
        action()
        wait(label, lambda: buttons(1, 2, count=3), 12)
        assert f".parent({owner})".encode() in PROTOCOL.read_bytes()[start:], label

    for dismiss in ("Escape", "Alt+F4"):
        prompt("file chooser", browser_id,
               lambda: run("wtype", "-M", "ctrl", "-k", "o", "-m", "ctrl"))
        task(320)
        wait("editor above chooser", lambda: buttons(1, 0, count=3))
        task(500)
        wait("browser task resumed chooser", lambda: buttons(1, 2, count=3))
        before = enters(browser_log)
        if dismiss == "Escape":
            run("/check/escape")
        else:
            close()
        wait(f"browser after {dismiss}", lambda: enters(browser_log) > before and buttons(1, 1))
        run("wtype", "-k", "z")
        wait("browser after chooser", lambda: "Draft ready" in attribute(browser_log, "title"))
        run("wtype", "-k", "r")
        wait("page reset", lambda: "Draft ready" not in attribute(browser_log, "title"))

    task(320)
    wait("editor focus", lambda: buttons(1, 0))
    run("wtype", "-k", "Home", "-k", "a")
    prompt("unsaved document", editor_id, close)
    task(500)
    wait("browser above prompt", lambda: buttons(1, 1, count=3))
    run("wtype", "-k", "z")
    wait("browser received key", lambda: "Draft ready" in attribute(browser_log, "title"))
    task(320)
    wait("editor task resumed save prompt", lambda: buttons(1, 2, count=3))
    before = enters(editor_log)
    run("wtype", "-k", "Escape")
    wait("editor back", lambda: enters(editor_log) > before and buttons(1, 0))
    run("wtype", "-k", "b", "-M", "ctrl", "-k", "s", "-m", "ctrl")
    wait("both edits", lambda: (doc / "Draft.txt").read_text() == "abOriginal\n")
    close()
    assert editor.wait(timeout=10) == 0
    wait("browser after editor closes", lambda: buttons(1, 0, count=1))
    close()
    assert browser.wait(timeout=10) == 0


def fullscreen_application(case, gpu):
    log = Path("browser.log")
    app = open_instance(case, Path("browser").absolute(), log, fullscreen=True)
    wait("focused browser", lambda: enters(log) and len(windows(True)) == 1, 22)
    wait("local page", lambda: "Draft" in (attribute(log, "title") or ""))
    verify_gpu(gpu)
    handle, = windows(True)

    def shortcut(key):
        run("wtype", "-s", "150", "-M", "logo", "-k", key, "-m", "logo")

    def cycle(scale, original, exit_key="F11"):
        width, height = round(1280 / scale), round(720 / scale)
        offset = PROTOCOL.stat().st_size
        run("wtype", "-k", "F11")
        wait("browser requested fullscreen", lambda:
             f"{handle}.inform_fullscreen()".encode() in PROTOCOL.read_bytes()[offset:])
        wait("output size", lambda: windows(True)[handle][-2:] == (width, height))

        # The actual page must cover the taskbar, including at fractional scale.
        def covered():
            matches = screenshot(scale)
            return all(matches(x, 18, (40, 120, 160)) for x in (16, width // 2, width - 16))

        wait("web content over the taskbar", covered)
        offset = PROTOCOL.stat().st_size
        if exit_key == "F11":
            run("wtype", "-k", "F11")
        else:
            shortcut("Down")
        wait("browser left fullscreen", lambda:
             f"{handle}.inform_not_fullscreen()".encode() in PROTOCOL.read_bytes()[offset:])
        try:
            wait(f"restored placement at {scale}x", lambda: windows(True)[handle] == original)
        except AssertionError:
            print("Expected", original, "observed", windows(True)[handle], file=sys.stderr)
            raise
        wait("active task back", lambda: buttons(scale, 0, count=1))
        original_title = attribute(log, "title")
        run("wtype", "z")
        wait("typing after F11", lambda: "Draft ready" in attribute(log, "title"))
        run("wtype", "r")
        wait("page reset", lambda: attribute(log, "title") == original_title)
        print("Fullscreen restored", case, scale, original, exit_key, flush=True)

    # First get a normal window even if the browser started maximized.
    trace = PROTOCOL.read_text(errors="replace")
    if trace.rfind(f"{handle}.inform_maximized()") > trace.rfind(f"{handle}.inform_unmaximized()"):
        offset = PROTOCOL.stat().st_size
        shortcut("Down")

        def restored():
            marker = f"{handle}.inform_unmaximized()".encode()
            response = PROTOCOL.read_bytes()[offset:].partition(marker)[2]
            return f"{handle}.dimensions(".encode() in response

        wait("client replied to initial restore", restored)
    wait("initial fit", lambda: windows(True)[handle][-1] <= 676)
    normal = windows(True)[handle]
    cycle(1, normal)
    shortcut("Right")
    right = (False, 640, 0, 640, 676)
    wait("snap before F11", lambda: windows(True)[handle] == right)
    cycle(1, right, "Super+Down")
    cycle(1, right)
    shortcut("Up")
    for scale in (1, 1.25, 2, 1):
        scale_output(scale)
        maximized = (False, 0, 0, round(1280 / scale), round(720 / scale) - 44)
        wait("maximized before F11", lambda: windows(True)[handle] == maximized)
        cycle(scale, maximized)
    shortcut("Down")
    wait("original floating window", lambda: windows(True)[handle] == normal)
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert app.wait(timeout=10) == 0


def title_buttons(case, mouse, gpu):
    target = TITLE_BUTTONS[case]
    folder = Path("one").absolute()
    framed = case in ("buttons-kwrite", "buttons-system-chrome")
    if target != "documents":
        # Exercise exactly the packaged default, even on an uninstalled
        # checkout. Neither the test profile nor its schemas leave bwrap.
        schemas = Path("schemas").absolute()
        schemas.mkdir()
        for source in Path("/usr/share/glib-2.0/schemas").glob("*.xml"):
            (schemas / source.name).symlink_to(source)
        (schemas / "50_evergreen.gschema.override").symlink_to("/check/buttons.override")
        run("glib-compile-schemas", "--strict", str(schemas))
        os.environ.update(GSETTINGS_SCHEMA_DIR=str(schemas), XDG_CURRENT_DESKTOP="Evergreen")
        if case == "buttons-breeze-firefox":
            assert Path("/usr/share/themes/Breeze/gtk-3.0/gtk.css").is_file(), "install breeze-gtk"
            # Firefox also consults the session theme via GSettings.
            # The private bus and disposable home keep this inside the test.
            run("gsettings", "set", "org.gnome.desktop.interface", "gtk-theme", "Breeze")
            os.environ["GTK_THEME"] = "Breeze"
        if framed:
            (folder / "Default").mkdir(parents=True)
            (folder / "Default" / "Preferences").write_text('{"browser":{"custom_chrome_frame":false}}')

    log = Path("application.log")
    if target == "documents":
        app = open_instance(target, folder, log)
    else:
        page = Path("owner.html").absolute()
        page.write_text("""<!doctype html><title>Owner</title>
            <body style="margin:0;height:100vh;background:teal"
              onclick="window.open('small.html','utility','popup,width=190,height=130')">Open</body>""")
        page.with_name("small.html").write_text(
            "<title>Tiny utility with a deliberately long title</title><body>Utility</body>")
        app = open_browser(target, folder, log, page.as_uri())
    wait("first active task", lambda: enters(log) and buttons(1, 0, count=1), 22)
    if target != "documents":
        wait("owner page", lambda: screenshot(1)(640, 365, (0, 128, 128)))
    verify_gpu(gpu)
    handle, = windows(True)
    full = (True, 4, 36, 1272, 636) if framed else (False, 0, 0, 1280, 676)

    def center_of(slot):
        # The two browsers supply their own hit targets. Count from Close.
        ssd, x, y, width, _ = windows(True)[handle]
        assert ssd == framed
        if framed:
            right, pitch, center = 14, 36, -18
        elif target == "chrome":
            right, pitch, center = 16, 32, 20
        elif case == "buttons-breeze-firefox":
            right, pitch, center = 20, 30, 22
        else:
            right, pitch, center = 26, 37, 22
        return x + width - right - pitch * slot, y + center

    def visible(slot):
        # A black-on-black theme can leave a working but invisible target.
        # Sample inside the control to avoid its border and the tab below.
        x, y = center_of(slot)
        data = sp.check_output(["grim", "-g", f"{x - 9},{y - 9} 18x18", "-t", "ppm", "-"],
                               timeout=5)
        magic, size, depth, pixels = data.split(b"\n", 3)
        assert (magic, size, depth) == (b"P6", b"18 18", b"255")
        levels = [sum(pixels[i:i + 3]) // 3 for i in range(0, len(pixels), 3)]
        return max(levels) - min(levels) >= 55

    def click(slot):
        pointer(mouse, *center_of(slot), 1)

    def zoom(maximize, expected):
        offset = PROTOCOL.stat().st_size
        click(1)
        method = "maximized" if maximize else "unmaximized"

        def settled():
            data = PROTOCOL.read_bytes()[offset:]
            after = data.partition(f"{handle}.inform_{method}()".encode())[2]
            return (f"{handle}.dimensions(".encode() in after
                    and (expected is None or windows(True)[handle] == expected))

        wait(method, settled)

    trace = PROTOCOL.read_bytes()
    if trace.rfind(f"{handle}.inform_maximized()".encode()) > trace.rfind(f"{handle}.inform_unmaximized()".encode()):
        zoom(False, None)

    # Fresh Firefox can briefly supply a 700px-tall frame before accepting
    # the fit above the 44px panel. Under load the first size after leaving
    # maximize can still be the maximized one. Save the settled restore point.
    def fitted():
        rect = windows(True)[handle]
        _, x, y, width, height = rect
        if (rect != full and x + width <= full[1] + full[3]
                and y + height <= full[2] + full[4]):
            time.sleep(.3)
            return rect if windows(True)[handle] == rect else None

    initial = wait("window fitted before clicking Maximize", fitted)
    for slot, label in enumerate(("Close", "Maximize", "Minimize")):
        wait(f"visible {label} at rest", lambda: visible(slot))
    zoom(True, full)
    offset = PROTOCOL.stat().st_size
    before = enters(log)
    click(2)
    wait("minimize button", lambda: f"{handle}.hide()".encode() in PROTOCOL.read_bytes()[offset:]
         and buttons(1, None, count=1, minimized=0))
    pointer(mouse, 320, 698, 1)
    wait("task restore", lambda: enters(log) > before and buttons(1, 0, count=1)
         and windows(True)[handle] == full)
    zoom(False, initial)
    if target != "documents":
        # Chrome can choose a system frame for a small popup even when
        # the owner supplied its own buttons. Check the actual new window.
        wait("owner ready after restore", lambda: screenshot(1)(640, 365, (0, 128, 128)))
        before = enters(log)
        pointer(mouse, 640, 355, 1)
        wait("utility focused", lambda: len(windows(True)) == 2 and enters(log) > before)
        popup, = set(windows(True)) - {handle}
        ssd, x, y, width, _ = windows(True)[popup]
        assert width < 300, width
        before = enters(log)
        pointer(mouse, x + width - (14 if ssd else 18), y + (-18 if ssd else 21), 1)
        wait("popup closed", lambda: f"{popup}.closed()".encode() in PROTOCOL.read_bytes()
             and enters(log) > before and buttons(1, 0, count=1))
        assert windows(True)[handle] == initial
        print(f"Small popup width={width} Evergreen frame={ssd}, focus returned", flush=True)
    click(0)
    assert app.wait(timeout=10) == 0
    print(f"Title controls passed on {target}, Evergreen frame={framed}, restored {initial[1:]}", flush=True)


def maximize_application(case, gpu):
    log = Path("application.log")
    app = open_instance(case, Path("one").absolute(), log)
    wait("focused window", lambda: enters(log) and len(windows(True)) == 1, 22)
    if case != "documents":
        wait("local browser page", lambda: "Draft" in (attribute(log, "title") or ""))
    verify_gpu(gpu)
    handle, = windows(True)
    framed = case == "documents"

    def shortcut(key):
        run("wtype", "-s", "150", "-M", "logo", "-k", key, "-m", "logo")

    def expect(key, method, rect=None):
        # An ordinary window may already fill the available space. Check
        # River's state change as well as the frame the client supplied.
        request = f"{handle}.inform_{method}()"
        offset = PROTOCOL.stat().st_size
        shortcut(key)

        def ready():
            with PROTOCOL.open("rb") as stream:
                stream.seek(offset)
                transaction = stream.read().split(request.encode(), 1)
            if len(transaction) < 2 or f"{handle}.dimensions(".encode() not in transaction[1]:
                return False
            return rect is None or windows(True).get(handle) == rect

        try:
            wait(f"{method} at {scale}x", ready)
        except AssertionError:
            print("Expected", rect, "observed", windows(True).get(handle),
                  "state request sent", request.encode() in PROTOCOL.read_bytes()[offset:],
                  file=sys.stderr)
            raise

    # Firefox can request a maximized first map on a small display.
    scale = 1
    trace = PROTOCOL.read_text(errors="replace")
    if trace.rfind(f"{handle}.inform_maximized()") > trace.rfind(f"{handle}.inform_unmaximized()"):
        print("Application started maximized", flush=True)
        expect("Down", "unmaximized")
    for scale in (1, 1.25, 2):
        scale_output(scale)
        width, height = round(1280 / scale), round(720 / scale) - 44
        full = (True, 4, 36, width - 8, height - 40) if framed else (False, 0, 0, width, height)

        def fitted():
            rect = windows(True)[handle]
            _, x, y, w, h = rect
            if x + w <= full[1] + full[3] and y + h <= full[2] + full[4]:
                return rect

        normal = wait("window fits before maximize", fitted)
        assert normal[0] == framed
        expect("Up", "maximized", full)
        shortcut("Up")
        expect("Down", "unmaximized", normal)
        print(f"Restored {case} {scale}x {normal[1:]} after {full[1:]}", flush=True)
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert app.wait(timeout=10) == 0


def drag_preview(mouse, scale, x, y, width):
    normal = windows()["kwrite"]
    accent = (136, 202, 255)

    def move(command):
        print(command, file=mouse.stdin, flush=True)
        assert mouse.stdout.readline() == "sent\n"

    def outline(left, right):
        matches = screenshot(scale)
        return (matches(0, 120, accent) == left
                and matches(1279 / scale, 120, accent) == right)

    grab = x + width // 2
    # Approach without touching. Check the original grab offset even when
    # most of the editor has crossed the screen edge. Allow pixel rounding.
    def follows(px):
        _, left, _, w, h = windows()["kwrite"]
        return (abs(left + width // 2 - px / scale) <= 1
                and (w, h) == normal[3:] and outline(False, False))

    # River advertises the new dimensions before the pointer uses the new
    # coordinate space. Wait for the title at its new physical position.
    wait("scaled title", lambda: screenshot(scale)(grab, 720 / scale - y + 8, 26))
    pointer(mouse, grab, y - 18, scale, 48 / scale - grab, 300 / scale - (y - 18), "hold")
    wait("free movement past left edge", lambda: follows(48))
    move("move 0 300")
    wait("left preview", lambda: outline(True, False))
    move("move 640 300")
    wait("preview withdrawn", lambda: outline(False, False))
    move("move 1232 300")
    wait("free movement past right edge", lambda: follows(1232))
    move("move 1279 300")
    wait("right preview", lambda: outline(False, True))
    assert windows()["kwrite"][3:] == normal[3:], "resized before release"
    move("release")
    half = round(640 / scale)
    snapped = (True, half + 4, 36, half - 8, round(720 / scale) - 84)
    wait("placed on right", lambda: windows()["kwrite"] == snapped and outline(False, False))
    run("wtype", "-M", "logo", "-k", "Down", "-m", "logo")
    wait("pre-drag rectangle", lambda: windows()["kwrite"] == normal)
    print(f"Preview and restore {scale}x {normal[1:]} via {snapped[1:]}", flush=True)


def editor_gesture(mouse, gpu, gesture):
    log = Path("kwrite.log")
    editor = open_instance("documents", Path("one").absolute(), log)
    wait("focused editor", lambda: enters(log) and "kwrite" in windows())
    verify_gpu(gpu)
    for scale in (1, 1.25, 2):
        scale_output(scale)

        def fitted():
            decorated, x, y, w, h = windows()["kwrite"]
            if decorated and (x + w + 4) * scale <= 1280 and (y + h + 48) * scale <= 720:
                return x, y, w

        x, y, width = wait("fitted editor", fitted)
        gesture(mouse, scale, x, y, width)
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert editor.wait(timeout=10) == 0


def matching_windows(case, mouse, gpu, tray_log=None):
    def close(app):
        run("wtype", "-s", "100", "-M", "alt", "-k", "F4", "-m", "alt")
        assert app.wait(timeout=10) == 0

    folders = [Path(folder).absolute() for folder in ("one", "two")]
    logs = [Path("first.log"), Path("second.log")]
    first = open_instance(case, folders[0], logs[0])
    wait("first window focus", lambda: enters(logs[0]), 22)
    second = open_instance(case, folders[1], logs[1])
    expect_new_window(logs[1], 1)
    if case in ("profiles", "chrome"):
        wait("first local page", lambda: "Draft" in (attribute(logs[0], "title") or ""))
    for name in ("app_id", "title"):
        value = wait(f"first {name}", lambda: attribute(logs[0], name))
        wait(f"matching {name}", lambda: attribute(logs[1], name) == value)
    title = attribute(logs[0], "title")
    switch(mouse, logs, 1, numbered=True)
    toggle_second(mouse, logs, 1, minimize=True, numbered=True)
    toggle_second(mouse, logs, 1, minimize=False, numbered=True)
    verify_gpu(gpu)

    if case == "documents":
        paths = [folder / "Draft.txt" for folder in folders]
        # KWrite marks just the edited window's title. Saving makes them match again.
        run("wtype", "-k", "z")
        wait("changed title", lambda: attribute(logs[1], "title") != title)
        assert attribute(logs[0], "title") == title
        switch(mouse, logs, 1, numbered=False)
        run("wtype", "-M", "ctrl", "-k", "s", "-m", "ctrl")
        wait("matching titles", lambda: attribute(logs[1], "title") == title)
        assert paths[0].read_text() == "Original\n" and "z" in paths[1].read_text()
        wait("numbers after save", lambda: buttons(1, 1, True))
    else:
        run("wtype", "-k", "z")
        wait("edit in second browser", lambda: "Draft ready" in attribute(logs[1], "title"))
        wait("distinct tasks", lambda: buttons(1, 1, False))
        previous = enters(logs[1])
        pointer(mouse, 500, 698, 1, button="right")
        wait("title changed under menu",
             lambda: "Draft paused" in (attribute(logs[1], "title") or "")
             and screenshot(1)(541, 75, 35))
        run("wtype", "-k", "Escape")
        wait("return to renamed browser", lambda: enters(logs[1]) > previous)
        run("wtype", "-k", "r")
        wait("matching titles after reset", lambda: attribute(logs[1], "title") == title)
        assert attribute(logs[0], "title") == title
        wait("numbers after reset", lambda: buttons(1, 1, True))

    scale_output(1.25)
    switch(mouse, logs, 1.25, numbered=True)
    before = toggle_second(mouse, logs, 1.25, minimize=True, numbered=True)
    green = (20, 190, 90)
    if tray_log:
        tray_icon(tray_log, 1.25, 1, green)
    old = pid("Panel")
    crash("Panel")
    wait("new panel", lambda: "work=1024x532 panel=44 restart=1" in events())
    assert pid("Panel") != old and first.poll() is None and second.poll() is None
    if tray_log:
        tray_icon(tray_log, 1.25, 2, green)
    wait("minimized after restart", lambda: buttons(1.25, 0, True, minimized=1))
    assert toggle_second(mouse, logs, 1.25, minimize=False, numbered=True) == before
    switch(mouse, logs, 1.25, numbered=True)
    keyboard_tasks(logs, 1.25)
    reorder_tasks(mouse, logs, 1.25)
    verify_gpu(gpu)

    # Remove the first window. The survivor moves left, the reopened one
    # goes on the right and both must still respond independently at 640×360.
    previous = enters(logs[0])
    pointer(mouse, 320, 576 - 22, 1.25)
    wait("focus first window", lambda: enters(logs[0]) > previous)
    previous = enters(logs[1])
    wait("first task active", lambda: buttons(1.25, 0, True))
    pointer(mouse, 320, 576 - 22, 1.25, button="right")
    wait("first task menu", lambda: screenshot(1.25)(361, 75, 35))
    pointer(mouse, 320, 576 - 74, 1.25)
    assert first.wait(timeout=10) == 0
    assert re.search(rb"xdg_toplevel#\d+\.close\(", logs[0].read_bytes())
    assert second.poll() is None
    wait("focus survivor", lambda: enters(logs[1]) > previous)
    wait("single unnumbered task", lambda: buttons(1.25, 0, False, count=1))
    scale_output(2)
    reopened = Path("reopened.log")
    third = open_instance(case, folders[0], reopened)
    expect_new_window(reopened, 2)
    wait("matching title after reopen", lambda: attribute(reopened, "title") == title)
    pair = [logs[1], reopened]
    if tray_log:
        tray_icon(tray_log, 2, 2, green)
        crash("Panel")
        wait("compact replacement", lambda: "work=640x316 panel=44 restart=2" in events())
        x = tray_icon(tray_log, 2, 3, green)
        pointer(mouse, x, 360 - 22, 2)
        tray_icon(tray_log, 2, 3, (35, 125, 235))
        wait("tray activation", lambda: "activated /StatusNotifierItem" in tray_log.read_text())
        verify_gpu(gpu)
    switch(mouse, pair, 2, numbered=True)
    keyboard_tasks(pair, 2)
    reorder_tasks(mouse, pair, 2)
    toggle_second(mouse, pair, 2, minimize=True, numbered=True)
    toggle_second(mouse, pair, 2, minimize=False, numbered=True)
    close(third)
    wait("single task on narrow output", lambda: buttons(2, 0, False, count=1))
    close(second)


def cascade_terminals(case, mouse, gpu):
    # Use the actual terminal shortcut. One scenario has a full-size
    # laptop display and the other barely fits a terminal above the bar.
    width, height = (1920, 1080) if case == "cascade-konsole" else (1280, 720)
    if width != 1280:
        run("wlr-randr", "--output", "HEADLESS-1", "--custom-mode", f"{width}x{height}")
        wait("larger display", lambda: re.search(r"river_output_v1#\d+\.dimensions\(1920, 1080\)",
                                                PROTOCOL.read_text(errors="replace")))

    def frames():
        handles = re.findall(r"(river_window_v1#\d+)\.get_node\(", PROTOCOL.read_text(errors="replace"))
        return windows(True, handles=handles)

    previous = {}
    for count in range(1, 11):
        run("wtype", "-s", "120", "-M", "logo", "-k", "3", "-m", "logo")
        wait("newest terminal focused", lambda: panel_state(count - 1, count) and len(frames()) == count)
        current = frames()
        assert previous.items() <= current.items(), "opening a window displaced an older terminal"
        previous = current

    verify_gpu(gpu)
    stack = list(previous.values())
    print("Terminal origins", [r[1:3] for r in stack], flush=True)
    assert all(fits_frame(r, 0, width, height - 44) for r in stack), stack
    assert len({r[3:] for r in stack}) == 1, stack
    assert len({r[1:3] for r in stack}) == 10, stack
    assert stack[1][2] > stack[0][2]
    assert any(b[2] < a[2] for a, b in zip(stack, stack[1:])), "no column break"

    # The last one's already focused. Reach each older one through its
    # exposed title, then verify that typing exits precisely that shell.
    for i, (handle, (_, x, y, _, _)) in enumerate(previous.items()):
        if i < 9:
            pointer(mouse, (x + 3) * 1280 / width, (y - 18) * 720 / height, 1)
            wait("old title focused", lambda: panel_state(0, 10 - i))
        run("wtype", "-s", "120", "exit", "-k", "Return")
        wait("selected terminal closed", lambda: f"{handle}.closed()".encode() in PROTOCOL.read_bytes())
    wait("all terminals gone", lambda: panel_state(None, 0))


def terminal(case, mouse, gpu):
    scale = 1.25 if case == "alacritty" else 2
    scale_output(scale)
    wait("empty bar", lambda: buttons(scale, None, count=0))
    if case == "alacritty":
        run("wtype", "-M", "alt", "-k", "F1", "-m", "alt")
    else:
        pointer(mouse, 48, 720 / scale - 22, scale)
    wait("launcher", lambda: screenshot(scale)(10, 70, 35))
    if case == "alacritty":
        run("wtype", "term", "-k", "Return")
    else:
        run("wtype", "term")
        wait("terminal selected", lambda: screenshot(scale)(FIRST_RESULT, first_result(scale), (45, 58, 72)))
        pointer(mouse, 400, 720 / scale - first_result(scale), scale)
    wait("focused terminal", lambda: case in windows() and "count=1 focus=1" in events())
    wait("single active task", lambda: buttons(scale, 0, count=1))
    verify_gpu(gpu)
    # The shell and this marker are in the same disposable, offline home.
    run("wtype", "echo evergreen > typed", "-k", "Return")
    marker = Path("typed")
    wait("typing reached terminal", lambda: marker.exists() and marker.read_text() == "evergreen\n")
    run("wtype", "exit", "-k", "Return")
    wait("terminal task removed", lambda: buttons(scale, None, count=0))

    # The third shortcut should honour the same terminal preference.
    offset = len(events())
    run("wtype", "-M", "logo", "-k", "3", "-m", "logo")
    wait("focused terminal shortcut", lambda: "count=1 focus=1" in events()[offset:]
         and case in windows() and buttons(scale, 0, count=1))
    run("wtype", "echo shortcut > typed", "-k", "Return")
    wait("typing reached second terminal", lambda: marker.read_text() == "shortcut\n")
    run("wtype", "exit", "-k", "Return")
    wait("terminal shortcut task removed", lambda: buttons(scale, None, count=0))
    assert "count=2" not in events()


# Inside the left edge of a row in the list, before its icon.
FIRST_RESULT = 258


def first_result(scale):
    # Logical distance from the bottom of the 1280×720 output. The menu
    # shows five rows instead of ten on the 640×360 logical desktop.
    return 268 if scale == 2 else 448


def launch_from_menu(case, mouse, scale):
    label, _, _ = LAUNCH[case]
    run("wtype", "-M", "alt", "-k", "F1", "-m", "alt")
    wait("launcher", lambda: screenshot(scale)(10, 70, 35))
    run("wtype", label)
    wait("unique application", lambda: screenshot(scale)(FIRST_RESULT, first_result(scale), (45, 58, 72)))
    if case == "launch-kwrite":
        pointer(mouse, 400, 720 / scale - first_result(scale), scale)
    else:
        run("wtype", "-k", "Return")


def launch_application(case, mouse, gpu):
    # Use the same task and focus assertions for both launch paths. These
    # installed entries create new windows in the disposable profile.
    app_id = LAUNCH[case][2] if case in LAUNCH else QUICK[case][1]
    scale = 1.25
    scale_output(scale)
    wait("empty bar", lambda: buttons(scale, None, count=0))
    slot = 1 if case == "quick-dolphin" else 2
    total = 3
    for count in range(1, total + 1):
        if case in LAUNCH:
            launch_from_menu(case, mouse, scale)
        elif count == 2:
            run("wtype", "-M", "logo", "-k", str(slot), "-m", "logo")
        else:
            pointer(mouse, 86 + 36 * (slot - 1), 576 - 22, scale)
        wait(f"focused {app_id} window {count}",
             lambda: f"count={count} focus={count}" in events() and set(windows()) == {app_id}, 22)
        wait(f"{count} visible tasks", lambda: buttons(scale, count - 1, count=count))
        if count == 2:
            original = windows(by_handle=True)
            assert len(original) == 2
            crash("Panel")
            wait("replacement panel", lambda: "work=1024x532 panel=44 restart=1" in events())
            wait("restored pair", lambda: buttons(scale, 1, count=2))
            assert windows(by_handle=True).keys() == original.keys()
    verify_gpu(gpu)
    assert f"count={total + 1}" not in events()
    assert "panel action" not in events(), "new windows required a task action"
    for remaining in reversed(range(total)):
        run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
        active = remaining - 1 if remaining else None
        wait(f"{remaining} tasks left", lambda: buttons(scale, active, count=remaining))


@contextmanager
def activation_replies():
    # Observe only message headers on this disposable bus. An unchanged task
    # count also happens if launch failed, so require the original owner's
    # reply to each distinct invocation before checking focus.
    name = "org.kde.plasma-systemmonitor"
    owner = sp.check_output([
        "dbus-send", "--session", "--print-reply=literal", "--dest=org.freedesktop.DBus",
        "/org/freedesktop/DBus", "org.freedesktop.DBus.GetNameOwner", f"string:{name}",
    ], text=True, timeout=5).strip()
    assert owner.startswith(":")
    trace = Path("activations.log")

    def replies():
        calls = []
        returned = set()
        for line in trace.read_text().splitlines():
            fields = line.split()
            if len(fields) == 8 and fields[0] == "mc" and fields[-1] == "CommandLine":
                calls.append((fields[3], fields[2]))  # caller and serial
            elif len(fields) == 6 and fields[0] == "mr" and fields[3] == owner:
                returned.add((fields[4], fields[5]))  # recipient and reply serial
        return len(calls) if all(call in returned for call in calls) else None

    with trace.open("w") as output:
        monitor = sp.Popen([
            "stdbuf", "-oL", "dbus-monitor", "--session", "--profile",
            f"type=method_call,destination={name},interface=org.kde.KDBusService,member=CommandLine",
            f"type=method_return,sender={owner}",
        ], stdout=output)
    try:
        # The monitor gives up its own bus name when monitoring starts.
        wait("private bus monitor", lambda: "NameLost" in trace.read_text())
        yield replies
    finally:
        monitor.terminate()
        monitor.wait(timeout=5)


def reuse(mouse, gpu):
    scale_output(1.25)
    wait("empty bar", lambda: buttons(1.25, None, count=0))
    launch_from_menu("reuse", mouse, 1.25)
    wait("first System Monitor task", lambda: set(windows()) == {"plasma-systemmonitor"}
         and buttons(1.25, 0, count=1), 22)

    doc = Path("Draft.txt").absolute()
    doc.write_text("Draft\n")
    log = Path("document.log")
    editor = open_window(log, ["kwrite", doc], QT_QPA_PLATFORM="wayland")
    expect_new_window(log, 1.25)
    original = tuple(windows(by_handle=True))
    assert len(original) == 2 and set(windows()) == {"plasma-systemmonitor", "kwrite"}
    offset = PROTOCOL.stat().st_size
    requests = 0
    minimized = None

    def editor_active():
        return buttons(scale, 1, minimized=minimized)

    with activation_replies() as replies:
        for restart, scale in enumerate((1.25, 2), 1):
            if scale == 2:
                scale_output(scale)
            wait("focused document", editor_active)
            for replaced in (False, True):
                if replaced:
                    crash("Panel")
                    wait("replacement panel", lambda: f"panel=44 restart={restart}" in events())
                    wait("restored document focus", editor_active)
                for path in ("menu", "quick"):
                    start = len(events())
                    before = PROTOCOL.stat().st_size
                    if path == "menu":
                        launch_from_menu("reuse", mouse, scale)
                    else:
                        run("wtype", "-M", "logo", "-k", "2", "-m", "logo")
                    requests += 1
                    wait(f"System Monitor reply {requests} via {path}", lambda: replies() == requests)
                    wait("document still active", editor_active)
                    run("wtype", "-k", "z", "-M", "ctrl", "-k", "s", "-m", "ctrl")
                    wait("key reached editor", lambda: doc.read_text().count("z") == requests)
                    assert "count=2 focus=1 " not in events()[start:], "implicit activation"
                    assert tuple(windows(by_handle=True)) == original
                    show = f"{original[0]}.show()".encode()
                    if minimized == 0:
                        assert show not in PROTOCOL.read_bytes()[before:], "implicit restore"

                    # Explicit selection must still reach that window.
                    if path == "menu":
                        pointer(mouse, 320, 720 / scale - 22, scale)
                    else:
                        run("wtype", "-M", "logo", "-k", "t", "-m", "logo")
                        wait("document selected", lambda: screenshot(scale)(470, 37, (136, 202, 255)))
                        run("wtype", "-k", "Home", "-k", "Return")
                    wait("original task active", lambda: buttons(scale, 0))
                    if minimized == 0:
                        wait("explicit restore", lambda: show in PROTOCOL.read_bytes()[before:])

                    # Minimize on the original panel, switch back normally on
                    # its replacement. Each launch path sees both states.
                    previous = enters(log)
                    minimized = None if replaced else 0
                    pointer(mouse, 470 if replaced else 320, 720 / scale - 22, scale)
                    wait("editor regained focus", lambda: enters(log) > previous and editor_active())
                verify_gpu(gpu)
                print(f"System Monitor scale={scale} replaced={replaced} replies={requests}", flush=True)
        assert replies() == 8 and "count=3" not in events()
        assert not re.search(rb"river_window_v1#\d+\.get_node\(", PROTOCOL.read_bytes()[offset:])
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert editor.wait(timeout=10) == 0
    wait("original task alone", lambda: buttons(2, 0, count=1))
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    wait("empty bar after closing original", lambda: buttons(2, None, count=0))


def search_frame():
    # Top result, its icon and the second line of a miss on HEADLESS-1. That
    # line lies between the first two rows, where a list has nothing.
    header = b"P6\n256 112\n255\n"
    shot = sp.check_output(["grim", "-g", "252,254 256x112", "-t", "ppm", "-"], timeout=4)
    assert shot.startswith(header) and len(shot) == len(header) + 256 * 112 * 3
    pixels = shot[len(header):]

    def region(x, y, w, h):
        stride = 256 * 3
        start = stride * y + 3 * x
        return b"".join(pixels[i:i + 3 * w] for i in range(start, start + h * stride, stride))

    if sum(v > 150 for v in region(10, 31, 140, 10)[::3]) > 12:
        return "miss"
    if any(v > 150 for v in region(46, 10, 120, 16)[::3]):
        if region(6, 18, 1, 1) == bytes((45, 58, 72)):
            return "icon" if bytes((17, 207, 131)) in region(8, 4, 29, 28) else "selected"
        return "row"
    return None


def search(gpu):
    # Publish a complete catalog in one rename. Queue the target's green
    # icon behind distinct SVG paths so edits can race with the icon worker.
    stage = Path(".local/share/stage").absolute()
    stage.mkdir(parents=True)
    image = Path("tile.svg").absolute()
    image.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48">'
                     + '<circle cx="24" cy="24" r="12"/>' * 900
                     + '<rect width="48" height="48" fill="#11cf83"/></svg>')
    for i in range(1024):
        name = "B12 Garden" if not i else f"000 Orchard {i}"
        entry = f"[Desktop Entry]\nName={name}\nType=Application\nExec=/usr/bin/true\n"
        if i < 193:
            icon = image.with_name(f"tile{i}.svg")
            icon.hardlink_to(image)
            entry += f"Icon={icon}\n"
        (stage / f"orchard{i}.desktop").write_text(entry)

    run("wtype", "-M", "alt", "-k", "F1", "-m", "alt")
    wait("launcher", lambda: screenshot(1)(10, 70, 35))
    run("wtype", "b12 garden")
    wait("initial miss", lambda: search_frame() == "miss")
    with tray_fixture() as (tray, _):
        stage.rename(stage.with_name("applications"))
        wait("new unselected result", lambda: search_frame() == "row")

        def measure(key, expected):
            start = time.monotonic_ns()
            run("wtype", "-k", key)
            while time.monotonic_ns() - start < 4_000_000_000:
                state = search_frame()
                if state in expected:
                    return state, (time.monotonic_ns() - start) / 1e6
            raise AssertionError(f"{key} did not render {expected}, last state {state}")

        for _ in range(3):
            measure("z", ("miss",))
            measure("BackSpace", ("selected", "icon"))
        samples = {"miss": [], "hit": []}
        pending = 0
        for _ in range(30):
            _, elapsed = measure("z", ("miss",))
            samples["miss"].append(elapsed)
            state, elapsed = measure("BackSpace", ("selected", "icon"))
            samples["hit"].append(elapsed)
            pending += state == "selected"
        wait("loaded icon", lambda: search_frame() == "icon")
        assert tray.poll() is None and "tray items=2 unavailable=1" in events()
        verify_gpu(gpu)
        print(f"Selected results before icon appeared: {pending}", flush=True)
        for label, values in samples.items():
            print(f"{label} us", *(round(v * 1000) for v in values), flush=True)
            values.sort()
            p95 = values[math.ceil(len(values) * 0.95) - 1]
            print(f"Command to captured {label} (ms) n={len(values)} "
                  f"median={statistics.median(values):.1f} p95={p95:.1f} max={values[-1]:.1f}",
                  flush=True)


def tab_layout(secondary):
    # The physical walkthrough uses the same checks at different resolutions.
    if not secondary:
        return 1280, 720, 0, 0

    def logical(output):
        mode, = (m for m in output["modes"] if m["current"])
        return tuple(round(mode[d] / output["scale"]) for d in ("width", "height"))

    outputs = json.loads(sp.check_output(["wlr-randr", "--json"], timeout=5))
    left, right = sorted((o for o in outputs if o["enabled"]), key=lambda o: o["position"]["x"])
    width, height = logical(left)
    assert left["position"] == {"x": 0, "y": 0}
    assert right["name"] == secondary and right["position"] == {"x": width, "y": 0}
    if secondary == "HEADLESS-2":
        assert logical(left) == logical(right) == (1280, 720)
        assert left["scale"] == 1 and right["scale"] == 1.25
    return width, height, *logical(right)


def browser_tabs(case, mouse, gpu, *, restore=False, secondary=None, keyboard=None):
    # A key changes only the page that received it. Check the title on the
    # specific River window, even when both pages share a browser process.
    page = Path("tabs.html").absolute()
    page.write_text("""<!doctype html><title>Loading</title>
    <body style="color:white;font:20px sans-serif"><script>
    const label = location.search.slice(1) || 'Alpha';
    document.title = label;
    const color = {Alpha:'#286286',Beta:'#2b825e',Gamma:'#a16030'}[label];
    function paintFocus() {
      document.body.style.background = '#444';
      requestAnimationFrame(() => requestAnimationFrame(() => {
        if (document.hasFocus()) document.body.style.background = color;
      }));
    }
    window.onfocus = window.onblur = paintFocus;
    paintFocus();
    document.body.append(label);
    window.onkeydown = e => {
      if (e.key === 't') window.open('?Beta', '_blank');
      if (e.key === 'p') window.open('?Gamma', '_blank', 'popup,width=410,height=280');
      if (/^[a-z]$/.test(e.key) && !'tp'.includes(e.key)) document.title = label+' '+e.key;
    };
    </script></body>""")

    width, height, other_width, other_height = tab_layout(secondary)

    def coords(x, y):
        # app-pointer uses 1280 x 720 units over the entire logical desktop.
        return round(x * 1280 / (width + other_width)), round(y * 720 / max(height, other_height))

    def tasks(active, count=2):
        if not secondary:
            return buttons(1, active, count=count)
        return panel_state(active, count) and screen_tone((320, 500, 685)[active], height - 33, 62)

    def key(name):
        if keyboard:
            # Match the per-key control's pre-key delay (wtype -s 100).
            time.sleep(.1)
            keyboard({"Return": "enter", "Escape": "cancel"}.get(name, name))
        else:
            run("wtype", "-s", "100", "-k", name)

    def shortcut(name):
        if keyboard:
            time.sleep(.1)
            keyboard("select-task" if name == "t" else name.lower())
        else:
            run("wtype", "-s", "100", "-M", "logo", "-k", name, "-m", "logo")

    def close_window():
        if keyboard:
            keyboard("close")
        else:
            run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")

    def send(name):
        run("wtype", "-M", "logo", "-M", "shift", "-k", name, "-m", "shift", "-m", "logo")

    def trace(offset, path=PROTOCOL):
        with path.open("rb") as stream:
            stream.seek(offset)
            return stream.read().decode(errors="replace")

    def titled(offset, title):
        match = wait(f"window titled {title}", lambda: re.search(
            rf'(river_window_v1#\d+)\.title\("{title} ', trace(offset)))
        return match[1]

    def check_alpha_keyboard():
        # Both windows share a connection. Match the last keyboard enter
        # to the surface of the window that last published Alpha's title.
        client = trace(0, log)
        owner = re.findall(r'(xdg_toplevel#\d+)\.set_title\("Alpha ', client)[-1]
        xdg = re.findall(rf"(xdg_surface#\d+)\.get_toplevel\(new id {owner}\)", client)[-1]
        surface = re.findall(rf"\.get_xdg_surface\(new id {xdg}, (wl_surface#\d+)\)", client)[-1]
        target = re.findall(r"wl_keyboard#\d+\.enter\(\d+, (wl_surface#\d+),", client)[-1]
        assert target == surface, (target, surface)

    def ready(check):
        # Give known focus gaps time to resolve before probing a lost key.
        deadline = time.monotonic() + 2
        while not check():
            if time.monotonic() >= deadline:
                return False
            time.sleep(.05)
        return True

    def focused(label, x):
        # A detached window can own the keyboard before its web content
        # is ready. Look for the focused page's fill before the first key.
        color = {"Alpha": (40, 98, 134), "Beta": (43, 130, 94)}[label]
        return screen_tone(x, height - 315, color)

    def visible(label, x):
        wait(f"focused {label} page", lambda: focused(label, x))

    def type_in(window, title, letter):
        offset = PROTOCOL.stat().st_size
        key(letter)
        assert titled(offset, f"{title} {letter}") == window

    def reselect(index):
        # Super+T selects the active task. Enter must return the keyboard
        # without minimizing the browser or activating another application.
        before = enters(log)
        shortcut("t")
        # Sample the center of a 3x3 crop on the one-pixel outline.
        wait("current browser task outlined", lambda: screen_tone(
            (320, 500, 685)[index] - 1, height - 38, (136, 202, 255)))
        key("Return")
        wait("keyboard back in browser", lambda: enters(log) > before)
        wait("browser still active", lambda: tasks(index, count=index + 1))

    def drag(start, end, y):
        def tell(*args):
            print(*args, file=mouse.stdin, flush=True)
            assert mouse.stdout.readline() == "sent\n"

        # Cross the tab tear-off threshold gradually. Wait for a real
        # Wayland data drag before dropping, even on a loaded machine.
        offset = PROTOCOL.stat().st_size
        tell(*coords(start, 20), *coords(start, 20), "hold")
        try:
            time.sleep(.15)
            for i in range(1, 28):
                tell("move", *coords(start + (end - start) * i / 27, 20 + (y - 20) * i / 27))
                time.sleep(.027)
            wait("browser tab drag", lambda: ".start_drag(" in trace(offset))
            time.sleep(.25)
            return trace(offset)
        finally:
            tell("release")

    if secondary:
        # Start both clients on the bar display even if the pointer was
        # left on the external monitor by a previous physical run.
        pointer(mouse, *coords(100, 180), 1)
    start = PROTOCOL.stat().st_size
    editor_log, log = Path("editor.log"), Path("browser.log")
    editor = open_instance("documents", Path("editor").absolute(), editor_log)
    wait("editor ready", lambda: enters(editor_log) and tasks(0, count=1))
    shortcut("Right")
    wait("editor snapped right", lambda: next(iter(windows(True, start).values()))[1] >= width // 2)

    browser = open_browser(case, Path("browser").absolute(), log, page.as_uri())
    wait("local page ready", lambda: enters(log) and "Alpha" in (attribute(log, "title") or ""), 22)
    original = titled(start, "Alpha")
    wait("browser task", lambda: tasks(1))
    shortcut("Left")
    wait("browser snapped left", lambda: windows(True, start).get(original, (None,))[1:4] == (0, 0, width // 2))
    offset = PROTOCOL.stat().st_size
    visible("Alpha", 240)
    first_tab = PROTOCOL.stat().st_size
    key("t")
    assert titled(offset, "Beta") == original
    wait("two tabs, one browser task", lambda: tasks(1))
    visible("Beta", 240)
    if secondary:
        type_in(original, "Beta", "x")
        offset = PROTOCOL.stat().st_size
    pointer(mouse, *coords(100, 20), 1)
    assert titled(offset, "Alpha") == original
    visible("Alpha", 240)
    assert ".get_node(new id river_node_v1" not in trace(offset)

    # Allow the tab opening animation and double-click interval to finish.
    time.sleep(.5)
    offset = PROTOCOL.stat().st_size
    before = enters(log)
    held = drag(100, width + other_width // 2 if secondary else 930, 210)
    detached = wait("new top-level window", lambda: re.search(
        r"(river_window_v1#\d+)\.get_node\(", trace(offset)))[1]
    wait("detached Alpha", lambda: detached + '.title("Alpha ' in trace(offset))
    assert detached != original
    wait("new active task", lambda: tasks(2, count=3))
    print("Separate window during drag" if detached + ".get_node(" in held
          else "LIMIT Separate window on release", flush=True)
    wait("detached keyboard focus", lambda: enters(log) > before)
    check_alpha_keyboard()
    _, x, y, w, h = wait("detached placement", lambda: windows(True, start).get(detached))
    if secondary:
        assert width <= x and x + w <= width + other_width and 0 <= y and y + h <= other_height, (
            "detached tab outside drop display", x, y, w, h)
        print("Detached window on second display", x, y, w, h, flush=True)
    sample = x + w // 2
    # In Firefox the new window can get the keyboard while the page
    # stays blurred. Require evidence of both before trying recovery.
    if case == "profiles" and not ready(lambda: focused("Alpha", sample)):
        assert screen_tone(sample, height - 315, 68), "expected the blurred test page"
        first, client = PROTOCOL.stat().st_size, log.stat().st_size
        key("q")
        wait("Firefox received key release", lambda: re.search(
            r"wl_keyboard#\d+\.key\(\d+, \d+, \d+, 0\)", trace(client, log)))
        assert tasks(2, count=3) and screen_tone(sample, height - 315, 68)
        reselect(2)
        assert '.title("Alpha q ' not in trace(first), "page received the probe key"
        print("DEGRADED Firefox detached page stayed blurred. Needed Super+T, Enter.", flush=True)
    visible("Alpha", sample)
    type_in(detached, "Alpha", "z")
    if secondary:
        shortcut("Up")
        wait("maximized on second display", lambda:
             windows(True, start)[detached][1:] == (width, 0, other_width, other_height))
        visible("Alpha", width + other_width // 2)
        type_in(detached, "Alpha", "y")
        tab_x = width + 100
    else:
        send("Page_Down")
        wait("original left on workspace 1", lambda: tasks(1))
        visible("Beta", 240)
        type_in(original, "Beta", "x")
        shortcut("Page_Down")
        wait("detached alone on workspace 2", lambda: tasks(0, count=1))
        scale_output(1.25)
        wait("detached at 125%", lambda: buttons(1.25, 0, count=1))
        type_in(detached, "Alpha", "y")
        scale_output(1)
        wait("scale restored", lambda: tasks(0, count=1))
        shortcut("Right")
        wait("detached snapped right", lambda: windows(True, start).get(detached, (None,))[1:4] == (640, 0, 640))
        send("Page_Up")
        wait("empty workspace", lambda: tasks(None, count=0))
        shortcut("Page_Up")
        wait("detached back on workspace 1", lambda: tasks(2, count=3))
        visible("Alpha", 970)
        tab_x = 740
    offset = PROTOCOL.stat().st_size
    before, other = enters(log), enters(editor_log)
    client_offset = log.stat().st_size
    held = drag(tab_x, 102, 18)
    wait("tab dropped", lambda: ".drop()" in trace(offset))
    wait("detached closed", lambda: detached + ".closed()" in trace(offset))
    assert titled(offset, "Alpha y") == original
    if secondary:
        assert windows(True, start, handles=[original])[original][1:4] == (0, 0, width // 2)
    wait("one browser task after reattachment", lambda: tasks(1))
    # Chrome can close the dragged window while the button is down.
    # Check a single letter before doing anything that could repair focus.
    closed_early = detached + ".closed()" in held
    if case == "chrome" and closed_early and not ready(lambda: enters(log) > before):
        history = trace(offset)
        assert f".focus_window({original})" in history
        assert re.search(r"wl_keyboard#\d+\.leave\(", trace(client_offset, log))
        first = PROTOCOL.stat().st_size
        key("q")
        wait("probe key released", lambda: re.search(
            r"zwp_virtual_keyboard_v1#\d+\.key\(\d+, \d+, 0\)", trace(first)))
        assert not re.search(r"wl_keyboard#\d+\.(enter|key)\(", trace(offset))
        print("DEGRADED Chrome lost keyboard focus on reattach. First key undelivered.", flush=True)
    else:
        wait("browser keyboard focus", lambda: enters(log) > before)
        check_alpha_keyboard()
        visible("Alpha", 240)
        type_in(original, "Alpha", "q")

    assert enters(editor_log) == other, "editor gained focus during reattachment"
    if restore:
        pointer(mouse, 500, 698, 1)
        wait("browser minimized", lambda: buttons(1, 0, minimized=1))
        before = enters(log)
        pointer(mouse, 500, 698, 1)
        wait("original restored", lambda: tasks(1))
        wait("restored keyboard focus", lambda: enters(log) > before)
    else:
        reselect(1)
        assert enters(editor_log) == other, "editor gained focus during selection"
    check_alpha_keyboard()
    visible("Alpha", 240)
    type_in(original, "Alpha", "r")

    offset = PROTOCOL.stat().st_size
    client_offset = log.stat().st_size
    pointer(mouse, *coords(210, 291), 1, button="right")
    popup = wait("context menu", lambda: re.search(r"(xdg_popup#\d+)\.configure\(",
                 trace(client_offset, log)))[1]
    # Check the popup's parent on the browser connection. Clients can
    # pick the same object IDs, so the combined server trace is ambiguous.
    client = log.read_text(errors="replace")
    owner = re.search(r'(xdg_toplevel#\d+)\.set_title\("Alpha r ', client)[1]
    parent = re.search(rf"(xdg_surface#\d+)\.get_toplevel\(new id {owner}\)", client)[1]
    assert f".get_popup(new id {popup}, {parent}," in client
    assert tasks(1)
    key("Escape")
    wait("context menu dismissed", lambda: popup + ".destroy()" in trace(client_offset, log))
    assert ".get_node(new id river_node_v1" not in trace(offset)
    type_in(original, "Alpha", "s")

    # A script-opened auxiliary window is a real toplevel. River can reuse
    # the detached window's protocol ID, so only inspect new title events.
    offset = PROTOCOL.stat().st_size
    key("p")
    auxiliary = titled(offset, "Gamma")
    assert auxiliary != original
    wait("popup window active", lambda: tasks(2, count=3))
    type_in(auxiliary, "Gamma", "v")
    close_window()
    wait("auxiliary closed", lambda: auxiliary + ".closed()" in trace(offset) and tasks(1))
    visible("Alpha", 240)
    type_in(original, "Alpha", "u")
    # Closing just the returned tab must reveal the surviving Beta page.
    offset = PROTOCOL.stat().st_size
    if keyboard:
        keyboard("close-tab")
    else:
        run("wtype", "-M", "ctrl", "-k", "w", "-m", "ctrl")
    assert titled(offset, "Beta x") == original
    visible("Beta", 240)
    type_in(original, "Beta", "b")
    assert tasks(1)
    verify_gpu(gpu)
    browser.terminate()
    browser.wait(timeout=10)
    wait("editor alone", lambda: tasks(0, count=1))
    close_window()
    assert editor.wait(timeout=10) == 0
    if keyboard:
        # Check Q was released at its normal key position and no virtual
        # keyboard or keymap changed during the two drags and recovery.
        history = trace(first_tab)
        assert re.search(r"zwp_virtual_keyboard_v1#\d+\.key\(\d+, 16, 0\)", history)
        assert ".create_virtual_keyboard(" not in history
        assert not re.search(r"zwp_virtual_keyboard_v1#\d+\.(keymap|destroy)\(", history)


@contextmanager
def guest_desktop():
    # An empty X desktop in the runner's private network and /tmp. Never
    # attach the event observer to an inherited or guessed display.
    import socket

    assert {name for _, name in socket.if_nameindex()} == {"lo"}
    assert "DISPLAY" not in os.environ
    args = ["Xvnc", "-displayfd", "1", "-localhost", "-nolisten", "tcp", "-rfbport", "5965",
            "-SecurityTypes", "None", "-geometry", "640x360", "-desktop", "Guest",
            "-noreset", "-AcceptCutText=0", "-SendCutText=0"]
    with Path("server.log").open("wb") as log, Path("guest.log").open("wb") as out:
        server = sp.Popen(args, stdout=sp.PIPE, stderr=log, text=True)
        try:
            assert select.select([server.stdout], [], [], 8)[0], "Xvnc startup timed out"
            number = server.stdout.readline().strip()
            assert number.isdecimal() and server.poll() is None, "Xvnc did not start"
            observer = sp.Popen(["stdbuf", "-oL", "xev", "-display", ":" + number,
                                 "-root", "-event", "keyboard"], stdout=out, stderr=log)
            try:
                yield "vnc://127.0.0.1:5965"
                assert observer.poll() is None and server.poll() is None
            finally:
                observer.terminate()
                observer.wait(timeout=5)
        finally:
            server.terminate()
            server.wait(timeout=5)
            server.stdout.close()


def viewer(gpu, key, width=1280, height=720, *, case="viewer"):
    vm = case != "viewer"
    desktop = None
    native = Path("native").absolute()
    draft = native / "Draft.txt"
    editor_log = Path("native.log")
    editor = open_instance("documents", native, editor_log)
    wait("native editor active", lambda: enters(editor_log) and buttons(1, 0, count=1))
    viewlog = Path("viewer.log")
    guest = Path("guest.log")

    def vnc_received():
        # Require a complete event, even if xev is still writing its output.
        return re.findall(r"Key(Press|Release) event,.*?state (0x\w+), keycode \d+ "
                          r"\(keysym 0x\w+, ([^)]+)\)", guest.read_text(errors="replace"), re.S)

    if vm:
        fixture = runpy.run_path(str(Path(__file__).with_name("vm.py")))
        graphics = None
        if case in ("vm-desktop", "vm-filter"):
            graphics = runpy.run_path(str(Path(__file__).with_name("guest.py")))
            desktop = graphics["Desktop"](guest, key, wait, case == "vm-filter")
        connection = fixture["boot"](wait, graphics)
        received = desktop.received if desktop else fixture["received"]
    else:
        connection = guest_desktop()
        received = vnc_received

    def delivered(command, name, state="0x0"):
        start = len(received())
        key(command)
        try:
            wait("guest released " + name, lambda: ("Release", state, name) in received()[start:])
        except AssertionError as error:
            raise AssertionError(f"{command} expected {name} with {state}, got {received()[start:]}") from error
        assert ("Press", state, name) in received()[start:], name

    def resumed(start, letter, action):
        if desktop:
            desktop.resumed(letter, action)
            return
        # A plain key in the guest is a barrier for earlier input. A bare
        # modifier can reach the viewer, but the host shortcut must not.
        delivered(letter, letter)
        presses = [name for event, _, name in received()[start:] if event == "Press"]
        assert [k for k in presses if k not in ("Alt_L", "Super_L")] == [letter], presses

    def fullscreen():
        # On a host-initiated restore Remote Viewer can still think it is
        # fullscreen. Observe which request it sends before toggling again.
        start = PROTOCOL.stat().st_size
        for _ in range(2):
            offset = viewlog.stat().st_size
            key("fullscreen")
            request = wait("viewer fullscreen request", lambda: re.search(
                rb"xdg_toplevel#\d+\.(set|unset)_fullscreen\(", viewlog.read_bytes()[offset:]))
            if request[1] == b"set":
                break
            print("DEGRADED Viewer requested fullscreen exit on F11 after host restore", flush=True)
        # Two transient dialogs may have mapped since the viewer. Track
        # its original handle across both close confirmations.
        size = f"{handle}.dimensions({width}, {height})".encode()
        wait("viewer covers output", lambda: size in PROTOCOL.read_bytes()[start:])

    with connection as uri:
        start = PROTOCOL.stat().st_size
        hotkeys = "toggle-fullscreen=F11,release-cursor=Shift+F12"
        if not vm:
            hotkeys += ",secure-attention=F12"
        mapping = "F8=Alt_L+Tab,F9=Alt_L+F4,F10=" + ("Super_L" if desktop else "Super_L+Page_Down")
        if case == "vm-filter":
            mapping += ",Super_L="
        args = ["remote-viewer", "--auto-resize=never", "--hotkeys=" + hotkeys,
                "--keymap=" + mapping, uri]
        view = open_window(viewlog, args, GDK_BACKEND="wayland")
        title = "EvergreenTest" if vm else "Guest"
        wait("connected viewer", lambda: enters(viewlog)
             and title in (attribute(viewlog, "title") or "") and buttons(1, 1))
        handle, = windows(True, start)
        verify_gpu(gpu)
        if desktop:
            desktop.state("closed")
            desktop.type_key("b")
        elif vm:
            # Wait for an end-to-end acknowledgement from the booted guest.
            delivered("b", "b")
        for full, text in ((False, "y"), (True, "yz")):
            if full:
                fullscreen()
            if desktop:
                desktop.mappings()
                key("de")
            else:
                delivered("f8", "Tab", "0x8")
                delivered("f9", "F4", "0x8")
                delivered("f10", "Next", "0x40")
                if not vm:
                    delivered("send-key", "Delete", "0xc")
                delivered("position-z", "z")
                key("de")
                # SPICE sends the physical key position. The VNC guest reports
                # a keysym, which follows the host layout.
                delivered("position-z", "z" if vm else "y")

            before = len(received())
            key("workspace")
            wait("empty second workspace", lambda: buttons(1, None, count=0))
            key("workspace")
            wait("viewer after workspace return", lambda: buttons(1, 1))
            resumed(before, "a", "workspace")
            if full:
                fullscreen()

            before = len(received())
            key("next", "release")
            wait("host Alt+Tab reached editor", lambda: buttons(1, 0))
            if full:
                key("us")
            key("position-z", "save")
            wait("host layout and focus", lambda: draft.read_text() == text + "Original\n")
            key("us", "next", "release")
            wait("viewer after Alt+Tab", lambda: buttons(1, 1))
            resumed(before, "b", "Alt+Tab")
            if full:
                fullscreen()

            before = len(received())
            offset = viewlog.stat().st_size
            key("close")
            wait("viewer close confirmation", lambda: buttons(1, 2, count=3))
            assert re.search(rb"xdg_toplevel#\d+\.close\(\)", viewlog.read_bytes()[offset:])
            key("cancel")
            wait("connection kept", lambda: buttons(1, 1))
            resumed(before, "c", "close")
            print("Fullscreen" if full else "Windowed",
                  "host shortcuts, viewer mappings and layout change passed", flush=True)

        # Leave fullscreen without focusing a different application.
        fullscreen()
        before = len(received())
        key("restore")
        wait("host restored the viewer", lambda: buttons(1, 1))
        resumed(before, "a", "restore")

        # Lose the connection while the guest has focus.
        fullscreen()
        if desktop:
            desktop.close_active()
        else:
            delivered("b", "b")
        assert view.poll() is None
    assert view.wait(timeout=10) == 0
    wait("editor after guest disconnect", lambda: buttons(1, 0, count=1))
    key("c", "save")
    wait("typing after disconnect", lambda: draft.read_text() == "yzcOriginal\n")
    key("close")
    assert editor.wait(timeout=6) == 0


def xwayland(mouse, gpu, key, width=1280, height=720, *, secondary=None, shrink=False):
    # Only the two X clients get a DISPLAY. The compositor reports its
    # socket in this session's runtime directory, never the host's.
    path = Path(os.environ["XDG_RUNTIME_DIR"]) / "x-display"
    display = wait("River's private X display", lambda: path.exists() and path.read_text().strip())
    assert re.fullmatch(r":\d+", display)
    assert Path(f"/tmp/.X11-unix/X{display[1:]}").is_socket()
    env = dict(os.environ, DISPLAY=display, SHELL="/bin/sh")
    del env["WAYLAND_DISPLAY"]

    def tasks(active, count=2, workspace="One"):
        # Sending a window and following it can leave both bars looking
        # identical. Check which workspace the panel actually received.
        wait(f"workspace {workspace}, task {active} active among {count}",
             lambda: panel_state(active, count, workspace) and buttons(1, active, count=count))

    def framed(start):
        # River can reuse an ID after a close. Match only this map.
        rects = wait("new frame", lambda: windows(True, start))
        (handle, rect), = rects.items()
        trace = PROTOCOL.read_bytes()[start:]
        assert trace.count(b".get_node(new id river_node_v1#") == 1
        assert trace.count(f"{handle}.use_ssd()".encode()) == 1
        assert fits_frame(rect, 0, width, height - 44), rect
        _, x, y, w, _ = rect
        wait("active title bar", lambda: screenshot(1)(x + w - 43, height - y + 18, 26))
        return handle, rect

    def terminal_line(letter, expected):
        key(letter, "enter")
        wait("terminal received " + letter, lambda: output.read_text() == expected)

    native = Path("native").absolute()
    log = Path("native.log")
    start = PROTOCOL.stat().st_size
    editor = open_instance("documents", native, log)
    wait("Wayland editor has focus", lambda: enters(log))
    tasks(0, 1)
    framed(start)
    verify_gpu(gpu)

    # Use an X11-only application and verify input at the receiving end.
    output = Path("terminal.txt")
    start = PROTOCOL.stat().st_size
    term = sp.Popen(["xterm", "-fa", "monospace", "-fs", "10", "-geometry", "64x16",
                     "-e", "/bin/sh", "-c", "cat > terminal.txt"], env=env)
    tasks(1)
    handle, original = framed(start)
    wait("terminal ready", output.exists)
    terminal_line("a", "a\n")
    key("right")
    middle = width // 2
    snapped = (True, middle + 4, 36, width - middle - 8, height - 84)
    wait("X11 right snap", lambda: windows(True, start).get(handle) == snapped)
    key("restore")
    wait("X11 restored", lambda: windows(True, start).get(handle) == original)
    key("next", "release")
    tasks(0)
    key("a", "save")
    draft = native / "Draft.txt"
    wait("native typing", lambda: draft.read_text() == "aOriginal\n")
    key("next", "release")
    tasks(1)
    terminal_line("b", "a\nb\n")
    key("send")
    tasks(0, 1)
    key("workspace")
    tasks(0, 1, "Two")
    terminal_line("c", "a\nb\nc\n")
    key("close")
    assert term.wait(timeout=6) == 0
    tasks(None, 0, "Two")
    key("workspace")
    tasks(0, 1)
    print("xterm received all three lines, snapped and restored", original, flush=True)

    # Repeat with a Qt X11 window and a real transient save prompt.
    doc = Path("Legacy.txt").absolute()
    doc.write_text("Original\n")
    start = PROTOCOL.stat().st_size
    legacy = sp.Popen(["kwrite", doc], env=dict(env, QT_QPA_PLATFORM="xcb"))
    tasks(1)
    owner, document_rect = framed(start)
    key("a")
    start = PROTOCOL.stat().st_size
    key("close")
    tasks(2, 3)
    prompt, prompt_rect = framed(start)
    assert f"{prompt}.parent({owner})".encode() in PROTOCOL.read_bytes()[start:]
    pointer(mouse, 320, 698, 1)
    tasks(0, 3)
    pointer(mouse, 500, 698, 1)
    tasks(2, 3)
    key("send")
    tasks(0, 1)
    key("workspace")
    tasks(1, 2, "Two")
    if secondary:
        offset = PROTOCOL.stat().st_size
        moved, restored = unplug_dialogs(secondary, (owner, prompt), width, height,
                                         count=2, workspace="Two", shrink=shrink)
        tasks(1, 2, "Two")

        # The floating pair fits on both outputs. Its relative position must
        # survive the transfer even when the document hits the far edge.
        def offset_from_editor(document, dialog):
            return dialog[1] - document[1], dialog[2] - document[2]

        expected = offset_from_editor(document_rect, prompt_rect)
        for frames in (moved, restored):
            assert frames[owner][-2:] == document_rect[-2:]
            assert frames[prompt][-2:] == prompt_rect[-2:]
            actual = offset_from_editor(frames[owner], frames[prompt])
            assert actual == expected, (expected, actual)
        trace = PROTOCOL.read_bytes()[offset:]
        for handle in (owner, prompt):
            assert f"{handle}.use_ssd()".encode() not in trace
            assert f"{handle}.get_node(".encode() not in trace
    key("cancel")
    tasks(0, 1, "Two")
    if secondary:
        wait("active X11 document after Escape", lambda: active_title(restored[owner]))
    key("b", "save")
    wait("both X11 edits survived", lambda: doc.read_text() == "abOriginal\n")
    key("close")
    assert legacy.wait(timeout=6) == 0
    tasks(None, 0, "Two")
    key("workspace")
    tasks(0, 1)
    key("c", "save")
    wait("native editor resumed", lambda: draft.read_text() == "acOriginal\n")
    key("close")
    assert editor.wait(timeout=6) == 0
    tasks(None, 0)
    print("X11 save prompt followed its owner, both editors saved their own text", flush=True)


def workspace_link(case, mouse, gpu):
    # One browser profile, two windows, an editor and one real GIO dispatch.
    # check-apps provides a disposable home and an isolated loopback device.
    import http.server
    import threading

    rename = threading.Event()

    class Page(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            # Release the title-only control once this window is hidden.
            if self.path == "/rename":
                if not rename.wait(timeout=30):
                    self.send_error(504)
                    return
                self.send_response(200)
                self.end_headers()
                self.wfile.write(b"Routine update")
                return
            title = {"/a": "Alpha draft", "/b": "Beta draft", "/link": "Incoming link"}.get(self.path)
            if not title:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            self.wfile.write((f"<title>{title}</title><script>"
                              "if(location.pathname==='/b')fetch('/rename')"
                              ".then(r=>r.text()).then(t=>document.title=t);"
                              "window.onkeydown=e=>{if(e.key==='z')document.title='Click';"
                              "if(e.key==='r')document.title='Keys'}"
                              "</script>").encode())

        def log_message(self, *args):
            pass

    def since(log, offset):
        with log.open("rb") as stream:
            stream.seek(offset)
            return stream.read()

    def titled(label, offset=0):
        matches = re.findall(rb' -> (river_window_v1#\d+)\.title\("' + label.encode(),
                             since(PROTOCOL, offset))
        return matches[-1] if matches else None

    def check_focus(offset):
        assert buttons(1, 1) and enters(editor_log) == before, "editor lost focus"
        trace = since(PROTOCOL, offset)
        assert not re.search(rb'river_seat_v1#\d+\.(focus_window|focus_shell_surface|clear_focus)\(', trace)
        assert second + b".show(" not in trace, "hidden window was revealed"
        return trace

    def task_strip():
        # Compare the launcher and tasks. Exclude the tray and ticking clock.
        shot = sp.check_output(["grim", "-s", "1", "-t", "ppm", "-"], timeout=5)
        magic, size, depth, pixels = shot.split(b"\n", 3)
        width, height = map(int, size.split())
        assert magic == b"P6" and depth == b"255" and len(pixels) == width * height * 3
        stride = width * 3
        return b"".join(pixels[row:row + 700 * 3]
                        for row in range(len(pixels) - 44 * stride, len(pixels), stride))

    def observe(action, send, label):
        # Compare requests from this browser process with the events River
        # forwards to the manager. Report method names only, never tokens.
        offset = PROTOCOL.stat().st_size
        client = browser_log.stat().st_size
        send()
        target = wait(label, lambda: titled(label, offset))
        assert target in (first, second), "unexpected third browser window"
        trace = check_focus(offset)

        def methods(log, proxy):
            names = re.findall(rb' -> ' + proxy + rb'\.(\w+)\(', log)
            return b",".join(sorted(set(names))).decode() or "none"

        window = methods(trace, target)
        seat = methods(trace, rb"river_seat_v1#\d+")
        changed = task_strip() != original
        activation = methods(since(browser_log, client), rb"xdg_activation_v1#\d+")
        print(f"{action} workspace={1 if target == first else 2}, window events={window}, "
              f"seat events={seat}, browser activation requests={activation}, "
              f"task strip changed={changed}", flush=True)
        return target, changed

    def key(name):
        run("wtype", "-s", "120", "-M", "logo", "-k", name, "-m", "logo")

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    profile = Path("browser").absolute()
    profile.mkdir()
    if case == "profiles":
        (profile / "user.js").write_text(
            'user_pref("browser.shell.checkDefaultBrowser", false);\n'
            'user_pref("browser.aboutwelcome.enabled", false);\n'
            'user_pref("browser.startup.homepage_override.mstone", "ignore");\n')
        args = ["firefox", "-profile", str(profile)]
    else:
        args = ["google-chrome-stable", "--ozone-platform=wayland",
                f"--user-data-dir={profile}", "--no-first-run",
                "--no-default-browser-check", "--disable-background-networking"]
    apps = Path(os.environ["XDG_DATA_HOME"]) / "applications"
    apps.mkdir(exist_ok=True, parents=True)
    (apps / "link-test.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=Link test\n"
        "MimeType=x-scheme-handler/http;\nExec=" + " ".join(args) + " %u\n")
    run("gio", "mime", "x-scheme-handler/http", "link-test.desktop")
    browser_log = Path("browser.log")
    browser = open_window(browser_log, [*args, base + "/a"])
    first = wait("first browser page", lambda: titled("Alpha draft"), 22)
    wait("first browser task", lambda: buttons(1, 0, count=1))
    doc = Path("Draft.txt").absolute()
    doc.write_text("Original\n")
    editor_log = Path("editor.log")
    editor = open_window(editor_log, ["kwrite", doc], QT_QPA_PLATFORM="wayland")
    wait("editor active", lambda: enters(editor_log) and buttons(1, 1))
    new_window = "-new-window" if case == "profiles" else "--new-window"
    run(*args, new_window, base + "/b")
    second = wait("second browser page", lambda: titled("Beta draft"))
    assert first != second
    wait("second browser task", lambda: buttons(1, 2, count=3))
    before = enters(editor_log)
    run("wtype", "-M", "logo", "-M", "shift", "-k", "Page_Down", "-m", "shift", "-m", "logo")
    wait("editor after sending second browser", lambda: enters(editor_log) > before and buttons(1, 1))
    before = enters(editor_log)
    offset = PROTOCOL.stat().st_size
    original = task_strip()
    updated, changed = observe("Title only", rename.set, "Routine update")
    assert updated == second and not changed, "hidden title update affected visible tasks"
    recipient, changed = observe("Link recipient", lambda: run("gio", "open", base + "/link"),
                                 "Incoming link")
    if recipient == second and not changed:
        print("LIMIT Link opened on workspace 2 without a visible task strip change", flush=True)
    # A link is never permission for the manager to guess a focus target.
    run("wtype", "-k", "Home", "-k", "j", "-M", "ctrl", "-k", "s", "-m", "ctrl")
    wait("editor kept typing", lambda: doc.read_text() == "jOriginal\n")
    check_focus(offset)

    # Reach the actual recipient without dispatching the URL again.
    if recipient == second:
        key("Page_Down")
        wait("only second browser active", lambda: buttons(1, 0, count=1))
    else:
        pointer(mouse, 320, 698, 1)
        wait("first browser selected", lambda: buttons(1, 0))
    count = 1 if recipient == second else 2
    for method, title in (("pointer", "Click"), ("keyboard", "Keys")):
        pointer(mouse, 320, 698, 1)
        wait("minimized target", lambda: buttons(
            1, None if count == 1 else 1, count=count, minimized=0))
        if method == "pointer":
            pointer(mouse, 320, 698, 1)
        else:
            key("t")
            wait("selector visible", lambda: screenshot(1)(
                320 if count == 1 else 500, 37, (136, 202, 255)))
            run("wtype", "-k", "Home", "-k", "Return")
        wait(f"target restored via {method}", lambda: buttons(1, 0, count=count))
        run("wtype", "-k", "z" if method == "pointer" else "r")
        assert wait("correct link accepted typing", lambda: titled(title)) == recipient
    verify_gpu(gpu)
    # Close both browser windows while the selector is open. Return must
    # never activate a survivor that inherited the highlighted slot.
    key("t")
    wait("selected browser", lambda: screenshot(1)(320, 37, (136, 202, 255)))
    actions = events().count("panel action")
    browser.terminate()
    browser.wait(timeout=10)
    wait("browser tasks removed", lambda: buttons(1, None, count=0) if count == 1
         else buttons(1, None, count=1) or buttons(1, 0, count=1))
    run("wtype", "-k", "Return")
    if count == 1:
        key("Page_Up")
    wait("surviving editor", lambda: buttons(1, 0, count=1))
    assert events().count("panel action") == actions
    run("wtype", "-M", "alt", "-k", "F4", "-m", "alt")
    assert editor.wait(timeout=10) == 0
    server.shutdown()
    server.server_close()


def resume_editor(key, lock, secondary, case, mouse):
    changed = case == "lock-changed"
    if case == "lock-resume":
        # Identical empty views must still thaw the original checkpoint.
        wait("empty layout", lambda: "checkpoint count=0" in events())
        with lock["cycle"]():
            wait("empty layout frozen", lambda: "outputs=1 locked=true" in events())
        wait("empty layout resumed", lambda: "outputs=1 locked=false" in
             events().rsplit("outputs=1 locked=true", 1)[1])
    folder, log = Path("editor").absolute(), Path("editor.log")
    if secondary:
        run("wlr-randr", "--output", secondary, "--on", "--custom-mode", "1280x720@75Hz",
            "--scale", "1.25", "--pos", "1280,0")
    if changed:
        other = open_instance("documents", Path("other").absolute(), Path("other.log"))
        wait("other editor", lambda: panel_state(0, 1))
    count = 1 + int(changed)
    editor = open_instance("documents", folder, log)
    wait("editor focus", lambda: enters(log) and panel_state(count - 1, count))
    key("a")
    wait("unsaved edit before locking", lambda: "*" in (attribute(log, "title") or ""))

    def place(shortcut):
        # A new window rectangle can arrive before KWrite processes Super up.
        # Finish each shortcut before measuring input during the lock. The key
        # itself belongs to the desktop, so go by the modifiers.
        start = log.stat().st_size
        key(shortcut)

        def released():
            held = [int(m) for m in re.findall(
                rb"wl_keyboard#\d+\.modifiers\(\d+, (\d+), ", log.read_bytes()[start:])]
            return any(mods & 64 for mods in held) and held[-1] == 0
        wait(f"editor saw Super release after {shortcut}", released)

    if secondary:
        place("send-right")
        wait("editor moved", lambda: any(r[1] >= 1280 for r in windows(True).values()))
    place("right")
    right = (True, 644, 36, 632, 636)
    snapped = (True, 1796, 36, 504, 536) if secondary else right
    wait("editor snapped", lambda: snapped in windows(True).values())
    wait("snapped checkpoint", lambda: f"checkpoint count={count} focused=true maximized=0 left=0 right=1"
         in events())
    before = enters(log)
    offset = log.stat().st_size
    if case in NORMAL_LOCK:
        if case in ("lock-menu-keys", "lock-menu-search"):
            key("menu")
            wait("launcher shown", lambda: screenshot(1)(10, 70, 35))
            wait("keyboard left editor for menu", lambda: re.search(
                rb"wl_keyboard#\d+\.leave\(", log.read_bytes()[offset:]))
        if case in ("lock-menu", "lock-menu-rtl"):
            def x(position):
                return 1280 - position if case == "lock-menu-rtl" else position

            pointer(mouse, x(50), 698, 1)
            wait("launcher shown", lambda: screenshot(1)(x(10), 70, 35))
            # Leaving while pressed must disarm the lock action.
            pointer(mouse, x(204), 720 - 76, 1, dx=x(310) - x(204))
            key("previous-entry")
            wait("menu still interactive", lambda: screenshot(1)(x(20), 76, (45, 58, 72)))
            assert "started Locker " not in events()
            pointer(mouse, x(204), 720 - 76, 1)
        elif case == "lock-menu-search":
            key("lock-query")
            wait("lock result selected", lambda: screenshot(1)(FIRST_RESULT, first_result(1), (45, 58, 72)))
            key("enter")
        elif case == "lock-menu-keys":
            # Power, then Lock beside it.
            key("previous-entry", "next-column")
            wait("lock highlighted", lambda: screenshot(1)(190, 76, (45, 58, 72)))
            key("enter")
        with lock["supervised_cycle"](wait, events, 1, shortcut=case == "lock-normal"):
            if case != "lock-normal":
                assert "panel action accepted=true" in events()
            wait("tasks hidden", lambda: panel_state(None, 0))
            lock["covered"]("HEADLESS-1", (1280, 720), lock["BLACK"])
            # Closing the menu can briefly return focus before the locker
            # takes it. Only an enter after this point proves focus returned.
            before = enters(log)
    elif case in ("lock-gap", "lock-retry"):
        lock["missed_unlock"](wait, events, PROTOCOL, crash, LAUNCHER, pid("Manager"),
                              managed=case == "lock-retry")
    else:
        with lock["cycle"]():
            wait("keyboard left editor for lock", lambda: re.search(
                rb"wl_keyboard#\d+\.leave\(", log.read_bytes()[offset:]))
            passive = lock["replace_locked"](wait, events, PROTOCOL, crash, 2 if secondary else 1)
            lock["covered"]("HEADLESS-1", (1280, 720), lock["BLACK"])
            if secondary:
                lock["covered"](secondary, (1280, 720), lock["BLACK"])
                run("wlr-randr", "--output", secondary, "--off")
                wait("second output lost", lambda: len([o for o in json.loads(
                    sp.check_output(["wlr-randr", "--json"], timeout=5)) if o["enabled"]]) == 1)
            if changed:
                other.terminate()
                other.wait(timeout=5)
            key("x")
            assert editor.poll() is None
            assert not re.search(rb"wl_keyboard#\d+\.(enter|key)\(", log.read_bytes()[offset:])
            assert (folder / "Draft.txt").read_text() == "Original\n"
            passive()
    focus = "false" if changed else "true"
    if case not in NORMAL_LOCK:
        wait("unlock match", lambda: f"manager recovery matched=1 live=1 focus={focus}" in events())
    if case in SUPERVISED:
        wait("explicit unlock", lambda: "River reported unlock" in events() and "locker exited" in events())
        # Stay past the supervisor's retry delay to rule out a spurious relock.
        time.sleep(1)
        assert "unlock unobserved" not in events().rsplit("River reported unlock", 1)[1]
        if case in NORMAL_LOCK:
            assert events().count("started Locker ") == 1
    wait("snapped to surviving output", lambda: list(windows(True).values()) == [right])
    if changed:
        wait("no guessed focus", lambda: panel_state(None, 1))
        assert enters(log) == before
        key("select-task")
        wait("selected task", lambda: screenshot(1)(320, 37, (136, 202, 255)))
        key("enter")
    wait("keyboard back", lambda: enters(log) > before and panel_state(0, 1))
    offset = log.stat().st_size
    key("b")
    wait("editor received B after unlock", lambda: re.search(
        rb"wl_keyboard#\d+\.key\(\d+, \d+, 48, 0\)", log.read_bytes()[offset:]))
    key("save")
    draft = folder / "Draft.txt"
    try:
        wait("resumed document", lambda: draft.read_text() == "abOriginal\n")
    except AssertionError as error:
        raise AssertionError(f"unexpected synthetic draft after unlock: {draft.read_text()!r}") from error
    key("restore")
    wait("restored frame fits", lambda: any(r != right and fits_frame(r, 0, 1280, 676)
                                            for r in windows(True).values()))
    key("close")
    assert editor.wait(timeout=10) == 0


def exercise(case, gpu):
    runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    display = Path(os.environ["WAYLAND_DISPLAY"])
    assert (runtime.parent.parent == Path("/tmp")
            and runtime.parent.name.startswith("evergreen-session-")
            and display.parent == runtime and display.is_socket()
            and Path.cwd() == runtime.parent / "home" and "DISPLAY" not in os.environ)
    wait("initial reservation", lambda: READY in events())
    # Keep the set of attached keyboards under test control in these cases.
    own_keyboards = case in FORMS or case in KEYBOARD_TABS or case in (*LOCK_CYCLES, *NORMAL_LOCK, *LOGIN_EDITOR, "save-as-devices") or case.startswith(("copy-grid-", "colors-"))
    keyboard = None if own_keyboards else sp.Popen(["wtype", "-"], stdin=sp.PIPE)
    mouse = sp.Popen(["/check/pointer"], stdin=sp.PIPE, stdout=sp.PIPE, text=True)
    if case in ("launch-chrome", "quick-chrome") or case.startswith("browser-"):
        profile = Path(".config/google-chrome")
        profile.mkdir(parents=True, exist_ok=True)
        (profile / "First Run").touch()
    secondary = "HEADLESS-2" if case in TWO_OUTPUTS else None
    if secondary:
        run("wlr-randr", "--output", secondary, "--off",
            "--output", "HEADLESS-1", "--pos", "0,0", "--custom-mode", "1280x720@60Hz")
    if case in ("volume", "volume-keys"):
        verify_gpu(gpu)
        runpy.run_path("/check/volume.py")["exercise"](
            case, mouse, pointer, wait, screenshot, run, enters, tray_selected)
    elif case in ("wifi", "bluetooth", "battery"):
        verify_gpu(gpu)
        extra = (events,) if case == "battery" else ()
        runpy.run_path(f"/check/{case}.py")["exercise"](
            mouse, pointer, wait, screenshot, run, enters, tray_selected, *extra)
    elif case == "startup":
        runpy.run_path("/check/startup.py")["exercise"](wait, events)
    elif case == "programs":
        runpy.run_path("/check/programs.py")["exercise"](wait, run, events)
    elif case == "tray-menu":
        verify_gpu(gpu)
        runpy.run_path("/check/tray-menu.py")["exercise"](mouse, pointer, wait, run, enters)
    elif case.startswith("colors-"):
        verify_gpu(gpu)
        with switch_keyboard() as key:
            runpy.run_path("/check/colors-grid.py")["exercise"](
                case.removeprefix("colors-"), key, wait, enters, open_window, open_browser)
    elif case.startswith("copy-grid-"):
        verify_gpu(gpu)
        with switch_keyboard() as key:
            runpy.run_path("/check/copy-grid.py")["exercise"](
                case.split("-")[2], mouse, key, pointer, wait, enters, open_window, open_browser)
    elif case.startswith("copy-"):
        verify_gpu(gpu)
        runpy.run_path("/check/terminal-copy.py")["exercise"](
            case.split("-")[1], mouse, pointer, wait, run, enters, open_window)
    elif case == "password":
        verify_gpu(gpu)
        runpy.run_path("/check/password.py")["exercise"](
            mouse, pointer, wait, run, enters, gpu)
    elif case in ("notifications", "notification-list"):
        verify_gpu(gpu)
        test = "exercise" if case == "notifications" else "unanswered"
        extra = (tray_selected,) if case == "notification-list" else ()
        runpy.run_path("/check/notifications.py")[test](
            mouse, pointer, wait, screenshot, run, enters, events, crash, *extra)
    elif case in NOTIFY:
        runpy.run_path("/check/notifications.py")["browser"](
            NOTIFY[case], Path("browser").absolute(), Path("browser.log"), mouse, pointer, wait,
            screenshot, run, enters, events, open_browser, attribute)
        verify_gpu(gpu)
    elif case == "recovery-window":
        verify_gpu(gpu)
        recovery_window()
    elif case in SLEEP:
        verify_gpu(gpu)
        exercise_sleep = runpy.run_path("/check/sleep.py")["exercise"]
        lock = runpy.run_path("/check/lock.py")
        if case in ("sleep-draft", "sleep-replug", "sleep-screen-off"):
            run("wlr-randr", "--output", secondary, "--on", "--custom-mode", "1280x720@75Hz",
                "--scale", "1.25", "--pos", "1280,0")
            wait("external ready", lambda: "outputs=2 locked=false" in events())
        if case in LOGIN_EDITOR:
            folder, log = Path("editor").absolute(), Path("editor.log")
            with switch_keyboard() as key:
                editor = open_instance("documents", folder, log)
                wait("editor focus", lambda: enters(log) and panel_state(0, 1))
                key("a")
                wait("unsaved draft", lambda: "*" in (attribute(log, "title") or ""))
                if case == "sleep-draft":
                    key("send-right")
                    wait("draft on external", lambda: any(r[1] >= 1280 for r in windows(True).values()))
                    key("right")
                    wait("snapped on external", lambda: (True, 1796, 36, 504, 536) in windows(True).values())
                before = enters(log)
                def menu():
                    key("menu")
                    wait("launcher shown", lambda: screenshot(1)(10, 70, 35))
                    key("lock-query")
                    wait("Lock selected", lambda: screenshot(1)(FIRST_RESULT, first_result(1), (45, 58, 72)))
                    key("enter")

                exercise_sleep(case, wait, events, crash, PROTOCOL, lock, DONE, key=key, menu=menu)
                wait("input restored", lambda: enters(log) > before and panel_state(0, 1))
                if case == "sleep-draft":
                    wait("draft stayed on the laptop", lambda: list(windows(True).values()) == [(True, 644, 36, 632, 636)])
                assert (folder / "Draft.txt").read_text() == "Original\n"
                key("b", "save")
                wait("saved across rescue", lambda: (folder / "Draft.txt").read_text() == "abOriginal\n")
                key("close")
                assert editor.wait(timeout=10) == 0
        else:
            exercise_sleep(case, wait, events, crash, PROTOCOL, lock, DONE, screenshot=screenshot)
    elif case in IDLE:
        verify_gpu(gpu)
        runpy.run_path("/check/lock.py")["idle"](case, wait, events, crash, PROTOCOL)
    elif case in (*LOCK_CYCLES, *NORMAL_LOCK):
        verify_gpu(gpu)
        lock = runpy.run_path("/check/lock.py")
        with switch_keyboard() as key:
            resume_editor(key, lock, secondary, case, mouse)
    elif case in SUPERVISED:
        verify_gpu(gpu)
        lock = runpy.run_path("/check/lock.py")
        lock["supervised"](case, wait, events, crash)
    elif case in LOCKS:
        verify_gpu(gpu)
        lock = runpy.run_path("/check/lock.py")
        lock["exercise"](wait, open_window, events, PROTOCOL, crash,
                         replace_manager=case == "lock-manager")
    elif case in ("save-as", "save-as-unplug", "save-as-devices"):
        with switch_keyboard() as key:
            save_as(mouse, gpu, key, secondary=secondary, cycle_keyboard=case == "save-as-devices")
    elif case in ("viewer", "vm", "vm-desktop", "vm-filter"):
        with switch_keyboard() as key:
            viewer(gpu, key, case=case)
    elif case in XWAYLAND:
        with switch_keyboard() as key:
            xwayland(mouse, gpu, key, secondary=secondary, shrink=secondary is not None)
    elif case == "search":
        search(gpu)
    elif case in SNAP:
        snap_pair(SNAP[case], gpu)
    elif case in DISPLAY_TABS:
        run("wlr-randr", "--output", secondary, "--on", "--custom-mode", "1600x900@75Hz",
            "--scale", "1.25", "--pos", "1280,0")
        if case in KEYBOARD_TABS:
            with switch_keyboard() as key:
                browser_tabs(DISPLAY_TABS[case], mouse, gpu, secondary=secondary, keyboard=key)
        else:
            browser_tabs(DISPLAY_TABS[case], mouse, gpu, secondary=secondary)
    elif case in TABS:
        browser_tabs(TABS[case], mouse, gpu, restore=case == "tabs-restore-chrome")
    elif case in WORKSPACE:
        workspace_link(WORKSPACE[case], mouse, gpu)
    elif case in SWITCH:
        with switch_keyboard() as key:
            switch_windows(SWITCH[case], mouse, gpu, key)
    elif case in AUTH:
        with switch_keyboard() as key:
            authentication(AUTH[case], mouse, gpu, key)
    elif case.startswith("appearance-"):
        verify_gpu(gpu)
        runpy.run_path("/check/appearance.py")["exercise"](
            case.removeprefix("appearance-"), open_browser, attribute, wait, enters, windows)
    elif case in FORMS:
        verify_gpu(gpu)
        with switch_keyboard() as key:
            browser_form(FORMS[case], key, mouse=mouse, picker="lxqt" if "-lxqt-" in case else "gtk")
    elif case in DIALOGS:
        dialogs(DIALOGS[case], mouse, gpu)
    elif case in FULLSCREEN:
        fullscreen_application(FULLSCREEN[case], gpu)
    elif case in TITLE_BUTTONS:
        title_buttons(case, mouse, gpu)
    elif case in MAXIMIZE:
        maximize_application(MAXIMIZE[case], gpu)
    elif case == "resize-title":
        editor_gesture(mouse, gpu, resize_title)
    elif case == "drag-preview":
        editor_gesture(mouse, gpu, drag_preview)
    elif case.startswith("browser-"):
        verify_gpu(gpu)
        runpy.run_path("/check/browser-defaults.py")["exercise"](case, wait, PROTOCOL, panel_state, screenshot)
    elif case.startswith("cascade-"):
        cascade_terminals(case, mouse, gpu)
    elif case in TERMINALS:
        terminal(case, mouse, gpu)
    elif case == "reuse":
        reuse(mouse, gpu)
    elif case in QUICK or case in LAUNCH:
        launch_application(case, mouse, gpu)
    elif case in WALKTHROUGH:
        with tray_fixture() as (tray, log):
            walkthrough(WALKTHROUGH[case], mouse, gpu, log)
            assert tray.poll() is None
    elif case == "tray":
        with tray_fixture() as (tray, log):
            matching_windows("documents", mouse, gpu, log)
            assert tray.poll() is None and log.read_text().count("activated /StatusNotifierItem") == 1
    elif case in ("documents", "profiles", "chrome"):
        matching_windows(case, mouse, gpu)
    else:
        recovery(case, gpu, keyboard, mouse)
    for device in (mouse, keyboard):
        if device is None:
            continue
        device.stdin.close()
        assert device.wait(timeout=5) == 0
    DONE.touch()


def recovery_window():
    # Cross the actual restart window once. The second manager must restore
    # a client that didn't exist in the first manager's checkpoint.
    clients = []

    def open_client():
        clients.append(sp.Popen(["wev"], stdout=sp.DEVNULL, stderr=sp.DEVNULL))
        wait("client checkpoint", lambda: f"checkpoint count={len(clients)} focused=true" in
             events().rsplit("started Manager ", 1)[1])

    def replace(role):
        before = events().count(READY)
        crash(role)
        wait("replacement ready", lambda: events().count(READY) == before + 1)
        if role == "Manager":
            n = len(clients)
            wait("current layout", lambda: f"manager recovery matched={n} live={n} focus=true" in
                 events().rsplit("started Manager ", 1)[1])
        assert all(p.poll() is None for p in clients)

    try:
        open_client()
        replace("Panel")
        replace("Panel")
        replace("Manager")
        open_client()
        time.sleep(61)
        replace("Manager")
        replace("Panel")
        assert "panel=44 restart=3" in events()
    finally:
        for p in clients:
            p.terminate()
            p.wait(timeout=5)


def recovery(case, gpu, keyboard, mouse):
    scale = 1.25 if case == "panel125" else 1
    logs = [Path("firefox.log"), Path("kwrite.log")]
    firefox = open_firefox(Path("profile").absolute(), logs[0])
    wait("Firefox window", lambda: "firefox" in windows() and enters(logs[0]), 22)
    document = Path("sample.txt").absolute()
    document.write_text("Evergreen recovery test\n")
    editor = open_window(logs[1], ["kwrite", document], QT_QPA_PLATFORM="wayland")
    expect_new_window(logs[1], 1)
    wait("two visible clients", lambda: len(windows()) == 2 and "count=2 focus=2" in events())
    original = frames()
    print(f"Frame warnings at second window={warnings()}", flush=True)

    def live():
        assert all(p.poll() is None for p in (firefox, editor, keyboard, mouse))
        verify_gpu(gpu)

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
        fatal_crash(FAILURES[case])

    toggle_second(mouse, logs, scale, minimize=True)
    toggle_second(mouse, logs, scale, minimize=False)
    assert frames() == before
    _, x, y, w, _ = frames()["kwrite"]
    previous = enters(logs[0])
    pointer(mouse, x + w - 18, y - 18, scale)
    assert editor.wait(timeout=10) == 0
    wait("focus return to Firefox", lambda: enters(logs[0]) > previous)
    run("wtype", "-s", "100", "-M", "alt", "-k", "F4", "-m", "alt")
    assert firefox.wait(timeout=10) == 0
    for log in logs:
        assert re.search(rb"xdg_toplevel#\d+\.close\(\)", log.read_bytes()), log


def main(case):
    assert os.getpid() <= 3 and Path.cwd() == Path("/home/test")
    apps = {"profiles": ("firefox",), "documents": ("kwrite",), "chrome": ("google-chrome-stable",)}
    for browser, tool in (("firefox", "firefox"), ("chrome", "google-chrome-stable")):
        apps["appearance-" + browser] = (tool, "dbus-run-session", "gsettings", "busctl")
    apps["browser-defaults"] = ("firefox", "google-chrome-stable", "xdg-mime", "xdg-open",
                                "kde-open", "wl-paste")
    apps["browser-portal"] = apps["browser-no-provider"] = apps["browser-defaults"] + (
        "flatpak", "dbus-update-activation-environment", "dbus-monitor", "stdbuf")
    apps["volume"] = ("wev", "pipewire", "wireplumber", "pipewire-pulse", "wpctl", "pactl")
    apps["wifi"] = apps["bluetooth"] = apps["battery"] = ("wev", "stdbuf")
    apps["tray-menu"] = ("wev", "stdbuf")
    apps["copy-konsole-chrome"] = ("konsole", "google-chrome-stable", "wl-copy", "wl-paste")
    apps["copy-alacritty-chrome"] = ("alacritty", "google-chrome-stable", "wl-copy", "wl-paste")
    apps["colors-kde"] = ("dbus-update-activation-environment", "konsole", "dolphin", "kwrite", "ark", "kcalc")
    apps["colors-others"] = ("dbus-update-activation-environment", "designer6", "firefox", "google-chrome-stable")
    apps["startup"] = ("busctl", "pgrep", "kwrite")
    apps["programs"] = ("alacritty", "pgrep")
    apps["copy-grid-files"] = ("dolphin", "kwrite", "wl-paste")
    apps["copy-grid-editors"] = ("dbus-update-activation-environment", "kwrite", "firefox", "google-chrome-stable", "wl-copy", "wl-paste")
    apps["copy-grid-terminals"] = ("dbus-update-activation-environment", "konsole", "alacritty", "kwrite", "google-chrome-stable", "wl-copy", "wl-paste")
    apps["password"] = ("wev", "stdbuf", "gdbus")
    apps["volume-keys"] = (*apps["volume"], "swaylock")
    apps["notifications"] = ("wev", "stdbuf", "swaylock", "notify-send", "gdbus")
    apps["notification-list"] = apps["notifications"]
    for name, target in NOTIFY.items():
        apps[name] = (*apps[target], "notify-send", "gdbus")
    apps["recovery-window"] = ("wev",)
    apps["save-as"] = apps["save-as-unplug"] = apps["save-as-devices"] = apps["documents"]
    for name in (*LOCK_CYCLES, *NORMAL_LOCK):
        apps[name] = apps["documents"]
    for name in ("lock-supervised", "lock-early", "lock-failure"):
        apps[name] = ("swaylock", "wev")
    for name in (*IDLE, *SLEEP):
        apps[name] = ("swaylock", "mpv") if name in ("idle-video", "idle-manual", "sleep-video", "sleep-dimming", "sleep-auto") else ("swaylock",)
    for name in LOGIN_EDITOR:
        apps[name] = ("kwrite",)
    for name in ("sleep-failure", "sleep-no-lock", "sleep-brightness", "power-restart", "power-shutdown", "power-sleep", "power-failed"):
        apps[name] = ("swaylock", "wev")
    for name in LOCKS:
        apps[name] = ("swaylock", "wev")
    apps["vm"] = ("kwrite", "remote-viewer", "qemu-system-x86_64", "busybox", "cpio")
    apps["vm-desktop"] = apps["vm-filter"] = apps["vm"] + (
        "icewm", "xterm", "xprop", "xwininfo", "xkbcomp", "ldd", "zstd")
    apps["viewer"] = ("kwrite", "Xvnc", "remote-viewer", "xev", "stdbuf")
    for name in XWAYLAND:
        apps[name] = ("kwrite", "Xwayland", "xterm")
    apps["search"] = ()
    apps["tray"] = apps["resize-title"] = apps["drag-preview"] = apps["documents"]
    for name, target in (MAXIMIZE | FULLSCREEN | TITLE_BUTTONS).items():
        apps[name] = apps[target]
    for name, browser in (WALKTHROUGH | SNAP | DIALOGS | FORMS | AUTH | SWITCH | WORKSPACE | TABS | DISPLAY_TABS).items():
        apps[name] = apps["documents"] + apps[browser]
    if case in WORKSPACE:
        apps[case] += ("gio",)
    if case in FORMS:
        apps[case] += ("dbus-monitor", "dbus-send", "stdbuf")
    apps.update({name: (name,) for name in TERMINALS})
    apps.update({f"cascade-{name}": (name,) for name in TERMINALS})
    apps.update({name: (tool,) for name, (_, tool, _) in LAUNCH.items()})
    apps.update({name: (tool,) for name, (tool, _, _) in QUICK.items()})
    apps["reuse"] += ("kwrite", "dbus-send", "dbus-monitor", "stdbuf")
    for tool in ("river", "wtype", "grim", "wlr-randr", "dbus-daemon",
                 *apps.get(case, ("firefox", "kwrite"))):
        if not shutil.which(tool):
            raise SystemExit(f"Missing {tool} inside test environment")
    wrapper = Path("/tmp/river")
    trace = "" if case == "search" else "env WAYLAND_DEBUG=server "
    args = ""
    if case in XWAYLAND:
        # Accept only the private launcher invocation. Ask River for its
        # display inside this case's private /tmp and network namespace.
        args = """[ "$*" = '-no-xwayland -log-level warning -c true' ] || exit 2
set -- -log-level warning -c 'echo "$DISPLAY" > "$XDG_RUNTIME_DIR/x-display"'
"""
    wrapper.write_text('#!/bin/sh\n' + args + 'exec ' + trace + shutil.which("river")
                       + ' "$@" 2>/tmp/river.log\n')
    wrapper.chmod(0o700)
    cmd = [LAUNCHER, "--private"]
    replacements = 2 if case == "recovery-window" else int(case in (
        "recover", "lock-manager", *LOCK_CYCLES, "lock-supervised", "lock-early", "lock-failure",
        "idle-rearm", "idle-handoff", "sleep-lock", "seat-locked"))
    sleep = runpy.run_path("/check/sleep.py") if case in SLEEP else None
    if sleep:
        sleep["prepare"](case, runpy.run_path("/check/lock.py")["prepare"])
        cmd.append("--test-lock")
        if case == "sleep-video":
            cmd.extend(["--idle-seconds", str(sleep["VIDEO_IDLE_SECONDS"])])
        cmd.append("--lock-settings" if case in ("sleep-brightness", "sleep-brightness-dim", "sleep-settings", "sleep-dimming", "sleep-screen-off", "sleep-auto", "sleep-auto-policy") else "--lock-before-sleep")
    elif case in IDLE:
        if case == "idle-rearm":
            runpy.run_path("/check/lock.py")["prepare"]("lock-retry")
        elif case == "idle-failure":
            runpy.run_path("/check/lock.py")["prepare"]("lock-failure")
        cmd.extend(["--test-lock", "--idle-seconds", "2"])
    elif case in SUPERVISED:
        runpy.run_path("/check/lock.py")["prepare"](case)
        cmd.append("--test-lock")
    if replacements or case in (*SLEEP, *IDLE, "river", *NORMAL_LOCK):
        cmd.append("--recover-manager")
    gpu = os.environ.get("EVERGREEN_TEST_RENDER_NODE", "")
    cmd.append("--")
    if case.startswith("appearance-"):
        # Recreate trial bus activation, still inside the disposable HOME,
        # private River and offline namespace. Never inherit a host bus.
        cmd.extend(["env", "XDG_CURRENT_DESKTOP=Evergreen",
                    "XDG_DATA_DIRS=/check/share:/usr/local/share:/usr/share",
                    "dbus-run-session", "--"])
    cmd.extend([sys.executable, "-I", __file__, case, "client", gpu])
    env = dict(os.environ, PATH="/tmp:" + os.environ["PATH"], EVERGREEN_TEST_TRACE_STATE="1")
    if case == "startup":
        env["EVERGREEN_TEST_STARTUP"] = "1"
    if case == "lock-menu-rtl":
        env["EVERGREEN_TEST_RTL"] = "1"
    if case in TWO_OUTPUTS:
        env["EVERGREEN_TEST_OUTPUTS"] = "2"
    terminal_name = case.removeprefix("cascade-")
    if terminal_name in TERMINALS:
        env["EVERGREEN_TERMINAL_DESKTOP"] = TERMINALS[terminal_name]
    if case == "reuse":
        env["EVERGREEN_QUICK_LAUNCH"] = ":org.kde.plasma-systemmonitor.desktop:"
    if case in QUICK and QUICK[case][2]:
        env["EVERGREEN_QUICK_LAUNCH"] = QUICK[case][2]
    baseline = set(Path("/proc").glob("[0-9]*"))
    fixture = sleep["fixture"](case, env, wait, DONE) if sleep else nullcontext()
    with fixture, EVENTS.open("w") as log:
        status = sp.run(cmd, env=env, stderr=log).returncode
    result = events()
    if not DONE.exists():
        print(result[-1900:], file=sys.stderr)
        raise AssertionError(f"{case} failed before completing the requested checks")
    if sleep and case in sleep["FATAL"]:
        assert status == 1 and sleep["FATAL"][case] in result, result[-500:]
        assert "sleep delay released" not in result and "River reported lock" not in result
        assert "confirmed emergency cover" not in result
    else:
        assert status == int(case in FAILURES), (status, result[-300:])
    assert result.count("started Panel ") == 1 + RESTARTS.get(case, 0)
    assert result.count("started Manager ") == 1 + replacements
    assert result.count("started River ") == result.count("started Bus ") == 1
    assert result.count("manager lost, starting one replacement") == replacements
    if case in FAILURES:
        role = FAILURES[case]
        reason = result.splitlines()[-1]
        assert (f"{role} exited" in reason
                or (role == "Manager" and "manager report pipe closed" in reason)), reason
    root = Path(re.search(r"session directory (\S+)", result)[1])
    assert not root.exists()
    assert not set(Path("/proc").glob("[0-9]*")) - baseline
    if case == "viewer" or case in XWAYLAND:
        assert not list(Path("/tmp/.X11-unix").glob("X*")), "X11 socket survived shutdown"
    print(f"PASS {case} status={status} renderer={gpu or 'software'} frame warnings={warnings()}")


if __name__ == "__main__":
    if not __debug__ or os.getuid() == 0 or Path(__file__) != Path("/check/test.py"):
        raise SystemExit("Run scripts/check-apps as an ordinary user")
    if len(sys.argv) == 2:
        main(sys.argv[1])
    else:
        exercise(sys.argv[1], sys.argv[3])
