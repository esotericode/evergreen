# SPDX-License-Identifier: GPL-3.0-or-later
"""Build a diskless graphical guest from installed Arch packages."""
import os
from pathlib import Path
import re
import shutil
import subprocess as sp

XORG = """
Section "ServerFlags"
    Option "AutoAddDevices" "false"
    Option "AutoAddGPU" "false"
    Option "AllowMouseOpenFail" "true"
EndSection
Section "Device"
    Identifier "Virtual"
    Driver "modesetting"
    Option "AccelMethod" "none"
EndSection
Section "Screen"
    Identifier "Guest"
    Device "Virtual"
    SubSection "Display"
        Modes "800x600"
    EndSubSection
EndSection
Section "InputDevice"
    Identifier "Keyboard"
    Driver "evdev"
    Option "Device" "KEYBOARD"
    Option "XkbLayout" "us"
EndSection
"""

START = r"""
/busybox mkdir -p /proc /dev/pts /dev/shm /tmp /var/log /var/lib/xkb /run /bin
/busybox mount -t proc proc /proc
/busybox mount -t devpts devpts /dev/pts
/busybox --install -s /bin
export DISPLAY=:0 HOME=/root PATH=/bin:/usr/bin USER=root LANG=C
insmod /bochs.ko
for name in /sys/class/input/event*/device/name; do
    case "$(cat "$name")" in
        *keyboard*) dev=$(basename "$(dirname "$(dirname "$name")")")
                    sed -i "s@KEYBOARD@/dev/input/$dev@" /etc/X11/xorg.conf;;
    esac
done
/usr/lib/Xorg :0 -nolisten tcp -noreset vt1 >/xlog 2>&1 &
until xprop -root >/dev/null 2>&1; do kill -0 $!; sleep .05; done
icewm &
wm=$!
until xprop -root _NET_SUPPORTING_WM_CHECK | grep -q 'window id'; do
    kill -0 "$wm"
    sleep .05
done

active() {
    id=$(xprop -root _NET_ACTIVE_WINDOW | awk '{print $NF}')
    xprop -id "$id" WM_NAME 2>/dev/null | cut -d '"' -f 2
}
terminal() {
    xterm -geometry "$2" -T "$1" -e /busybox sh /read "$1" &
    until test "$(active)" = "$1"; do
        kill -0 "$wm" "$!"
        sleep .05
    done
}
terminal Alpha 50x10+10+10
terminal Beta 50x10+225+200
echo "Desktop ready"
# IceWM keeps the menu window around even after Escape. Check visibility.
while kill -0 "$wm"; do
    menu=closed
    for id in $(xwininfo -root -children | awk '/"IceMenu"/ {print $1}'); do
        if xwininfo -id "$id" | grep -q 'Map State: IsViewable'; then menu=open; fi
    done
    count=$(xwininfo -root -tree | grep -c '("xterm" "XTerm")')
    echo "state $(active) $menu $count"
    sleep .08
done
"""

READ = r"""
stty raw -echo
echo "Type here in $1"
while IFS= read -r -n 1 key; do
    printf '%s' "$key"
    echo "typed $1 $key" >/dev/ttyS0
done
"""


