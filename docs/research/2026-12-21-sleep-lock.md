# L05 · Lock before sleep

**2026-12-21 · [M4](../../ROADMAP.md) · [Q9 and Q10](../QUALITY.md) · Disposable sessions only**

The [launcher](../../crates/evergreen-session/src/main.rs) accepts `--lock-before-sleep` after `--test-lock` and the optional [idle timeout](2026-12-21-idle-lock.md). Omit it to keep previous behavior. This option can end the disposable session and discard its unsaved files on failure. Use a separate test login, an independent way back and synthetic data.

**Follow-up.** This records L05. [L06](2026-12-21-trial-home.md) adds a second way to confirm coverage. The current `sleep-failure` and `sleep-no-lock` cases exercise recovery. The deadline failure has its own case.

[L10-R](2026-12-21-trial-recovery.md) adds retries for failed renewal on resume and exercises authentication during that interval.

## How the delay works

[Systemd’s inhibitor protocol](https://systemd.io/INHIBITOR_LOCKS/) gives an application a limited time to prepare for sleep. Once the limit expires, logind may continue even if the application still holds the file descriptor. The [login1 API](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html) signals the end of the operation even if sleep failed. A log message alone cannot prove the machine slept.

1. Before launching the desktop, the [guard](../../crates/evergreen-session/src/sleep.rs) subscribes to logind, requests a `sleep` delay and reads `InhibitDelayMaxUSec`. The console uses the system bus directly. The private test requires an explicit fixture socket.
2. On `PrepareForSleep(true)`, request the [supervised lock](2026-12-21-lock-supervision.md) even during playback. Keep a pending or existing locker. Release the delay only after the current locker signals readiness and the manager reports River’s lock.
3. On `PrepareForSleep(false)`, obtain a new delay for the next cycle. Resume never authorizes unlock. Only River’s unlock report restores the desktop.
4. Allow three quarters of the advertised delay, measured from receiving the signal, for confirmation. Reserve the remainder for dispatch and teardown. Missing the deadline, losing logind or receiving the end signal before confirmation fails this experiment. The launcher shuts down the disposable session with any remaining delay still held. This cannot guarantee teardown before an external deadline.

There is no protection here for sleep that bypasses logind. A slow or stalled machine could still run out of time. The failure behavior requires a separate design review for a persistent session.

## Reproduce without suspending

Run the commands in the [development guide](../DEVELOPMENT.md). Each case uses [a mock login1 service](../../scripts/tests/sleep.py) with a separate D-Bus daemon inside the offline namespace. The service passes a new pipe descriptor for each delay. Its read end reports when all copies close. No test method requests real sleep or accepts credentials.

| Case | Observation required |
|---|---|
| `sleep-lock` | Both confirmations precede release. Sample both virtual outputs before and after simulated resume. Replace the manager while still locked. A second request uses the same locker. Each resume renews the delay. |
| `sleep-video` | mpv inhibits the two-second idle timer. Sleep still locks the display during playback. |
| `sleep-delayed` | Withhold the locker readiness byte after River locks and repeat the sleep signal. The delay stays held and only one locker starts. |
| `sleep-cycle` | A synthetic locker releases its first lock after simulated resume. Another sleep request needs a fresh confirmed lock. |
| `sleep-failure` | Malformed readiness followed by a stalled retry ends the session without reporting a release for sleep. |
| `sleep-early` | An end signal before confirmation fails the session. |
| `sleep-lost` | Losing the logind service fails the session. |
| `sleep-no-lock` | A test double sends the expected readiness byte without obtaining a compositor lock. The delay remains held up to the failure deadline. |

The last four cases expect a nonzero launcher exit and a specific diagnostic. Every case checks for leftover processes and temporary session files.

## Physical procedure and result

One dedicated Intel laptop used systemd 262.3, River 0.5.2 and swaylock 1.8.6. The only connected display was the built-in 1920 × 1080 panel. We used release binaries, a separate local test account with a temporary password, a timed return to Plasma and an independent administration path. Keyboard and protocol tracing were off.

1. Save any work on the machine. Check `/sys/power/mem_sleep`, the kernel suspend success and failure counters, and `systemd-inhibit --list`. Arrange a way to wake the machine locally. Here the hardware alarm was available and unused. We scheduled a single [RTC wake](https://man7.org/linux/man-pages/man8/rtcwake.8.html) for about 35 seconds later, immediately before requesting sleep.
2. Use the [test console](../DEVELOPMENT.md) with manual and pre-sleep locking enabled. Confirm the supervisor holds one sleep delay. In KWrite, insert `a` before `Original` without saving. Request ordinary suspend via logind. Leave the lid open.
3. Observe the display until the locker appears after wake. Verify a successful suspend and a fresh delay before unlocking. Enter the test password locally. Without clicking, type `b` and save.

The launcher acquired a five-second delay. Its log showed preparation, one locker start, the swaylock confirmation, River’s lock report and then release of the delay. Kernel events showed entry into `s2idle` and exit about 37 seconds apart. The successful suspend count increased from zero to one and the failure count stayed at zero.

The operator saw only the green locker on wake. Logind listed a renewed delay for the same supervisor before the operator unlocked. KWrite retained the unsaved edit, received the next letter and saved exactly `abOriginal` followed by a newline. The temporary account and home were removed. Plasma was active and the alarm was off.

This was one observed wake, without continuous frame capture. A transient frame cannot be ruled out. Repeat on a physical external display, with a cable change while locked and after updates to the power stack. No physical hibernation, lid action, user switch or failed-lock suspend was attempted. Keep the [personal trial](2026-12-19-login-and-lock.md) pending.

## L12 follow-up · 2026-12-21

[HDMI wake and reconnect](2026-12-21-hdmi-resume.md) passed on the dedicated laptop with the built-in and 4K displays. The operator kept the session locked through removal and reconnection after wake, then saved both edits without clicking.
