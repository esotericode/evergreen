# SPDX-License-Identifier: GPL-3.0-or-later
"""Only run inside check-apps' private display, device and login namespaces."""
import os
from pathlib import Path
import re
import subprocess as sp
import sys
import time

BUS = Path("/run/evergreen-bus")
UPOWER = "org.freedesktop.UPower"
SELECTED = (45, 58, 72)
PLUGGED, LOW, CRITICAL = (136, 202, 255), (255, 196, 122), (255, 143, 128)
WIDTH, HEIGHT = 312, 76
# Plugged in, charge, state, warning, and seconds until it is empty or full.
STATES = {
    "charging": (True, 41.7, 1, 1, 0, 4_800),
    "full": (True, 100.0, 4, 1, 0, 0),
    "idle": (True, 80.0, 5, 1, 0, 0),
    "battery": (False, 73.0, 2, 1, 11_460, 0),
    "low": (False, 18.0, 2, 3, 2_400, 0),
    "critical": (False, 4.0, 2, 4, 420, 0),
    "empty": (False, 2.0, 2, 5, 120, 0),
    "weak": (True, 4.0, 2, 4, 420, 0),
}
# A wireless mouse: its charge, or nothing while it sleeps.
MOUSE = {"mouse-low": 8.0, "mouse-away": None, "mouse-full": 95.0}


def serve():
    """A stand-in for UPower. Each line on standard input sets a state."""
    from gi.repository import Gio, GLib

    properties = "org.freedesktop.DBus.Properties"
    root, display = "/org/freedesktop/UPower", "/org/freedesktop/UPower/devices/DisplayDevice"
    mouse_path = "/org/freedesktop/UPower/devices/mouse_1"
    bus = Gio.DBusConnection.new_for_address_sync(
        os.environ["DBUS_SYSTEM_BUS_ADDRESS"], Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
        | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    now = mouse = None

    def wireless():
        return {"PowerSupply": GLib.Variant("b", False), "IsPresent": GLib.Variant("b", True),
                "Model": GLib.Variant("s", "Wireless Mouse"), "Percentage": GLib.Variant("d", mouse),
                "State": GLib.Variant("u", 2), "WarningLevel": GLib.Variant("u", 3 if mouse <= 10 else 1),
                "BatteryLevel": GLib.Variant("u", 1)}

    def device():
        if now is None:
            return {"IsPresent": GLib.Variant("b", False)}
        _, charge, state, warning, empty, full = now
        return {"IsPresent": GLib.Variant("b", True), "Percentage": GLib.Variant("d", charge),
                "State": GLib.Variant("u", state), "WarningLevel": GLib.Variant("u", warning),
                "TimeToEmpty": GLib.Variant("x", empty), "TimeToFull": GLib.Variant("x", full)}

    def method(_bus, _sender, path, _interface, member, _params, reply):
        if member == "GetAll" and path == display:
            reply.return_value(GLib.Variant("(a{sv})", (device(),)))
        elif member == "GetAll" and path == mouse_path and mouse is not None:
            reply.return_value(GLib.Variant("(a{sv})", (wireless(),)))
        elif member == "EnumerateDevices":
            reply.return_value(GLib.Variant("(ao)", ([] if mouse is None else [mouse_path],)))
        elif member == "GetCriticalAction":
            reply.return_value(GLib.Variant("(s)", ("PowerOff",)))
        elif member == "Get" and path == root:
            on_battery = now is not None and not now[0]
            reply.return_value(GLib.Variant("(v)", (GLib.Variant("b", on_battery),)))
        else:
            reply.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", member)

    def name(member, args):
        bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                      member, args, None, Gio.DBusCallFlags.NONE, 2000, None)

    def event(source, _condition):
        nonlocal now, mouse
        # Several lines may arrive together.
        lines = os.read(source, 4096).decode().split()
        for line in lines:
            if line == "stop":
                name("ReleaseName", GLib.Variant("(s)", (UPOWER,)))
            elif line == "start":
                name("RequestName", GLib.Variant("(su)", (UPOWER, 4)))
            elif line in MOUSE:
                mouse = MOUSE[line]
                member = "DeviceRemoved" if mouse is None else "DeviceAdded"
                bus.emit_signal(None, root, UPOWER, member, GLib.Variant("(o)", (mouse_path,)))
            else:
                now = STATES.get(line)
                assert now or line == "none"
                bus.emit_signal(None, display, properties, "PropertiesChanged",
                                GLib.Variant("(sa{sv}as)", (UPOWER + ".Device", device(), [])))
        if not lines:
            loop.quit()
        return bool(lines)

    xml = f"""<node><interface name="{properties}">
      <method name="Get"><arg type="s" direction="in"/><arg type="s" direction="in"/>
        <arg type="v" direction="out"/></method>
      <method name="GetAll"><arg type="s" direction="in"/>
        <arg type="a{{sv}}" direction="out"/></method>
    </interface><interface name="{UPOWER}">
      <method name="EnumerateDevices"><arg type="ao" direction="out"/></method>
      <method name="GetCriticalAction"><arg type="s" direction="out"/></method>
    </interface></node>"""
    for path in (root, display, mouse_path):
        for interface in Gio.DBusNodeInfo.new_for_xml(xml).interfaces:
            bus.register_object(path, interface, method, None, None)
    name("RequestName", GLib.Variant("(su)", (UPOWER, 4)))
    GLib.io_add_watch(sys.stdin.fileno(), GLib.IO_IN | GLib.IO_HUP, event)
    loop = GLib.MainLoop()
    loop.run()


