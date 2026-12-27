# SPDX-License-Identifier: GPL-3.0-or-later
"""Copy from every kind of application to every other kind. Text, marked text,
files, pictures and large documents."""
import os
import signal
import subprocess as sp
import sys
import time
from pathlib import Path

GROUPS = {
    "editors": ("kwrite", "firefox", "chrome", "gtk4", "gtk3"),
    "terminals": ("konsole", "alacritty", "kwrite", "chrome", "gtk4"),
}
TERMINALS = ("konsole", "alacritty")
PAGE = """<!doctype html><title>Words</title>
<style>html, body, textarea { margin: 0; width: 100%; height: 95%; border: 0 }</style>
<textarea autofocus></textarea>"""
EDITOR = """
import sys, gi
gi.require_version("Gtk", sys.argv[1])
from gi.repository import Gtk, GLib
loop = GLib.MainLoop()
if sys.argv[1] == "3.0":
    Gtk.init([])
    window = Gtk.Window(title="Words")
    window.add(Gtk.TextView())
    window.connect("destroy", lambda *_: loop.quit())
    window.show_all()
else:
    window = Gtk.Window(title="Words")
    window.set_child(Gtk.TextView())
    window.connect("close-request", lambda *_: loop.quit())
    window.present()
loop.run()
"""
# Linux key codes. Applications look at the layout of a real keyboard, which
# never changes between two keys.
CODES = {name: code for row, first in (("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44))
         for code, name in enumerate(row, first)}
CODES |= {"Return": 28, " ": 57, "Tab": 15, "Escape": 1, "BackSpace": 14, "F1": 59, "F4": 62, "Up": 103,
          "Insert": 110, "Delete": 111}
MODIFIERS = {"shift": 1, "ctrl": 4, "alt": 8, "logo": 64}
LETTERS = "abcdefghijklmnopqrstuvwxyz"


def every_pair(names):
    """One walk that takes each step from one name to another exactly once."""
    left = {a: [b for b in names if b != a] for a in names}
    stack, walk = [names[0]], []
    while stack:
        if left[stack[-1]]:
            stack.append(left[stack[-1]].pop())
        else:
            walk.append(stack.pop())
    assert len(walk) == len(names) * (len(names) - 1) + 1
    return walk[::-1]


def chords(switch_key):
    def key(*combinations):
        for combination in combinations:
            *mods, last = combination.split("+")
            switch_key(f"{sum(MODIFIERS[m] for m in mods)} {CODES[last]}")
    return key


def clipboard(kind=None):
    kinds = ("--type", kind) if kind else ()
    return sp.run(["wl-paste", "-n", *kinds], capture_output=True, timeout=5).stdout


def files(mouse, switch_key, pointer, wait, enters, open_window):
    key = chords(switch_key)
    here, there = Path("here").absolute(), Path("there").absolute()
    here.mkdir()
    there.mkdir()
    names = "Größe 한글.txt", "second.txt"
    logs = iter(Path(f"window-{n}.log") for n in range(20))

    def opened(*command, **extra):
        log = next(logs)
        app = open_window(log, command, QT_QPA_PLATFORM="wayland", **extra)
        wait(f"{command[0]} open", lambda: enters(log), 20)
        time.sleep(1.2)
        return app

    def close(app):
        key("alt+F4")
        app.wait(timeout=12)
        time.sleep(1)

    def arrived(names):
        return all((there / name).exists() and (there / name).read_text() == name for name in names)

    # Copy from one folder window to another, with the first still open or not.
    for verb, leave in (("c", False), ("c", True), ("x", False), ("x", True)):
        for name in names:
            (here / name).write_text(name)
            (there / name).unlink(missing_ok=True)
        source = opened("dolphin", "--new-window", here)
        key("ctrl+a", "ctrl+" + verb)
        wait("files offered", lambda: clipboard("text/uri-list").count(b"file://") == 2)
        if leave:
            close(source)
            assert clipboard("text/uri-list").count(b"file://") == 2, "the files went with their window"
        target = opened("dolphin", "--new-window", there)
        key("ctrl+v")
        wait("files pasted", lambda: arrived(names), 10)
        # Cutting moves them, also when the window that cut them is gone.
        wait("originals", lambda: all((here / name).exists() == (verb == "c") for name in names), 5)
        close(target)
        if not leave:
            close(source)
        print("files", "moved" if verb == "x" else "copied", "after closing" if leave else "", flush=True)

    picture = opened(sys.executable, "-I", "/check/image-clipboard.py", GDK_BACKEND="wayland")
    key("ctrl+c")
    wait("picture offered", lambda: clipboard("image/png").startswith(b"\x89PNG"))
    png = clipboard("image/png")
    picture.terminate()  # It has nothing to close it with.
    picture.wait(timeout=5)
    time.sleep(1)
    assert clipboard("image/png") == png, "the picture went with its window"
    # Dolphin makes a file in the first format that it is offered.
    target = opened("dolphin", "--new-window", there)
    before = set(there.iterdir())
    key("ctrl+v")
    time.sleep(1.5)
    key("Return")
    made = lambda: [new.read_bytes() for new in set(there.iterdir()) - before if new.suffix == ".png"]
    wait("picture pasted into a folder", lambda: made() == [png], 5)
    close(target)
    print("picture after closing", flush=True)

    text = "".join(f"{n} Größe 한글\n" for n in range(250_000))
    large = Path("large.txt")
    large.write_text(text)
    editor = opened("kwrite", large)
    time.sleep(2)
    key("ctrl+a", "ctrl+c")
    wait("large text", lambda: clipboard().decode() == text, 10)
    time.sleep(1)
    close(editor)
    assert clipboard().decode() == text, "the large text went with its window"
    print("large text after closing", len(text.encode()), flush=True)


def exercise(group, mouse, switch_key, pointer, wait, enters, open_window, open_browser):
    if group == "files":
        return files(mouse, switch_key, pointer, wait, enters, open_window)
    # The defaults that the package installs.
    schemas = Path("schemas").absolute()
    schemas.mkdir()
    for schema in Path("/usr/share/glib-2.0/schemas").iterdir():
        if schema.suffix in (".xml", ".override"):
            (schemas / schema.name).symlink_to(schema)
    (schemas / "50_evergreen.gschema.override").unlink(missing_ok=True)
    (schemas / "50_evergreen.gschema.override").symlink_to("/check/buttons.override")
    sp.run(["glib-compile-schemas", schemas], check=True, timeout=10, stderr=sp.DEVNULL)
    defaults = {"GSETTINGS_SCHEMA_DIR": str(schemas), "XDG_CURRENT_DESKTOP": "Evergreen"}
    os.environ.update(defaults)
    # GTK 4 asks the settings portal, which the bus starts.
    sp.run(["dbus-update-activation-environment", *defaults], check=True, timeout=5)
    names, apps, logs, recent, failures = GROUPS[group], {}, {}, [], []
    page = Path("words.html").absolute()
    page.write_text(PAGE)
    # Short names for what the terminals run.
    Path("p").write_text("clear; exec cat > typed\n")
    Path("m").write_text("clear; cat > marked; mv marked typed\n")
    Path("c").write_text("clear; yes $(cat typed) | head -90\n")
    editor = Path("editor.py")
    editor.write_text(EDITOR)

    key = chords(switch_key)

    def write(text):
        key(*text)

    def held():
        return clipboard().decode()

    def offer(text):
        sp.run(["wl-copy", text], check=True, timeout=5)

    def expect(what, text):
        try:
            wait(what, lambda: held() == text, 3)
            return True
        except AssertionError:
            failures.append(f"{what}: {held()!r} instead of {text!r}")
            print("FAILED", failures[-1], flush=True)
            offer(text[:-1])
            return False

    def switch(name):
        steps = recent.index(name)
        if steps == 0:
            return
        before = enters(logs[name])
        switch_key(*["next"] * steps, "release")
        wait("switch to " + name, lambda: enters(logs[name]) > before, 5)
        recent.insert(0, recent.pop(steps))

    def paste(name, letter):
        """Replace the contents and add a letter, so that it is new text."""
        if name in TERMINALS:
            Path("typed").unlink(missing_ok=True)
            write("sh p")
            key("Return")
            wait("cat", Path("typed").exists)
            time.sleep(.1)
            key("ctrl+shift+v")
            time.sleep(.1)
            key(letter, "Return", "ctrl+d")
            time.sleep(.1)
        else:
            key("ctrl+a", "ctrl+v")
            time.sleep(.1)
            write(letter)

    def copy(name):
        if name in TERMINALS:
            write("sh c")
            key("Return")
            time.sleep(.6)
            pointer(mouse, 20, 300, 1)
            pointer(mouse, 20, 300, 1)
            time.sleep(.1)
            key("ctrl+shift+c")
        else:
            key("ctrl+a", "ctrl+c")

    for name in names:
        log = logs[name] = Path(name + ".log")
        if name in ("firefox", "chrome"):
            apps[name] = open_browser(name, Path("profile-" + name).absolute(), log, page.as_uri())
        elif name == "kwrite":
            Path("words.txt").touch()
            apps[name] = open_window(log, ["kwrite", "words.txt"], QT_QPA_PLATFORM="wayland")
        elif name in TERMINALS:
            apps[name] = open_window(log, [name], QT_QPA_PLATFORM="wayland")
        else:
            apps[name] = open_window(log, [sys.executable, "-I", editor, name[-1] + ".0"], GDK_BACKEND="wayland")
        wait(name + " open", lambda: enters(log), 20)
        recent.insert(0, name)
        time.sleep(1.5 if name in ("firefox", "chrome") else .4)
        key("logo+Up")
        time.sleep(.3)
        pointer(mouse, 640, 400, 1)

    walk = every_pair(names)
    # Konsole marks one word at a time, and ends it where the script changes.
    text = "Größe" if group == "terminals" else "Größe한글"
    offer(text)
    last = "wl-copy"
    for step, name in enumerate(walk):
        letter = LETTERS[step % len(LETTERS)]
        switch(name)
        paste(name, letter)
        copy(name)
        if expect(f"{last} to {name}", text + letter):
            text += letter
        last = name
    print("pairs", len(walk) - 1, "failed", len(failures), flush=True)

    # Mark text in one and press the middle button in the next.
    for name, target in zip(names, (*names[1:], names[0])):
        switch(target)
        if target in TERMINALS:
            write("sh m")
            key("Return")
        else:
            key("ctrl+a", "BackSpace")
        # Marking comes last. Emptying the target marked its old text.
        switch(name)
        paste(name, "m")
        copy(name)
        if not expect(f"before marking in {name}", text + "m"):
            continue
        text += "m"
        switch(target)
        pointer(mouse, 640, 400, 1, button="middle")
        time.sleep(.3)
        key("n", *(("Return", "ctrl+d") if target in TERMINALS else ()))
        time.sleep(.1)
        copy(target)
        if expect(f"marked in {name} for {target}", text + "n"):
            text += "n"

    # Start has a text field of its own.
    key("alt+F1")
    time.sleep(.6)
    paste("start", "s")
    copy("start")
    if expect(f"{last} to Start", text + "s"):
        text += "s"
    key("ctrl+a", "shift+Delete", "shift+Insert")
    time.sleep(.1)
    write("u")
    copy("start")
    if expect("cut and pasted in Start with the older keys", text + "u"):
        text += "u"
    key("Escape", "Escape")
    time.sleep(.5)
    # A program that hangs has to hang alone.
    hung = sp.Popen(["wl-copy", "--foreground", "hung"])
    wait("last copy before it hangs", lambda: held() == "hung")
    hung.send_signal(signal.SIGSTOP)
    before = enters(logs[recent[0]])
    key("alt+F1")
    time.sleep(.6)
    key("ctrl+v", "Escape", "Escape")
    wait("Start closed after pasting from a program that hangs", lambda: enters(logs[recent[0]]) > before, 2)
    hung.kill()
    hung.wait(timeout=5)
    offer(text)
    time.sleep(.5)
    switch(recent[1])
    paste(recent[0], "t")
    copy(recent[0])
    if expect(f"Start to {recent[0]}", text + "t"):
        text += "t"

    # Nothing is lost with its application, whichever one it is.
    for name in list(recent):
        switch(name)
        paste(name, "q")
        copy(name)
        if not expect("before closing " + name, text + "q"):
            continue
        text += "q"
        if name in TERMINALS:
            write("exit")
            key("Return")
        elif name == "kwrite":
            key("ctrl+s", "alt+F4")
        else:
            key("alt+F4")
        apps[name].wait(timeout=12)
        recent.remove(name)
        time.sleep(1)
        expect("after closing " + name, text)
    assert not failures, failures
