# SPDX-License-Identifier: GPL-3.0-or-later
"""Only run inside check-apps' private display, device and login namespaces."""
import os
from pathlib import Path
import re
import runpy
import subprocess as sp


def exercise(mouse, pointer, wait, screenshot, run, enters):
    runtime = Path(f"/run/user/{os.getuid()}")
    if not __debug__ or Path(__file__) != Path("/check/volume.py") or Path("/dev/snd").exists():
        raise SystemExit("Run scripts/check-apps volume")
    assert not runtime.exists()
    runtime.mkdir(mode=0o700, parents=True)
    provider = dict(os.environ, XDG_RUNTIME_DIR=str(runtime))
    os.environ.update(PIPEWIRE_RUNTIME_DIR=str(runtime), PULSE_SERVER=f"unix:{runtime}/pulse/native")
    tools = runpy.run_path("/check/audio.py")
    service, output, create = (tools[name] for name in ("service", "output", "create"))
    check, state = tools["wait"], tools["state"]
    log = Path("window.log")
    keys = Path("keys.log")

    def level(name, percent, muted):
        check("confirmed volume", state, lambda value: value == (name, percent, muted))

    def key(name):
        run("wtype", "-k", name)

    def focus(before):
        wait("keyboard focus returned", lambda: enters(log) > before)
        offset = keys.stat().st_size
        key("z")
        wait("Z reached original window", lambda: re.search(rb"sym:\s*z\b", keys.read_bytes()[offset:]))

    def visible(scale=1):
        match = screenshot(scale)
        # Check the popup and its blue slider, clear of the moving handle.
        width = 1280 / scale
        return match(width - 175, 120, 35) and match(width - 197, 86, (136, 202, 255))

    def gesture(action):
        print(action, file=mouse.stdin, flush=True)
        assert mouse.stdout.readline() == "sent\n"

    with service(provider, "pipewire"):
        check("PipeWire", lambda: output("pw-cli", "info", "0"))
        with service(provider, "wireplumber", "-p", "policy"), service(provider, "pipewire-pulse"):
            check("Pulse", lambda: output("pactl", "info"))
            desk = create("Speakers")
            check("Speakers", state, lambda s: s and s[0] == "Speakers")
            output("wpctl", "set-volume", desk, "42%")
            level("Speakers", 42, False)
            with log.open("wb") as trace, keys.open("wb") as output_log:
                client = sp.Popen(["stdbuf", "-oL", "wev"], stdout=output_log, stderr=trace,
                                  env=dict(os.environ, WAYLAND_DEBUG="client"))
            try:
                wait("focused test window", lambda: enters(log))
                before = enters(log)
                pointer(mouse, 1190, 698, 1)
                wait("volume flyout", visible)
                pointer(mouse, 998, 634, 1)
                level("Speakers", 42, True)
                pointer(mouse, 1155, 634, 1)
                level("Speakers", 50, True)
                pointer(mouse, 998, 634, 1)
                level("Speakers", 50, False)
                key("Escape")
                focus(before)

                before = enters(log)
                run("wtype", "-M", "logo", "-k", "b", "-m", "logo")
                wait("tray selection", lambda: screenshot(1)(1060, 75, 35))
                key("End")
                key("Return")
                wait("keyboard volume flyout", visible)
                key("Right")
                level("Speakers", 51, False)
                key("space")
                level("Speakers", 51, True)
                for button, percent in (("Home", 0), ("Page_Up", 10), ("End", 100),
                                        ("Page_Down", 90), ("Left", 89)):
                    key(button)
                    level("Speakers", percent, True)
                pointer(mouse, 1155, 634, 1)
                level("Speakers", 50, True)
                # Over the slider Iced handles Up itself. Check for a double step.
                key("Up")
                level("Speakers", 51, True)
                key("Return")
                level("Speakers", 51, False)
                pointer(mouse, 600, 360, 1)
                focus(before)

                phones = create("Headphones")
                output("pactl", "set-default-sink", "Headphones")
                check("Headphones", state, lambda s: s and s[0] == "Headphones")
                output("wpctl", "set-volume", phones, "39%")
                level("Headphones", 39, False)
                before = enters(log)
                pointer(mouse, 1190, 698, 1)
                wait("headphone flyout", visible)
                pointer(mouse, 1155, 634, 1, button="hold")
                level("Headphones", 50, False)
                gesture("move 1202 634")
                level("Headphones", 75, False)
                output("pactl", "set-default-sink", "Speakers")
                level("Speakers", 51, False)
                wait("held slider dismissed", lambda: not visible())
                gesture("move 1100 634")
                gesture("release")
                focus(before)
                level("Speakers", 51, False)
                assert output("wpctl", "get-volume", phones) == "Volume: 0.75"

                # Losing the selected output must also cancel an open popup.
                before = enters(log)
                pointer(mouse, 1190, 698, 1)
                wait("speaker flyout after switch", visible)
                output("pw-cli", "destroy", desk)
                level("Headphones", 75, False)
                wait("removed output dismissed", lambda: not visible())
                focus(before)

                for scale in (1.25, 2):
                    run("wlr-randr", "--output", "HEADLESS-1", "--scale", str(scale))
                    width, height = 1280 / scale, 720 / scale
                    wait("rescaled taskbar", lambda: screenshot(scale)(width - 200, 42, 26))
                    before = enters(log)
                    pointer(mouse, width - 90, height - 22, scale)
                    wait("rescaled popup", lambda: visible(scale))
                    pointer(mouse, width - 90, height - 22, scale)
                    focus(before)
            finally:
                client.terminate()
                client.wait(timeout=4)
