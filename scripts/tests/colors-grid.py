# SPDX-License-Identifier: GPL-3.0-or-later
"""Every kind of application is dark without any setting, and most follow App
colors while they are open."""
import json
import os
import statistics
import subprocess as sp
import sys
import time
from pathlib import Path

TOOLKIT = """
import sys, gi
gi.require_version("Gtk", sys.argv[1])
from gi.repository import Gtk, GLib
loop = GLib.MainLoop()
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
window = Gtk.Window(title="Colors")
if sys.argv[1] == "3.0":
    box.pack_start(Gtk.Button(label="Bar"), False, False, 30)
    box.pack_start(Gtk.TextView(), True, True, 0)
    window.add(box)
    window.show_all()
else:
    box.append(Gtk.Button(label="Bar", margin_top=30, margin_bottom=30))
    box.append(Gtk.TextView(vexpand=True))
    window.set_child(box)
    window.present()
loop.run()
"""
# The file dialog that browsers and sandboxed applications get.
DIALOG = """
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
bus.call_sync("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
              "org.freedesktop.portal.FileChooser", "OpenFile",
              GLib.Variant("(ssa{sv})", ("", "Pick", {})), None, 0, 8000, None)
GLib.MainLoop().run()
"""
PAGE = """<!doctype html><title>Colors</title><meta name="color-scheme" content="light dark">"""
# Which parts an application colors itself: a terminal stays black.
GROUPS = {
    "kde": {"konsole": ("bars",), "dolphin": ("bars", "body"), "kwrite": ("bars", "body"),
            "ark": ("bars", "body"), "kcalc": ("body",)},
    "others": {"designer6": ("bars", "body"), "gtk3": ("bars", "body"), "gtk4": ("bars", "body"),
               "firefox": ("bars", "body"), "chrome": ("bars", "body"),
               "chrome-qt": ("bars", "body"), "dialog": ("bars", "body")},
}
# GTK 3 reads the colors once. The program behind the dialog runs until logout.
REOPENED = ("gtk3",)
ONCE = ("dialog",)
ROWS = {"title": (4, 20), "bars": (44, 84), "body": (300, 600)}


def exercise(group, key, wait, enters, open_window, open_browser):
    settings = Path(".config/evergreen/settings.toml")
    settings.parent.mkdir(parents=True, exist_ok=True)
    names = {"XDG_CURRENT_DESKTOP": "Evergreen"}
    os.environ.update(names)
    sp.run(["dbus-update-activation-environment", *names], check=True, timeout=5)
    page = Path("colors.html").absolute()
    page.write_text(PAGE)

    def shades(name, step):
        image = sp.check_output(["grim", "-t", "ppm", "-"], timeout=5)
        header = b"P6\n1280 720\n255\n"
        assert image.startswith(header)
        if Path("/shots").is_dir():
            sp.run(["grim", f"/shots/colors-{name}-{step}.png"], timeout=5)
        pixels = image[len(header):]
        return {part: round(statistics.median(
            sum(pixels[at:at + 3]) / 3
            for y in range(top, end, 4) for at in range((y * 1280 + 200) * 3, (y * 1280 + 1100) * 3, 21)))
            for part, (top, end) in ROWS.items()}

    def choose(colors):
        settings.write_text(f"app_color_scheme = '{colors}'\n")

    def start(name, log):
        python = lambda code, *args: open_window(log, (sys.executable, "-I", "-c", code, *args))
        if name in ("gtk3", "gtk4"):
            return python(TOOLKIT, name[-1] + ".0")
        if name == "dialog":
            return python(DIALOG)
        if name.startswith("chrome"):
            profile = Path("profile-" + name).absolute()
            (profile / "Default").mkdir(parents=True)
            if name == "chrome-qt":
                (profile / "Default/Preferences").write_text(
                    json.dumps({"extensions": {"theme": {"system_theme": 2}}}))
            return open_browser("chrome", profile, log, page.as_uri(),
                                chrome_flags=("--password-store=basic",))
        if name == "firefox":
            return open_browser("firefox", Path("profile-firefox").absolute(), log, page.as_uri())
        return open_window(log, (name,), QT_QPA_PLATFORM="wayland")

    def opened(name, step):
        log = Path(f"colors-{name}-{step}.log")
        app = start(name, log)
        if name == "dialog":
            time.sleep(3)
        else:
            wait(f"{name} open", lambda: enters(log), 25)
            time.sleep(1.5)
        key("64 103")
        time.sleep(1)
        return app

    def close(app):
        app.terminate()
        try:
            app.wait(timeout=8)
        except sp.TimeoutExpired:
            app.kill()
            app.wait(timeout=5)
        time.sleep(.6)

    failures = []
    for name, parts in GROUPS[group].items():
        # Nobody has chosen anything yet. Evergreen is dark by default.
        settings.unlink(missing_ok=True)
        time.sleep(.3)
        app = opened(name, 0)
        seen = []
        for step, colors in enumerate(("dark",) if name in ONCE else ("dark", "light", "dark")):
            if step:
                choose(colors)
                if name in REOPENED:
                    close(app)
                    app = opened(name, step)
            right = lambda shade: shade < 100 if colors == "dark" else shade > 160
            end = time.monotonic() + 3
            while True:
                shade = shades(name, step)
                if all(right(shade[part]) for part in parts) or time.monotonic() > end:
                    break
                time.sleep(.3)
            seen.append(shade)
            wrong = [part for part in parts if not right(shade[part])]
            if wrong:
                failures.append(f"{name} {('opened', 'switched', 'switched back')[step]} {colors}: {wrong}")
        print("COLORS", name, *("/".join(str(shade[part]) for part in ROWS) for shade in seen), flush=True)
        close(app)
    for failure in failures:
        print("FAILED", failure, flush=True)
    assert not failures, failures
