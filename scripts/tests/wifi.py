# SPDX-License-Identifier: GPL-3.0-or-later
"""Only run inside check-apps' private display, device and login namespaces."""
import os
from pathlib import Path
import re
import subprocess as sp

BUS = Path("/run/evergreen-bus")
# The heights of the popup: closed service or switched off, the four other
# networks, and the same with a password field. Without a connection, five
# networks with the error of a password field, and without it.
NOTE, LIST, FORM, WRONG, UNUSED = 100, 306, 392, 368, 258
SELECTED, ERROR = (45, 58, 72), (255, 164, 148)


def exercise(mouse, pointer, wait, screenshot, run, enters):
    if not __debug__ or Path(__file__) != Path("/check/wifi.py") or BUS.exists():
        raise SystemExit("Run scripts/check-apps wifi")
    symbols = []
    log, keys, requests = Path("window.log"), Path("keys.log"), Path("requests.log")

    def key(*names):
        run("wtype", *(arg for name in names for arg in ("-k", name)))

    def click(x, y, scale=1):
        pointer(mouse, x, y, scale)

    def shown(height, scale=1):
        # While it grows, the old contents hang below the new upper edge for a
        # moment. Check both ends.
        match = screenshot(scale)
        x = 1280 / scale - 180
        return (match(x, 54, 35) and match(x, 50 + height - 6, 35)
                and not match(x, 50 + height + 6, 35))

    def symbol():
        # Go by its shape. A wider font for the clock moves it to the left.
        width, height = 36, 20
        shot = sp.check_output(
            ["grim", "-g", f"1136,688 {width}x{height}", "-t", "ppm", "-"], timeout=5)
        head = f"P6\n{width} {height}\n255\n".encode()
        assert shot.startswith(head)
        pixels = shot[len(head):]
        lit = {(at % width, at // width) for at in range(width * height)
               if min(pixels[3 * at:3 * at + 3]) > 150}
        total, foot = len(lit), sum(15 <= y < 18 for _, y in lit)
        pieces = 0
        while lit:
            pieces += 1
            edge = [lit.pop()]
            while edge:
                x, y = edge.pop()
                near = lit & {(x + i, y + j) for i in (-1, 0, 1) for j in (-1, 0, 1)}
                lit -= near
                edge += near
        # The dot and the waves of the fan do not touch. The socket is wide at
        # the bottom, unlike the stroke. A dot alone means it is connecting.
        name = ("none" if not total else "fan" if pieces > 1 else "dot" if total < 20 else
                "cable" if foot > 10 else "slash")
        symbols.append((name, total, foot, pieces))
        return name

    def tell(event):
        before = asked().count(f"done {event}")
        print(event, file=service.stdin, flush=True)
        wait(event, lambda: asked().count(f"done {event}") > before)

    def asked():
        return requests.read_text().splitlines()

    def received():
        return keys.read_bytes().count(b"sym:")

    def count(line):
        return sum(entry.startswith(line) for entry in asked())

    def focus(before):
        wait("keyboard focus returned", lambda: enters(log) > before)
        offset = keys.stat().st_size
        key("z")
        wait("Z reached original window",
             lambda: re.search(rb"sym:\s*z\b", keys.read_bytes()[offset:]))

    def reopened():
        # The attempt goes on without the list, which asks again next time.
        before = enters(log)
        click(1156, 698)
        wait("networks nearby", lambda: shown(LIST))
        click(1000, 603)
        wait("password field", lambda: shown(FORM))
        run("wtype", "wrong horse")
        key("Return")
        click(600, 360)
        focus(before)
        wait("given up", lambda: count("disconnect") == 1)
        before = enters(log)
        click(1156, 698)
        wait("field from before", lambda: shown(WRONG))
        key("Escape")
        wait("only rows", lambda: shown(UNUSED))
        # The card is a button now.
        click(1000, 603)
        wait("field again", lambda: shown(UNUSED + FORM - LIST))
        key("Escape", "Escape")
        focus(before)
        tell("home")
        wait("connected at home", lambda: symbol() == "fan")

    def popup():
        before = enters(log)
        typed = received()
        tries = count("add Harbor-5G")
        click(1156, 698)
        wait("networks nearby", lambda: shown(LIST))
        # A new network asks for its password in the list.
        click(1000, 603)
        wait("password field", lambda: shown(FORM))
        run("wtype", "wrong horse")
        key("Return")
        wait("first attempt", lambda: count("add Harbor-5G lock=sae for=user:tester:") == tries + 1)
        wait("wrong password", lambda: shown(WRONG) and screenshot(1)(1100, 720 - 472, ERROR))
        # The field has the keyboard again, and still holds the password.
        run("wtype", "-M", "ctrl", "-k", "a", "-m", "ctrl", "correct horse")
        click(1205, 554)
        wait("second attempt", lambda: count("add Harbor-5G") == tries + 2)
        wait("saved after it connected", lambda: count("keep 1") == 1)
        wait("connected", lambda: shown(LIST) and symbol() == "fan")
        assert received() == typed, "the password reached another window"

        # Escape gives up the field first, then closes the list.
        click(1000, 603)
        wait("another password field", lambda: shown(FORM))
        key("Escape")
        wait("only the list", lambda: shown(LIST))
        key("Escape")
        focus(before)

    def keyboard():
        before = enters(log)
        run("wtype", "-M", "logo", "-k", "b", "-m", "logo")
        wait("tray selection", lambda: screenshot(1)(1250, 75, 35))
        key("End", "Left", "Return")
        # The first saved network has the selection.
        wait("selected network", lambda: shown(LIST) and screenshot(1)(1120, 720 - 523, SELECTED))
        key("Return")
        wait("saved network", lambda: count("activate Birchwood") == 1)
        wait("connected again", lambda: symbol() == "fan")
        key("Escape")
        focus(before)

    def states():
        before = enters(log)
        click(1156, 698)
        wait("networks nearby", lambda: shown(LIST))
        gone = count("disconnect")
        click(1202, 444)
        wait("disconnected", lambda: count("disconnect") > gone)
        wait("list without a connection", lambda: shown(UNUSED))
        wait("not connected", lambda: symbol() == "slash")
        click(1227, 670 - 258 + 26)
        wait("switched off", lambda: count("set WirelessEnabled false") == 1)
        wait("nothing nearby", lambda: shown(NOTE))
        # By keyboard, without a selection so far.
        key("Down", "space")
        wait("switched on", lambda: count("set WirelessEnabled true") == 1)
        key("Escape")
        focus(before)

        # Two of the symbols, and a service that goes away and comes back.
        tell("cable")
        wait("cable", lambda: symbol() == "cable")
        tell("home")
        wait("connected at home", lambda: symbol() == "fan")
        tell("stop")
        wait("no service", lambda: symbol() == "none")
        before = enters(log)
        click(1156, 698)
        wait("explanation", lambda: shown(NOTE))
        click(600, 360)
        focus(before)

    def scaled():
        for scale in (1.25, 2):
            run("wlr-randr", "--output", "HEADLESS-1", "--scale", str(scale))
            width, height = 1280 / scale, 720 / scale
            wait("rescaled taskbar", lambda: screenshot(scale)(width - 200, 42, 26))
            before = enters(log)
            # Both it and the speaker are narrower on a small screen.
            at = width - (124 if scale == 1.25 else 104)
            click(at, height - 22, scale)
            wait("rescaled popup", lambda: shown(NOTE, scale))
            click(at, height - 22, scale)
            focus(before)

    bus = sp.Popen(["dbus-daemon", "--session", "--nofork", f"--address=unix:path={BUS}"])
    try:
        wait("private system bus", BUS.exists)
        with requests.open("wb") as output:
            service = sp.Popen(["/check/fake-network"], stdin=sp.PIPE, stdout=output, text=True,
                               env={"DBUS_SYSTEM_BUS_ADDRESS": f"unix:path={BUS}"})
        with log.open("wb") as trace, keys.open("wb") as output:
            client = sp.Popen(["stdbuf", "-oL", "wev"], stdout=output, stderr=trace,
                              env=dict(os.environ, WAYLAND_DEBUG="client"))
        try:
            wait("focused test window", lambda: enters(log))
            wait("connected symbol", lambda: symbol() == "fan")
            reopened()
            popup()
            keyboard()
            states()
            scaled()
        finally:
            print("symbols", sorted(set(symbols)), flush=True)
            client.terminate()
            client.wait(timeout=4)
            service.kill()
            service.wait(timeout=4)
    finally:
        bus.kill()
        bus.wait(timeout=4)
