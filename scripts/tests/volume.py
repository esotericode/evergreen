# SPDX-License-Identifier: GPL-3.0-or-later
"""Only run inside check-apps' private display, device and login namespaces."""
import os
from pathlib import Path
import re
import runpy
import subprocess as sp
import time


def exercise(case, mouse, pointer, wait, screenshot, run, enters, tray_selected):
    runtime = Path(f"/run/user/{os.getuid()}")
    if not __debug__ or Path(__file__) != Path("/check/volume.py") or Path("/dev/snd").exists():
        raise SystemExit("Run scripts/check-apps volume or volume-keys")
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

    def popup(desk):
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
        wait("tray selection", tray_selected)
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
            speaker = width - (90 if scale == 1.25 else 76)
            pointer(mouse, speaker, height - 22, scale)
            wait("rescaled popup", lambda: visible(scale))
            pointer(mouse, speaker, height - 22, scale)
            focus(before)

    def hardware(desk):
        up, down, mute = ("XF86Audio" + name for name in ("RaiseVolume", "LowerVolume", "Mute"))
        accent, grey, dark = (136, 202, 255), (187, 197, 209), 35

        def press(*names):
            run("wtype", *(arg for name in names for arg in ("-k", name)))

        def hold(name, ms):
            return sp.Popen(["wtype", "-P", name, "-s", str(ms), "-p", name])

        def meter(color=accent):
            # The start of the level bar, low in the center of the display.
            match = screenshot(1)
            return match(572, 112, color) and match(520, 112, dark)

        def message():
            # Text in place of the bar. The surface has the same size.
            match = screenshot(1)
            return match(520, 112, dark) and not match(572, 112, accent) and not match(572, 112, grey)

        def volume(device):
            return round(float(output("wpctl", "get-volume", device).split()[1]) * 100)

        def settled(device):
            before = volume(device)
            time.sleep(.4)
            assert volume(device) == before, "the level kept moving"
            return before

        def set_level(device, percent):
            output("wpctl", "set-volume", device, f"{percent}%")

        def works(device):
            # The panel looks for the audio service at growing intervals.
            before = volume(device)

            def moved():
                press(up)
                time.sleep(.3)
                return volume(device) != before
            wait("panel connected to the audio service", moved, 12)

        works(desk)
        set_level(desk, 42)
        level("Speakers", 42, False)
        # One press is one step. The window keeps the keyboard throughout.
        press(up)
        level("Speakers", 47, False)
        wait("volume meter", meter)
        offset = keys.stat().st_size
        press("z")
        wait("typing with the meter", lambda: re.search(rb"sym:\s*z\b", keys.read_bytes()[offset:]))
        wait("meter dismissed", lambda: not meter())
        press(up, up, down)
        level("Speakers", 52, False)

        # Two quick presses are two toggles, even before the first is confirmed.
        press(mute)
        level("Speakers", 52, True)
        wait("muted meter", lambda: meter(grey))
        press(mute, mute)
        time.sleep(.5)
        level("Speakers", 52, True)
        press(mute, mute, mute)
        level("Speakers", 52, False)
        press(mute, down)
        level("Speakers", 47, True)
        press(up)
        level("Speakers", 52, False)

        # Up never lowers an amplified output and stops at 100%.
        set_level(desk, 125)
        level("Speakers", 125, False)
        press(up)
        wait("meter at an unchanged level", meter)
        level("Speakers", 125, False)
        press(down)
        level("Speakers", 100, False)
        press(up)
        time.sleep(.3)
        level("Speakers", 100, False)

        # A held key repeats and stops on release.
        assert hold(down, 900).wait(timeout=5) == 0
        after = settled(desk)
        assert after % 5 == 0 and 60 <= after <= 85, after
        text = keys.read_bytes()
        assert b"XF86Audio" not in text and not re.search(rb"wl_keyboard\] leave", text)

        # The key belongs to the output it started on.
        phones = create("Headphones")
        output("pactl", "set-default-sink", "Headphones")
        check("Headphones", state, lambda s: s and s[0] == "Headphones")
        set_level(phones, 39)
        output("pactl", "set-default-sink", "Speakers")
        set_level(desk, 10)
        level("Speakers", 10, False)
        for change in (("pactl", "set-default-sink", "Headphones"), ("pw-cli", "destroy", phones)):
            current, other = (desk, phones) if change[0] == "pactl" else (phones, desk)
            untouched = volume(other)
            held = hold(up, 1800)
            time.sleep(.6)
            output(*change)
            assert held.wait(timeout=5) == 0
            assert settled(other) == untouched, "a held key reached another output"
            if current == desk:
                # Fourteen steps would have fit into the whole hold.
                assert 15 <= settled(desk) <= 45, volume(desk)
                press(up)
                level("Headphones", 44, False)
        check("Speakers again", state, lambda s: s and s[0] == "Speakers")
        set_level(desk, 30)
        level("Speakers", 30, False)
        press(up)
        level("Speakers", 35, False)

        # The keys also work with a popup or menu open. Neither closes.
        wait("meter dismissed", lambda: not meter())
        before = enters(log)
        pointer(mouse, 1190, 698, 1)
        wait("volume flyout", visible)
        press(up)
        level("Speakers", 40, False)
        time.sleep(.2)
        assert visible() and not meter(), "the open popup already shows the level"
        press("Escape")
        focus(before)
        before = enters(log)
        run("wtype", "-M", "alt", "-k", "F1", "-m", "alt")
        wait("launcher", lambda: screenshot(1)(10, 70, 35))
        press(down)
        level("Speakers", 35, False)
        assert screenshot(1)(10, 70, 35), "the menu closed"
        press("Escape")
        focus(before)

        # The microphone key says what it did. The monitor of an output is no
        # microphone.
        wait("meter dismissed", lambda: not meter())
        assert output("pactl", "get-default-source") == "@DEFAULT_SOURCE@"
        press("XF86AudioMicMute")
        wait("no microphone message", message)
        assert output("pactl", "get-source-mute", "Speakers.monitor") == "Mute: no"
        wait("message dismissed", lambda: not message())
        output("pw-cli", "create-node", "adapter",
               "{ factory.name=support.null-audio-sink media.class=Audio/Source/Virtual "
               "node.name=Mic node.description=Mic audio.position=[ MONO ] object.linger=true }")

        def silent(expected):
            check("microphone", lambda: output("pactl", "get-source-mute", "Mic"),
                  lambda value: value == "Mute: " + ("yes" if expected else "no"))
        check("Mic", lambda: output("pactl", "get-default-source"), lambda s: s == "Mic")
        silent(False)
        time.sleep(1)  # The panel hears of the new device on its own.
        press("XF86AudioMicMute")
        silent(True)
        wait("microphone message", message)
        press("XF86AudioMicMute", "XF86AudioMicMute")
        time.sleep(.5)
        silent(True)
        output("pactl", "set-source-mute", "Mic", "0")
        time.sleep(.3)
        press("XF86AudioMicMute")
        silent(True)
        press("XF86AudioMicMute")
        silent(False)
        level("Speakers", 35, False)
        wait("message dismissed", lambda: not message())

        # Without a device the key explains itself and the next one works.
        wait("meter dismissed", lambda: not meter())
        output("pw-cli", "destroy", desk)
        time.sleep(.5)
        press(up)
        wait("no output message", message)
        desk = create("Desk")
        check("Desk", state, lambda s: s and s[0] == "Desk")
        set_level(desk, 50)
        level("Desk", 50, False)
        wait("message dismissed", lambda: not message())
        works(desk)
        return desk

    def restarted(desk):
        press = lambda name: run("wtype", "-k", name)
        up = "XF86AudioRaiseVolume"
        output("wpctl", "set-volume", desk, "20%")
        time.sleep(.3)
        press(up)
        time.sleep(1.5)
        assert output("wpctl", "get-volume", desk) == "Volume: 0.20", "changed without the service"
        with service(provider, "pipewire-pulse"):
            check("Pulse again", lambda: output("pactl", "info"))

            def works():
                press(up)
                time.sleep(.3)
                return output("wpctl", "get-volume", desk) != "Volume: 0.20"
            wait("key after the service returned", works, 12)
            output("wpctl", "set-volume", desk, "60%")
            level("Desk", 60, False)
            press(up)
            level("Desk", 65, False)
            # Like every other shortcut, the keys are off behind the lock.
            ready, done = os.pipe()
            sp.Popen(["swaylock", "-c", "000000", "-R", str(done)], pass_fds=[done])
            os.close(done)
            assert os.read(ready, 1) == b"\n"
            press(up)
            time.sleep(.5)
            level("Desk", 65, False)

    with service(provider, "pipewire"):
        check("PipeWire", lambda: output("pw-cli", "info", "0"))
        with service(provider, "wireplumber", "-p", "policy"):
            with service(provider, "pipewire-pulse"):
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
                    if case == "volume":
                        popup(desk)
                    else:
                        desk = hardware(desk)
                finally:
                    client.terminate()
                    client.wait(timeout=4)
            if case == "volume-keys":
                restarted(desk)