def exercise(mouse, pointer, wait, screenshot, run, enters, tray_selected, events):
    if not __debug__ or Path(__file__) != Path("/check/battery.py") or BUS.exists():
        raise SystemExit("Run scripts/check-apps battery")
    log, keys = Path("window.log"), Path("keys.log")

    def key(*names):
        run("wtype", *(arg for name in names for arg in ("-k", name)))

    def tell(event):
        print(event, file=service.stdin, flush=True)

    def colors(scale=1):
        # Go by the colors of the symbol. Nothing else near the clock has them.
        shot = sp.check_output(
            ["grim", "-g", f"{1280 / scale - 160:.0f},{720 / scale - 36:.0f} 120x28",
             "-t", "ppm", "-"], timeout=5)
        head = re.match(rb"P6\s+\d+\s+\d+\s+255\s", shot).group()
        pixels = [shot[at:at + 3] for at in range(len(head), len(shot), 3)]
        found = {}
        for name, color in (("plugged", PLUGGED), ("low", LOW), ("critical", CRITICAL)):
            count = sum(all(abs(a - b) < 12 for a, b in zip(pixel, color)) for pixel in pixels)
            if count:
                found[name] = count
        return found

    def only(name):
        return list(colors()) == ([name] if name else [])

    def shown(scale=1):
        match = screenshot(scale)
        x = 1280 / scale - 60
        return (match(x, 54, 35) and match(x, 50 + HEIGHT - 4, 35)
                and not match(x, 50 + HEIGHT + 6, 35))

    def focus(before):
        wait("keyboard focus returned", lambda: enters(log) > before)
        offset = keys.stat().st_size
        key("z")
        wait("Z reached original window",
             lambda: re.search(rb"sym:\s*z\b", keys.read_bytes()[offset:]))

    def leaves():
        return len(re.findall(rb"wl_keyboard#\d+\.leave\(", log.read_bytes()))

    def symbols():
        tell("charging")
        wait("charging", lambda: only("plugged"))
        some = colors()["plugged"]
        tell("full")
        wait("full", lambda: only("plugged") and colors()["plugged"] > some)
        tell("low")
        wait("low", lambda: only("low"))
        tell("critical")
        wait("critical", lambda: only("critical"))
        tell("battery")
        wait("in use", lambda: only(None))
        # It stays in its place without an answer, and catches up later.
        tell("stop")
        tell("charging")
        tell("start")
        wait("service returned", lambda: only("plugged"))

    def popup():
        before = enters(log)
        pointer(mouse, 1190, 698, 1)
        wait("charge", shown)
        tell("low")
        wait("low while open", lambda: "low" in colors() and shown())
        key("Escape")
        focus(before)
        # The low warning alone must never be mistaken for the tray.
        assert not tray_selected(), "tray detected before Super+B"
        # It is the last of the controls beside the clock.
        before = enters(log)
        left = leaves()
        run("wtype", "-M", "logo", "-k", "b", "-m", "logo")
        wait("tray selection", tray_selected)
        # It is painted just before the keyboard moves to it.
        wait("keyboard in the tray", lambda: leaves() > left)
        key("End")
        wait("selected battery", lambda: screenshot(1)(1186, 10, SELECTED))
        key("Return")
        wait("charge by keyboard", shown)
        # Its popup goes with the battery.
        tell("none")
        wait("no battery", lambda: only(None) and not shown())
        focus(before)
        # The speaker has the place beside the clock again.
        before = enters(log)
        pointer(mouse, 1190, 698, 1)
        wait("volume", lambda: screenshot(1)(1250, 50 + 100, 35))
        key("Escape")
        focus(before)
        tell("charging")
        wait("battery returned", lambda: only("plugged"))

    def cards():
        found = re.findall(r"notifications live=(\d+) shown=(\d+) height=(\d+) kept=(\d+)", events())
        return tuple(map(int, found[-1])) if found else (0, 0, 0, 0)

    def picture(name):
        if Path("/shots").is_dir():
            sp.run(["grim", f"/shots/battery-{name}.png"], timeout=5)

    def warnings():
        def expect(state, live, shown):
            before = events().count("notifications live=")
            tell(state)
            wait(state, lambda: events().count("notifications live=") > before
                 and cards()[:2] == (live, shown))
            time.sleep(.3)
            picture(state)

        typing = enters(log)
        assert cards()[:2] == (0, 0), cards()
        expect("low", 1, 1)
        low = cards()[2]
        # One card gets worse. It does not become two.
        expect("critical", 1, 1)
        assert cards()[2] > low, "the critical warning says more"
        expect("empty", 1, 1)
        # A charger ends it. One that is too weak does not.
        expect("charging", 0, 0)
        expect("weak", 1, 1)
        expect("full", 0, 0)
        # A mouse wakes up and sleeps all day. Once is enough.
        expect("mouse-low", 1, 1)
        reports = events().count("notifications live=")
        for line in ("mouse-away", "mouse-low", "mouse-away", "mouse-low"):
            tell(line)
            time.sleep(.3)
        assert events().count("notifications live=") == reports, "the mouse was announced again"
        expect("mouse-full", 0, 0)
        assert enters(log) == typing, "a warning took the keyboard"
        tell("charging")
        wait("charging again", lambda: only("plugged"))

    def scaled():
        for scale in (1.25, 2):
            run("wlr-randr", "--output", "HEADLESS-1", "--scale", str(scale))
            wait("rescaled symbol", lambda: "plugged" in colors(scale))
            before = enters(log)
            at = 1280 / scale - (90 if scale == 1.25 else 76)
            pointer(mouse, at, 720 / scale - 22, scale)
            wait("rescaled charge", lambda: shown(scale))
            pointer(mouse, at, 720 / scale - 22, scale)
            focus(before)

    bus = sp.Popen(["dbus-daemon", "--session", "--nofork", f"--address=unix:path={BUS}"])
    try:
        wait("private system bus", BUS.exists)
        service = sp.Popen([sys.executable, "-I", __file__], stdin=sp.PIPE, text=True,
                           env=dict(os.environ, DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={BUS}"))
        with log.open("wb") as trace, keys.open("wb") as output:
            client = sp.Popen(["stdbuf", "-oL", "wev"], stdout=output, stderr=trace,
                              env=dict(os.environ, WAYLAND_DEBUG="client"))
        try:
            wait("focused test window", lambda: enters(log))
            assert only(None)
            symbols()
            warnings()
            popup()
            scaled()
        finally:
            client.terminate()
            client.wait(timeout=4)
            service.kill()
            service.wait(timeout=4)
    finally:
        bus.kill()
        bus.wait(timeout=4)


if __name__ == "__main__":
    serve()