def populate(root):
    def write(name, value):
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(value)

    # Copy only packaged programs and their libraries. No host account files,
    # input devices, X configuration or desktop session enter the image.
    paths = ["/usr/lib/Xorg", "/usr/bin/xkbcomp", "/usr/bin/icewm", "/usr/bin/xterm",
             "/usr/bin/xprop", "/usr/bin/xwininfo", "/usr/lib/xorg/modules/input/evdev_drv.so",
             "/usr/lib/xorg/modules/drivers/modesetting_drv.so"]
    for path in paths:
        if not Path(path).is_file():
            raise SystemExit(f"Missing graphical guest prerequisite {path}")
    libraries = sp.check_output(["ldd", *paths], text=True, env={"PATH": "/usr/bin", "LC_ALL": "C"})
    if "not found" in libraries:
        raise SystemExit("Missing graphical guest shared library, check ldd output for Xorg and IceWM")
    for name in set(paths + re.findall(r"\s(/[^\s]+) \(0x", libraries)):
        dest = root / name[1:]
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(name, dest)
    for name in ("usr/share/X11/locale", "usr/share/fonts/misc"):
        shutil.copytree("/" + name, root / name)
    for font in ("DejaVuSans", "DejaVuSans-Bold", "DejaVuSansMono"):
        shutil.copy(f"/usr/share/fonts/TTF/{font}.ttf", root / "usr/share/fonts")
    (root / "lib64").symlink_to("usr/lib64")
    xkb = Path("/usr/share/X11/xkb")
    shutil.copytree(xkb, root / xkb.resolve().relative_to("/"))
    if xkb.is_symlink():
        (root / "usr/share/X11/xkb").symlink_to(xkb.resolve())
    module = Path("/usr/lib/modules") / os.uname().release / "kernel/drivers/gpu/drm/tiny/bochs.ko.zst"
    if not module.is_file():
        raise SystemExit(f"Graphical guest needs the running kernel's display module at {module}")
    with (root / "bochs.ko").open("wb") as out:
        sp.run(["zstd", "-dc", module], stdout=out, check=True)
    write("etc/X11/xorg.conf", XORG)
    write("etc/fonts/fonts.conf",
          '<fontconfig><dir>/usr/share/fonts</dir><cachedir>/tmp</cachedir></fontconfig>')
    write("etc/passwd", "root:x:0:0:root:/root:/bin/sh\n")
    write("etc/group", "root:x:0:\n")
    write("root/.icewm/preferences", "Win95Keys=1\n")
    write("root/.icewm/menu", 'prog "Guest terminal" - xterm\n')
    write("read", READ)


class Desktop:
    """Read guest focus, menu visibility and text independently of host focus."""

    def __init__(self, log, key, wait, filtered):
        self.log = log
        self.key = key
        self.wait = wait
        self.filtered = filtered
        self.target = "Beta"
        self.expected = []
        self.terminals = 2

    def state(self, menu=None):
        offset = self.log.stat().st_size

        def fresh():
            # A sample can already be in progress when the viewer regains focus.
            rows = re.findall(rb"state (Alpha|Beta) (open|closed) (\d+)\r?\n",
                              self.log.read_bytes()[offset:])
            if len(rows) >= 2:
                name, visible, count = rows[-1]
                if (name.decode() == self.target and int(count) == self.terminals
                        and (menu is None or menu == visible.decode())):
                    return visible.decode()

        return self.wait(f"guest {self.target} menu={menu} terminals={self.terminals}", fresh)

    def received(self):
        return re.findall(r"typed (\w+) (.)\n", self.log.read_text(errors="replace"))

    def type_key(self, letter):
        self.expected.append((self.target, letter))
        self.key(letter)
        self.wait(f"{letter} in guest {self.target}", lambda: len(self.received()) >= len(self.expected))
        assert self.received() == self.expected, self.received()

    def mappings(self):
        # F10 sends a deliberate Super even with physical Super_L filtered.
        self.key("f10")
        self.state("open")
        self.key("cancel")
        self.state("closed")
        self.key("f8")
        self.target = "Alpha" if self.target == "Beta" else "Beta"
        self.state("closed")
        self.type_key("c")

    def resumed(self, letter, action):
        if self.state() == "open":
            assert not self.filtered and action in ("workspace", "restore"), action
            print(f"DEGRADED Guest Start menu opened on host {action}, dismissing once", flush=True)
            self.key("cancel")
            self.state("closed")
        self.type_key(letter)

    def close_active(self):
        assert self.target == "Beta"
        self.key("f9")
        self.terminals = 1
        self.target = "Alpha"
        self.state("closed")
        self.type_key("b")
