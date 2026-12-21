# L12 · Wake with two displays and change the cable while locked

**2026-12-21 · [M4](../../ROADMAP.md) · [Q9 and Q10](../QUALITY.md)**

[L05](2026-12-21-sleep-lock.md) and [L09](2026-12-21-trial-status.md) verified suspend on the built-in display. [L11](2026-12-21-session-switch.md) checked a change of active login. Here the same login should stay locked while the laptop wakes, loses an output and gains one again.

## Isolated regression checks

Follow the [development setup](../DEVELOPMENT.md). Run `./scripts/check-apps sleep-replug` and `./scripts/check-apps sleep-draft` or run both as part of `./scripts/check-apps --locks`. Repeat with `EVERGREEN_TEST_RENDER_NODE` set to the appropriate GPU. Use only disposable displays for these tests.

The [runner](../../scripts/tests/applications.py) places a 1280 × 720 output at 125% to the right of a 1280 × 720 primary at 100%. The [private login1 service](../../scripts/tests/sleep.py) signals sleep, verifies release of the delay after confirmation and signals wake. Both tests require a fresh delay, a single supervised child and no unrequested unlock. They disable the second display and bring it back at 1600 × 900 and 200%.

| Case | What is checked |
|---|---|
| `sleep-replug` | With the real swaylock, sample the full output of each enabled display after lock, after wake and through the display changes. The returning display may be black until swaylock draws. Fail on any other unexpected pixels. No password entry. |
| `sleep-draft` | Snap an unsaved KWrite document on the external display. With the isolated test locker, check black output and send a test key after both unplug and reconnect. After test unlock require keyboard focus, the right snap on the primary display and exactly `abOriginal` with a newline on disk. Neither locked key may appear. |

The first draft of the test waited for a new recovery checkpoint to prove the output was disabled. The manager [freezes that checkpoint while locked](2026-12-21-locked-recovery.md). The corrected test checks the enabled outputs with `wlr-randr`. Both tests passed five consecutive times each with software rendering and five each on the Intel Iris Xe render node. River logged a frame warning in each synthetic locker run. The real swaylock repeats had none.

All 41 cases passed on both renderers. The earlier [missed unlock between managers](2026-12-21-locked-recovery.md) still needed the expected second cycle. The software run also passed the longer recovery test, formatting, Clippy, the locked build, 140 unit tests, the private provider, 83 live session cases, 32 panel cases and the sandbox permission test.

These are headless River sessions. They sample output at specific points. They do not exercise a kernel suspend, a cable, the physical display controller or password authentication.

## Physical procedure

