# SPDX-License-Identifier: GPL-3.0-or-later
"""Private login1 fixture. No system bus or power operation in these tests."""
from contextlib import contextmanager
import os
import shutil
from pathlib import Path
import subprocess as sp
import sys
import time


ROOT = Path("/tmp/login1")
ADDRESS = "unix:path=" + str(ROOT / "bus")
SERVICE = "org.freedesktop.login1"
INTERFACE = SERVICE + ".Manager"
OBJECT = "/org/freedesktop/login1"
FATAL = {
    "sleep-failure": "sleep lock unconfirmed before deadline",
    "sleep-no-lock": "sleep lock unconfirmed before deadline",
    "sleep-early": "sleep ended without confirmed lock",
    "sleep-lost": "sleep guard lost logind",
}


def prepare(case, wrapper):
    shared = {"sleep-early": "lock-early", "sleep-cycle": "lock-retry", "sleep-failure": "lock-failure"}
    if case in shared:
        wrapper(shared[case])
    elif case in ("sleep-no-lock", "sleep-delayed"):
        # Exercise both halves of the gate in isolation. Either emit the
        # expected byte without locking, or withhold it after River locks.
        tool = Path("/tmp/swaylock")
        if case == "sleep-no-lock":
            body = "echo\nexec sleep 30\n"
        else:
            body = f"""{shutil.which("swaylock")} "$@" >/tmp/ready-byte &
pid=$!
while [ ! -f /tmp/proceed ]; do sleep .02; done
cat /tmp/ready-byte
wait "$pid"
"""
        tool.write_text("#!/bin/sh\n" + body)
        tool.chmod(0o700)


def serve(case):
    from gi.repository import Gio, GLib

    flags = Gio.DBusConnectionFlags
    bus = Gio.DBusConnection.new_for_address_sync(
        ADDRESS, flags.AUTHENTICATION_CLIENT | flags.MESSAGE_BUS_CONNECTION, None, None)
    interface = Gio.DBusNodeInfo.new_for_xml(f"""
    <node><interface name="{INTERFACE}">
        <method name="Inhibit">
            <arg type="s" direction="in"/><arg type="s" direction="in"/>
            <arg type="s" direction="in"/><arg type="s" direction="in"/>
            <arg type="h" direction="out"/>
        </method>
        <property name="InhibitDelayMaxUSec" type="t" access="read"/>
        <property name="PreparingForSleep" type="b" access="read"/>
        <signal name="PrepareForSleep"><arg type="b"/></signal>
    </interface></node>""")
    count = 0
    preparing = False
    loop = GLib.MainLoop()

    def inhibit(conn, sender, path, iface, method, args, invocation):
        nonlocal count
        assert method == "Inhibit" and args.unpack() == ("sleep", "Evergreen", "Lock before sleep", "delay")
        assert not preparing
        count += 1
        # Each call has a new pipe. HUP independently proves all copies of
        # the inhibitor descriptor were closed, even across child launches.
        read, write = os.pipe()
        fds = Gio.UnixFDList.new()
        index = fds.append(write)
        os.close(write)

        def released(fd, condition, n=count):
            os.close(fd)
            (ROOT / f"released-{n}").touch()
            return False

        GLib.io_add_watch(read, GLib.PRIORITY_DEFAULT, GLib.IO_HUP, released)
        invocation.return_value_with_unix_fd_list(GLib.Variant("(h)", (index,)), fds)

    def prop(conn, sender, path, iface, name):
        if name == "PreparingForSleep":
            return GLib.Variant("b", preparing)
        assert name == "InhibitDelayMaxUSec"
        return GLib.Variant("t", 2_000_000 if case in ("sleep-failure", "sleep-no-lock") else 5_000_000)

    def tick():
        nonlocal preparing
        request = ROOT / "request"
        if request.exists():
            command = request.read_text()
            request.unlink()
            if command == "exit":
                loop.quit()
                return False
            preparing = command == "prepare"
            bus.emit_signal(None, OBJECT, INTERFACE, "PrepareForSleep",
                            GLib.Variant("(b)", (preparing,)))
        return True

    bus.register_object(OBJECT, interface.interfaces[0], inhibit, prop, None)
    reply = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                          "RequestName", GLib.Variant("(su)", (SERVICE, 4)), None, 0, 2000, None)
    assert reply.unpack() == (1,)
    GLib.timeout_add(15, tick)
    (ROOT / "ready").touch()
    loop.run()


