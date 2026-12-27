# SPDX-License-Identifier: GPL-3.0-or-later
"""Private login1 fixture. No system bus or power operation in these tests."""
from contextlib import contextmanager
import json
import os
import shutil
import signal
from pathlib import Path
import runpy
import subprocess as sp
import sys
import time

latest_panel = runpy.run_path(str(Path(__file__).with_name("panel_state.py")))["matches"]


VIDEO_IDLE_SECONDS = 5
ROOT = Path("/tmp/login1")
ADDRESS = "unix:path=" + str(ROOT / "bus")
POWER = "org.freedesktop.UPower"
POWER_PATH = "/org/freedesktop/UPower"
SERVICE = "org.freedesktop.login1"
INTERFACE = SERVICE + ".Manager"
SESSION = SERVICE + ".Session"
OBJECT = "/org/freedesktop/login1"
PATH = OBJECT + "/session/_314"
FATAL = {
    "sleep-deadline": "sleep lock unconfirmed before deadline",
    "sleep-early": "sleep ended without confirmed lock",
    "sleep-lost": "sleep guard lost logind",
    "power-failed": "restart request failed",
}
# What the menu cases must ask of the service, in order.
MENU_REQUESTS = {"power-restart": ["Reboot"], "power-shutdown": ["PowerOff"],
                 "power-sleep": ["Suspend"], "power-failed": ["Reboot"]}


def prepare(case, wrapper):
    shared = {"sleep-early": "lock-early", "sleep-cycle": "lock-retry", "sleep-reauth": "lock-retry"}
    real = shutil.which("swaylock")
    if case in ("seat-return", "seat-fast", "seat-relock", "sleep-draft", "sleep-settings"):
        wrapper("lock-retry")
        if case == "seat-relock":
            # Authentication finishes away from the seat, but the process
            # holding the launcher's child slot outlives the return.
            with Path("/tmp/swaylock").open("a") as tool:
                tool.write("""
while n == 1 and not Path('/tmp/retire').exists():
    time.sleep(.02)
""")
    elif case in ("seat-delayed", "seat-sleep"):
        wrapper("lock-early")
    elif case == "sleep-save":
        wrapper("lock-retry")
        tool = Path("/tmp/swaylock")
        tool.rename("/tmp/synthetic-lock")
        tool.write_text("""#!/bin/sh
if [ ! -e /tmp/replacing ]; then touch /tmp/replacing; exec sleep 30; fi
exec /tmp/synthetic-lock "$@"
""")
        tool.chmod(0o700)
    elif case == "sleep-deadline":
        wrapper("lock-early")
    elif case in shared:
        wrapper(shared[case])
    elif case in ("sleep-failure", "sleep-no-lock", "sleep-delayed"):
        # Exercise both halves of the gate in isolation. Either emit the
        # expected byte without locking, or withhold it after River locks.
        tool = Path("/tmp/swaylock")
        if case == "sleep-failure":
            # Only attempt two marks the stall. Attempt one can be killed
            # at any point after its bad byte, including before exec.
            body = f"""if [ ! -e /tmp/tried ]; then
    touch /tmp/tried
    printf '?'
    exec sleep 30
fi
if [ -e /tmp/replacing ]; then exec {real} "$@"; fi
touch /tmp/replacing
exec sleep 30
"""
        elif case == "sleep-no-lock":
            body = f"""if [ -e /tmp/replacing ]; then exec {real} "$@"; fi
touch /tmp/replacing
echo
exec sleep 30
"""
        else:
            body = f"""{shutil.which("swaylock")} "$@" >/tmp/ready-byte &
pid=$!
while [ ! -f /tmp/proceed ]; do sleep .02; done
cat /tmp/ready-byte
wait "$pid"
"""
        tool.write_text("#!/bin/sh\n" + body)
        tool.chmod(0o700)


def running(name):
    for comm in Path("/proc").glob("[0-9]*/comm"):
        try:
            if comm.read_text().strip() == name:
                return True
        except (FileNotFoundError, ProcessLookupError):
            pass  # Exited since the listing.
    return False


