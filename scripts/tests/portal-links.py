# SPDX-License-Identifier: GPL-3.0-or-later
"""Offline Flatpak fixture for the private browser tests."""
import os
from pathlib import Path
import shutil
import subprocess as sp

APP = "org.example.EvergreenLinks"
RUNTIME = "org.example.EvergreenPlatform"


def prepare(case, config):
    root = Path.cwd()
    # Never add an unsigned test remote to someone's Flatpak installation.
    assert root == Path.home() and root.parent.parent == Path("/tmp")
    assert root.parent.name.startswith("evergreen-session-") and root.name == "home"
    assert Path(os.environ["XDG_DATA_HOME"]) == root / ".local/share"
    assert not (root / ".local/share/flatpak").exists()
    assert Path(__file__) == Path("/check/portal-links.py")
    portals = config / "xdg-desktop-portal"
    portals.mkdir()
    choice = "none" if case == "browser-no-provider" else "gtk"
    (portals / "portals.conf").write_text(
        f"[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.AppChooser={choice}\n")
    # The private launcher's bus predates the test client's trial desktop names.
    sp.run(["dbus-update-activation-environment", "XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"],
           check=True, timeout=5)
    # Use the Arch x86-64 loader and the example's runtime libraries offline.
    lib = root / "platform/usr/lib"
    lib.mkdir(parents=True)
    (root / "platform/files").mkdir()
    (lib.parent / "lib64").symlink_to("lib")
    for name in ("ld-linux-x86-64.so.2", "libc.so.6", "libm.so.6", "libgcc_s.so.1"):
        shutil.copy(Path("/usr/lib") / name, lib)
    runtime = f"runtime={RUNTIME}/x86_64/1\nsdk={RUNTIME}/x86_64/1\n"
    (root / "platform/metadata").write_text(f"[Runtime]\nname={RUNTIME}\n" + runtime)
    (root / "client/files/bin").mkdir(parents=True)
    (root / "client/export").mkdir()
    shutil.copy("/check/portal-link", root / "client/files/bin")
    (root / "client/metadata").write_text(f"[Application]\nname={APP}\ncommand=portal-link\n" + runtime)

    def flatpak(*args):
        sp.run(["flatpak", *args], check=True, timeout=10, stdout=sp.DEVNULL)

    repo = root / "repo"
    flatpak("build-export", "--runtime", repo, "platform", "1")
    flatpak("build-export", repo, "client", "1")
    # The repository and its only two refs are built inside the offline namespace.
    flatpak("remote-add", "--user", "--no-gpg-verify", "fixture", repo.as_uri())
    flatpak("install", "--user", "--noninteractive", "--no-related", "fixture", RUNTIME, APP)


def client(url, *options):
    return ["flatpak", "run", "--user", "--no-documents-portal", "--no-a11y-bus", APP, url, *options]


def request(url, expected):
    reply = sp.check_output(client(url), text=True, timeout=12).strip()
    assert reply == expected, (url, reply, expected)


def cancel(url, wait, panel_state):
    trace = Path("chooser.log")
    # Check the identity forwarded by the portal, without collecting message bodies.
    rule = ("type=method_call,interface=org.freedesktop.impl.portal.AppChooser,"
            f"member=ChooseApplication,arg1='{APP}'")
    with trace.open("w") as output:
        monitor = sp.Popen(["stdbuf", "-oL", "dbus-monitor", "--session", "--profile", rule],
                           stdout=output)
    process = None
    try:
        wait("chooser monitor", lambda: "NameLost" in trace.read_text())
        process = sp.Popen(client(url, "--ask"), text=True, stdout=sp.PIPE)
        wait("Flatpak chooser", lambda: "ChooseApplication" in trace.read_text())
        wait("focused chooser", lambda: panel_state(2, 3))
        sp.run(["/check/escape"], timeout=5, check=True)
        reply, _ = process.communicate(timeout=8)
        assert process.returncode == 0 and reply.strip() == "Response 1", reply
        wait("focus after Escape", lambda: panel_state(1, 2))
        print(f"Cancelled chooser for {APP}, focus returned to Chrome", flush=True)
    finally:
        if process is not None and process.poll() is None:
            process.kill()
            process.wait(timeout=5)
        monitor.terminate()
        monitor.wait(timeout=5)
