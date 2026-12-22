# L30 · Screen Lock in Settings

**2026-12-22 · Trial release 14**

## Design check

“I don’t want the laptop to lock while I’m reading.” Look in **Settings → Screen Lock**. Choose **Never** under **Lock after inactivity** to stop just the timer. The explanation above it confirms that sleep and switching users still lock. For manual locking only, clear **Lock automatically** and read the warning before applying. The previous interval is remembered. Both choices leave the immediate [Start → Lock action](2026-12-21-menu-lock.md) alone, consistent with [0007](../decisions/0007-settings-and-start.md).

The [page](../../crates/evergreen-settings/src/screen_lock.rs) shares the checkbox, colors, navigation and action bar with the other pages. Use arrows to change the interval and Space for the checkbox. Enter applies, Escape or Undo cancels. Switching pages preserves drafts. Apply and Undo leave focus in Settings. Sleep, dimming and screen-off timers are separate.

## Saved behavior

| Lock automatically | Idle interval | Inactivity | Sleep and switching users | Super+L and Start → Lock |
|---|---|---|---|---|
| Checked by default | 1, 2, 5, 10, 15, 30 or 60 minutes | Request after the interval, subject to idle inhibition | Request lock | Available |
| Checked | Never | No request | Request lock | Available |
| Unchecked | Remembered | No request | No automatic request | Available |

The [shared parser and writer](../../crates/evergreen-settings/src/lib.rs) validate both fields and publish them together. Defaults are `automatic_lock = true` and `idle_lock_minutes = 5`. Zero means Never. The [observer](../../crates/evergreen-session/src/preferences.rs) reads off the supervisor loop and uses a directory watch, falling back to a five-second retry if watching fails. Invalid files retain the last good values, or defaults at startup. Removing the file restores defaults. Unrelated changes do not restart the timeout.

[Idle notifications](../../crates/evergreen-session/src/idle.rs) track only enabled intervals. A closed or replaced panel has no authority over the timer. The [sleep guard](../../crates/evergreen-session/src/sleep.rs) keeps its login1 connection for live changes. Manual mode releases the delay at preparation and renews it on wake. [Explicit login1 Lock](../../crates/evergreen-session/src/seat.rs) is honored even in manual mode. A settings change cannot cancel a lock already requested or release the compositor. The [existing rapid-return limitation](2026-12-21-session-switch.md) still applies.

## Checks

- On the test laptop’s physical built-in display at 1920×1080 and 100%, three disposable local logins ran the release binaries on River 0.5.2 and Iris Xe. The first opened Settings through Start and used the keyboard to apply one minute. The timer fired after 60 seconds. Swaylock and River both confirmed the lock. Changing the file to manual only while locked left the same locker running with no unlock report.
- The second login started in manual mode with one minute saved. It stayed unlocked through a physical switch away and back and then 68 seconds idle. Super+L locked it. The third started with automatic locking enabled and the idle timer set to Never. Switching away triggered compositor coverage and swaylock remained active on return.
- The [isolated settings test](../../crates/evergreen-session/tests/private.rs) checked pointer and keyboard selection, cancellation, invalid settings, external repair, a pending wallpaper draft and navigation to About. The initial test moved the pointer away too quickly to select the page reliably. Waiting for hover fixed it. The two affected pages passed three consecutive Iris Xe runs and a software run. On Meteor Lake the full session suite and the [placement checks](../QUALITY.md) passed. Reviewed default, maximized, snapped and compact layouts at 100%, 125% and 200%, including the 306×264 minimum.
- All 44 isolated cases passed on Iris Xe. [`sleep-settings`](../../scripts/tests/sleep.py) used a private login1 fixture and a synthetic locker for nine cycles, including Super+L and menu Lock in each mode, an explicit login1 lock request, simulated sleep with automatic locking both off and on and a live edit while locked. The editor retained its unsaved text and accepted typing after unlock. Four software runs passed. River reported frame timeouts during the test.
- The dedicated trial package passed integrity and executable comparisons. The upgrade preserved the account’s settings and Plasma entry. Before downgrading follow the [release 13 compatibility note](2026-12-21-trial-entry.md).

No actual suspend, password entry or hands-on unlock in this pass. The [combined HDMI check](../tracking/SECOND-DISPLAY.md) remains open. For a hands-on check, try a one-minute timeout, unlock locally and type in the previously active test document. Restore the original settings.
