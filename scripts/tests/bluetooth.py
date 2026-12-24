# SPDX-License-Identifier: GPL-3.0-or-later
"""Only run inside check-apps' private display, device and login namespaces."""
import os
from pathlib import Path
import re
import subprocess as sp
import time

BUS = Path("/run/evergreen-bus")
# Parts of the popup: around the rows, a row and its gap, and a row with a
# second line. The last is a row that asks to compare numbers.
FRAME, ROW, TALL, ASKS = 60, 40, 58, 144
NOTE = FRAME + 40
SELECTED = 45, 58, 72


def height(*rows):
    return FRAME + sum(rows) - 2


def exercise(mouse, pointer, wait, screenshot, run, enters):
    if not __debug__ or Path(__file__) != Path("/check/bluetooth.py") or BUS.exists():
        raise SystemExit("Run scripts/check-apps bluetooth")
    log, keys, requests = Path("window.log"), Path("keys.log"), Path("requests.log")

    def key(*names):
        run("wtype", "-s", "150", *(arg for name in names for arg in ("-k", name)))

    def click(x, y, scale=1):
        # Rows that have just moved do not take a click.
        time.sleep(0.5)
        pointer(mouse, x, y, scale)

    def shown(height, scale=1):
        # While it grows, the old contents hang below the new upper edge for a
        # moment. Check both ends.
        match = screenshot(scale)
        x = 1280 / scale - 180
        return (match(x, 54, 35) and match(x, 50 + height - 6, 35)
                and not match(x, 50 + height + 6, 35))

    def look(x, y, width, height):
        shot = sp.check_output(
            ["grim", "-g", f"{x},{y} {width}x{height}", "-t", "ppm", "-"], timeout=5)
        head = f"P6\n{width} {height}\n255\n".encode()
        assert shot.startswith(head)
        pixels = shot[len(head):]
        return {(at % width, at // width): tuple(pixels[3 * at:3 * at + 3])
                for at in range(width * height)}

    def reason(y):
        # Smooth letters hardly ever have the pure color.
        return any(r > 180 and max(g, b) < r - 60 for r, g, b in look(960, y, 200, 20).values())

    def symbol():
        # Go by its shape. A wider font for the clock moves it to the left, and
        # without it the bell takes its place. Only this one has an upright
        # stroke, which is dim while the radio is off.
        light = {at: min(color) for at, color in look(1090, 688, 60, 20).items()}
        for stem in range(8, 52):
            stroke = [light[stem, y] for y in range(2, 18)]
            # The edge of a selected button has nothing beside it.
            arms = [any(light[x, y] > 70 for y in range(20)) for x in (stem - 3, stem + 3)]
            if sum(value > 70 for value in stroke) < 14 or not all(arms):
                continue
            if sum(value > 150 for value in stroke) < 14:
                return "off"
            dots = [any(light[x, y] > 150 for x in (side - 1, side, side + 1) for y in (9, 10))
                    for side in (stem - 7, stem + 7)]
            return "connected" if all(dots) else "idle"
        return "none"

    def tell(event):
        before = asked().count(f"done {event}")
        print(event, file=service.stdin, flush=True)
        wait(event, lambda: asked().count(f"done {event}") > before)

    def asked():
        return requests.read_text().splitlines()

    def requested(line, times=1):
        wait(line, lambda: asked().count(line) == times)

    def focus(before):
        wait("keyboard focus returned", lambda: enters(log) > before)
        offset = keys.stat().st_size
        key("z")
        wait("Z reached original window",
             lambda: re.search(rb"sym:\s*z\b", keys.read_bytes()[offset:]))

    def known():
        # Headphones in use, a speaker out of reach and a mouse.
        before = enters(log)
        click(1122, 698)
        wait("known devices", lambda: shown(height(TALL, ROW, ROW, ROW)))
        click(1000, 603)
        requested("connect Travel Mouse")
        wait("mouse connected", lambda: shown(height(TALL, ROW, TALL, ROW)))
        click(1000, 545)
        requested("connect Attic Speaker")
        three = height(TALL, TALL, TALL, ROW)
        wait("reason under the speaker", lambda: shown(three) and reason(536))
        assert "search" not in asked(), "searching disturbs the headphones"
        # Disconnect is at the end of the first card.
        click(1202, 670 - three + 52 + 28)
        requested("Disconnect Studio Headphones")
        click(600, 360)
        focus(before)

    def pointer_pairs():
        tell("new")
        wait("nothing connected", lambda: symbol() == "idle")
        before = enters(log)
        click(1122, 698)
        requested("search")
        wait("new devices", lambda: shown(height(TALL, ROW, ROW, ROW, ROW)))
        click(1000, 563)
        requested("pair Pocket Phone")
        requested("stop search")
        wait("numbers to compare", lambda: shown(height(ROW, ROW, ASKS, ROW, ROW)))
        assert "RequestConfirmation true" not in asked()
        click(1208, 556)
        requested("RequestConfirmation true")
        requested("set Trusted true Pocket Phone")
        # It is above the search now, and offers nothing to connect to.
        wait("known phone", lambda: shown(height(ROW, ROW, ROW, ROW, ROW)))
        key("Escape")
        focus(before)

    def keyboard():
        before = enters(log)
        run("wtype", "-s", "150", "-M", "logo", "-k", "b", "-m", "logo")
        wait("tray selection", lambda: screenshot(1)(1250, 75, 35))
        key("End", "Left", "Left", "Return")
        # The devices from the last search are forgotten when the list closes.
        wait("selected phone", lambda: shown(height(ROW, ROW))
             and screenshot(1)(1120, 720 - 603, SELECTED))
        key("Down", "Return")
        requested("search", 2)
        wait("new devices", lambda: shown(height(ROW, TALL, ROW, ROW, ROW)))
        key("Down", "Return")
        requested("pair Keys Mini")
        wait("code to type", lambda: shown(height(ROW, ROW, ASKS, ROW, ROW)))
        requested("connect Keys Mini")
        wait("keyboard connected", lambda: symbol() == "connected")
        # Delete asks first, and Cancel is selected.
        key("Home", "Down", "Delete")
        key("Return")
        key("Delete", "Tab", "Return")
        requested("remove Pocket Phone")
        key("Escape")
        focus(before)

    def states():
        before = enters(log)
        click(1122, 698)
        one = height(TALL, ROW)
        wait("one device", lambda: shown(one))
        click(1227, 670 - one + 26)
        requested("set Powered false ")
        wait("switched off", lambda: shown(NOTE) and symbol() == "off")
        key("Down", "space")
        requested("set Powered true ")
        wait("switched on", lambda: shown(height(ROW, ROW)))
        key("Escape")
        focus(before)
        tell("unplugged")
        wait("no adapter", lambda: symbol() == "none")
        tell("home")
        wait("adapter is back", lambda: symbol() == "connected")
        tell("stop")
        wait("no service", lambda: symbol() == "none")

    bus = sp.Popen(["dbus-daemon", "--session", "--nofork", f"--address=unix:path={BUS}"])
    try:
        wait("private system bus", BUS.exists)
        with requests.open("wb") as output:
            service = sp.Popen(["/check/fake-bluetooth"], stdin=sp.PIPE, stdout=output, text=True,
                               env={"DBUS_SYSTEM_BUS_ADDRESS": f"unix:path={BUS}"})
        with log.open("wb") as trace, keys.open("wb") as output:
            client = sp.Popen(["stdbuf", "-oL", "wev"], stdout=output, stderr=trace,
                              env=dict(os.environ, WAYLAND_DEBUG="client"))
        try:
            wait("focused test window", lambda: enters(log))
            wait("connected symbol", lambda: symbol() == "connected")
            known()
            pointer_pairs()
            keyboard()
            states()
        finally:
            print(*asked(), sep="\n", flush=True)
            client.terminate()
            client.wait(timeout=4)
            service.kill()
            service.wait(timeout=4)
    finally:
        bus.kill()
        bus.wait(timeout=4)
