# SPDX-License-Identifier: GPL-3.0-or-later
"""Check the installed URL handlers from a separate client in check-apps."""
import http.server
import os
from pathlib import Path
import re
import runpy
import socket
import subprocess as sp
import threading


LINKS = ("x-scheme-handler/http", "x-scheme-handler/https")
OPENERS = ("GIO", "xdg-open", "kde-open")


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/Rejected":
            self.server.rejected.set()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(f"<title>{self.path[1:]}</title>Web link".encode())

    def log_message(self, *args):
        pass


def address_is(url):
    # Wait for the browser to publish this exact address. A previous copy can
    # still own the clipboard after wtype has finished sending the keys.
    sp.run(["wtype", "-M", "ctrl", "-k", "l", "-k", "c", "-m", "ctrl"], check=True, timeout=5)
    result = sp.run(["wl-paste", "-n"], capture_output=True, text=True, timeout=3)
    return result.returncode == 0 and result.stdout == url


def exercise(scenario, wait, protocol, panel_state, screenshot):
    home = Path.cwd()
    assert home == Path.home() and home.parent.parent == Path("/tmp")
    assert home.parent.name.startswith("evergreen-session-") and home.name == "home"
    config = home / ".config"
    config.mkdir(exist_ok=True)
    # Mirror the trial client's XDG values without entering the installed login.
    os.environ.update(XDG_CURRENT_DESKTOP="Evergreen", XDG_SESSION_DESKTOP="evergreen-trial",
                      XDG_CONFIG_HOME=str(config), XDG_DATA_HOME=str(home / ".local/share"),
                      XDG_STATE_HOME=str(home / ".local/state"), XDG_CACHE_HOME=str(home / ".cache"))
    # Resolve and open links from one long-running application. Import GIO
    # after setting the desktop and home since it caches those values.
    from gi.repository import Gio, GLib

    def handlers(kind):
        while GLib.MainContext.default().iteration(False):
            pass
        app = Gio.AppInfo.get_default_for_type(kind, False)
        xdg = sp.check_output(["xdg-mime", "query", "default", kind], text=True, timeout=5)
        return xdg.strip(), app.get_id() if app else None

    shared = config / "mimeapps.list"
    scoped = config / "evergreen-mimeapps.list"
    assert not shared.exists() and not scoped.exists()
    inherited = [handlers(kind) for kind in LINKS]
    print("Inherited HTTP and HTTPS (xdg-mime, GIO)", inherited, flush=True)

    # A host may advertise a non-browser for web URLs. Only dispatch to a
    # known pair. Leave a local document association and a comment intact.
    def associations(browser):
        text = "[Default Applications]\n# Local documents\ntext/html=firefox.desktop\n"
        if browser != "automatic":
            text += "".join(f"{kind}={browser}.desktop\n" for kind in LINKS)
        return text

    initial = associations("firefox")
    shared.write_text(initial)
    # Limit just Settings' list to the two installed browser entries. The
    # independent launchers still use the unmodified system catalog.
    catalog = home / "catalog" / "applications"
    catalog.mkdir(parents=True)
    for desktop in ("firefox.desktop", "google-chrome.desktop"):
        (catalog / desktop).symlink_to(Path("/usr/share/applications") / desktop)

    def choose(browser, count):
        other = home / "preferences"
        prefs = sp.Popen(["/check/evergreen-settings", "--settings-root", other],
                         env=dict(os.environ, XDG_DATA_DIRS=str(catalog.parent)))
        wait("focused Settings", lambda: panel_state(count, count + 1)
             and screenshot(1)(396, 628, (45, 58, 72)))
        sp.run(["wtype", "-M", "ctrl", "-k", "Tab", "-m", "ctrl", "-k", "Tab"],
               check=True, timeout=5)
        wait("Web links", lambda: screenshot(1)(1005, 565, (45, 58, 72)))
        target = {"google-chrome": ["-k", "End"], "firefox": ["-k", "Home", "-k", "Down"],
                  "automatic": ["-k", "Home"]}[browser]
        sp.run(["wtype", *target], check=True, timeout=5)
        wait("pending browser", lambda: screenshot(1)(940, 102, (136, 202, 255)))
        sp.run(["wtype", "-k", "Return"], check=True, timeout=5)
        expected = associations(browser)
        wait("saved " + browser, lambda: shared.read_text() == expected)
        assert not (other / "mimeapps.list").exists()
        sp.run(["wtype", "-M", "alt", "-k", "F4", "-m", "alt"], check=True, timeout=5)
        assert prefs.wait(timeout=8) == 0

    portal = None
    openers = OPENERS
    if scenario != "browser-defaults":
        portal = runpy.run_path("/check/portal-links.py")
        portal["prepare"](scenario, config)
        if scenario == "browser-portal":
            openers = ("OpenURI", *OPENERS)
    processes = []

    def launch(opener, url):
        if opener == "OpenURI":
            portal["request"](url, "Response 0")
            return
        if opener == "GIO":
            Gio.AppInfo.launch_default_for_uri(url, None)
            return
        # xdg-open can stay alive until the browser closes. The private
        # supervisor owns these clients and checks cleanup on session exit.
        processes.append(sp.Popen([opener, url], stdout=sp.DEVNULL, stderr=sp.DEVNULL))

    def recipient(label):
        trace = protocol.read_text(errors="replace")
        hit = re.search(r'(river_window_v1#\d+)\.title\("' + label, trace)
        if hit:
            names = re.findall(hit[1] + r'\.app_id\("([^"]+)"', trace)
            if names:
                return hit[1], names[-1].lower()

    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page) as server, socket.socket() as closed:
        server.rejected = threading.Event()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        rejected = f"http://127.0.0.1:{server.server_port}/Rejected"
        # Reserve a non-listening port. Verify HTTPS dispatch in the address
        # bar without network access, certificate exceptions or a TLS server.
        closed.bind(("127.0.0.1", 0))
        # Keep both processes running while reverting to the first window.
        stages = (("firefox", 0, 1), ("google-chrome", 1, 2), ("firefox", 0, 2))
        for step, (browser, active, count) in enumerate(stages):
            desktop = browser + ".desktop"
            if step:
                choose(browser, step)
            for kind in LINKS:
                wait(f"{kind} handled by {desktop}", lambda: handlers(kind) == (desktop, desktop))
            assert handlers("text/html") == ("firefox.desktop",) * 2

            if scenario == "browser-no-provider":
                portal["request"](rejected, "UnknownMethod")
                portal["request"](f"https://127.0.0.1:{closed.getsockname()[1]}/Rejected", "UnknownMethod")
                print("No AppChooser, HTTP and HTTPS returned UnknownMethod", flush=True)

            for index, opener in enumerate(openers):
                label = f"WebLink{step}{index}"
                case = f"{label} via {opener} to {browser}"
                launch(opener, f"http://127.0.0.1:{server.server_port}/{label}")
                window, app = wait(case, lambda: recipient(label), 22)
                assert app == browser, (case, app)
                # A link to an existing window need not raise it. Select it
                # explicitly for the address check only after proving delivery.
                if step == 2 and panel_state(1, 2):
                    sp.run(["wtype", "-M", "alt", "-k", "Tab", "-m", "alt"], check=True, timeout=5)
                wait("active " + browser, lambda: panel_state(active, count))

                offset = protocol.stat().st_size
                url = f"https://127.0.0.1:{closed.getsockname()[1]}/Secure{step}{index}"
                launch(opener, url)
                changed = re.compile((window + r'\.title\("(?!' + label + r')').encode())
                wait("navigation in " + window, lambda: changed.search(protocol.read_bytes(), offset))
                wait("HTTPS address for " + case, lambda: panel_state(active, count) and address_is(url))
                print("HTTP and HTTPS", case, flush=True)
            if scenario == "browser-portal" and step == 1:
                portal["cancel"](rejected, wait, panel_state)
                assert shared.read_text() == associations(browser)
        server.shutdown()
        assert not server.rejected.is_set(), "A cancelled or unavailable link reached the server"
    assert shared.read_bytes() == initial.encode() and not scoped.exists()
    choose("automatic", 2)
    wait("original defaults", lambda: [handlers(kind) for kind in LINKS] == inherited)
    shared.unlink()
    for process in processes:
        assert process.poll() in (None, 0), (process.args, process.returncode)