@contextmanager
def fixture(case, env, wait):
    ROOT.mkdir(mode=0o700)
    env["EVERGREEN_TEST_LOGIN1_SOCKET"] = str(ROOT / "bus")
    with sp.Popen(["dbus-daemon", "--session", "--nofork", "--address=" + ADDRESS]) as bus:
        try:
            wait("private sleep bus", lambda: (ROOT / "bus").is_socket())
            with sp.Popen([sys.executable, "-I", "/check/sleep.py", case]) as mock:
                try:
                    wait("login1 fixture", lambda: (ROOT / "ready").exists())
                    yield
                    if case != "sleep-lost":
                        wait("final delay released", lambda: (ROOT / f"released-{count(case)}").exists())
                finally:
                    mock.terminate()
        finally:
            bus.terminate()


def count(case):
    return 1 if case in FATAL else 3 if case in ("sleep-cycle", "sleep-lock") else 2


def request(command):
    temp = ROOT / "next"
    temp.write_text(command)
    temp.rename(ROOT / "request")


def exercise(case, wait, events, crash, trace, lock, done):
    def released(n):
        return (ROOT / f"released-{n}").exists()

    def signal(command):
        request(command)
        wait("fixture command", lambda: not (ROOT / "request").exists())

    def confirm(n, lockers):
        wait("inhibitor release", lambda: released(n))
        log = events()
        assert log.count("sleep delay released after confirmed lock") == n
        assert log.count("River reported lock") == log.count("swaylock confirmed compositor lock") == lockers
        assert log.count("started Locker ") == lockers
        color = bytes.fromhex("14332d")
        if case != "sleep-cycle":
            wait("solid cover", lambda: lock["covered"](lock["PRIMARY"], lock["BUILTIN"], color, lock["BLACK"]))
        if case == "sleep-lock":
            wait("external cover", lambda: lock["covered"](lock["EXTERNAL"], (960, 600), color, lock["BLACK"]))
        signal("resume")
        wait("new delay", lambda: events().count("sleep delay acquired") == n + 1)
        assert not released(n + 1) and "River reported unlock" not in events().split("sleep preparation ended")[-1]
        if case == "sleep-lock":
            assert lock["covered"](lock["PRIMARY"], lock["BUILTIN"], color)
            assert lock["covered"](lock["EXTERNAL"], (960, 600), color)

    assert "sleep delay acquired" in events() and not released(1)
    if case == "sleep-lost":
        done.touch()
        signal("exit")
        time.sleep(10)
        raise AssertionError("launcher survived service loss")

    player = None
    try:
        if case == "sleep-lock":
            sp.run(["wlr-randr", "--output", lock["EXTERNAL"], "--on", "--custom-mode", "960x600@75Hz",
                    "--scale", "1.25", "--pos", "1280,0"], timeout=5, check=True)
            wait("external ready", lambda: "outputs=2 locked=false" in events())
        if case == "sleep-video":
            player = sp.Popen(["mpv", "--no-config", "--no-audio", "--vo=wlshm", "--stop-screensaver=yes",
                               "av://lavfi:testsrc=size=320x180:rate=12"], stdout=sp.DEVNULL)
            wait("playback inhibitor", lambda: b".create_inhibitor(" in trace.read_bytes())
            time.sleep(2.3)
            assert "started Locker " not in events()
        signal("prepare")
        wait("lock request", lambda: "started Locker " in events())
        if case == "sleep-delayed":
            wait("River locked first", lambda: "River reported lock" in events()
                 and Path("/tmp/ready-byte").read_bytes() == b"\n")
            assert "swaylock confirmed" not in events()
        if case == "sleep-no-lock":
            wait("readiness alone", lambda: "swaylock confirmed" in events())
        if case in FATAL or case == "sleep-delayed":
            time.sleep(.25)
            assert not released(1)
            if case in FATAL:
                done.touch()
                if case == "sleep-early":
                    signal("resume")
                time.sleep(10)
                raise AssertionError("unconfirmed sleep did not end the session")
            signal("prepare")
            Path("/tmp/proceed").touch()
        confirm(1, 1)
        if case == "sleep-video":
            assert player.poll() is None and "idle timeout reached" not in events()
        if case == "sleep-cycle":
            Path("/tmp/release-1").touch()
            wait("unlock", lambda: "River reported unlock" in events() and "locker exited" in events())
            signal("prepare")
            confirm(2, 2)
        if case == "sleep-lock":
            wait("locked checkpoint", lambda: "locked=true" in events())
            crash("Manager")
            wait("replacement", lambda: events().count("panel=44 restart=0") == 2)
            signal("prepare")
            confirm(2, 1)
    finally:
        if player is not None:
            player.terminate()
            player.wait(timeout=5)


if __name__ == "__main__":
    assert Path(__file__) == Path("/check/sleep.py") and os.getuid() != 0
    serve(sys.argv[1])
