# SPDX-License-Identifier: GPL-3.0-or-later
"""Only run inside check-apps' private display, bus and login namespaces."""
import http.server
import os
from pathlib import Path
import re
import select
import shutil
import signal
import subprocess as sp
import threading
import time

NAME = "org.freedesktop.Notifications"
RIGHT, BOTTOM = 1268, 670  # The corner of the stack on a 1280x720 output.
# Ubuntu, which hosts GitHub's containers, confines /usr/bin/notify-send by path
# and keeps it off this private bus. The same program runs freely from here.
SENDER = shutil.copy("/usr/bin/notify-send", "/tmp/evergreen-sender")


def send(*args):
    # An application may block until the reply, so the answer must be prompt.
    start = time.monotonic()
    reply = sp.check_output([SENDER, "-p", *args], text=True, timeout=5)
    assert time.monotonic() - start < 1.5, "the sender waited"
    return int(reply)


def call(method, *args):
    return sp.run(["gdbus", "call", "--session", "-d", NAME, "-o", "/org/freedesktop/Notifications",
                   "-m", f"{NAME}.{method}", "--", *args], text=True, capture_output=True, timeout=5)


def raw(summary, actions, hints, expire=-1, replaces=0):
    reply = call("Notify", "Mail", str(replaces), "/etc/passwd", summary, "Text", actions, hints, str(expire))
    assert reply.returncode == 0, reply.stderr
    return int(re.search(r"uint32 (\d+)", reply.stdout)[1])


class Cards:
    def __init__(self, mouse, pointer, wait, screenshot, events):
        self.mouse, self.pointer, self.wait = mouse, pointer, wait
        self.screenshot, self.events = screenshot, events
        self.sender = None

    def __call__(self):
        found = re.findall(r"notifications live=(\d+) shown=(\d+) height=(\d+)", self.events())
        return tuple(map(int, found[-1])) if found else (0, 0, 0)

    def shows(self, live, shown):
        def arrived():
            # Its own message is easily lost among the desktop's.
            assert not (self.sender and self.sender.poll()), "notify-send failed"
            return self()[:2] == (live, shown)
        self.wait(f"{shown} of {live} shown", arrived, 6)
        # The trace reports the decision. Check the picture as well.
        height = self()[2]

        def drawn(above):
            # A clickable card is lighter under a resting pointer.
            match = self.screenshot(1)
            return any(match(RIGHT - 6, 720 - BOTTOM + above, tone) for tone in (35, 45))
        self.wait("cards drawn", lambda: drawn(6) == bool(shown), 4)
        if shown:
            self.wait("the top card", lambda: drawn(height - 6), 4)
            assert not drawn(height + 4), "larger than its cards"
        return height

    def click(self, dx, dy):
        # Offsets from the lower right corner. A new card ignores clicks at first.
        time.sleep(.6)
        self.pointer(self.mouse, RIGHT - dx, BOTTOM - dy, 1)


