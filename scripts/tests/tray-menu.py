# SPDX-License-Identifier: GPL-3.0-or-later
"""Only run inside check-apps' private display, device and login namespaces."""
import os
from pathlib import Path
import re
import struct
import subprocess as sp
import sys
import time
import zlib

# One icon from a toolkit, and three of applications with less to offer.
TOOLKIT, REFUSES, PLAIN, HUNG = (200, 60, 160), (240, 150, 30), (60, 190, 120), (110, 120, 230)
ACCENT, SELECTED = (136, 202, 255), (45, 58, 72)


def serve():
    from gi.repository import Gio, GLib

    item, menu = "org.kde.StatusNotifierItem", "com.canonical.dbusmenu"
    properties = "org.freedesktop.DBus.Properties"
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    icons = {"/Refuses": REFUSES, "/Plain": PLAIN, "/Hung": HUNG}
    waiting = []

    def pixmap(color):
        return GLib.Variant("a(iiay)", [(16, 16, bytes((255, *color)) * 256)])

    # The three ways to hand over a picture without an installed icon theme.
    pictures = {
        "/Refuses": {"IconName": GLib.Variant("s", str(Path("refuses.png").resolve()))},
        "/Plain": {"IconName": GLib.Variant("s", "plain"),
                   "IconThemePath": GLib.Variant("s", str(Path("own-icons").resolve()))},
        "/Hung": {"IconPixmap": pixmap(HUNG)},
    }

    def method(_bus, _sender, path, interface, member, params, reply):
        if interface == menu:
            if path == "/Hung/Menu":
                print("hung", member)
                return waiting.append(reply)
            if member == "GetLayout":
                rows = [(1, {"label": GLib.Variant("s", "_Settings…")})]
                for row, name in enumerate(("Online", "Away"), 2):
                    rows.append((row, {
                        "label": GLib.Variant("s", name), "toggle-type": GLib.Variant("s", "radio"),
                        "toggle-state": GLib.Variant("i", row == 2)}))
                children = [GLib.Variant("(ia{sv}av)", (*row, [])) for row in rows]
                reply.return_value(GLib.Variant("(u(ia{sv}av))", (1, (0, {}, children))))
            elif member == "AboutToShow":
                reply.return_value(GLib.Variant("(b)", (False,)))
            else:
                print("event", *params.unpack()[:2])
                reply.return_value(None)
        elif member == "Get":
            key = params.unpack()[1]
            values = {**pictures[path], "Status": GLib.Variant("s", "Active"),
                      "Title": GLib.Variant("s", path[1:])}
            if path != "/Plain":
                values["Menu"] = GLib.Variant("o", path + "/Menu")
            if key in values:
                reply.return_value(GLib.Variant("(v)", (values[key],)))
            else:
                reply.return_dbus_error("org.freedesktop.DBus.Error.UnknownProperty", key)
        elif member == "Activate" and path != "/Refuses":
            print("activated", path)
            reply.return_value(None)
        else:
            reply.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", member)

    xml = f"""<node><interface name="{properties}">
      <method name="Get"><arg type="s" direction="in"/><arg type="s" direction="in"/>
        <arg type="v" direction="out"/></method></interface>
    <interface name="{item}">
      <method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
    </interface>
    <interface name="{menu}">
      <method name="AboutToShow"><arg type="i" direction="in"/><arg type="b" direction="out"/>
        </method>
      <method name="GetLayout"><arg type="i" direction="in"/><arg type="i" direction="in"/>
        <arg type="as" direction="in"/><arg type="u" direction="out"/>
        <arg type="(ia{{sv}}av)" direction="out"/></method>
      <method name="Event"><arg type="i" direction="in"/><arg type="s" direction="in"/>
        <arg type="v" direction="in"/><arg type="u" direction="in"/></method>
    </interface></node>"""
    info = Gio.DBusNodeInfo.new_for_xml(xml)
    for path in icons:
        for name in (properties, item):
            bus.register_object(path, info.lookup_interface(name), method, None, None)
        bus.register_object(path + "/Menu", info.lookup_interface(menu), method, None, None)

    def register(connection, _name, owner):
        for path in icons:
            connection.call_sync(owner, "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher",
                                 "RegisterStatusNotifierItem", GLib.Variant("(s)", (path,)),
                                 None, Gio.DBusCallFlags.NONE, 2000, None)
        print("registered")

    Gio.bus_watch_name_on_connection(bus, "org.kde.StatusNotifierWatcher",
                                     Gio.BusNameWatcherFlags.NONE, register, None)
    GLib.MainLoop().run()


def picture(path, color):
    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data)))
    row = b"\0" + bytes(color) * 32
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 32, 32, 8, 2, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(row * 32)) + chunk(b"IEND", b""))


