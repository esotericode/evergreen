# SPDX-License-Identifier: GPL-3.0-or-later
"""Open numbered documents on a disposable Evergreen display."""
import os
import sys
from pathlib import Path

import gi

assert os.environ["WAYLAND_DISPLAY"].startswith(os.environ["XDG_RUNTIME_DIR"] + "/wayland-")
gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, GLib, Gtk

windows = []
count = int(sys.argv[1]) if len(sys.argv) > 1 else 8


def key_pressed(_controller, key, _code, _state, number):
    if key == Gdk.KEY_z:
        print("typed in document", number)
    return False


def add():
    number = len(windows) + 1
    title = ("تقرير المشروع للربع الأخير من العام" if number % 2 == 0 else
             "Project report for the final quarter of the year")
    window = Gtk.Window(title=f"{title} — {number:02}.odt")
    if number == 2 and "--short" in sys.argv:
        window.set_title("تقرير")
    if "--duplicates" in sys.argv:
        window.set_title("Draft.txt")
        window.connect("close-request", lambda *_: print("close request", number))
    window.set_default_size(340, 176)
    window.set_child(Gtk.Label(label=f"Test document {number}"))
    keys = Gtk.EventControllerKey.new()
    keys.connect("key-pressed", key_pressed, number)
    window.add_controller(keys)
    windows.append(window)
    if number < count:
        window.connect("map", lambda *_: GLib.idle_add(add))
    window.present()
    return False


def control():
    # Change a window independently of keyboard focus and held pointer buttons.
    for action in ("rename", "remove", "reopen"):
        marker = Path(action)
        if marker.exists():
            marker.unlink()
            if action == "rename":
                windows[0].set_title("Edited.txt")
            elif action == "remove":
                windows[1].destroy()
            else:
                add()
    return True


add()
if "--duplicates" in sys.argv:
    root = Path(os.environ["XDG_RUNTIME_DIR"]).parent
    if not (count == 2 and root.parent == Path("/tmp")
            and root.name.startswith("evergreen-session-") and Path.cwd() == root / "home"):
        raise SystemExit("Expected two documents in the disposable session home")
    GLib.timeout_add(30, control)
GLib.MainLoop().run()
