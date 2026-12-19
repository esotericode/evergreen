# H01 · First sessions on the built-in display

**2026-12-19 · M2 · [Procedure](2026-12-19-session-review.md) · [Checks](../DEVELOPMENT.md)**

Three runs used the same dedicated Latitude 5520 with CachyOS, Linux 7.3.9, Intel Iris Xe (i915), Mesa 26.3.1, libinput 1.33.1, River 0.5.2, wlroots 0.20.3 and Rust 1.100.1. The first ran main at `549fd1c`. The second included the launcher and logging fixes. The third also included the focus fix.

## Setup and recovery

A separate unprivileged account owned an active local text login on seat0. A temporary systemd service with a login PAM session and the real terminal attached ran the [wrapper](../../scripts/test-console). A second text console was accessible and the operator could independently return to the original login. Test only on a designated machine. Leave the launcher’s [local console checks](../../crates/evergreen-session/src/console.rs) enabled. Both the wrapper and the launcher rejected detached invocations.

River acquired the GPU through logind and used DRM, GLES2 and libinput. The built-in keyboard and touchpad were open. The sole output was eDP-1 at 1920 × 1080, 59.999 Hz, scale 1. The panel reserved 44 pixels, leaving 1920 × 1036. Each run ended with two presses of Ctrl+Super+Escape, exit status zero, removal of the temporary home and a return to the text console. The original graphical login resumed. No display manager changes were needed.

The first session had local input. The repeatable checks below used a virtual keyboard and pointer connected only to the disposable Wayland socket. Captures came from the physical output. They cannot establish scanout latency or how the touchpad feels.

## Firefox failed before displaying a window

The installed Firefox 162.0.1 exited with status 11 on the first run. Four crash records had the same GTK stack. A foreground launch under a text login reproduced the failure on a headless GPU output too. GTK 3.24.52 aborted when its SVG icon loader failed. Bubblewrap 0.13.1 rejected the login’s ambient `CAP_WAKE_ALARM`. The ordinary private checks from SSH passed because that login lacked the capability.

To compare on an affected dedicated login, inspect `grep '^CapAmb:' /proc/self/status` first. Use the same [locked build](../DEVELOPMENT.md) and run these private commands without a graphical login. Never grant capabilities to reproduce this.

```sh
session="${CARGO_TARGET_DIR:-target}/debug/evergreen-session"
"$session" --private -- sh -ec '
    grep -E "^Cap(Amb|Eff):" /proc/self/status
    bwrap --unshare-all --ro-bind /usr /usr --symlink /usr/lib /lib \
        --symlink /usr/lib /lib64 /usr/bin/true'
"$session" --private -- firefox
```

Before the change the test client reported the login bit in both fields and Bubblewrap exited 1. Clearing only the ambient set before launching the probe made Bubblewrap succeed. The [launcher](../../crates/evergreen-session/src/main.rs) now [clears ambient capabilities](https://man7.org/linux/man-pages/man2/PR_CAP_AMBIENT_CLEAR_ALL.2const.html) before starting children. In the same login the client reported zero in both fields and exited successfully. The [live tests](../../crates/evergreen-session/tests/private.rs) check the ambient set in direct and D-Bus activated processes. No loader or browser sandbox settings changed.

On the built-in screen Firefox opened from quick launch, loaded `about:robots`, survived panel replacement, minimized and restored. One manager replacement matched the same live window and restored focus. Firefox closed with Alt+F4 and reopened from a menu search. The last run also launched Google Chrome 159.0.8154.112 from the menu and loaded `chrome://dino`. Both used disposable profiles. [A1 and A2](../COMPATIBILITY.md) remain partial.

## Cancelling exit left the editor without focus

1. Open Alacritty. Launch KWrite and verify typing stays in the terminal. Use Super+T, End and Enter to select the editor.
2. Type synthetic text into a new document. Click the active editor’s task to minimize it. Confirm exit while the terminal has focus.
3. The terminal closes and the editor reappears with a save prompt. Press Escape and type again without clicking.

Before the fix the prompt closed, the panel reported no focused task and typing had no effect until a click. Minimizing had removed the editor from focus history. Only its prompt had been focused since the terminal exited. The [manager](../../crates/evergreen-wm/src/policy.rs) now uses the closing focused window’s still-visible parent when no focus history or pending selection survives. The GTK regression failed before the fix and passed afterward. The final physical run showed the original text and the newly typed suffix together. Discarding the synthetic document and confirming exit then worked.

## Resize and remaining observations

- During a 32-step corner drag Alacritty widened from 808 to 1,153 pixels. The left 270 × 36 title region matched byte for byte across 13 captures including both endpoints. This samples one title at scale 1.
- Libinput reported discarded touch jumps on the first run. The same touchpad had the same diagnostic in KWin on this boot. The [libinput guidance](https://wayland.freedesktop.org/libinput/doc/latest/touchpad-jumping-cursors.html) describes filtering and rate limiting. Check pointing, secondary click, two-finger scrolling and dragging by hand before claiming touchpad support.
- The first run logged six busy DRM atomic commits on eDP-1. Neither later run logged one. The cause and visible effect are unknown. Repeat under similar activity and check for visible stalls. River also logged occasional frame deadlines and inactive text input updates. Keep [startup diagnostics](2026-12-19-firefox-startup.md) separate from process crashes.
- The wrapper now captures River’s version before printing it. Direct output to the log overwrote the kernel line on the first run. Both later logs kept both versions.
- Physical latency, suspend, locking, hotplug, multi-output and multi-seat behavior remain open.
