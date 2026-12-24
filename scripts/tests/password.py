# SPDX-License-Identifier: GPL-3.0-or-later
"""Only run inside check-apps' private display, device and login namespaces."""
import json
import os
from pathlib import Path
import pwd
import re
import socket
import subprocess as sp
import sys
import threading
import time

BUS = Path("/run/evergreen-bus")
HELPER = Path("/run/polkit/agent-helper.socket")
NAME, OBJECT = "org.freedesktop.PolicyKit1", "/org/freedesktop/PolicyKit1/Authority"
AGENT = NAME + ".AuthenticationAgent"
RIGHT, WRONG = "correct horse", "wrong horse"
BAR, CARD, ERROR = 26, 35, (255, 164, 148)


def polkit():
    """Stand in for polkit and its root helper. Lines on stdin give orders."""
    import gi
    gi.require_version("Gio", "2.0")
    from gi.repository import Gio, GLib

    XML = f"""<node><interface name="{NAME}.Authority">
      <method name="RegisterAuthenticationAgent"><arg type="(sa{{sv}})" direction="in"/>
        <arg type="s" direction="in"/><arg type="s" direction="in"/></method>
    </interface></node>"""
    bus = Gio.DBusConnection.new_for_address_sync(
        f"unix:path={BUS}", Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
        | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    agent, locked = [], threading.Event()

    def say(*words):
        print(*words, flush=True)

    def called(_bus, sender, _path, _interface, method, args, invocation):
        subject, locale, path = args.unpack()
        assert method == "RegisterAuthenticationAgent"
        agent[:] = [sender, path]
        invocation.return_value(None)
        say("registered", subject[0], subject[1]["session-id"], locale)

    def own(flags=0):
        return bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus",
                             "org.freedesktop.DBus", "RequestName",
                             GLib.Variant("(su)", (NAME, flags)), None, 0, -1, None)

    def ask(order):
        users = [("unix-group", {"gid": GLib.Variant("u", 998)})]
        users += [("unix-user", {"uid": GLib.Variant("u", uid)}) for uid in order["users"]]
        cookie = order["cookie"]
        details = {name: str(os.getpid()) for name in ("polkit.caller-pid", "polkit.subject-pid")}

        def answered(_bus, result):
            try:
                bus.call_finish(result)
                say("reply", cookie, "ok")
            except GLib.Error as error:
                say("reply", cookie, Gio.DBusError.get_remote_error(error))
        bus.call(agent[0], agent[1], AGENT, "BeginAuthentication",
                 GLib.Variant("(sssa{ss}sa(sa{sv}))", (
                     "org.example.install", order["message"], "", details, cookie, users)),
                 None, 0, 2 ** 31 - 1, None, answered)

    def cancel(order):
        bus.call(agent[0], agent[1], AGENT, "CancelAuthentication",
                 GLib.Variant("(s)", (order["cookie"],)), None, 0, -1, None, None)

    def restart(_order):
        bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                      "ReleaseName", GLib.Variant("(s)", (NAME,)), None, 0, -1, None)
        own()
        say("restarted")

    def lock(order):
        (locked.set if order["on"] else locked.clear)()
        say("locked", order["on"])

    def read():
        for line in sys.stdin:
            order = json.loads(line)
            run = {"ask": ask, "cancel": cancel, "restart": restart, "lock": lock}[order["do"]]
            GLib.idle_add(lambda run=run, order=order: run(order) and False)

    def converse(client):
        with client, client.makefile("rw") as talk:
            user, cookie = talk.readline().strip(), talk.readline().strip()
            say("helper", user, cookie)
            if locked.is_set():
                talk.write("PAM_ERROR_MSG The account is locked.\\n(9 minutes left)\nFAILURE\n")
                talk.flush()
                return
            talk.write("PAM_PROMPT_ECHO_OFF Password: \n")
            talk.flush()
            answer = talk.readline()
            if not answer:
                say("gone", cookie)
                return
            say("answer", cookie, answer.strip())
            talk.write("SUCCESS\n" if answer == RIGHT + "\n" else "FAILURE\n")
            talk.flush()

    HELPER.parent.mkdir()
    server = socket.socket(socket.AF_UNIX)
    server.bind(str(HELPER))
    server.listen()

    def accept():
        while True:
            threading.Thread(target=converse, args=(server.accept()[0],), daemon=True).start()

    bus.register_object(OBJECT, Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0], called, None, None)
    own()
    for work in (read, accept):
        threading.Thread(target=work, daemon=True).start()
    say("ready")
    GLib.MainLoop().run()


