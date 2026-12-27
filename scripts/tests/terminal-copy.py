# SPDX-License-Identifier: GPL-3.0-or-later
"""Copy text from a Chrome application window into a terminal and back."""
import base64
import subprocess as sp
import time
from pathlib import Path

TEXT, BUTTON = (40, 200, 120), (200, 60, 160)
LINE = "Evergreen copies this line"
MANY = "first line\nsecond line\nthird line"
PAGE = """<!doctype html><title>Words</title><style>
html, body { margin: 0; background: #fff; overflow: hidden }
div { position: fixed; left: 0; white-space: nowrap }
#line { top: 0; background: rgb(40, 200, 120); font: 24px/60px sans-serif }
#copy { top: 100px; background: rgb(200, 60, 160); width: 120px; height: 60px }
</style><div id=line>%s</div><div id=copy></div><script>
copy.onclick = () => navigator.clipboard.writeText(%r);
</script>"""
# Right of the browser and below the first lines of the terminal.
SHELL = 1000, 560


def exercise(terminal, mouse, pointer, wait, run, enters, open_window):
    page = Path("words.html").absolute()
    page.write_text(PAGE % (LINE, MANY))
    logs = Path("words.log"), Path("terminal.log")

    def box(color):
        shot = sp.check_output(["grim", "-t", "ppm", "-"], timeout=5)[len(b"P6\n1280 720\n255\n"):]
        wanted = bytes(color)
        found = [divmod(i // 3, 1280) for i in range(0, len(shot), 3) if shot[i:i + 3] == wanted]
        if len(found) < 500:
            return None
        ys, xs = zip(*found)
        return min(xs), min(ys), max(xs), max(ys)

    def key(*names):
        for name in names:
            *mods, last = name.split("+")
            args = [a for m in mods for a in ("-M", m)]
            run("wtype", "-s", "150", *args, "-k", last, *[a for m in mods for a in ("-m", m)])

    def focus(log, x, y):
        before = enters(log)
        pointer(mouse, x, y, 1)
        try:
            wait("focus", lambda: enters(log) > before, 1)
        except AssertionError:
            pass  # It had the focus already.

    def command(line):
        focus(logs[1], *SHELL)
        run("wtype", "-s", "150", line, "-k", "Return")

    def paste(name, expected, how):
        target = Path(name)
        command(f"cat > {name}")
        wait("cat", target.exists)
        how()
        time.sleep(.5)
        pointer(mouse, *SHELL, 1)
        key("Return", "ctrl+d")
        try:
            wait(name, lambda: target.read_text() == expected + "\n")
        except AssertionError:
            raise AssertionError(f"{name}: pasted {target.read_text()!r}") from None
        print("copied", name, flush=True)

    window = open_window(logs[1], [terminal], QT_QPA_PLATFORM="wayland")
    wait("terminal", lambda: enters(logs[1]), 20)
    key("logo+Right")
    browser = open_window(logs[0], [
        "google-chrome-stable", "--ozone-platform=wayland", f"--user-data-dir={Path('chrome').absolute()}",
        "--no-first-run", "--no-default-browser-check", "--disable-background-networking",
        "--window-size=600,300", f"--app={page.as_uri()}"])
    wait("page", lambda: box(TEXT), 20)
    key("logo+Left")
    wait("page at the left edge", lambda: (box(TEXT) or [99])[0] < 20)
    time.sleep(1)
    left, top, right, bottom = box(TEXT)
    middle = (top + bottom) // 2
    button = box(BUTTON)
    button = button[0] + 60, button[1] + 30

    def select():
        focus(logs[0], button[0] + 200, button[1])
        pointer(mouse, left + 1, middle, 1, right - left - 2, 0)

    def line():
        select()
        key("ctrl+c")
        time.sleep(.3)

    def lines():
        focus(logs[0], button[0] + 200, button[1])
        pointer(mouse, *button, 1)
        time.sleep(.3)

    def keys():
        key("ctrl+shift+v")

    line()
    paste("keys", LINE, keys)
    lines()
    paste("button", MANY, keys)
    select()
    paste("marked", LINE, lambda: pointer(mouse, *SHELL, 1, button="middle"))
    if terminal == "konsole":  # Alacritty takes no dropped text.
        select()
        paste("dropped", LINE, lambda: pointer(
            mouse, left + 60, middle, 1, SHELL[0] - left - 60, SHELL[1] - middle, button="carry"))

    # The terminal copies while the browser has the keyboard, as a program in
    # it can do at any time. River may refuse that. Later copies still count.
    old = base64.b64encode(b"old words of the terminal").decode()
    command(f"sleep 4; printf '\\033]52;c;{old}\\a'; touch late")
    line()
    assert not Path("late").exists(), "the terminal copied too early"
    wait("late copy", Path("late").exists, 6)
    time.sleep(.5)
    lines()
    paste("after-late", MANY, keys)
    line()
    paste("after-late-again", LINE, keys)

    # Emptied on purpose stays empty.
    def held():
        return sp.run(["wl-paste", "-n"], capture_output=True, text=True, timeout=5).stdout

    assert held() == LINE
    run("wl-copy", "--clear")
    time.sleep(3)
    assert held() == "", "a cleared clipboard came back"

    # Text outlives its application, also with several lines.
    lines()
    browser.terminate()
    browser.wait(timeout=8)
    paste("after-closing", MANY, keys)
    assert window.poll() is None
    window.terminate()
    window.wait(timeout=8)
