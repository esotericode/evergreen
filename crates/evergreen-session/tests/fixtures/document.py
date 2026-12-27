# SPDX-License-Identifier: GPL-3.0-or-later
"""Synthetic unsaved document for the private Wayland shortcut test."""
import os
import sys

if not os.environ["WAYLAND_DISPLAY"].startswith(os.environ["XDG_RUNTIME_DIR"] + "/wayland-"):
    raise SystemExit("Expected a private socket")

os.environ["GDK_BACKEND"] = "wayland"
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, GLib, Gtk

owner = Gtk.Window(title="Test document")
owner.set_default_size(540, 320)
owner.set_child(Gtk.Label(label="An unsaved test document"))
dialog = None
requests = 0

if sys.argv[1:] in (["displays"], ["asks"]):
    colors = Gtk.CssProvider()
    colors.load_from_data(b"""
        window label { background-color: #2878a0; }
        .prompt label { background-color: #b45a28; }
    """)
    Gtk.StyleContext.add_provider_for_display(owner.get_display(), colors, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)


def respond(window, response):
    global dialog
    if response in (Gtk.ResponseType.CANCEL, Gtk.ResponseType.DELETE_EVENT):
        print("cancelled", requests)
    window.destroy()
    dialog = None


def on_close(window):
    global dialog, requests
    requests += 1
    print("close request", requests)
    if requests == 3:
        return True
    if dialog is None:
        dialog = Gtk.MessageDialog(
            transient_for=window, modal=True, buttons=Gtk.ButtonsType.OK_CANCEL,
            message_type=Gtk.MessageType.QUESTION, text="Save the test document?",
        )
        dialog.add_css_class("prompt")
        dialog.connect("response", respond)
        dialog.connect("notify::is-active", focused, "dialog")
        dialog.present()
    return True


def focused(window, _prop, name):
    if window.is_active():
        print(name, "focused", requests)


def key_pressed(_controller, key, *_args):
    if key == Gdk.KEY_x and requests == 3:
        owner.destroy()
        print("document closed")
        return True
    if key == Gdk.KEY_z and owner.is_active() and dialog is None:
        print("owner received key", requests)
    return False


keyboard = Gtk.EventControllerKey.new()
keyboard.connect("key-pressed", key_pressed)
owner.add_controller(keyboard)
owner.connect("notify::is-active", focused, "owner")
owner.connect("close-request", on_close)
owner.present()


def asked():
    # Like a copy that finds an existing file while someone works elsewhere.
    if not os.path.exists("ask"):
        return True
    on_close(owner)
    return False


if sys.argv[1:] == ["asks"]:
    GLib.timeout_add(100, asked)
GLib.MainLoop().run()
