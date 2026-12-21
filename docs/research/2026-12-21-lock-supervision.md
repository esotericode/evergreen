# L03 · Supervise a foreground locker on a dedicated seat

**2026-12-21 · [M4](../../ROADMAP.md) · [Q9 and Q10](../QUALITY.md) · Based on `8624ec5`**

The [test launcher](../../crates/evergreen-session/src/main.rs) accepts an explicit `--test-lock` for the dedicated console or a private recovery test with a foreground client. A regular development session still has no lock. The console still has a temporary home and a time limit.

**Follow-up.** [L10-R](2026-12-21-trial-recovery.md) replaces the single retry limit after a confirmed lock. The startup limit still applies before confirmation.

## What the supervisor can know

[Super+L](../../crates/evergreen-wm/src/shortcuts.rs) asks the launcher to start one foreground swaylock. The [supervisor](../../crates/evergreen-session/src/locker.rs) creates a separate readiness pipe for each child. The console uses `/usr/bin/swaylock` with an empty configuration. The distribution’s [PAM client](https://raw.githubusercontent.com/swaywm/swaylock/v1.8.6/pam.c) handles authentication. Evergreen never reads password input.

The [1.8.6 implementation](https://raw.githubusercontent.com/swaywm/swaylock/v1.8.6/main.c) writes a newline to the requested descriptor after compositor confirmation. A launch, timeout, other byte or end of file cannot establish readiness. The manager separately reports River’s lock and unlock events. The [Wayland lock](https://wayland.app/protocols/ext-session-lock-v1) belongs to the compositor. Process exit alone can never authorize task or focus restoration.

- **Manager dies before the checkpoint.** The launcher records the request before spawning the locker. It marks the replacement layout locked even if the last checkpoint predates River’s lock event. This suppresses task publication and focus while waiting. Display coverage is unconfirmed until the locker receives the compositor response.
- **Unlock occurs between managers.** Each manager has a new report channel. An event queued by the old manager cannot clear the new manager’s hold. If the locker has gone away, wait until the replacement has reported usable space before retrying. After a missed unlock the user may need to authenticate again.
- **Locker dies or startup fails.** The launcher allows 750 ms for an unlock report to arrive after child exit. Without one, it requests one fresh lock. A five-second startup deadline bounds a stalled readiness pipe. Failed confirmation never means success. A second failure stops automatic retries. If the compositor is still locked, use the separate recovery path.

## Private tests

Follow [Build and test](../DEVELOPMENT.md) to run the five new [cases](../../scripts/tests/lock.py). The tests use disposable virtual outputs in an isolated namespace. No password is entered. The crash and delayed startup tests use real swaylock. The other cases substitute a test process only inside that namespace.

| Case | What must happen |
|---|---|
| `lock-normal` | Release the test lock without crashing anything. Require a fresh keyboard enter, correct saved edits and no second lock. |
| `lock-supervised` | A manager restart keeps the same locker. Stopping that locker leaves a blank screen until a second locker confirms. |
| `lock-early` | Delay the first locker. Press Super+L twice and stop the manager before readiness. The new panel stays empty, only one locker starts and the display becomes covered. |
| `lock-retry` | Release a synthetic lock between managers. The supervisor requests a fresh cycle when the unlock event is missing. The editor saves both edits after release. |
| `lock-failure` | A malformed readiness byte followed by a hung process exhausts the retry budget. There is no confirmation or restart loop. |

The first normal unlock test failed with Intel and software rendering. The panel showed a focused task but the application never received keyboard focus. The [focus policy](../../crates/evergreen-wm/src/policy.rs) now cancels pending focus on lock and requests the latest surviving window once on unlock unless a layer owns the keyboard. A replacement manager still applies the stricter [identity check](2026-12-21-locked-recovery.md).

On the Intel laptop and with software rendering, each of the five cases passed five times. Both machines also repeated the six L01 and L02 controls and the manager, recovery, River, bus and panel-limit cases. The unsupervised `lock-gap` control still required a manual second test cycle. The new `lock-retry` case used the supervisor. The synthetic locker creates no surfaces, so River can log a lock-surface timeout while blanking the outputs.

## Dedicated seat checklist

Use the [guarded console](../../scripts/test-console) on a separate unprivileged test login with its own temporary password. Keep a second administrator connection available. Leave keyboard and protocol tracing off. Never type credentials into an application, a private test harness or a chat.

1. Open a copy of a file containing `Original` followed by one newline. Type `a` before it and press Super+L.
2. Verify coverage on the laptop and external display. Check for both locker readiness and River’s lock event. Authenticate locally, type `b` without clicking and save. Check the exact text `abOriginal` with the trailing newline.
3. Type `c` without saving and press Super+L again. Confirm lock on both screens. From the separate connection, verify the manager’s process, owner and supervisor in this disposable session. Stop only that manager. Confirm a new panel and manager, the same locker and no early recovery report.
4. Authenticate on the test laptop. Without clicking, type `d` and save. Require a River unlock report, one matching window with focus and the exact saved text `abcdOriginal` followed by one newline.
5. End the disposable session through the independent supervisor. Check that the original desktop is active again. Use a separate disposable login for a rejection check. Stop if authentication fails unexpectedly. Remove any temporary login created for the check.

## Physical results

These release checks used the dedicated Intel laptop with the built-in 1920 × 1080 display and a 3840 × 2160 HDMI monitor. The operator used the physical keyboard. The temporary accounts had no administrative group membership. The regular login, the existing test login, the display manager and PAM policy remained unchanged. The sessions had an independent stop path and a time limit. No passwords, keyboard traces or protocol traces were collected.

- In the first login the operator confirmed both screens turned green and an incorrect password left them locked. A replacement manager and panel started with the original locker alive. The system [failed-login policy](https://man.archlinux.org/man/pam_faillock.8.en) blocked the temporary account after three refusals. River never reported unlock. The cause of the unexpected refusal was not established. The session ended through the independent supervisor.
- On a fresh disposable login with the focus fix, Super+L locked both displays and a successful local authentication produced River’s unlock event. KWrite accepted the first letter without a click. The saved file matched `abOriginal` with its trailing newline.

The same operator added `c` without saving and locked again. The launcher replaced the manager and panel while keeping the second locker. The next local authentication succeeded. The replacement matched one live window and restored focus. KWrite accepted `d` immediately. Both the physical display and a separate file comparison confirmed `abcdOriginal` followed by one newline. Both sessions returned to Plasma. Both temporary accounts and their home directories were removed.

The missed-unlock timing case used a synthetic locker. The operator unlocked **after** the replacement was ready in the physical run. The real test did not exercise idle, cable removal, suspend, user switching or a persistent login. Keep [the first personal trial](2026-12-19-login-and-lock.md) pending. Next evaluate idle notifications and inhibitors in isolation before connecting power events.