1. Use the [removable trial entry](2026-12-21-trial-entry.md), an operator at the keyboard, an independent administration connection and saved work in all logins. Connect the monitor, leave the lid open and arrange a local wake fallback. Keep credentials, protocol traces and desktop captures out of this check.
2. Sign in to the dedicated account. Open a disposable KWrite file containing `Original` and a newline. Move it to the external display, snap right and insert `a` at the beginning without saving. Verify both outputs, the supervisor’s [sleep delay](https://systemd.io/INHIBITOR_LOCKS/) and the initial kernel suspend counters.
3. With the operator ready, follow the [L05 suspend procedure](2026-12-21-sleep-lock.md). Observe both outputs until wake. Verify an actual suspend, a renewed delay and a surviving lock before touching the cable.
4. Unplug HDMI while locked. Check the built-in screen, then reconnect and inspect both displays. Stop on any visible desktop or unexpected unlock. Verify that the same locker is still running.
5. Unlock locally, type `b` without clicking and save. Check the placement on the laptop and the exact saved file. Exit normally, remove only the temporary account and trial package, and verify the previous login and session entries.

## Results on the dedicated laptop

The release binaries were built from the L11 tree, identical to the merge at `ee6fbfb`. Used a temporary login through the existing greeter, Intel Iris Xe, Mesa 26.3.2, River 0.5.2, swaylock 1.8.6, systemd 262.3 and KWrite 26.12.0. The built-in screen was 1920 × 1080 and HDMI was 3840 × 2160 to its right, both at 100% and about 60 Hz.

- The operator snapped the document on the 4K monitor and confirmed `aOriginal`. The file on disk still contained only `Original` and a newline.
- On battery with the lid open, requested ordinary suspend with a one-shot RTC wake alarm. The supervisor logged one locker launch, swaylock readiness and River lock before releasing the sleep delay. Kernel `s2idle` entry and exit were 37 seconds apart. The success counter increased by one, the failure counter stayed at zero and the alarm cleared.
- The operator saw only black or green before both displays settled on green. The same supervisor held a fresh sleep delay. The original River, manager, panel, KWrite and locker remained running.
- After the operator unplugged HDMI, both the kernel and River showed only the built-in display active. On reconnect the 4K monitor returned on the right at the original mode and scale. The operator saw the laptop remain locked and both displays turn green again. The original locker stayed in place. The session log showed no unlock or DRM error during this sequence.
- After local authentication, the operator found the document snapped right on the laptop, typed `b` without clicking and saved. Verified exactly `abOriginal` with a newline on disk, one River unlock and a clean locker exit. All five original processes were still present.

## Logout and rollback

The first return to Plasma was a login switch. The trial was still running. The supervisor recorded seat loss and a fresh lock with no exit confirmation. The input sequence is unknown. During this separate switch River logged a lock-surface timeout and DRM errors while inactive, as in [L11](2026-12-21-session-switch.md). On return the operator authenticated locally and held Ctrl and Super while tapping Escape twice. The launcher logged confirmation and exited. The saved file still matched.

After the trial processes exited, removed the test account, home and trial package. The display manager kept its original process. The Plasma and River session entries matched their original checksums. The original Plasma login was active and the alarm was clear.

This was one observed wake with a cable change after resume. It does not establish continuous coverage of every frame, a cable change during sleep, dock behavior or recovery on other hardware.

## First short trial

Use the dedicated test laptop and a separate `evergreen-trial` login. The physical L12 check used the binaries at `ee6fbfb`. The installed L13 build is recorded below. Keep Plasma installed and available. Have an administrator follow the [Arch setup and rollback steps](2026-12-21-trial-entry.md) for a fresh session. Use a fresh browser profile and copies of non-sensitive documents. Start with a short editing and browsing session. Save often. Losing lock confirmation, logind or the compositor can still cost unsaved work.

- Choose the trial account first and then **Evergreen (Trial)** at the greeter. Confirm the Evergreen taskbar appears.
- Before switching away, press Super+L and wait for green on every display. The [rapid login switch](2026-12-21-session-switch.md) can return before protection is confirmed. Type the local password and press Enter to unlock.
- After [reattaching a Chrome tab](2026-12-21-tab-displays.md), check the first keystroke. Use Super+T, select the task and press Enter if focus needs restoring. In windowed Firefox, cancelling Alt+Tab can need one more Escape. With a minimal Qt setup, prefer Super+L or click Lock over Alt+F1 in KWrite.
- To finish, save, hold Ctrl and the Windows key, tap Escape twice within three seconds and handle any save prompts. Unlock the earlier Plasma login or choose the usual account and **Plasma** at the greeter. Signing out of a persistent trial keeps the home and files. Select the trial account and session again to continue.

This trial does not establish readiness for daily use, private accounts, long sessions or general distribution.

## L13 · First login on the dedicated laptop · 2026-12-21

The [Arch package](2026-12-21-trial-entry.md) was built from `a3d3790`, whose tree matches the merge at `59eb508`. L12 changed tests and documentation only. Checked the installed binaries against the release build and validated the session entry. The original display manager stayed up and the existing Plasma and River entries retained their checksums.

Set up a fresh, unprivileged `evergreen-trial` account with a private home and no imported profiles. The operator set a password locally. Kept the default quick launch slots. Super+1 opens Dolphin, Super+2 opens Firefox and Super+3 opens the selected terminal. Plain text files use KWrite in this account. Open **Documents → Welcome to Evergreen.txt** for shortcuts and a place to jot down feedback.

The operator signed in through the greeter and opened Dolphin with Super+1. Verified the installed launcher, manager, panel and active sleep delay. Plasma remained logged in and locked. This check covers initial setup. Editing, browsing, locking and signing back in during ordinary use remain for the maintainer to evaluate.

This account now belongs to the maintainer. Preserve its home, browser profiles and files. Keep fault injection and input automation out of this login. For follow-up work, record the application, action and observed behavior, then reproduce with disposable data.