def browser(case, folder, log, mouse, pointer, wait, screenshot, run, enters, events, open_browser, attribute):
    """A page sends real notifications through the browser's own service."""
    cards = Cards(mouse, pointer, wait, screenshot, events)

    class Page(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            self.send_response(200 if self.path == "/" else 404)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            if self.path == "/":
                self.wfile.write(b"""<title>Ready</title><style>html{background:#2878a0}</style>
                <script>
                let count = 0;
                onkeydown = event => {
                    if (event.key === 'r') document.title = 'Listening';
                    if (event.key !== 'n') return;
                    document.title = 'Sending';
                    const note = new Notification('Lunch?', {body: 'From the test page'});
                    note.onshow = () => document.title = 'Shown ' + ++count;
                    note.onclick = () => document.title = 'Opened';
                    note.onerror = () => document.title = 'Refused ' + Notification.permission;
                };
                </script>""")

    # Allow this page to send without the browser's own prompt.
    folder.mkdir()
    if case == "chrome":
        (folder / "Default").mkdir()
        (folder / "Default" / "Preferences").write_text(
            '{"profile":{"default_content_setting_values":{"notifications":1}}}')
    else:
        (folder / "prefs.js").write_text(
            'user_pref("permissions.default.desktop-notification", 1);\n')

    def title(expected):
        wait(f"title {expected}", lambda: expected in (attribute(log, "title") or ""), 8)

    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        app = open_browser(case, folder, log, f"http://127.0.0.1:{server.server_port}/")
        try:
            wait("browser focused", lambda: enters(log), 22)
            wait("test page", lambda: "Ready" in (attribute(log, "title") or ""), 22)

            # A starting browser can drop keys. Only this harmless one repeats,
            # so a message that gets lost after it still fails the test.
            tries = 0

            def listening():
                nonlocal tries
                tries += 1
                run("wtype", "-k", "r")
                time.sleep(.2)
                return "Listening" in (attribute(log, "title") or "")
            wait("page receives keys", listening)
            print(f"Page received key press {tries}", flush=True)
            focused = enters(log)
            run("wtype", "-k", "n")
            cards.shows(1, 1)
            title("Shown 1")
            cards.click(200, cards()[2] - 40)
            title("Opened")
            cards.shows(0, 0)

            # Nothing covers a full screen page except something urgent.
            run("wtype", "-k", "F11")
            wait("page over the bar", lambda: screenshot(1)(640, 18, (40, 120, 160)))
            run("wtype", "-k", "n")
            wait("held back", lambda: cards()[:2] == (1, 0))
            time.sleep(1)
            assert screenshot(1)(RIGHT - 6, 60, (40, 120, 160)), "covered a full screen page"
            urgent = send("-u", "critical", "Battery", "Plug in the charger")
            wait("urgent over full screen", lambda: cards()[:2] == (2, 1))
            wait("urgent drawn", lambda: screenshot(1)(RIGHT - 6, 720 - BOTTOM + 6, 35))
            assert call("CloseNotification", str(urgent)).returncode == 0
            run("wtype", "-k", "F11")
            wait("bar back", lambda: not screenshot(1)(640, 18, (40, 120, 160)))
            cards.shows(1, 1)
            assert enters(log) == focused, "a notification took the keyboard"
        finally:
            server.shutdown()
            app.terminate()
            app.wait(timeout=8)


def exercise(mouse, pointer, wait, screenshot, run, enters, events, crash):
    if not __debug__ or Path(__file__) != Path("/check/notifications.py"):
        raise SystemExit("Run scripts/check-apps notifications")
    log, keys = Path("window.log"), Path("keys.log")

    cards = Cards(mouse, pointer, wait, screenshot, events)
    shows, click = cards.shows, cards.click

    def typed(name="z"):
        offset = keys.stat().st_size
        run("wtype", "-k", name)
        wait("typing reached the window",
             lambda: re.search(rb"sym:\s*" + name.encode() + rb"\b", keys.read_bytes()[offset:]))

    def finished(sender, expected=""):
        assert select.select([sender.stdout], [], [], 6)[0], "the sender never heard back"
        out, _ = sender.communicate(timeout=6)
        assert out.strip() == expected, out

    def waiting(*args):
        cards.sender = sp.Popen([SENDER, "--wait", *args], stdout=sp.PIPE, text=True)
        return cards.sender

    with log.open("wb") as trace, keys.open("wb") as output:
        client = sp.Popen(["stdbuf", "-oL", "wev"], stdout=output, stderr=trace,
                          env=dict(os.environ, WAYLAND_DEBUG="client"))
    try:
        wait("focused test window", lambda: enters(log))
        pointer(mouse, 640, 20, 1)
        wait("service", lambda: call("GetCapabilities").returncode == 0)
        assert "body-markup" not in call("GetCapabilities").stdout
        focused = enters(log)

        # It appears, leaves the keyboard alone and goes away by itself.
        sender = waiting("-t", "1", "Saved", "Draft.txt")
        assert shows(1, 1) == 88
        typed()
        finished(sender)
        shows(0, 0)

        # The close button, a named choice and the card itself.
        sender = waiting("-u", "critical", "Battery", "Plug in the charger")
        shows(1, 1)
        pointer(mouse, RIGHT - 24, BOTTOM - 64, 1)
        time.sleep(.2)
        assert cards()[:2] == (1, 1), "a click landed on a card that had just appeared"
        click(24, 64)
        finished(sender)
        for choice, spot in (("later", (90, 28)), ("reply", (270, 28)), ("default", (200, 100))):
            sender = waiting("-A", "default=Open", "-A", "reply=Reply", "-A", "later=Later", "Mail", "Lunch?")
            assert shows(1, 1) == 130
            click(*spot)
            finished(sender, choice)
            shows(0, 0)

        # Without an action the card is not a button. A replacement stays put.
        plain = send("-u", "critical", "Plain", "Nothing to open")
        shows(1, 1)
        click(200, 30)
        time.sleep(.3)
        assert cards()[:2] == (1, 1)
        assert send("-u", "critical", "-r", str(plain), "Longer", "word " * 90) == plain
        assert shows(1, 1) == 128
        assert call("CloseNotification", str(plain)).returncode == 0
        shows(0, 0)
        assert call("CloseNotification", str(plain)).returncode != 0

        # Nothing can answer once the sender has left.
        raw("Gone", "['default','','go','Go']", "{'urgency': <byte 2>}")
        wait("choices withdrawn", lambda: cards() == (1, 1, 88))
        shows(1, 1)
        click(24, 64)
        shows(0, 0)

        # Broken pictures, odd types and markup are all harmless.
        for hints in ("{'image-data': <(4096, 4096, 4, true, 8, 4, [byte 1, 2])>}",
                      "{'image-data': <'text'>, 'urgency': <'high'>, 'desktop-entry': <5>}",
                      "{'image-path': <'file:///etc/passwd'>}",
                      "{'image-data': <(1, 1, 4, true, 8, 4, [byte 250, 10, 20, 255])>}"):
            last = raw("<b>1 < 2</b> &amp;", "[]", hints, 30000)
            assert shows(1, 1) == 88
            assert call("CloseNotification", str(last)).returncode == 0
        shows(0, 0)

        # A pointer moving over a card holds it past its time.
        send("-t", "4000", "Read me slowly")
        shows(1, 1)
        for step in range(5):
            time.sleep(1)
            pointer(mouse, 1100 + step, 640, 1, button="move")
        assert cards()[:2] == (1, 1), "it left while being read"
        pointer(mouse, 640, 100, 1, button="move")
        wait("gone after the pointer left", lambda: cards()[0] == 0, 4)

        # A crowd takes turns, even above a pointer that rests in the corner.
        pointer(mouse, 1244, 606, 1, button="move")
        for i in range(5):
            send(f"Message {i}")
        shows(5, 3)
        wait("others got a turn", lambda: cards()[0] <= 2, 8)
        wait("all gone", lambda: cards()[0] == 0, 12)
        assert enters(log) == focused, "a notification took the keyboard"

        # A menu near the same corner goes first. Time stops meanwhile.
        send("-t", "4000", "Behind the menu")
        shows(1, 1)
        pointer(mouse, 320, 698, 1, button="right")
        wait("hidden by the menu", lambda: cards()[:2] == (1, 0))
        time.sleep(4.2)
        assert cards()[:2] == (1, 0)
        run("wtype", "-k", "Escape")
        shows(1, 1)
        wait("gone", lambda: cards()[0] == 0, 6)

        # Nothing is lost or shown while locked.
        ready, done = os.pipe()
        lock = sp.Popen(["swaylock", "-c", "000000", "-R", str(done)], pass_fds=[done])
        os.close(done)
        assert os.read(ready, 1) == b"\n"
        wait("tasks hidden", lambda: re.findall(r"panel update count=(\d+)", events())[-1] == "0")
        send("-t", "4000", "Private")
        time.sleep(4.5)
        assert cards()[:2] == (1, 0) and screenshot(1)(RIGHT - 6, 56, 0)
        lock.send_signal(signal.SIGUSR1)
        assert lock.wait(timeout=5) == 0
        shows(1, 1)

        # A new panel takes over the name and never reuses an old ID.
        old = send("-u", "critical", "Before")
        crash("Panel")
        wait("panel replacement", lambda: "panel=44 restart=1" in events())
        wait("service again", lambda: call("GetServerInformation").returncode == 0, 10)
        assert send("-u", "critical", "After") > old
        assert call("CloseNotification", str(old)).returncode != 0
        shows(1, 1)
        typed()
    finally:
        client.terminate()
        client.wait(timeout=4)