def serve(case):
    from gi.repository import Gio, GLib

    flags = Gio.DBusConnectionFlags
    bus = Gio.DBusConnection.new_for_address_sync(
        ADDRESS, flags.AUTHENTICATION_CLIENT | flags.MESSAGE_BUS_CONNECTION, None, None)
    interface = Gio.DBusNodeInfo.new_for_xml(f"""
    <node><interface name="{INTERFACE}">
        <method name="GetSessionByPID">
            <arg type="u" direction="in"/><arg type="o" direction="out"/>
        </method>
        <method name="ListInhibitors"><arg type="a(ssssuu)" direction="out"/></method>
        <method name="CanSuspend"><arg type="s" direction="out"/></method>
        <method name="Suspend"><arg type="b" direction="in"/></method>
        <method name="CanReboot"><arg type="s" direction="out"/></method>
        <method name="Reboot"><arg type="b" direction="in"/></method>
        <method name="CanPowerOff"><arg type="s" direction="out"/></method>
        <method name="PowerOff"><arg type="b" direction="in"/></method>
        <method name="Inhibit">
            <arg type="s" direction="in"/><arg type="s" direction="in"/>
            <arg type="s" direction="in"/><arg type="s" direction="in"/>
            <arg type="h" direction="out"/>
        </method>
        <property name="InhibitDelayMaxUSec" type="t" access="read"/>
        <property name="PreparingForSleep" type="b" access="read"/>
        <signal name="PrepareForSleep"><arg type="b"/></signal>
    </interface><interface name="{SESSION}">
        <method name="SetBrightness">
            <arg type="s" direction="in"/><arg type="s" direction="in"/>
            <arg type="u" direction="in"/>
        </method>
        <property name="Active" type="b" access="read"/>
        <signal name="Lock"/><signal name="Unlock"/>
    </interface><interface name="{POWER}">
        <property name="OnBattery" type="b" access="read"/>
    </interface></node>""")
    battery = False
    active = True
    count = 0
    preparing = False
    loop = GLib.MainLoop()

    def inhibit(conn, sender, path, iface, method, args, invocation):
        nonlocal count, preparing
        if method == "ListInhibitors":
            locks = [("sleep", "Evergreen", "Lock before sleep", "delay", 1000, 100)]
            if (ROOT / "block").exists():
                locks.append(((ROOT / "block").read_text(), "Test", "Busy", "block-weak", 1000, 101))
            invocation.return_value(GLib.Variant("(a(ssssuu))", (locks,)))
            return
        if method.startswith("Can"):
            result = "challenge" if (ROOT / "challenge").exists() else "yes"
            def answer():
                invocation.return_value(GLib.Variant("(s)", (result,)))
                return False
            if (ROOT / "slow").exists():
                (ROOT / "checking").touch()
                GLib.timeout_add(1200, answer)
            else:
                answer()
            return
        if method == "Suspend":
            assert case in ("sleep-auto", "sleep-auto-policy", "power-sleep") and active and not preparing
            assert args.unpack() == (False,)
            with (ROOT / "attempts").open("a") as log:
                print(method, file=log)
            if (ROOT / "deny").exists():
                invocation.return_dbus_error("org.freedesktop.DBus.Error.AccessDenied", "denied")
                return
            preparing = True
            bus.emit_signal(None, OBJECT, INTERFACE, "PrepareForSleep", GLib.Variant("(b)", (True,)))
            invocation.return_value(None)
            return
        if method in ("Reboot", "PowerOff"):
            assert args.unpack() == (False,)
            # Every window and session process must be gone by now.
            early = " early" if running("river") or running("wev") else ""
            with (ROOT / "attempts").open("a") as log:
                print(method + early, file=log)
            if (ROOT / "deny").exists():
                invocation.return_dbus_error("org.freedesktop.DBus.Error.AccessDenied", "denied")
            else:
                invocation.return_value(None)
            return
        if method == "SetBrightness":
            kind, name, value = args.unpack()
            assert case in ("sleep-dimming", "sleep-brightness", "sleep-brightness-dim") and active and (kind, name) == ("backlight", "panel")
            if (ROOT / "reject-once").exists():
                (ROOT / "reject-once").unlink()
                invocation.return_dbus_error("org.freedesktop.DBus.Error.Failed", "simulated busy backlight")
                return
            (ROOT / "brightness").write_text(str(value))
            with (ROOT / "levels").open("a") as log:
                print(value, file=log)
            invocation.return_value(None)
            return
        if method == "GetSessionByPID":
            assert args.unpack() == (0,)
            invocation.return_value(GLib.Variant("(o)", (PATH,)))
            return
        assert method == "Inhibit" and args.unpack() == ("sleep", "Evergreen", "Lock before sleep", "delay")
        if preparing or (ROOT / "refuse").exists():
            invocation.return_dbus_error("org.freedesktop.login1.OperationInProgress",
                                         "renewal unavailable")
            return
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
        if name == "OnBattery":
            return GLib.Variant("b", battery)
        if name == "Active":
            return GLib.Variant("b", active)
        if name == "PreparingForSleep":
            return GLib.Variant("b", preparing)
        assert name == "InhibitDelayMaxUSec"
        return GLib.Variant("t", 3_200_000 if case in ("sleep-failure", "sleep-no-lock", "sleep-save", "sleep-deadline") else 5_000_000)

    def activate(value, path=PATH):
        nonlocal active
        if path == PATH:
            active = value
        bus.emit_signal(None, path, "org.freedesktop.DBus.Properties", "PropertiesChanged",
                        GLib.Variant("(sa{sv}as)", (SESSION, {"Active": GLib.Variant("b", value)}, [])))

    def tick():
        nonlocal preparing, battery
        request = ROOT / "request"
        if request.exists():
            command = request.read_text()
            request.unlink()
            if command in ("battery", "plugged"):
                battery = command == "battery"
                bus.emit_signal(None, POWER_PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged",
                                GLib.Variant("(sa{sv}as)", (POWER, {"OnBattery": GLib.Variant("b", battery)}, [])))
                return True
            if command == "exit":
                loop.quit()
                return False
            if command in ("away", "back", "rapid", "other"):
                if command == "other":
                    activate(False, PATH + "1")
                    bus.emit_signal(None, PATH + "1", SESSION, "Lock", None)
                else:
                    activate(command == "back")
                    if command == "rapid":
                        activate(True)
                return True
            if command in ("Lock", "Unlock"):
                bus.emit_signal(None, PATH, SESSION, command, None)
                return True
            preparing = command == "prepare"
            bus.emit_signal(None, OBJECT, INTERFACE, "PrepareForSleep",
                            GLib.Variant("(b)", (preparing,)))
        return True

    bus.register_object(OBJECT, interface.interfaces[0], inhibit, prop, None)
    bus.register_object(PATH, interface.interfaces[1], inhibit, prop, None)
    if case in ("sleep-brightness-dim", "sleep-dimming", "sleep-screen-off", "sleep-auto", "sleep-auto-policy", "sleep-settings"):
        bus.register_object(POWER_PATH, interface.interfaces[2], None, prop, None)
        reply = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                              "RequestName", GLib.Variant("(su)", (POWER, 4)), None, 0, 2000, None)
        assert reply.unpack() == (1,)
    reply = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                          "RequestName", GLib.Variant("(su)", ("org.evergreen.TestLogin1", 4)), None, 0, 2000, None)
    assert reply.unpack() == (1,)
    GLib.timeout_add(15, tick)
    (ROOT / "ready").touch()
    loop.run()


@contextmanager
def fixture(case, env, wait, done):
    ROOT.mkdir(mode=0o700)
    env["EVERGREEN_TEST_LOGIN1_SOCKET"] = str(ROOT / "bus")
    with sp.Popen(["dbus-daemon", "--session", "--nofork", "--address=" + ADDRESS]) as bus:
        try:
            wait("private sleep bus", lambda: (ROOT / "bus").is_socket())
            with sp.Popen([sys.executable, "-I", "/check/sleep.py", case]) as mock:
                try:
                    wait("login1 fixture", lambda: (ROOT / "ready").exists())
                    yield
                    if done.exists() and case != "sleep-lost":
                        wait("final delay released", lambda: (ROOT / f"released-{count(case)}").exists())
                    if done.exists() and case in MENU_REQUESTS:
                        assert requests() == MENU_REQUESTS[case], requests()
                finally:
                    mock.terminate()
        finally:
            bus.terminate()


