# L11 · Lock the trial when switching local logins

**2026-12-21 · [M4](../../ROADMAP.md) · Built-in display tested, rapid return has a timing limit**

During [L10](2026-12-21-menu-lock.md) we found the trial still running without a locker after a switch to Plasma. The original sequence is unknown. For this check we deliberately activated another login from an unlocked trial, returned to Evergreen, and checked the draft after local authentication.

## What the launcher does

The trial and the console test with `--lock-before-sleep` share one system bus connection for [sleep](../../crates/evergreen-session/src/sleep.rs) and [session monitoring](../../crates/evergreen-session/src/seat.rs). The private runner uses a separate test bus. The launcher resolves its own session with `GetSessionByPID(0)`, subscribes to the concrete object and requires an active login at startup. It consumes individual changes to `Active`, including a false and true pair in the same burst. A login1 `Lock` signal requests the supervised locker. Neither `Unlock` nor a return to active can release River’s lock.

On leaving an unlocked session the launcher immediately requests the [same emergency cover](../../crates/evergreen-session/src/cover.rs) used before sleep. After the [session lock protocol](https://wayland.app/protocols/ext-session-lock-v1) confirms the lock, the cover disconnects without unlocking. River keeps the outputs blank while [the supervisor](../../crates/evergreen-session/src/locker.rs) starts the foreground swaylock. An existing lock stays in place. Authentication finishing while away requests coverage again. A new request survives the previous locker’s exit.

An inactive output may be unable to present a frame. Keep monitoring child exits and the readiness pipe while away. Restart its five-second startup timeout on return. If the seat returns with a required lock still unconfirmed, allow five seconds for confirmation before ending the session. The separate sleep deadline still applies. An unconfirmed return or loss of logind can cost unsaved edits.

**Limit.** The [logind session interface](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html) reports device pause before the activity change and resumes devices after the return notification. Evergreen observes those messages asynchronously. It cannot hold River’s device resume until it has processed them. Always use Super+L and verify the lock on every display before deliberately switching. We have no frame-by-frame or physical input guarantee during an immediate round trip.

## Reproduce with isolated sessions

Follow [the development setup](../DEVELOPMENT.md). Run `./scripts/check-apps --locks` as an ordinary user or pass one case name. Repeat with the GPU render node. The [login1 fixture](../../scripts/tests/sleep.py) controls a private bus and the [application runner](../../scripts/tests/applications.py) creates disposable sessions. Signals for another session should do nothing. Keep simulated authentication and scripted input inside these sessions.

| Case | Required result |
|---|---|
| `seat-return` | Leave with a dirty KWrite file. Confirm coverage, return and send an unsolicited login1 unlock. The locked keystroke must be absent from the file after test authentication. |
| `seat-fast` | Emit both activity changes together. Require the same lock and exact saved file, `abOriginal` followed by a newline. |
| `seat-locked` | Request a lock via login1, leave, replace the manager, then stop the locker. Require a new green swaylock with no unlock through return. |
| `seat-delayed` | Hold swaylock startup. Confirm black output across return and green once the locker is ready. |
| `seat-relock` | Finish authentication while away. Hold the first child open through return, then let it exit. The replacement must accept another test authentication and preserve both edits. |
| `seat-sleep` | Request sleep during a delayed locker handoff. Retain the delay until confirmation, renew on simulated wake and return to one locker. |

The first `seat-relock` run timed out waiting for the second locker. The previous process still occupied the child slot when the new cover succeeded. Marking the new request pending before trying to launch lets the supervisor retry after the old child exits. The corrected test passed three consecutive software repeats and the six named cases passed with both software and Intel rendering.

On both renderers the full run passed all 39 lock, idle, sleep and switch cases. `seat-relock` logged one frame warning on each. The existing [missed unlock between managers](2026-12-21-locked-recovery.md) still needed a second lock cycle on both. Formatting, Clippy, the locked build, 140 unit tests, the private provider, 83 live session tests, 32 panel tests and the sandbox permission check also passed on both hosts.

## Physical repeat and observations

Used the [removable Arch entry](2026-12-21-trial-entry.md), Intel Iris Xe, the built-in 1920×1080 display, River 0.5.2, swaylock 1.8.6, systemd 262.3 and KWrite 26.12.0. The release package included session monitoring. The later fix for a child exiting after reauthentication was exercised in the isolated sessions only.

1. Keep a separate administration connection. Confirm the other login is locked and identify both session IDs and virtual terminals with `loginctl`. Use a throwaway trial login and a file containing `Original` plus a newline. Use local password entry only. Never collect credentials, input traces or screenshots of a real login.
2. Type `a` without saving. From the administration connection use `loginctl activate` with the locked login’s ID. Wait for confirmation, then activate the trial again. The operator saw only green or black on return. While inactive River reported a denied DRM commit and a lock-surface timeout. It confirmed cover and swaylock became ready before return.
3. With the trial still locked, switch away and stop only the verified supervised locker of the dedicated test account. Wait for a replacement before returning. Repeated twice with no intervening unlock. After the repeat the operator unlocked locally, typed `b` without clicking and saved. The file matched `abOriginal` plus a newline.
4. Type `c` without saving. Activate the locked login and request return as soon as the kernel reports its terminal. The observed interval between terminal readings was about 4 ms. This measures terminal selection, not display time. The launcher observed reactivation **before** River confirmed the cover. The operator did not notice a transition. After a separate local unlock and `d` without clicking, the saved file matched `abcdOriginal` plus a newline.
5. Sign out normally. The original Plasma login resumed. No trial processes remained. Removed the temporary account and package, checked both original desktop entries and verified the display manager kept its original process.

No physical suspend, HDMI or input injection during the switch. Repeat with a second display. To establish a stronger guarantee for rapid returns, check whether the compositor can keep presentation and input blocked through handoff. An eventual password prompt alone cannot answer that question.