def exercise(mouse, pointer, wait, run, enters):
    if not __debug__ or Path(__file__) != Path("/check/tray-menu.py"):
        raise SystemExit("Run scripts/check-apps tray-menu")
    log, keys, toolkit, others = (Path(name + ".log") for name in ("window", "keys", "qt", "others"))

    def frame():
        shot = sp.check_output(["grim", "-t", "ppm", "-"], timeout=5)
        return shot[len(b"P6\n1280 720\n255\n"):]

    def close(color, wanted):
        return all(abs(a - b) <= 8 for a, b in zip(color, wanted))

    def icon(color):
        pixels = frame()
        xs = [x for x in range(900, 1260)
              if close(pixels[3 * (698 * 1280 + x):][:3], color)]
        return xs[len(xs) // 2] if 14 <= len(xs) <= 24 else None

    def popup(pixels=None):
        """The left, top, right and bottom edge of the open menu."""
        pixels = pixels or frame()
        def edge(x, y):
            return close(pixels[3 * (y * 1280 + x):][:3], (88, 88, 88))
        row = [x for x in range(800, 1279) if edge(x, 669)]
        if len(row) < 140:
            return None
        middle = row[len(row) // 2]
        column = [y for y in range(20, 669) if edge(middle, y)]
        # The corners are round.
        return (row[0] - 7, column[0], row[-1] + 7, 669) if column else None

    def rows(count, dividers=0, title=True):
        height = 32 * (count + title) + 9 * dividers + 16
        def shown():
            box = popup()
            return box if box and abs(box[3] + 1 - box[1] - height) <= 1 else None
        return wait(f"menu with {count} entries", shown)

    def arrow(x):
        # Bright, and wider at the bottom than at the top.
        pixels = frame()
        lit = [sum(min(pixels[3 * (y * 1280 + i):][:3]) > 150 for i in range(x - 12, x + 13))
               for y in range(690, 707)]
        return 8 <= sum(lit) <= 60 and sum(lit[:4]) == 0

    def toolkit_icon(theme="kde"):
        # Sessions load KDE's theme, and KDE's library then provides the icon.
        # Without that theme Qt does it all by itself, and differently.
        with toolkit.open("ab") as output:
            return sp.Popen(["/check/tray-menu"], stdout=output, stderr=sp.STDOUT,
                            env=dict(os.environ, QT_QPA_PLATFORM="wayland",
                                     QT_QPA_PLATFORMTHEME=theme))

    def stop(process):
        process.kill()
        process.wait(timeout=4)

    def key(*names):
        run("wtype", "-s", "150", *(arg for name in names for arg in ("-k", name)))

    def said(path, line):
        return lambda: line in path.read_text()

    def focus(before):
        wait("keyboard focus returned", lambda: enters(log) > before)
        offset = keys.stat().st_size
        key("z")
        wait("Z reached original window",
             lambda: re.search(rb"sym:\s*z\b", keys.read_bytes()[offset:]))

    def real():
        at = wait("toolkit icon", lambda: icon(TOOLKIT))
        before = enters(log)
        pointer(mouse, at, 698, 1, button="right")
        # Below the title: a name, a command, a check mark, a submenu, Quit and
        # Evergreen's own entry.
        box = rows(6, 3)
        assert "about to show" in toolkit.read_text()
        assert abs(box[2] - (at + 13)) <= 3, (box, at)
        # The first entry is disabled. A click there does nothing.
        pointer(mouse, at - 60, box[1] + 8 + 48, 1)
        pointer(mouse, at - 60, box[1] + 8 + 80, 1)
        wait("command", said(toolkit, "chose open"))
        focus(before)
        for state in ("true", "false"):
            pointer(mouse, at, 698, 1, button="right")
            box = rows(6, 3)
            marked = sum(close(frame()[3 * ((box[1] + 129) * 1280 + x):][:3], ACCENT)
                         for x in range(box[0], box[0] + 50))
            assert (marked > 0) == (state == "false"), (state, marked)
            pointer(mouse, at - 60, box[1] + 8 + 32 * 3 + 9 + 16, 1)
            wait("check mark", said(toolkit, "chose mute " + state))
        # A submenu opens in the same place, and closes the menu with a choice.
        pointer(mouse, at, 698, 1, button="right")
        box = rows(6, 3)
        pointer(mouse, at - 60, box[1] + 8 + 32 * 4 + 9 + 16, 1)
        box = rows(3, 1, title=False)
        pointer(mouse, at - 60, box[1] + 8 + 16, 1)
        box = rows(6, 3)
        pointer(mouse, at - 60, box[1] + 8 + 32 * 4 + 9 + 16, 1)
        box = rows(3, 1, title=False)
        pointer(mouse, at - 60, box[1] + 8 + 32 + 9 + 32 + 16, 1)
        wait("choice in the submenu", said(toolkit, "chose away"))
        # A click elsewhere closes the menu without a choice.
        wait("closed", lambda: popup() is None)
        pointer(mouse, at, 698, 1, button="right")
        rows(6, 3)
        before = enters(log)
        pointer(mouse, 500, 300, 1)
        wait("closed by a click", lambda: popup() is None)
        focus(before)
        # A left click still belongs to the application.
        pointer(mouse, at, 698, 1)
        wait("activation", said(toolkit, "activated"))

    def keyboard():
        before = enters(log)
        run("wtype", "-M", "logo", "-k", "b", "-m", "logo")
        wait("tray selection", lambda: popup() is not None)
        key("Menu")
        rows(6, 3)
        # Open, Mute, Status, and into it. Then back out with Escape.
        key("Down", "Down", "Right")
        rows(3, 1, title=False)
        key("Escape")
        rows(6, 3)
        key("Return")
        rows(3, 1, title=False)
        key("Return")
        wait("choice by keyboard", said(toolkit, "chose online"))
        focus(before)

    def overflow():
        chosen = Path(".config/evergreen/tray.toml")
        at = icon(TOOLKIT)
        before = enters(log)
        pointer(mouse, at, 698, 1, button="right")
        box = rows(6, 3)
        pointer(mouse, at - 60, box[3] - 8 - 16, 1)
        # The arrow takes its place on the taskbar.
        wait("hidden icon", lambda: icon(TOOLKIT) is None and arrow(at))
        wait("saved choice", lambda: chosen.exists() and "/messenger" in chosen.read_text().lower())
        focus(before)
        # It stays there when the application starts again.
        stop(processes.pop())
        wait("no arrow", lambda: not arrow(at))
        processes.append(toolkit_icon())
        wait("arrow again", lambda: arrow(at))
        assert icon(TOOLKIT) is None
        before = enters(log)
        pointer(mouse, at, 698, 1)
        inside = 1280 - 12 - 224 + 12 + 18, 669 - 10 - 18
        def shown():
            pixels = frame()
            return close(pixels[3 * (inside[1] * 1280 + inside[0]):][:3], TOOLKIT)
        wait("icon in the list", shown)
        pointer(mouse, *inside, 1, button="right")
        box = rows(6, 3)
        pointer(mouse, 1200, box[3] - 8 - 16, 1)
        wait("icon back on the taskbar", lambda: icon(TOOLKIT) == at)
        wait("saved return", lambda: "messenger" not in chosen.read_text().lower())
        focus(before)

    def less():
        before = enters(log)
        # It cannot be activated, so a click opens the menu.
        for _ in range(2):
            at = wait("icon with only a menu", lambda: icon(REFUSES))
            pointer(mouse, at, 698, 1)
            box = rows(3)
            pointer(mouse, at - 60, box[1] + 8 + 48, 1)
            focus(before)
            before = enters(log)
        wait("both choices", lambda: others.read_text().count("event 1 clicked") == 2)
        at = wait("icon without a menu", lambda: icon(PLAIN))
        pointer(mouse, at, 698, 1, button="right")
        box = rows(1)
        assert "activated /Plain" not in others.read_text()
        pointer(mouse, at - 60, box[1] + 8 + 48, 1)
        wait("opened", said(others, "activated /Plain"))
        focus(before)
        # The taskbar stays usable while an application does not answer.
        at = wait("icon that does not answer", lambda: icon(HUNG))
        pointer(mouse, at, 698, 1, button="right")
        wait("pending menu", said(others, "hung"))
        pointer(mouse, 52, 698, 1)
        wait("Start", lambda: close(frame()[3 * (400 * 1280 + 230):][:3], (35, 35, 35)))
        before = enters(log)
        key("Escape")
        focus(before)
        # The late answer opens nothing.
        time.sleep(1.5)
        assert popup() is None
        before = enters(log)
        pointer(mouse, at, 698, 1, button="right")
        rows(1)
        key("Escape")
        focus(before)

    theme = Path(".local/share/icons/hicolor/32x32/apps")
    theme.mkdir(parents=True)
    picture(theme / "messenger.png", TOOLKIT)
    picture(Path("refuses.png"), REFUSES)
    Path("own-icons").mkdir()
    picture(Path("own-icons/plain.png"), PLAIN)
    processes = []
    try:
        with log.open("wb") as trace, keys.open("wb") as output:
            processes.append(sp.Popen(["stdbuf", "-oL", "wev"], stdout=output, stderr=trace,
                                      env=dict(os.environ, WAYLAND_DEBUG="client")))
        wait("focused test window", lambda: enters(log))
        processes.append(toolkit_icon("generic"))
        real()
        stop(processes.pop())
        wait("no icon", lambda: icon(TOOLKIT) is None)
        toolkit.write_bytes(b"")
        processes.append(toolkit_icon())
        real()
        keyboard()
        overflow()
        with others.open("wb") as output:
            processes.append(sp.Popen([sys.executable, "-I", "-u", __file__], stdout=output))
        wait("other icons", said(others, "registered"))
        less()
    finally:
        for process in reversed(processes):
            stop(process)


if __name__ == "__main__":
    serve()
