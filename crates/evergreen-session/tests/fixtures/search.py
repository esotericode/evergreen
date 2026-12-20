# SPDX-License-Identifier: GPL-3.0-or-later
"""Open a synthetic document and register it on the disposable recent list."""
import os
from pathlib import Path

home = Path.home()
if not (Path.cwd() == home and home.parent.parent == Path("/tmp")
        and home.parent.name.startswith("evergreen-session-")
        and Path(os.environ["WAYLAND_DISPLAY"]).parent == home.parent / "run"
        and Path(os.environ["XDG_DATA_HOME"]) == home / ".local/share"):
    raise SystemExit("Expected a private Evergreen session")

os.environ["GDK_BACKEND"] = "wayland"
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk

# GtkRecentManager needs both fields to serialize a valid application entry.
GLib.set_prgname("python3")
GLib.set_application_name("Search fixture")
document = home / "b12orchid.txt"
document.write_text("b12cobalt")
window = Gtk.Window(title=document.name)
window.set_child(Gtk.Label(label=document.read_text()))
window.set_default_size(440, 240)
window.present()
recent = Gtk.RecentManager.get_default()
recent_file = home / ".local/share/recently-used.xbel"
assert recent.add_item(document.as_uri())


def registered():
    if not recent.has_item(document.as_uri()) or not recent_file.exists():
        return True
    saved = GLib.BookmarkFile()
    assert saved.load_from_file(str(recent_file))
    assert saved.has_item(document.as_uri())
    print("document registered")
    return False


loop = GLib.MainLoop()
window.connect("close-request", lambda *_: loop.quit())
GLib.timeout_add(30, registered)
loop.run()
