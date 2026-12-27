# SPDX-License-Identifier: GPL-3.0-or-later
"""Synthetic status items for Evergreen's private test bus only."""
import os
import sys
from pathlib import Path

from gi.repository import Gio, GLib

assert os.environ["DBUS_SESSION_BUS_ADDRESS"].startswith("unix:path=/tmp/evergreen-session-")
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
watcher = "org.kde.StatusNotifierWatcher"
item = "org.kde.StatusNotifierItem"
name = "org.example.EvergreenTest"
path = "/StatusNotifierItem"
properties = "org.freedesktop.DBus.Properties"
waiting = []
stalled = True
extras = [f"/Icon{i}" for i in range(8)] if "--many" in sys.argv else []
status = "Passive"
color = [255, 20, 190, 90]


def call(dest, obj, iface, member, args):
    return bus.call_sync(dest, obj, iface, member, args, None, Gio.DBusCallFlags.NO_AUTO_START,
                         2000, None).unpack()[0:1]


def daemon(member, args):
    return call("org.freedesktop.DBus", "/org/freedesktop/DBus",
                "org.freedesktop.DBus", member, args)


def register(connection, service, owner):
    waiting.clear()
    targets = extras + ["/Stalled", name] if extras else [name, name, path, "/Stalled", "/Stalled"]
    for target in targets:
        call(owner, "/StatusNotifierWatcher", watcher, "RegisterStatusNotifierItem",
             GLib.Variant("(s)", (target,)))
    try:
        call(owner, "/StatusNotifierWatcher", watcher, "RegisterStatusNotifierItem",
             GLib.Variant("(s)", ("org.freedesktop.DBus",)))
    except GLib.Error:
        pass
    else:
        raise AssertionError("registered the bus itself")
    ids, = call(owner, "/StatusNotifierWatcher", properties, "Get",
                GLib.Variant("(ss)", (watcher, "RegisteredStatusNotifierItems")))
    expected = [name + path] + [bus.get_unique_name() + obj for obj in extras + ["/Stalled"]]
    assert sorted(ids) == sorted(expected), ids
    print("registered many" if extras else "registered two")


def method(connection, sender, obj, iface, member, params, reply):
    if obj == "/Stalled" and stalled:
        # Leave the call pending while the event loop handles the healthy item.
        if not waiting:
            print("property stalled")
        waiting.append(reply)
        return
    if member == "Get":
        key = params.unpack()[1]
        pixels = color
        title = "Test service"
        if obj in extras:
            index = extras.index(obj)
            pixels = [255, 32 + 24 * index, 155, 213]
            title = ["Sound", "Messages", "Music", "Battery", "Update", "Cloud", "Notes",
                     "اللغة العربية · Long label " * 6][index]
        values = {"IconPixmap": GLib.Variant("a(iiay)", [(16, 16, bytes(pixels * 256))]),
                  "Title": GLib.Variant("s", title), "IconName": GLib.Variant("s", ""),
                  "Status": GLib.Variant("s", status if obj == "/Icon1" else "Active")}
        if key in values:
            reply.return_value(GLib.Variant("(v)", (values[key],)))
        else:
            reply.return_dbus_error("org.freedesktop.DBus.Error.UnknownProperty", key)
    elif member == "Activate":
        reply.return_value(None)
        print("activated", obj)
        if extras:
            return
        color[:] = [255, 35, 125, 235]
        bus.emit_signal(None, path, item, "NewIcon", None)


xml = f"""<node>
<interface name="{properties}">
  <method name="Get"><arg type="s" direction="in"/><arg type="s" direction="in"/>
    <arg type="v" direction="out"/></method>
</interface>
<interface name="{item}">
  <method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
  <signal name="NewIcon"/>
</interface>
</node>"""
for obj in [path, "/Stalled"] + extras:
    for interface in Gio.DBusNodeInfo.new_for_xml(xml).interfaces:
        bus.register_object(obj, interface, method, None, None)


def control():
    global stalled, status
    for state in ("NeedsAttention", "Passive"):
        marker = Path(state)
        if extras and marker.exists():
            marker.unlink()
            status = state
            bus.emit_signal(None, "/Icon1", item, "NewStatus", GLib.Variant("(s)", (status,)))
            print("status", status)
    if stalled and Path("recover-quietly").exists():
        stalled = False
        print("item answers again")
    if stalled and Path("recover-item").exists():
        stalled = False
        bus.emit_signal(None, "/Stalled", item, "NewIcon", None)
        print("item recovered")
    if Path("drop-service").exists():
        Path("drop-service").unlink()
        daemon("ReleaseName", GLib.Variant("(s)", (name,)))
        print("service released")
    if Path("drop-owner").exists():
        bus.close_sync(None)
        print("owner gone")
        return False
    return True


assert daemon("RequestName", GLib.Variant("(su)", (name, 4))) == (1,)
Gio.bus_watch_name_on_connection(bus, watcher, Gio.BusNameWatcherFlags.NONE, register, None)
GLib.timeout_add(40, control)
print("tray fixture ready")
GLib.MainLoop().run()
