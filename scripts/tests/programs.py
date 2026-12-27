# SPDX-License-Identifier: GPL-3.0-or-later
"""Start finds programs that need a terminal, says when one does not open, and
the taskbar knows windows by the name that their desktop file announces. Files
open in the program that Evergreen's list names, unless a person chose one."""
import os
from pathlib import Path
import signal
import subprocess as sp
import sys
import time

MAGENTA = (255, 0, 255)
ICON = """<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><path fill="#f0f" d="M0 0h48v48H0z"/></svg>"""


def exercise(wait, run, events):
    home = Path.home()
    files(home)
    icon = home / "icon.svg"
    icon.write_text(ICON)
    apps = Path(os.environ["XDG_DATA_HOME"]) / "applications"
    apps.mkdir(parents=True)

    def entry(name, command, extra=""):
        text = f"[Desktop Entry]\nType=Application\nName={name}\nIcon={icon}\nExec={command}\n{extra}\n"
        (apps / f"{name.lower()}.desktop").write_text(text)

    entry("Toolbox", "/usr/bin/python3 -I /check/programs.py one %F two", "Terminal=true")
    entry("Greeter", "/usr/bin/python3 -I /check/programs.py greeter", "StartupWMClass=org.example.Hello")
    entry("Broken", "/usr/bin/python3 -I /check/programs.py fail")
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
    os.kill(int((home / "greeter").read_text()), signal.SIGKILL)
    wait("window gone", lambda: not marked())
    time.sleep(1.5)
    assert not card(), "a card about a program that did open"

    start("broken")
    wait("waiting for a second program", (home / "ready").exists)
    other = sp.Popen(["alacritty", "--class", "org.example.Hello"])
    try:
        wait("unrelated window", marked)
        assert not card()
        (home / "finish").touch()
        wait("failed program reached its exit", (home / "failed").exists)
        wait("card despite the other application", card)
    finally:
        other.terminate()
        other.wait(timeout=5)


def files(home):
    """What opens a file, asked in the two ways that programs use."""
    listed = {}
    for line in Path("/check/share/applications/evergreen-mimeapps.list").read_text().splitlines():
        if "=" in line:
            kind, names = line.split("=")
            assert kind not in listed and names.endswith(";"), line
            listed[kind] = names.split(";")[:-1]
    env = dict(os.environ, XDG_CURRENT_DESKTOP="Evergreen",
               XDG_DATA_DIRS="/check/share:/usr/local/share:/usr/share")
    ask = lambda *args: sp.run(args, env=env, capture_output=True, text=True, timeout=9).stdout.strip()
    tried = 0
    # A resolver can faithfully open a picture in a browser if the shipped
    # list is wrong. Check the intended defaults independently of that list.
    preferred = {
        "text/plain": "org.kde.kate.desktop",
        "text/x-python": "org.kde.kate.desktop",
        "application/json": "org.kde.kate.desktop",
        "application/xml": "org.kde.kate.desktop",
        "image/png": "org.kde.gwenview.desktop",
        "video/mp4": "org.kde.haruna.desktop",
        "audio/flac": "org.kde.elisa.desktop",
        "application/pdf": "org.kde.okular.desktop",
        "application/zip": "org.kde.ark.desktop",
        "inode/directory": "org.kde.dolphin.desktop",
    }
    for kind, name in preferred.items():
        assert listed[kind][0] == name, (kind, name, listed[kind])
        first = [name for name in listed[kind] if Path("/usr/share/applications", name).exists()][:1]
        if first:
            tried += 1
            answers = ask("xdg-mime", "query", "default", kind), ask("gio", "mime", kind).split("\n")[0].split()[-1]
            assert answers == (first[0], first[0]), (kind, first, answers)
    assert tried > 3, "too few programs here to tell"
    # The choice of a person comes first.
    own = Path(os.environ.get("XDG_CONFIG_HOME") or home / ".config") / "mimeapps.list"
    own.parent.mkdir(parents=True, exist_ok=True)
    own.write_text("[Default Applications]\ntext/plain=Alacritty.desktop\n")
    assert ask("xdg-mime", "query", "default", "text/plain") == "Alacritty.desktop"
    own.unlink()


if __name__ == "__main__":
    home = Path.home()
    if sys.argv[1] == "greeter":
        (home / "greeter").write_text(str(os.getpid()))
        os.execlp("alacritty", "alacritty", "--class", "org.example.Hello")
    if sys.argv[1] == "fail":
        (home / "ready").touch()
        for _ in range(150):
            if (home / "finish").exists():
                (home / "failed").touch()
                sys.exit(1)
            time.sleep(.1)
        sys.exit(2)
    home.joinpath("toolbox").write_text(" ".join([str(os.isatty(0)), *sys.argv[1:]]))
    input()
