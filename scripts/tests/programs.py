# SPDX-License-Identifier: GPL-3.0-or-later
"""Start finds programs that need a terminal, says when one does not open, and
the taskbar knows windows by the name that their desktop file announces."""
import os
from pathlib import Path
import subprocess as sp
import sys
import time

MAGENTA = (255, 0, 255)
ICON = """<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><path fill="#f0f" d="M0 0h48v48H0z"/></svg>"""


def exercise(wait, run, events):
    home = Path.home()
    icon = home / "icon.svg"
    icon.write_text(ICON)
    apps = Path(os.environ["XDG_DATA_HOME"]) / "applications"
    apps.mkdir(parents=True)

    def entry(name, command, extra=""):
        text = f"[Desktop Entry]\nType=Application\nName={name}\nIcon={icon}\nExec={command}\n{extra}\n"
        (apps / f"{name.lower()}.desktop").write_text(text)

    entry("Toolbox", "/usr/bin/python3 -I /check/programs.py one %F two", "Terminal=true")
    entry("Greeter", "alacritty --class org.example.Hello", "StartupWMClass=org.example.Hello")
    entry("Broken", "/usr/bin/false")
    time.sleep(1.5)

    def pixels(left, top, width, height):
        shot = sp.check_output(["grim", "-t", "ppm", "-g", f"{left},{top} {width}x{height}", "-"], timeout=5)
        body = shot[-width * height * 3:]
        return list(zip(body[::3], body[1::3], body[2::3]))

    # The first task button, past the quick launchers.
    marked = lambda: pixels(160, 676, 200, 44).count(MAGENTA) > 100
    card = lambda: "notifications live=1 shown=1" in events()

    def start(name):
        run("wtype", "-M", "alt", "-k", "F1", "-m", "alt")
        time.sleep(.6)
        run("wtype", name)
        time.sleep(.6)
        run("wtype", "-k", "Return")

    seen = home / "toolbox"
    start("toolbox")
    wait("program in a terminal", seen.exists)
    assert seen.read_text() == "True one two", seen.read_text()

    def closed():
        # The program runs before its window takes keys.
        run("wtype", "-k", "Return")
        time.sleep(.3)
        return not sp.run(["pgrep", "-x", "alacritty"], capture_output=True).stdout
    wait("terminal closed", closed)

    assert not marked()
    start("greeter")
    wait("icon in the taskbar", marked)
    # Its window was there. Whatever went wrong later is not a failed start.
    sp.run(["pkill", "-KILL", "-x", "alacritty"], check=True)
    wait("window gone", lambda: not marked())
    time.sleep(1.5)
    assert not card(), "a card about a program that did open"

    start("broken")
    wait("card about the failed start", card)


if __name__ == "__main__":
    Path.home().joinpath("toolbox").write_text(" ".join([str(os.isatty(0)), *sys.argv[1:]]))
    input()
