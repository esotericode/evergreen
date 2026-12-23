# L02 · Keep applications alive during a locked manager restart

**2026-12-21 · [M4 research](../../ROADMAP.md) · [Q9 and Q10](../QUALITY.md) · Based on L01 at `d3f946a`**

**One manager replacement preserved KWrite under lock on the test laptop.** After an unlock in isolation, the editor saved exactly the pre-lock and post-unlock edits. One timing case still requires intervention. If River processes unlock while neither manager is listening, Evergreen can miss it. A new lock and unlock recovered the test document.

## What changed

[L01](2026-12-21-session-lock.md) reproduced a shutdown even though River and swaylock were healthy. The empty task list sent on lock also invalidated the private recovery layout. The original Intel check reproduced the missing checkpoint before the manager change.

Preserving the layout alone failed a different check. The [River protocol](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) specifies `session_locked` in the first manage sequence for a manager binding during a lock. In the private River 0.5.2 trace the original manager received it. After rebinding, the replacement requested focus and populated a one-task panel without receiving that event. The sampled screen stayed covered and the application received no key. Checking pixels alone would have missed the manager error.

- The [manager](../../crates/evergreen-wm/src/panel.rs) now marks its last complete [layout](../../crates/evergreen-state/src/layout.rs) as locked before publishing the empty view. It freezes the layout until unlock. The launcher and manager require recovery version 10. Rebuild them together.
- The [replacement](../../crates/evergreen-wm/src/main.rs) inherits that flag, services the panel and reports available space. It leaves the task list empty, shortcuts disabled and saved state untouched until River reports `session_unlocked`.
- At the first unlocked manage sequence, [recovery](../../crates/evergreen-wm/src/recovery.rs) checks the live River identifiers and output globals. Windows from a missing display fit on the surviving primary. A changed window set discards focus history. The ordinary [one-replacement limit](../ARCHITECTURE.md) and shutdown on a missing checkpoint remain.

The flag cannot establish security. River enforces the [session lock](https://wayland.app/protocols/ext-session-lock-v1). The checkpoint travels asynchronously. These tests kill the manager after the launcher received the lock flag. A crash before delivery could leave an older checkpoint. The test does not establish that every crash ordering keeps the panel empty.

## Repeatable checks

Run each case with [check-apps](../DEVELOPMENT.md) in an isolated session. The table covers five runs per case on each laptop. The Intel laptop used Iris Xe, Mesa 26.3.2, River 0.5.2 and swaylock 1.8.6. The development laptop used software rendering.

| Case | Required observation | Intel | Software |
|---|---|---:|---:|
| `lock` | Coverage through output change, panel restart and locker replacement | 5/5 | 5/5 |
| `lock-manager` | A real swaylock survives manager loss. No key reaches wev and no task, focus request or restoration appears | 5/5 | 5/5 |
| `lock-resume` | An empty layout resumes saving after unlock. A later crash preserves the snapped editor | 5/5 | 5/5 |
| `lock-unplug` | Disable the 125% secondary holding the editor during recovery. Restore the right half of the primary | 5/5 | 5/5 |
| `lock-changed` | Close the other editor under lock. Require explicit task selection before typing | 5/5 | 5/5 |
| `lock-gap` | Pause the launcher and release the test lock between managers. A second cycle was needed | 5/5 recovered | 5/5 recovered |

Only the last four use a [test client](../../crates/evergreen-test-support/examples/lock-cycle.rs) on disposable virtual outputs. It requests and releases its own lock, with no authentication or lock surfaces. River logged a lock surface timeout before confirming the blank displays. This accounts for the expected warning per blank cycle. The test client has no role in a login session.

The [editor cases](../../scripts/tests/applications.py) type `a` before the crash, then `b` and Ctrl+S after recovery. They require `abOriginal` followed by one newline. After a window disappears the test waits for the task’s selection outline before pressing Enter. Immediately submitting both keys in an early software run raced selection. The [lock fixture](../../scripts/tests/lock.py) checks the replacement separately from the original manager. The launcher must start only one River and bus and leave no processes or session directory behind.

On both laptops, `manager`, `recover`, `river`, `bus` and `panel-limit` retained their expected shutdown behavior. The ordinary recovery control restores windows before testing the second failure.

## Physical screens

Two release runs used the [dedicated console](../DEVELOPMENT.md), disposable home, unprivileged test account and independent SSH supervision. The session reported child processes, checkpoint counts and panel state. Wayland and keyboard tracing stayed off.

1. Open a synthetic KWrite document on the test console. Verify a focused checkpoint. Start foreground swaylock with a solid background and require readiness and the locked two-output checkpoint.
2. Use the [coverage check](../../scripts/tests/lock.py) at native pixel sizes on the built-in 1920 × 1080 display and 3840 × 2160 HDMI monitor. Stop only the original manager after verifying its executable and supervisor.
3. Require a new manager and an empty replacement panel. Check both displays again. Disable HDMI, check the laptop, then enable HDMI to the right at 200% and check both. Confirm the original KWrite and swaylock processes are still running and no match report has arrived.
4. Stop swaylock and verify River blanks both outputs. End the disposable session through the independent supervisor.

All sampled covers matched. Both sessions returned to Plasma. HDMI stayed plugged in. These captures cannot exclude a flash between samples. There was no password entry, real authentication, suspend or physical cable removal in this study.

## Next check

For a [personal trial](2026-12-19-login-and-lock.md), first test a supervised foreground locker with a dedicated test account and independent recovery. Check rejected and successful authentication with no keyboard or protocol traces. Observe lock and unlock on either side of a manager handoff. Require a fresh confirmed cycle when state is uncertain. A timeout or process exit must never authorize a restore. Idle locking, pre-suspend protection and a persistent login remain separate work.

## 2026-12-23 · Distinguish placement input from input while locked

The [first run on main after PR #43](https://github.com/esotericode/evergreen/actions/runs/51380037649/job/158747099552) failed the `lock-unplug` check for keyboard input. The job lacked the event detail needed to classify that occurrence. A temporary diagnostic in the isolated editor fixture reproduced the assertion on the fourth two-core software run. The editor recorded the final Super release from Super+Right after the test had already marked the start of its input check, then reported keyboard leave. No test letter reached the editor while locked in that trace.

The [fixture](../../scripts/tests/applications.py) now waits for KWrite to record Super release for each move and snap before starting the lock. It waits for keyboard leave before replacing the manager. The check still rejects **every** key or focus entry after the marker through the locked probe, including the key sent during the lock. It still requires the exact saved draft after unlocking. Run `./scripts/check-apps lock-unplug` with software rendering on two cores to repeat. See the [integration log](../tracking/LOG.md) for the repetitions and negative control.
