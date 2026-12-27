# SPDX-License-Identifier: GPL-3.0-or-later
"""Programs for the login start once, when the tray is ready for their icons."""
import os
from pathlib import Path
import signal
import subprocess as sp
import time


def exercise(wait, events):
    started = Path.home() / "started"

    def lines():
        return sorted(started.read_text().splitlines()) if started.exists() else []

    display = os.environ["WAYLAND_DISPLAY"]
    expected = [f"{name} b true {display} clean" for name in ("icon", "program")]
    wait("both programs", lambda: len(lines()) >= 2, 15)
    time.sleep(1)
    assert lines() == expected, lines()

    # A new panel finds the programs running.
    panels = events().count("reservation")
    panel = int(sp.check_output(["pgrep", "-x", "evergreen-panel"], text=True).split()[0])
    os.kill(panel, signal.SIGKILL)

    def replaced():
        found = sp.run(["pgrep", "-x", "evergreen-panel"], capture_output=True, text=True).stdout.split()
        return found and int(found[0]) != panel
    wait("a new panel", replaced, 15)
    time.sleep(12)  # Longer than the panel waits for a tray.
    assert lines() == expected, ("started again", lines())
    assert len(sp.run(["pgrep", "-fx", "sleep 60"], capture_output=True).stdout.split()) == 2, panels

    choose(wait)


def choose(wait):
    """Switch one program off and add another in Settings, by keyboard."""
    saved = Path(".config/evergreen/startup.toml")

    def key(*names):
        time.sleep(.5)  # Settings takes no input while it saves.
        sp.run(["wtype", "-s", "200", *(arg for name in names for arg in name.split())], check=True)

    settings = sp.Popen(["/check/evergreen-settings"])
    try:
        time.sleep(2)
        # The third page.
        key("-M ctrl -k Tab -k Tab -m ctrl")
        time.sleep(.5)
        # By name, "icon" comes before "program", then the row that adds one.
        key("-k space", "-M ctrl -k Return -m ctrl")
        wait("program switched off", lambda: saved.exists() and 'off = ["icon.desktop"]' in saved.read_text())
        for keys in ("-k End", "-k Return", "kwrite", "-k Return", "-M ctrl -k Return -m ctrl"):
            key(keys)
        wait("application added", lambda: 'apps = ["org.kde.kwrite.desktop"]' in saved.read_text())
        assert 'off = ["icon.desktop"]' in saved.read_text()
        # Unchecked again, it leaves the list.
        key("-k space", "-M ctrl -k Return -m ctrl")
        wait("application removed", lambda: "apps = []" in saved.read_text())
    finally:
        settings.terminate()
        settings.wait(timeout=4)
