# SPDX-License-Identifier: GPL-3.0-or-later
"""Stay open until the private session test has observed the save prompt."""
import os

if not os.environ["WAYLAND_DISPLAY"].startswith(os.environ["XDG_RUNTIME_DIR"] + "/wayland-"):
    raise SystemExit("Expected a private socket")

os.environ["GDK_BACKEND"] = "wayland"
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk

loop = GLib.MainLoop()
window = Gtk.Window(title="Slow task")
window.set_default_size(300, 200)


def active(win, _prop):
    if win.is_active():
        print("slow activated")


def finish():
    if not os.path.exists("finish-close"):
        return True
    window.destroy()
    print("slow closed")
    loop.quit()
    return False


def close(_win):
    print("slow close request")
    GLib.timeout_add(25, finish)
    return True


window.connect("notify::is-active", active)
window.connect("close-request", close)
window.present()
loop.run()
