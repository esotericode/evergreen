# SPDX-License-Identifier: GPL-3.0-or-later
"""Offer a two-pixel test texture on Ctrl+C from a focused GTK window."""
from pathlib import Path
import os

import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gdk, GLib


def copy(controller, key, code, modifiers):
    if key == Gdk.KEY_c and modifiers & Gdk.ModifierType.CONTROL_MASK:
        provider = Gdk.ContentProvider.new_for_bytes("image/png", texture.save_to_png_bytes())
        assert window.get_clipboard().set_content(provider)
        return True
    return False


if __name__ == "__main__":
    root = Path(os.environ["XDG_RUNTIME_DIR"]).parent
    assert (root.parent == Path("/tmp") and root.name.startswith("evergreen-session-")
            and Path.cwd() == root / "home" and Path(os.environ["WAYLAND_DISPLAY"]).parent == root / "run")
    pixels = GLib.Bytes.new(bytes([255, 0, 0, 255, 0, 0, 255, 255]))
    texture = Gdk.MemoryTexture.new(2, 1, Gdk.MemoryFormat.R8G8B8A8, pixels, 8)
    window = Gtk.Window(title="Test image")
    window.set_child(Gtk.Picture.new_for_paintable(texture))
    window.set_default_size(280, 140)
    keys = Gtk.EventControllerKey.new()
    keys.connect("key-pressed", copy)
    window.add_controller(keys)
    window.present()
    GLib.MainLoop().run()