def exercise(mouse, pointer, wait, run, enters, gpu):
    if not __debug__ or Path(__file__) != Path("/check/password.py") or BUS.exists():
        raise SystemExit("Run scripts/check-apps password")
    log, keys, words = Path("window.log"), Path("keys.log"), Path("polkit.log")
    own = os.getuid()
    name = pwd.getpwuid(own).pw_name
    cookies = iter(range(1, 100))

    def key(*names):
        run("wtype", *(arg for name in names for arg in ("-k", name)))

    def said():
        return words.read_text().splitlines()

    def count(line):
        return sum(entry == line for entry in said())

    def order(do, **details):
        print(json.dumps({"do": do, **details}), file=service.stdin, flush=True)

    def picture():
        shot = sp.check_output(["grim", "-t", "ppm", "-"], timeout=5)
        head = b"P6\n1280 720\n255\n"
        assert shot.startswith(head) and len(shot) == len(head) + 1280 * 720 * 3

        def at(x, y):
            start = len(head) + 3 * (y * 1280 + x)
            return tuple(shot[start:start + 3])
        return at

    def near(color, tone):
        target = (tone,) * 3 if isinstance(tone, int) else tone
        return all(abs(a - b) <= 2 for a, b in zip(color, target))

    def covered(at):
        # The taskbar is dimmed like everything else, and the card is in the
        # middle. Without a GPU everything around it is black.
        return max(at(700, 698)) <= BAR // 2 + 2 and near(at(450, 360), CARD)

    def bottom(at):
        # The card is exactly as high as its contents.
        return next(y for y in range(700, 300, -1) if near(at(450, y), CARD))

    def shown():
        return covered(picture())

    def fill(text):
        """The prompt ignores typing that starts too early, but never a part of it."""
        for _ in range(5):
            time.sleep(0.5)
            run("wtype", text)
            for _ in range(20):
                at = picture()
                # The border of Continue turns blue. Its fill depends on the pointer.
                if covered(at) and any(at(x, bottom(at) - 36)[2] > 180 for x in range(721, 728)):
                    return
                time.sleep(0.05)
        raise AssertionError("the prompt takes no text")

    def closed():
        return near(picture()(700, 698), BAR)

    def ask(message="Authentication is required to install software", users=(0, own), **more):
        cookie = f"cookie-{next(cookies)}"
        order("ask", message=message, users=list(users), cookie=cookie, **more)
        return cookie

    def settled(cookie, attempt=1, user=name):
        wait("helper has a question", lambda: count(f"helper {user} {cookie}") == attempt)
        wait("password prompt", shown)

    def replied(cookie, answer):
        wait(f"reply {answer}", lambda: count(f"reply {cookie} {answer}") == 1)

    def enter(cookie, answer):
        # Enter on a button counts after the same moment as typing.
        for _ in range(5):
            time.sleep(0.5)
            key("Return")
            if any(line == f"reply {cookie} {answer}" for line in said()):
                break
        replied(cookie, answer)

    def received():
        # Letting go of the last key can already count for the next window.
        names = re.findall(rb"sym:\s*(\S+)", keys.read_bytes())
        return sum(name not in (b"Return", b"Escape", b"Tab") for name in names)

    def back(before, typed):
        wait("desktop is back", closed)
        wait("keyboard focus returned", lambda: enters(log) > before)
        assert received() == typed, "the password reached another window"
        offset = keys.stat().st_size
        key("z")
        wait("Z reached original window",
             lambda: re.search(rb"sym:\s*z\b", keys.read_bytes()[offset:]))

    cancelled = NAME + ".Error.Cancelled"

    def typing():
        before, typed = enters(log), received()
        cookie = ask()
        settled(cookie)
        fill(WRONG)
        key("Return")
        wait("first answer", lambda: count(f"answer {cookie} {WRONG}") == 1)
        settled(cookie, 2)
        wait("error line", lambda: (at := picture()) and any(
            near(at(x, y), ERROR) for x in range(462, 474) for y in range(300, 460)))
        fill(RIGHT)
        # The pointer can finish it too.
        edge = bottom(picture())
        pointer(mouse, 772, edge - 36, 1)
        replied(cookie, "ok")
        back(before, typed)

    def early():
        # This was meant for the window below. It may count as a whole on a
        # slow computer, but half of it must never be sent.
        before, typed = enters(log), received()
        cookie = ask()
        settled(cookie)
        run("wtype", "-d", "60", "meant for a chat")
        key("Return")
        time.sleep(0.5)
        answers = [line for line in said() if line.startswith(f"answer {cookie}")]
        assert all(line.endswith(" meant for a chat") for line in answers), answers
        fill(RIGHT)
        key("Return")
        replied(cookie, "ok")
        back(before, typed)

    def refusing():
        before, typed = enters(log), received()
        cookie = ask()
        settled(cookie)
        fill("half a")
        key("Escape")
        replied(cookie, cancelled)
        back(before, typed)
        # Tab reaches Cancel, and Enter presses it.
        before, typed = enters(log), received()
        cookie = ask(users=(0,))
        settled(cookie, user="root")
        key("Tab")
        enter(cookie, cancelled)
        back(before, typed)
        assert not any(line.startswith(f"answer {cookie}") for line in said())

    def waiting():
        before, typed = enters(log), received()
        first, second, third = ask(), ask(), ask()
        settled(first)
        assert not any(line.endswith((second, third)) for line in said()), "two prompts at once"
        # polkit no longer wants to know the second one.
        order("cancel", cookie=second)
        replied(second, cancelled)
        fill(RIGHT)
        key("Return")
        replied(first, "ok")
        settled(third)
        order("cancel", cookie=third)
        replied(third, cancelled)
        back(before, typed)
        assert count(f"helper {name} {second}") == 0

    def locked_out():
        before, typed = enters(log), received()
        order("lock", on=True)
        cookie = ask()
        settled(cookie)
        # There is nothing to try again by itself.
        time.sleep(0.5)
        assert count(f"helper {name} {cookie}") == 1
        enter(cookie, cancelled)
        order("lock", on=False)
        back(before, typed)

    def strangers():
        target = sp.check_output(
            ["gdbus", "call", "--address", f"unix:path={BUS}", "--dest", "org.freedesktop.DBus",
             "--object-path", "/org/freedesktop/DBus", "--method",
             "org.freedesktop.DBus.ListNames"], text=True)
        refused = 0
        for unique in re.findall(r"':1\.\d+'", target):
            result = sp.run(
                ["gdbus", "call", "--address", f"unix:path={BUS}", "--dest", unique.strip("'"),
                 "--object-path", "/org/evergreen/AuthenticationAgent", "--timeout", "3",
                 "--method", AGENT + ".BeginAuthentication", "a", "Give me your password", "",
                 "{}", "stolen", f"[('unix-user', {{'uid': <uint32 {own}>}})]"],
                text=True, stdout=sp.PIPE, stderr=sp.STDOUT)
            refused += "NotAuthorized" in result.stdout
        assert refused == 1 and closed(), "a stranger may ask"

    def restarted():
        cookie = ask()
        settled(cookie)
        before = sum(line.startswith("registered") for line in said())
        order("restart")
        wait("prompt of the old polkit left", closed)
        wait("registered again",
             lambda: sum(line.startswith("registered") for line in said()) > before)
        cookie = ask()
        settled(cookie)
        key("Escape")
        replied(cookie, cancelled)

    def orphan():
        cookie = ask()
        settled(cookie)
        agent.kill()
        agent.wait(timeout=4)
        wait("prompt left with its agent", closed)

    bus = sp.Popen(["dbus-daemon", "--session", "--nofork", f"--address=unix:path={BUS}"])
    try:
        wait("private system bus", BUS.exists)
        with words.open("wb") as output:
            service = sp.Popen(["python3", "-I", __file__], stdin=sp.PIPE, stdout=output, text=True)
        wait("polkit", lambda: "ready" in said())
        with log.open("wb") as trace, keys.open("wb") as output:
            client = sp.Popen(["stdbuf", "-oL", "wev"], stdout=output, stderr=trace,
                              env=dict(os.environ, WAYLAND_DEBUG="client"))
        agent = sp.Popen(["/check/evergreen-agent"], stdin=sp.DEVNULL, env=dict(
            os.environ, DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={BUS}", XDG_SESSION_ID="7",
            ICED_BACKEND="wgpu,tiny-skia" if gpu else "tiny-skia", WGPU_BACKEND="vulkan"))
        try:
            wait("focused test window", lambda: enters(log))
            wait("registered", lambda: count("registered unix-session 7 C.UTF-8") == 1)
            typing()
            early()
            refusing()
            waiting()
            locked_out()
            strangers()
            restarted()
            orphan()
        finally:
            print("\n".join(said()[-12:]), flush=True)
            for process in (client, agent, service):
                process.kill()
                process.wait(timeout=4)
    finally:
        bus.kill()
        bus.wait(timeout=4)


if __name__ == "__main__":
    polkit()
