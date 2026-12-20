# SPDX-License-Identifier: GPL-3.0-or-later
"""Open numbered documents on a disposable Evergreen display."""
import os
import sys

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


add()
GLib.MainLoop().run()
