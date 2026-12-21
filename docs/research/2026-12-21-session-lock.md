# L01 · Lock confirmation, display coverage and crash behavior

**2026-12-21 · [M4 research](../../ROADMAP.md) · [Q9 and Q10](../QUALITY.md) · Desktop at `23b3b98`**

**Continue evaluating swaylock.** River kept the test displays covered through panel restart and locker loss. A new locker could take over the locked session. Losing Evergreen’s window manager ended the private session, even with the locker alive. That can cost unsaved work. Resolve recovery before relying on this for a persistent login.

This was a coverage and failure study. No password was entered, no authentication was attempted and no session was unlocked. No lock shortcut, timeout, suspend hook or login entry was installed.

## How to tell when a lock is ready

The [Wayland session lock protocol](https://wayland.app/protocols/ext-session-lock-v1) requires the compositor to cover every output before confirming a lock. It retains the lock if the client dies. A replacement client depends on compositor policy. Evergreen’s [River protocol](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) specifies a lock event even when the manager first connects during a lock. [L02](2026-12-21-locked-recovery.md) found that River 0.5.2 did not replay it in the tested handoff.

The [swaylock 1.8.6 manual](https://raw.githubusercontent.com/swaywm/swaylock/v1.8.6/swaylock.1.scd) describes `--ready-fd`. The [implementation](https://raw.githubusercontent.com/swaywm/swaylock/v1.8.6/main.c) writes one newline after processing the compositor’s confirmation. The private tests required both that byte and River’s lock event. Protocol tracing belongs only in synthetic tests.

For a future session supervisor, keep the dedicated locker in the foreground. Tie each readiness pipe to one launch. Treat timeout, EOF and conflicting signals as unconfirmed. Report failure and check compositor state before retrying. A failed second request can mean a lock already exists. Keep the desktop covered if the locker exits. Never infer unlock from an exit code. Keep authentication in the locker and secrets out of the shell and logs.

## Automated cases

Follow [Build and test](../DEVELOPMENT.md). Run as an ordinary user with the render node set for Intel or unset for software.

```sh
./scripts/check-apps lock
./scripts/check-apps lock-manager
```

Both use [offline isolation](../../scripts/check-apps), a disposable home, virtual outputs and synthetic input. They check child cleanup and temporary directory removal. The [lock fixture](../../scripts/tests/lock.py) checks every pixel of each sampled output against a known solid color. It accepts only the previous cover while waiting for a transition.

| Observation | Intel Iris Xe | Software |
|---|---:|---:|
| Confirmed lock, hotplug, panel restart, duplicate denial, locker death and replacement | 5/5 | 5/5 |
| Manager crash ended the locked session with no usable checkpoint | 5/5 | 5/5 |

1. Give a normal `wev` client keyboard focus and verify a synthetic F8 release. Confirm the desktop has visible content. After locking, verify keyboard leave and no further focus or key events in that client during the probes.
2. Pause the confirmed locker and enable a second output at 960 × 600, 125% and 75 Hz. The original screen kept the lock color. The added screen was black until the locker resumed, then showed the same color.
3. Restart the panel and wait for its new reservation. A second swaylock received `finished`, exited unsuccessfully and closed its pipe without confirmation. Both screens retained the original lock color.
4. Terminate only the active locker abruptly. Both outputs went black. Disable and restore the second output at 1280 × 720, 200% and 120 Hz while the locker is absent. Require black on both, then a second confirmed lock and a distinct replacement color on both. End the disposable session.

In three additional software checks a stand-in process closed the pipe without data, held it open beyond the five-second test deadline or sent the newline without taking a lock. The test rejected all three. The existing `manager`, `recover`, `river`, `bus` and `panel-limit` controls passed on both machines.

## Physical screens

One release-build run used a [dedicated console](../DEVELOPMENT.md) with a separate test account, independent SSH recovery and a time limit. Keep the ordinary desktop separate. Disable protocol tracing and use synthetic content. Run all clients as the unprivileged test user on the disposable session’s own socket.

- Start with a visible taskbar on the 1920 × 1080 built-in panel and a 3840 × 2160 HDMI monitor. Use the fixture’s `locker` and `covered` helpers with the actual connector names and native pixel sizes. After readiness both captures were solid green.
- Disable HDMI using wlr-randr, pause the locker and re-enable HDMI at 200% to the right. HDMI was black. After resuming the locker, both screens were green.
- Stop the locker abruptly. Both captures were black. Start a second locker and require a fresh readiness byte. Both captures were blue. End the test through the independent supervisor. The console exited successfully and Plasma resumed.

HDMI stayed plugged in. The captures are samples of compositor output. They cannot exclude a brief flash between frames or establish physical panel behavior during suspend. No real credentials or personal desktop captures were used.

The test laptop used Linux 7.3.9-1-cachyos, Mesa 26.3.2, River 0.5.2, wlroots 0.20.3 and swaylock 1.8.6. The development laptop used software rendering and a temporary copy of the same locker version.

## Manager loss at `23b3b98`

**Follow-up.** [L02](2026-12-21-locked-recovery.md) changed the expected result of `lock-manager`. The following observations describe the original failure.

The first manager loss followed locker loss and an output change. The separate `lock-manager` case isolates it on one output with a healthy locker, the original panel and `--recover-manager` enabled. It requires a focused window checkpoint before locking and verifies that the task list clears on lock. The launcher reports `no usable manager checkpoint` and exits with status 1. A passing test here reproduces a **degraded outcome**.

The [manager](../../crates/evergreen-wm/src/recovery.rs) excludes locked sessions from checkpointing and restoration. [Publishing](../../crates/evergreen-wm/src/panel.rs) invalidates the previous layout and the [launcher](../../crates/evergreen-session/src/recovery.rs) refuses replacement. Simply reusing a pre-lock layout could restore stale focus or placements.

Next, test whether a replacement manager can stay passive under River’s lock, preserve applications and reconcile live window identities and outputs after a confirmed unlock. Retain the [existing recovery limits](2026-12-18-manager-recovery.md). Before a [personal trial](2026-12-19-login-and-lock.md), separately exercise authentication, actual unlock, manual and idle locking, cable changes, account switching, pre-suspend locking and resume.