def count(case):
    if case in ("sleep-dimming", "sleep-brightness", "sleep-brightness-dim", "sleep-screen-off", "power-restart", "power-shutdown") or case in FATAL or (case.startswith("seat-") and case != "seat-sleep"):
        return 1
    return 3 if case in ("sleep-auto", "sleep-auto-policy", "sleep-settings", "sleep-cycle", "sleep-lock", "sleep-renew") else 2


def request(command):
    temp = ROOT / "next"
    temp.write_text(command)
    temp.rename(ROOT / "request")


def exercise_seat(case, wait, events, crash, signal, lock, key):
    confirmed = "swaylock confirmed compositor lock"
    green = bytes.fromhex("14332d")
    black = lock["BLACK"]

    def covered(color):
        return lock["covered"](lock["PRIMARY"], lock["BUILTIN"], color, None if color == black else black)

    signal("other")
    time.sleep(.15)
    assert "local login inactive" not in events() and "started Locker " not in events()
    if case == "seat-locked":
        signal("Lock")
        wait("login lock", lambda: confirmed in events() and covered(green))
        signal("away")
        wait("seat left", lambda: "local login inactive" in events())
        wait("layout frozen", lambda: "outputs=1 locked=true" in events())
        crash("Manager")
        wait("replacement", lambda: events().count("panel=44 restart=0") == 2)
        assert events().count("started Locker ") == 1
        assert "River confirmed seat cover" not in events()
        crash("Locker")
        wait("replacement while away", lambda: events().count(confirmed) == 2 and covered(green))
        signal("back")
        wait("return", lambda: "local login active again" in events())
        assert "River reported unlock" not in events() and covered(green)
        return

    if case == "seat-relock":
        signal("Lock")
        wait("initial lock", lambda: confirmed in events() and "River reported lock" in events())
        signal("away")
        wait("away", lambda: "local login inactive" in events())
        Path("/tmp/release-1").touch()
        wait("relock", lambda: "River confirmed seat cover" in events() and covered(black))
        signal("back")
        wait("active", lambda: "local login active again" in events())
        assert "locker exited" not in events() and covered(black)
        Path("/tmp/retire").touch()
        wait("second locker ready", lambda: events().count(confirmed) == 2)
        key("x")
        assert covered(black) and events().count("River reported unlock") == 1
        Path("/tmp/release-2").touch()
        wait("second unlock", lambda: events().count("River reported unlock") == 2)
        return

    signal("rapid" if case == "seat-fast" else "away")
    wait("compositor cover", lambda: "River confirmed seat cover" in events())
    wait("locker started", lambda: "started Locker " in events())
    if case == "seat-delayed":
        assert confirmed not in events() and covered(black)
        signal("back")
        wait("active", lambda: "local login active again" in events())
        assert covered(black) and "River reported unlock" not in events()
        Path("/tmp/proceed").touch()
        wait("locker took over", lambda: confirmed in events() and covered(green))
        assert events().count("started Locker ") == 1
        return

    wait("replacement ready", lambda: confirmed in events() and covered(black))
    if case != "seat-fast":
        signal("back")
    wait("return", lambda: "local login active again" in events())
    signal("Unlock")
    key("x")
    assert "River reported unlock" not in events() and covered(black)
    assert events().count("started Locker ") == 1
    Path("/tmp/release-1").touch()
    wait("authenticated return", lambda: "River reported unlock" in events())


def resume_displays(wait, events, signal, released, lock, key):
    """Unplug and reconnect while locked, once with swaylock and once with a test draft."""
    primary, external = lock["PRIMARY"], lock["EXTERNAL"]
    black = lock["BLACK"]
    color = black if key is not None else bytes.fromhex("14332d")

    def covered(size=None):
        assert lock["covered"](primary, lock["BUILTIN"], color)
        if size:
            # On a new output, River may supply black before swaylock draws.
            previous = None if color == black else black
            wait("external cover", lambda: lock["covered"](external, size, color, previous))
        assert events().count("started Locker ") == 1 and "River reported unlock" not in events()

    signal("prepare")
    wait("delay released", lambda: released(1))
    assert "sleep delay released after confirmed lock" in events()
    assert "River reported lock" in events() and "swaylock confirmed compositor lock" in events()
    covered((1280, 720))
    signal("resume")
    wait("renewed delay", lambda: events().count("sleep delay acquired") == 2)
    covered((1280, 720))
    sp.run(["wlr-randr", "--output", external, "--off"], check=True, timeout=5)
    # The recovery checkpoint is deliberately frozen until unlock.
    wait("external disabled", lambda: [o["name"] for o in json.loads(
        sp.check_output(["wlr-randr", "--json"], timeout=5)) if o["enabled"]] == [primary])
    covered()
    if key is not None:
        key("x")
    sp.run(["wlr-randr", "--output", external, "--on", "--custom-mode", "1600x900@60Hz",
            "--scale", "2", "--pos", "1280,0"], check=True, timeout=5)
    covered((1600, 900))
    assert not released(2)
    if key is not None:
        key("x")
        Path("/tmp/release-1").touch()
        wait("explicit unlock", lambda: "River reported unlock" in events())


