# SPDX-License-Identifier: GPL-3.0-or-later
"""A diskless Linux console for the private Remote Viewer check."""
from contextlib import contextmanager
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import tempfile


# Run only as init inside the test VM. Its console reports key positions
# over the virtual serial port. No host input devices are passed through.
INIT = """#!/busybox sh
set -eu
test "$$" = 1
/busybox mount -t devtmpfs devtmpfs /dev
/busybox mount -t sysfs sysfs /sys
test "$(/busybox cat /sys/class/dmi/id/product_name)" = EvergreenTest
echo "Evergreen VM shortcut test" >/dev/tty1
/busybox showkey -k </dev/tty1
/busybox poweroff -f
"""


def initramfs(image):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name in ("dev", "sys"):
            (root / name).mkdir()
        shutil.copy("/usr/bin/busybox", root / "busybox")
        (root / "init").write_text(INIT)
        (root / "init").chmod(0o755)
        with image.open("xb") as out:
            sp.run(["cpio", "-o", "-H", "newc", "--owner=0:0", "--quiet"], cwd=root,
                   input=b"dev\nsys\ninit\nbusybox\n", stdout=out, check=True)


def received():
    # Match the VNC observer's press/release and modifier representation.
    names = {15: "Tab", 30: "a", 44: "z", 46: "c", 48: "b", 56: "Alt_L",
             62: "F4", 109: "Next", 125: "Super_L"}
    modifiers = {29: 4, 42: 1, 56: 8, 125: 64}
    result = []
    state = 0
    trace = Path("guest.log").read_text(errors="replace")
    for code, action in re.findall(r"keycode\s+(\d+) (press|release)", trace):
        number = int(code)
        result.append((action.capitalize(), hex(state), names.get(number, code)))
        mask = modifiers.get(number, 0)
        state = state | mask if action == "press" else state & ~mask
    return result


@contextmanager
def boot(wait):
    kernel = Path("/usr/lib/modules") / os.uname().release / "vmlinuz"
    if not kernel.is_file():
        raise SystemExit("Missing running kernel image at " + str(kernel))
    image = Path("guest.cpio")
    initramfs(image)
    sock = Path("spice.sock").absolute()
    serial = Path("guest.log")
    args = ["qemu-system-x86_64", "-name", "EvergreenTest", "-accel", "kvm", "-cpu", "host",
            "-m", "512", "-nodefaults", "-no-user-config", "-display", "none", "-nic", "none",
            "-monitor", "none", "-no-reboot", "-device", "VGA", "-smbios", "type=1,product=EvergreenTest",
            "-kernel", kernel, "-initrd", image, "-append", "console=ttyS0 quiet panic=-1 rdinit=/init",
            "-serial", "file:guest.log", "-spice", f"unix=on,addr={sock},disable-ticketing=on,"
            "disable-copy-paste=on,disable-agent-file-xfer=on"]
    guest = sp.Popen(args, stdin=sp.DEVNULL)
    try:
        def ready():
            if guest.poll() is not None:
                raise AssertionError("VM exited before console startup. Check KVM and static BusyBox.")
            return sock.is_socket() and serial.exists() and b"Press any keys" in serial.read_bytes()

        wait("VM keyboard", ready, 15)
        yield "spice+unix://" + str(sock)
        assert guest.poll() is None, "guest exited before the disconnect check"
    finally:
        guest.terminate()
        guest.wait(timeout=5)
        sock.unlink(missing_ok=True)
