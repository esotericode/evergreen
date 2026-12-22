# SPDX-License-Identifier: GPL-3.0-or-later
"""Real Settings portal, browser chrome and an offline color-scheme listener."""
from pathlib import Path
import statistics
import subprocess as sp
import time


def exercise(case, open_browser, attribute, wait, enters, windows):
    assert Path.cwd().match("/tmp/evergreen-session-*/home")
    namespace = "org.freedesktop.appearance"
    interface = "org.gnome.desktop.interface"

    def portal(*args):
        return sp.check_output(["busctl", "--user", "call", "org.freedesktop.portal.Desktop",
                                "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings",
                                *args], text=True, timeout=8).strip()

    def read():
        return portal("ReadOne", "ss", namespace, "color-scheme")

    def gtk(value):
        sp.run(["gsettings", "set", interface, "color-scheme", value], check=True, timeout=5)
        wait("GTK setting forwarded", lambda: value in portal("ReadOne", "ss", interface, "color-scheme"))

    # Deliberately disagree with our default. Unrelated GTK keys must
    # remain available and changes must never leak as a second scheme.
    gtk("prefer-light")
    assert read() == "v u 1"
    assert '"color-scheme" u 1' in portal("ReadAll", "as", "1", "org.freedesktop.*")
    assert namespace not in portal("ReadAll", "as", "1", interface)
    assert "gtk-theme" in portal("ReadAll", "as", "1", interface)

    page = Path("appearance.html").absolute()
    page.write_text("""<script>
        const dark = matchMedia("(prefers-color-scheme: dark)");
        let changes = 0;
        function report() {
            document.title = "Scheme " + (dark.matches ? "dark " : "light ") + changes;
        }
        dark.onchange = () => { changes++; report(); };
        report();
        </script>""")
    log = Path("browser.log")
    # Empty temporary home, no PAM login or wallet. Keep a first-run
    # wallet prompt from covering the sample. Never use a personal profile.
    browser = open_browser(case, Path("profile").absolute(), log, page.as_uri(),
                           chrome_flags=("--password-store=basic",))

    def title():
        return attribute(log, "title") or ""

    wait("focused offline page", lambda: enters(log) and "Scheme " in title(), 20)
    sp.run(["wtype", "-s", "100", "-M", "logo", "-k", "Up", "-m", "logo"], check=True)

    wait("maximized browser", lambda: (False, 0, 0, 1280, 676) in windows().values())

    def toolbar():
        # Sample the median across empty tab strip, outside web content.
        image = sp.check_output(["grim", "-t", "ppm", "-"], timeout=5)
        header = b"P6\n1280 720\n255\n"
        assert image.startswith(header)
        start = len(header) + (19 * 1280 + 740) * 3
        return statistics.median(image[start:start + 160 * 3])

    def expect(dark, changes):
        wait("public portal", lambda: read() == ("v u 1" if dark else "v u 2"))
        result = f"Scheme {'dark' if dark else 'light'} {changes}"
        wait(result, lambda: result in title())
        wait("browser tab strip", lambda: toolbar() < 100 if dark else toolbar() > 160)
        print(case, result, "tab strip", toolbar(), flush=True)

    # Chrome can load the page before its first asynchronous portal read.
    # Count only transitions after the initial theme has reached the page.
    wait("initial dark preference", lambda: "Scheme dark " in title())
    initial = int(title().split()[2])
    expect(True, initial)
    gtk("default")
    gtk("prefer-light")
    config = Path(".config/evergreen/settings.toml")
    config.parent.mkdir(exist_ok=True, parents=True)
    config.write_text("app_color_scheme = 'light'\n")
    expect(False, initial + 1)
    config.write_text("app_color_scheme = 'invalid'\n")
    time.sleep(0.3)
    expect(False, initial + 1)
    config.unlink()
    expect(True, initial + 2)
    sp.run(["wtype", "-s", "100", "-M", "alt", "-k", "F4", "-m", "alt"], check=True)
    assert browser.wait(timeout=10) == 0
