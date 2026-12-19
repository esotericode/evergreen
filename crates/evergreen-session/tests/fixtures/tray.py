# SPDX-License-Identifier: GPL-3.0-or-later
"""Synthetic status items for Evergreen's private test bus only."""
import os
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
color = [255, 20, 190, 90]


def call(dest, obj, iface, member, args):
    return bus.call_sync(dest, obj, iface, member, args, None, Gio.DBusCallFlags.NO_AUTO_START,
                         2000, None).unpack()[0:1]


def daemon(member, args):
    return call("org.freedesktop.DBus", "/org/freedesktop/DBus",
                "org.freedesktop.DBus", member, args)


def register(connection, service, owner):
    waiting.clear()
    for target in [name, name, path, "/Stalled", "/Stalled"]:
        call(owner, "/StatusNotifierWatcher", watcher, "RegisterStatusNotifierItem",
             GLib.Variant("(s)", (target,)))
    try:
        call(owner, "/StatusNotifierWatcher", watcher, "RegisterStatusNotifierItem",
             GLib.Variant("(s)", ("org.freedesktop.DBus",)))
    except GLib.Error:
        pass
    else:
        raise AssertionError("registered someone else's service")
    ids, = call(owner, "/StatusNotifierWatcher", properties, "Get",
                GLib.Variant("(ss)", (watcher, "RegisteredStatusNotifierItems")))
    assert sorted(ids) == sorted([name + path, bus.get_unique_name() + "/Stalled"]), ids
    print("registered two")


def method(connection, sender, obj, iface, member, params, reply):
    if obj == "/Stalled" and stalled:
        # Leave the call pending while the event loop handles the healthy item.
        if not waiting:
            print("property stalled")
        waiting.append(reply)
        return
    if member == "Get":
        key = params.unpack()[1]
        values = {"IconPixmap": GLib.Variant("a(iiay)", [(16, 16, bytes(color * 256))]),
                  "IconName": GLib.Variant("s", ""), "Status": GLib.Variant("s", "Active")}
        if key in values:
            reply.return_value(GLib.Variant("(v)", (values[key],)))
        else:
            reply.return_dbus_error("org.freedesktop.DBus.Error.UnknownProperty", key)
    elif member == "Activate":
        reply.return_value(None)
        print("activated")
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
for obj in [path, "/Stalled"]:
    for interface in Gio.DBusNodeInfo.new_for_xml(xml).interfaces:
        bus.register_object(obj, interface, method, None, None)


def control():
    global stalled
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
