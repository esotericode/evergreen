# SPDX-License-Identifier: GPL-3.0-or-later
"""Request interactive operations through GTK on a private Wayland socket."""
import os

if not os.environ["WAYLAND_DISPLAY"].startswith(os.environ["XDG_RUNTIME_DIR"] + "/wayland-"):
    raise SystemExit("Expected a private socket")

os.environ["GDK_BACKEND"] = "wayland"
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, GLib, Gtk

loop = GLib.MainLoop()
window = Gtk.Window(title="Floating test window")
window.set_decorated(False)
window.set_default_size(400, 260)
window.set_size_request(220, 160)


def pressed(gesture, count, x, y):
    surface = window.get_surface()
    device = gesture.get_current_event_device()
    button = gesture.get_current_button()
    stamp = gesture.get_current_event_time()
    if button == 1:
        surface.begin_move(device, button, x, y, stamp)
        # River takes the pointer. A release outside this window might
        # never reach the gesture, including after an Escape cancellation.
        gesture.reset()
        print("move requested")
    elif button == 3:
        surface.begin_resize(Gdk.SurfaceEdge.SOUTH_EAST, device, button, x, y, stamp)
        print("resize requested")


def position(_, x, y):
    print("pointer", round(x), round(y))


def key_pressed(_, key, code, modifiers):
    if key == Gdk.KEY_F11:
        if window.is_fullscreen():
            window.unfullscreen()
        else:
            window.fullscreen()
        return True
    return False


keys = Gtk.EventControllerKey.new()
keys.connect("key-pressed", key_pressed)
window.add_controller(keys)
motion = Gtk.EventControllerMotion.new()
motion.connect("enter", position)
motion.connect("motion", position)
motion.connect("leave", lambda *_: print("pointer left"))
window.add_controller(motion)
gesture = Gtk.GestureClick.new()
gesture.set_button(0)
gesture.connect("pressed", pressed)
window.add_controller(gesture)
window.connect("close-request", lambda *_: loop.quit())
window.present()
window.get_surface().connect("layout", lambda _, w, h: print("size", w, h))
loop.run()