def exercise_prompt(case, wait, events, signal, released, lock):
    primary, external = lock["PRIMARY"], lock["EXTERNAL"]
    green = bytes.fromhex("14332d")
    signal("prepare")
    wait("locked for sleep", lambda: released(1))
    assert "sleep delay released after confirmed lock" in events()
    assert "swaylock confirmed compositor lock" in events() and "River reported lock" in events()
    signal("resume")
    wait("fresh delay", lambda: events().count("sleep delay acquired") == 2)
    assert not released(2)

    def sample(output, size, *, new=False):
        pixels = lock["frame"](output, size)
        width, height = size
        if new and pixels == lock["BLACK"] * (width * height):
            return False  # A new output may still be blanked by River.
        # The area outside the prompt must be solid, including the taskbar.
        row = width * 3
        margin = (width // 2 - min(size) // 4) * 3
        border = green * (margin // 3)
        for y in range(height):
            line = pixels[y * row:(y + 1) * row]
            assert line.startswith(border) and line.endswith(border), (output, y)
        assert pixels[:height // 4 * row] == green * (width * (height // 4))
        assert pixels[-(height // 4 * row):] == green * (width * (height // 4))
        return pixels

    def prompt(output, size, *, new=False):
        pixels = sample(output, size, new=new)
        if not pixels:
            return False
        width, height = size

        def band(top, bottom):
            return pixels[(height * top // 100) * width * 3:(height * bottom // 100) * width * 3]

        # Fractional scaling blends the ink with the background. Count light
        # pixels separately from the darker native ring and check the gaps.
        for top, bottom, minimum in [(30, 36, 400), (46, 54, 25), (63, 70, 200)]:
            assert sum(g > 190 for g in band(top, bottom)[1::3]) > minimum, (output, top)
        for gap in (band(36, 37), band(63, 64)):
            assert gap == green * (len(gap) // 3), (output, "indicator overlap")
        return pixels

    if case == "sleep-prompt-fallback":
        pixels = sample(primary, lock["BUILTIN"])
        assert pixels.count(green) > 0.99 * 1280 * 720
        assert "Failed to load background image" in events() or "Failed to read background image" in events()
    else:
        initial = prompt(primary, lock["BUILTIN"])
        for mode, scale in [("1280x720", "2"), ("960x600", "1.25")]:
            size = tuple(map(int, mode.split("x")))
            sp.run(["wlr-randr", "--output", external, "--on", "--custom-mode", mode + "@60Hz",
                    "--scale", scale, "--pos", "1280,0"], check=True, timeout=5)
            wait("prompt on new output", lambda: prompt(external, size, new=True))
            sp.run(["wlr-randr", "--output", external, "--off"], check=True, timeout=5)
        # Only synthetic input in the isolated session. Never submit to PAM.
        sp.run(["wtype", "-k", "x"], check=True, timeout=5)
        wait("key feedback", lambda: bytes.fromhex("affada") in prompt(primary, lock["BUILTIN"]))
        sp.run(["wtype", "-k", "Escape"], check=True, timeout=5)
        wait("cleared", lambda: bytes.fromhex("233f39") in sample(primary, lock["BUILTIN"]))
        wait("idle prompt restored", lambda: sample(primary, lock["BUILTIN"]) == initial)
    assert events().count("started Locker ") == 1 and "River reported unlock" not in events()


def automatic_config(battery=0, plugged=0, automatic=True):
    path = Path.home() / ".config/evergreen/settings.toml"
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_suffix(".tmp")
    temp.write_text(f"automatic_lock = {str(automatic).lower()}\n"
                    f"sleep_battery_seconds = {battery}\nsleep_plugged_seconds = {plugged}\n")
    temp.replace(path)


def requests():
    path = ROOT / "attempts"
    return path.read_text().splitlines() if path.exists() else []


def attempts():
    return len(requests())


def exercise_auto(wait, events, trace, signal, confirm):
    # The dedicated private login1 name uses two seconds per configured minute.
    status = Path(os.environ["XDG_RUNTIME_DIR"]) / "evergreen-automatic-sleep"
    wait("sleep service", lambda: status.exists() and status.read_text() == "plugged")
    player = sp.Popen(["mpv", "--no-config", "--no-audio", "--vo=wlshm", "--stop-screensaver=yes",
                       "av://lavfi:testsrc=size=320x180:rate=12"], stdout=sp.DEVNULL)
    try:
        wait("playback inhibitor", lambda: b".create_inhibitor(" in trace.read_bytes())
        automatic_config(plugged=60)
        wait("AC timer", lambda: "automatic sleep timer 2000 ms" in events())
        time.sleep(2.5)
        assert attempts() == 0 and "started Locker " not in events()
        (ROOT / "block").write_text("shutdown:sleep")
    finally:
        player.terminate()
        player.wait(timeout=5)
    wait("sleep block", lambda: status.read_text() == "blocked")
    (ROOT / "block").write_text("idle")
    wait("idle block", lambda: events().count("automatic sleep postponed by inhibitor") >= 2)
    assert attempts() == 0
    (ROOT / "block").unlink()
    confirm(1, 1)
    assert attempts() == 1
    # Device activity on wake can end the compositor's idle period.
    # It is not an unlock. Don't send the sleeping laptop straight back.
    sp.run(["wtype", "-s", "100", "-k", "Escape"], check=True, timeout=5)
    signal("battery")
    wait("battery", lambda: status.read_text() == "battery")
    signal("plugged")
    wait("AC", lambda: status.read_text() == "plugged")
    time.sleep(2.5)
    assert attempts() == 1
    # Never must not disable an explicit sleep or the existing guard.
    automatic_config()
    sp.run(["wtype", "-s", "150", "-k", "Escape"], check=True, timeout=5)
    time.sleep(2.5)
    assert attempts() == 1
    signal("prepare")
    confirm(2, 1)


def exercise_power(case, wait, events, confirm, done, screenshot):
    """Drive the Power page. Only the private service receives a request."""
    chosen = (45, 58, 72)
    received = Path("window.log")

    def seen(text):
        return received.read_text().count(text)

    def keys(*names):
        sp.run(["wtype", *(arg for name in names for arg in ("-k", name))], check=True, timeout=5)

    def open_menu():
        # The menu is visible before it has the keyboard. Wait for both.
        left = seen("wl_keyboard] leave")
        sp.run(["wtype", "-M", "alt", "-k", "F1", "-m", "alt"], check=True, timeout=5)
        wait("launcher shown", lambda: screenshot(1)(10, 70, 35))
        wait("keyboard left the window", lambda: window.poll() is not None
             or seen("wl_keyboard] leave") > left)

    def choose(row):
        # Sleep, Sign out, Restart, Shut down. The second Return arrives with
        # the menu above Power and must reach nothing.
        open_menu()
        keys("Up", "Return", "Return", *["Down"] * row)
        wait("action selected", lambda: screenshot(1)(21, (264, 192, 156, 120)[row - 1], chosen))
        keys("Return")

    def refused(text):
        wait(text, lambda: text in events())
        wait("notice shown", lambda: screenshot(1)(850, 112, 35))
        # An earlier notice can still be up, and shortcuts are ignored until
        # the closing menu has returned the keyboard.
        wait("window has the keyboard", lambda: seen("wl_keyboard] enter") > seen("wl_keyboard] leave"))
        assert window.poll() is None and attempts() == 0
        assert "Private session exit" not in events()

    def ends():
        time.sleep(15)
        raise AssertionError("session survived the request")

    with received.open("w") as log:
        window = sp.Popen(["stdbuf", "-oL", "wev"], stdout=log)
    wait("window", lambda: latest_panel(events(), count=1, focus=1)
         and seen("wl_keyboard] enter"))
    block = ROOT / "block"
    if case == "power-restart":
        block.write_text("sleep:shutdown")
        choose(3)
        refused("restart refused: Blocked")
        block.write_text("sleep")
        (ROOT / "challenge").touch()
        choose(3)
        refused("restart refused: Denied")
        (ROOT / "challenge").unlink()
        done.touch()
        choose(3)
        ends()
    if case == "power-failed":
        (ROOT / "deny").touch()
        done.touch()
        choose(3)
        ends()
    if case == "power-shutdown":
        # A frozen window neither closes nor causes any other event.
        open_menu()
        window.send_signal(signal.SIGSTOP)
        sp.run(["wtype", "shut down"], check=True, timeout=5)
        wait("full name selected", lambda: screenshot(1)(258, 448, chosen))
        keys("Return")
        wait("cancelled", lambda: "Private session exit cancelled." in events())
        wait("notice shown", lambda: screenshot(1)(850, 112, 35))
        assert attempts() == 0
        # It then obeys the old request. That must not revive the shutdown.
        window.send_signal(signal.SIGCONT)
        window.wait(timeout=5)
        time.sleep(.5)
        assert "exit confirmed" not in events() and attempts() == 0
        done.touch()
        choose(4)
        ends()
    assert case == "power-sleep"
    block.write_text("sleep")
    choose(1)
    refused("sleep refused: Blocked")
    # A playing video holds an idle lock. An explicit choice still counts.
    block.write_text("idle")
    choose(1)
    confirm(1, 1)
    assert attempts() == 1 and window.poll() is None
    assert "Private session exit" not in events()


def exercise_policy(wait, events, signal, released):
    status = Path(os.environ["XDG_RUNTIME_DIR"]) / "evergreen-automatic-sleep"
    wait("sleep service", lambda: status.exists() and status.read_text() == "plugged")

    def activity():
        sp.run(["wtype", "-s", "100", "-k", "x"], check=True, timeout=5)

    automatic_config(battery=60, automatic=False)
    wait("manual lock policy", lambda: "screen lock automatic=false" in events())
    time.sleep(2.4)
    assert attempts() == 0
    signal("battery")
    wait("battery timer", lambda: "automatic sleep timer 2000 ms" in events())
    signal("away")
    time.sleep(2.5)
    assert attempts() == 0
    (ROOT / "slow").touch()
    signal("back")
    wait("slow capability query", lambda: (ROOT / "checking").exists())
    activity()
    (ROOT / "checking").unlink()
    wait("next idle query", lambda: (ROOT / "checking").exists())
    automatic_config(automatic=False)
    wait("timer disabled", lambda: "automatic sleep timer disabled" in events().rsplit("2000 ms", 1)[-1])
    time.sleep(1.5)
    assert attempts() == 0
    (ROOT / "checking").unlink()
    automatic_config(battery=60, automatic=False)
    wait("last slow query", lambda: (ROOT / "checking").exists())
    (ROOT / "block").write_text("idle")
    wait("inhibitor during capability check", lambda: status.read_text() == "blocked")
    (ROOT / "slow").unlink()
    (ROOT / "block").unlink()
    (ROOT / "challenge").touch()
    automatic_config(battery=60, automatic=False)
    wait("challenge skipped", lambda: status.read_text() == "failed")
    assert attempts() == 0
    (ROOT / "challenge").unlink()
    (ROOT / "deny").touch()
    activity()
    wait("denial", lambda: attempts() == 1 and "automatic sleep request failed" in events())
    assert status.read_text() == "failed"
    (ROOT / "deny").unlink()
    time.sleep(2.5)
    assert attempts() == 1 and not released(1)
    activity()
    wait("request after new activity", lambda: attempts() == 2 and released(1))
    assert "sleep delay released in manual-only mode" in events()
    activity()  # Activity during preparation must not count as a return.
    signal("resume")
    wait("protection renewed", lambda: events().count("sleep delay acquired") == 2)
    time.sleep(2.5)
    assert attempts() == 2 and "started Locker " not in events()
    activity()
    wait("fresh interval after return", lambda: attempts() == 3 and released(2))
    signal("resume")
    wait("second renewal", lambda: events().count("sleep delay acquired") == 3)


def exercise_screen_off(wait, events, signal, lock):
    # Two outputs. The backlight is intentionally missing.
    runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    status = runtime / "evergreen-screen-off"
    wait("outputs available", lambda: status.exists() and status.read_text() == "plugged")
    dim = runtime / "evergreen-dimming"
    wait("no backlight", lambda: dim.exists() and dim.read_text() == "no-backlight")
    path = Path.home() / ".config/evergreen/settings.toml"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("off_plugged_seconds = 30\noff_battery_seconds = 0\n")
    wait("two outputs off", lambda: events().count(" Off\n") == 2, timeout=39)
    assert "started Locker " not in events()
    before = len(events())
    signal("battery")
    wait("Never wakes both", lambda: events()[before:].count(" On\n") == 2)
    signal("plugged")
    wait("second idle period", lambda: events().count(" Off\n") == 4, timeout=39)
    signal("Lock")
    wait("lock while off", lambda: "swaylock confirmed compositor lock" in events()
         and "River reported lock" in events())
    # Removing an output must wake the surviving one without unlocking it.
    before = len(events())
    sp.run(["wlr-randr", "--output", lock["EXTERNAL"], "--off"], check=True, timeout=5)
    wait("remaining screen awake", lambda: " On\n" in events()[before:])
    wait("covered on return", lambda: lock["covered"](
        lock["PRIMARY"], lock["BUILTIN"], bytes.fromhex("14332d"), lock["BLACK"]))
    assert "River reported unlock" not in events() and events().count("started Locker ") == 1


def exercise_brightness(wait, events, signal, lock):
    # No UPower on this bus. A hardware key needs only an active login
    # and a single writable backlight through the private session proxy.
    up, down = "XF86MonBrightnessUp", "XF86MonBrightnessDown"
    status = Path(os.environ["XDG_RUNTIME_DIR"]) / "evergreen-dimming"
    value = ROOT / "brightness"
    writes = ROOT / "levels"
    panel = Path.home() / "backlight/panel"
    panel.parent.mkdir()
    (ROOT / "max_brightness").write_text("1000")
    value.write_text("501")
    automatic_config(automatic=False)
    wait("manual mode", lambda: "screen lock automatic=false" in events())

    def keys(*args):
        sp.run(["wtype", "-s", "120", *args], check=True, timeout=6)

    def level(n):
        wait(f"brightness {n}", lambda: value.read_text() == str(n))

    def meter():
        frame = lock["frame"](lock["PRIMARY"], lock["BUILTIN"])
        # The accent bar is above the panel, in the lower center.
        return bytes.fromhex("88caff") * 20 in frame[3 * 1280 * 575:3 * 1280 * 635]

    keys("-k", up)
    wait("missing backlight", lambda: "brightness adjustment failed" in events())
    panel.symlink_to(ROOT)
    duplicate = panel.with_name("other")
    duplicate.symlink_to(ROOT)
    keys("-k", down)
    wait("ambiguous backlight", lambda: events().count("brightness adjustment failed") == 2)
    assert not writes.exists()
    duplicate.unlink()
    log = ROOT / "focused"
    with log.open("w") as output, sp.Popen(["stdbuf", "-oL", "wev"], stdout=output) as app:
        try:
            wait("keyboard focus", lambda: "wl_keyboard] enter:" in log.read_text())
            keys("-k", up)
            level(551)
            wait("brightness meter", meter)
            keys("-k", "x")
            wait("typing with meter", lambda: "utf8: 'x'" in log.read_text())
            assert "MonBrightness" not in log.read_text()
            assert "wl_keyboard] leave:" not in log.read_text()
            wait("meter dismissed", lambda: not meter())
            assert writes.read_text().splitlines() == ["551"]
            keys("-k", up, "-k", up, "-k", down)
            level(601)
            assert writes.read_text().splitlines() == ["551", "601", "651", "601"]
            keys("-P", down, "-s", "820", "-p", down)
            time.sleep(.25)
            after = int(value.read_text())
            assert 50 <= after < 551, after
            time.sleep(.5)
            level(after)
            # River cancels repeats when an unrelated key is pressed.
            keys("-P", up, "-s", "100", "-k", "x", "-s", "650", "-p", up)
            level(after + 50)
        finally:
            app.terminate()

    value.write_text("980")
    keys("-k", up)
    level(1000)
    value.write_text("60")
    keys("-k", down)
    level(50)
    (ROOT / "reject-once").touch()
    keys("-k", up)
    wait("rejected step", lambda: status.read_text() == "failed")
    level(50)
    keys("-k", up)
    level(100)
    signal("away")
    wait("inactive", lambda: "local login inactive" in events())
    keys("-k", up)
    time.sleep(.3)
    level(100)
    signal("back")
    wait("active again", lambda: "local login active again" in events())
    keys("-k", down)
    level(50)
    lock["request"]()
    wait("locked", lambda: "River reported lock" in events())
    keys("-k", up)
    time.sleep(.3)
    level(50)


def exercise_brightness_dim(wait, events):
    panel = Path.home() / "backlight/panel"
    panel.parent.mkdir()
    (ROOT / "max_brightness").write_text("1000")
    value = ROOT / "brightness"
    value.write_text("701")
    panel.symlink_to(ROOT)
    path = Path.home() / ".config/evergreen/settings.toml"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("dim_plugged_seconds = 30\n")
    wait("idle dim", lambda: "idle display dimmed" in events(), timeout=40)
    assert value.read_text() == "350"
    sp.run(["wtype", "-s", "120", "-k", "XF86MonBrightnessDown"], check=True, timeout=5)
    wait("step from normal level", lambda: value.read_text() == "651")
    sp.run(["wtype", "-s", "120", "-k", "x"], check=True, timeout=5)
    path.write_text("dim_plugged_seconds = 0\n")
    wait("timer off", lambda: "display dim timer disabled" in events())
    time.sleep(.3)
    assert value.read_text() == "651"
    assert "started Locker" not in events()


def exercise_dimming(wait, events, trace, signal):
    status = Path(os.environ["XDG_RUNTIME_DIR"]) / "evergreen-dimming"
    wait("missing backlight", lambda: status.exists() and status.read_text() == "no-backlight")
    panel = Path.home() / "backlight/panel"
    panel.parent.mkdir()
    (ROOT / "max_brightness").write_text("1000")
    (ROOT / "brightness").write_text("701")
    panel.symlink_to(ROOT)
    path = Path.home() / ".config/evergreen/settings.toml"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("dim_plugged_seconds = 30\ndim_battery_seconds = 0\noff_plugged_seconds = 30\n")
    wait("AC profile", lambda: status.read_text() == "plugged")
    signal("battery")
    wait("battery profile", lambda: status.read_text() == "battery")
    assert "display dim timer disabled" in events()
    signal("plugged")
    wait("AC timer", lambda: events().count("display dim timer 30000 ms") == 2)
    player = sp.Popen(["mpv", "--no-config", "--no-audio", "--vo=wlshm", "--stop-screensaver=yes",
                       "av://lavfi:testsrc=size=320x180:rate=12"], stdout=sp.DEVNULL)
    try:
        wait("visible player", lambda: latest_panel(events(), count=1, focus=1))
        wait("playback inhibitor", lambda: b".create_inhibitor(" in trace.read_bytes())
        time.sleep(31)
        assert not (ROOT / "levels").exists() and " Off\n" not in events()
    finally:
        player.terminate()
        player.wait(timeout=4)
    wait("idle dim", lambda: "idle display dimmed" in events(), timeout=37)
    assert (ROOT / "brightness").read_text() == "350"
    wait("screen off", lambda: " Off\n" in events())
    before = len(events())
    (ROOT / "reject-once").touch()
    sp.run(["wtype", "-s", "150", "-k", "x"], check=True, timeout=5)
    wait("display wake", lambda: " On\n" in events()[before:])
    wait("temporary restore error", lambda: status.read_text() == "failed")
    wait("activity", lambda: "idle brightness restored" in events())
    wait("retry succeeded", lambda: status.read_text() == "plugged")
    assert (ROOT / "levels").read_text().splitlines() == ["350", "701"]
    assert events().count("idle timer armed for 300000 ms") == 1
    assert "started Locker " not in events()


def exercise_preferences(wait, events, signal, released, lock, menu):
    path = Path.home() / ".config/evergreen/settings.toml"
    path.parent.mkdir(parents=True, exist_ok=True)
    default = "screen lock automatic=true idle_minutes=5"
    manual = "screen lock automatic=false idle_minutes=5"
    never = "screen lock automatic=true idle_minutes=0"

    def write(text, expected):
        before = len(events())
        new = path.with_suffix(".new")
        new.write_text(text)
        new.replace(path)
        wait(expected, lambda: expected in events()[before:])

    def unlock(n):
        wait("locked", lambda: events().count("River reported lock") == n)
        with lock["supervised_cycle"](wait, events, n, shortcut=False):
            assert events().count("River reported unlock") == n - 1
        wait("unlocked", lambda: events().count("River reported unlock") == n)
        wait("reaped", lambda: events().count("locker exited") == n)

    assert default in events() and "idle timer armed for 300000 ms" in events()
    write("automatic_lock = false\nwallpaper = 'bad'", "keeping screen lock settings")
    assert manual not in events()
    write("idle_lock_minutes = 1", "idle timer armed for 60000 ms")
    write("automatic_lock = false", manual)
    signal("away")
    wait("away", lambda: "local login inactive" in events())
    signal("back")
    wait("back", lambda: "local login active again" in events())
    signal("prepare")
    wait("manual sleep", lambda: released(1))
    assert "sleep delay released in manual-only mode" in events()
    signal("resume")
    wait("guard retained", lambda: events().count("sleep delay acquired") == 2)
    assert "started Locker" not in events() and "River confirmed seat cover" not in events()

    for n, (text, expected) in enumerate([
        (None, manual), ("idle_lock_minutes = 0", never), ("", default)
    ]):
        if text is not None:
            write(text, expected)
        lock["request"]()
        unlock(n * 2 + 1)
        menu()
        unlock(n * 2 + 2)
        assert events().count("panel action accepted=true") >= n + 1
        if n < 2:
            assert events().count("idle timer armed") == 2

    write("idle_lock_minutes = 0", never)
    signal("prepare")
    wait("protected sleep", lambda: released(2))
    assert "sleep delay released after confirmed lock" in events()
    signal("resume")
    wait("renewal", lambda: events().count("sleep delay acquired") == 3)
    # Changing the preference while locked must never release the lock.
    write("automatic_lock = false\nsleep_plugged_seconds = 60", manual)
    signal("Unlock")
    assert not Path("/tmp/finished-7").exists()
    assert "automatic sleep timer 2000 ms" not in events()
    unlock(7)
    wait("sleep possible after unlock", lambda: "automatic sleep timer 2000 ms" in events())
    write("automatic_lock = false", "automatic sleep timer disabled")
    signal("Lock")
    unlock(8)
    write("idle_lock_minutes = 0", never)
    signal("away")
    wait("seat protected", lambda: "River confirmed seat cover" in events())
    signal("back")
    wait("returned", lambda: events().count("local login active again") == 2)
    unlock(9)
    before = len(events())
    path.unlink()
    wait("defaults restored", lambda: "idle timer armed for 300000 ms" in events()[before:])


def exercise(case, wait, events, crash, trace, lock, done, *, key=None, menu=None, screenshot=None):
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
    if case.startswith("power-"):
        exercise_power(case, wait, events, confirm, done, screenshot)
        return
    if case == "sleep-auto":
        exercise_auto(wait, events, trace, signal, confirm)
        return
    if case == "sleep-auto-policy":
        exercise_policy(wait, events, signal, released)
        return
    if case == "sleep-screen-off":
        exercise_screen_off(wait, events, signal, lock)
        return
    if case == "sleep-brightness":
        exercise_brightness(wait, events, signal, lock)
        return
    if case == "sleep-brightness-dim":
        exercise_brightness_dim(wait, events)
        return
    if case == "sleep-dimming":
        exercise_dimming(wait, events, trace, signal)
        return
    if case == "sleep-settings":
        exercise_preferences(wait, events, signal, released, lock, menu)
        return
    if case in ("sleep-prompt", "sleep-prompt-fallback"):
        exercise_prompt(case, wait, events, signal, released, lock)
        return
    if case in ("sleep-replug", "sleep-draft"):
        assert (key is not None) == (case == "sleep-draft")
        resume_displays(wait, events, signal, released, lock, key)
        return
    if case == "seat-sleep":
        # A black seat cover should not release the sleep delay while
        # the foreground locker has yet to take over authentication.
        signal("away")
        wait("covered", lambda: "River confirmed seat cover" in events() and "started Locker " in events())
        signal("prepare")
        wait("preparing", lambda: "sleep preparation started" in events())
        assert not released(1) and "sleep delay released" not in events()
        Path("/tmp/proceed").touch()
        confirm(1, 1)
        signal("back")
        wait("return", lambda: "local login active again" in events())
        assert events().count("started Locker ") == 1 and "River reported unlock" not in events()
        assert lock["covered"](lock["PRIMARY"], lock["BUILTIN"], bytes.fromhex("14332d"))
        return
    if case.startswith("seat-"):
        exercise_seat(case, wait, events, crash, signal, lock, key)
        assert not released(1) and "sleep preparation started" not in events()
        return
    if case == "sleep-lost":
        done.touch()
        signal("exit")
        time.sleep(10)
        raise AssertionError("launcher survived service loss")

    player = None
    try:
        if case in ("sleep-lock", "sleep-failure"):
            sp.run(["wlr-randr", "--output", lock["EXTERNAL"], "--on", "--custom-mode", "960x600@75Hz",
                    "--scale", "1.25", "--pos", "1280,0"], timeout=5, check=True)
            wait("external ready", lambda: "outputs=2 locked=false" in events())
        if case == "sleep-video":
            player = sp.Popen(["mpv", "--no-config", "--no-audio", "--vo=wlshm", "--stop-screensaver=yes",
                               "av://lavfi:testsrc=size=320x180:rate=12"], stdout=sp.DEVNULL)
            wait("visible player", lambda: latest_panel(events(), count=1, focus=1))
            wait("playback inhibitor", lambda: b".create_inhibitor(" in trace.read_bytes())
            time.sleep(VIDEO_IDLE_SECONDS + .3)
            assert "started Locker " not in events()
        if case in ("sleep-failure", "sleep-no-lock"):
            player = sp.Popen(["wev"], stdout=sp.DEVNULL)
            wait("visible client", lambda: latest_panel(events(), count=1, focus=1))
        if case == "sleep-deadline":
            import signal as signals
            import re
            pid = int(re.search(r"started River (\d+)", events())[1])
            os.kill(pid, signals.SIGSTOP)
        signal("prepare")
        wait("lock request", lambda: "started Locker " in events())
        if case in ("sleep-renew", "sleep-reauth"):
            wait("first confirmed lock", lambda: released(1))
            refuse = ROOT / "refuse"
            refuse.touch()
            signal("resume")
            wait("repeated refusal", lambda: events().count("sleep delay renewal failed") >= 2)
            assert events().count("sleep delay acquired") == 1
            assert "River reported unlock" not in events()
            if case == "sleep-reauth":
                # Authenticate during the outage. A new lock must be requested
                # while the previous delay is still unavailable.
                Path("/tmp/release-1").touch()
                wait("relocked", lambda: events().count("River reported lock") == 2
                     and events().count("swaylock confirmed compositor lock") == 2)
                refuse.unlink()
                wait("renewal", lambda: events().count("sleep delay acquired") == 2)
                assert not released(2) and events().count("River reported unlock") == 1
                Path("/tmp/release-2").touch()
                wait("unlock after renewal", lambda: events().count("River reported unlock") == 2)
            else:
                color = bytes.fromhex("14332d")
                assert lock["covered"](lock["PRIMARY"], lock["BUILTIN"], color)
                refuse.unlink()
                wait("renewal", lambda: events().count("sleep delay acquired") == 2)
                assert not released(2)
                signal("prepare")
                wait("new delay released", lambda: released(2))
                refuse.touch()
                failures = events().count("sleep delay renewal failed")
                signal("resume")
                wait("another refusal", lambda: events().count("sleep delay renewal failed") > failures)
                signal("prepare")
                wait("second sleep during retry", lambda: "sleep before delay renewal, still locked" in events())
                refuse.unlink()
                signal("resume")
                wait("final delay", lambda: events().count("sleep delay acquired") == 3)
                assert not released(3) and "River reported unlock" not in events()
                assert events().count("started Locker ") == 1
                assert lock["covered"](lock["PRIMARY"], lock["BUILTIN"], color)
            return
        if case == "sleep-delayed":
            wait("River locked first", lambda: "River reported lock" in events()
                 and Path("/tmp/ready-byte").read_bytes() == b"\n")
            assert "swaylock confirmed" not in events()
        if case == "sleep-no-lock":
            wait("readiness alone", lambda: "swaylock confirmed" in events())
        if case in ("sleep-failure", "sleep-no-lock", "sleep-save"):
            time.sleep(.25)
            assert not released(1)
            wait("emergency release", lambda: released(1))
            wait("confirmed emergency cover", lambda: "River confirmed emergency cover" in events())
            assert "sleep delay released after confirmed lock" not in events()
            assert lock["covered"](lock["PRIMARY"], lock["BUILTIN"], lock["BLACK"])
            if case == "sleep-failure":
                assert lock["covered"](lock["EXTERNAL"], (960, 600), lock["BLACK"])
            signal("resume")
            wait("renewed", lambda: events().count("sleep delay acquired") == 2)
            if case == "sleep-save":
                wait("synthetic replacement", lambda: "swaylock confirmed" in events())
                assert events().count("started Locker ") == 2 and "River reported unlock" not in events()
                Path("/tmp/release-1").touch()
                wait("test unlock", lambda: "River reported unlock" in events())
                return
            wait("replacement lock", lambda: lock["covered"](
                lock["PRIMARY"], lock["BUILTIN"], bytes.fromhex("14332d"), lock["BLACK"]))
            if case == "sleep-failure":
                assert events().count("missing readiness byte") == 1
                wait("external replacement", lambda: lock["covered"](
                    lock["EXTERNAL"], (960, 600), bytes.fromhex("14332d"), lock["BLACK"]))
            assert events().count("started Locker ") == (3 if case == "sleep-failure" else 2)
            assert player.poll() is None and "River reported unlock" not in events()
            assert "River reported lock" in events()
            return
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
