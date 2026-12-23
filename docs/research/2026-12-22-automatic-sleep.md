# L33 · Automatic sleep

**2026-12-22 · Trial release 18 candidate**

## Design check

“I want my laptop to sleep on battery, but stay awake when plugged in.” The two columns in [Settings → Power](../../crates/evergreen-settings/src/power.rs) already answer that question for dimming and display power. A third row makes the six delays comparable. The timers run independently. Both new choices start at **Never** so upgrading cannot put an existing login to sleep unexpectedly.

Choose a minute interval or Never. Apply saves the page, Undo drops the draft and Escape closes an open list first. [Screen Lock](2026-12-22-screen-lock.md) still decides whether sleep requires authentication. Power warns about waking without a password when automatic locking is off. Neither choosing Never nor disabling automatic lock disables a manual suspend.

## Request and recovery

- The [controller](../../crates/evergreen-session/src/automatic_sleep.rs) uses a River idle notification that honors playback inhibition. It needs a known power source, an active seat, an enabled timeout and an armed [sleep guard](../../crates/evergreen-session/src/sleep.rs). It discards pending checks on activity, disabling the timer or leaving the seat.
- At expiry check [login1](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html) for suspend capability, [inhibitors](https://systemd.io/INHIBITOR_LOCKS/), current sleep preparation and the session’s active state. Defer on idle or sleep blocks, including weak blocks. Check again after a full interval. Delay inhibitors, including Evergreen’s own, coordinate preparation. The separate queries and dispatch are not atomic.
- Only a positive capability reply permits a noninteractive suspend request. A failure or authorization challenge leaves the login running. Wait for activity before another attempt. The existing guard handles preparation by Evergreen and external callers alike.
- On resume, restore the delay inhibitor immediately. When the screen is locked, wait for River’s unlock before starting a new sleep interval. Without a locker, disregard input during preparation, wait for one quiet second, then require activity before counting a new interval. This can ignore a single brief interaction right at wake.

## Repeatable checks

Follow [Development](../DEVELOPMENT.md) for the private session and application dependencies. These cases use a dedicated login1 fixture on a private bus. Only that service name enables accelerated intervals.

| Check | Evidence |
| --- | --- |
| `./scripts/check-apps sleep-auto` | Real mpv inhibition, two types of system block, a single request after release, input while locked, source changes and a separate explicit sleep signal with Never. |
| `./scripts/check-apps sleep-auto-policy` | Battery and AC, inactive seat, slow queries cancelled by input or Never, a late blocker, authorization challenge, denial and retry, activity during preparation and the first new request after returning without a locker. |
| `./scripts/check-apps sleep-settings` | Changing settings and a login1 Unlock signal cannot start the next sleep timer while River is locked. The timer starts after the test locker releases. |
| `./scripts/check-session --gtk` | Mouse and keyboard changes, cancellation, Apply, Never and preservation of unrelated keys and comments. |

Inspected the Power page at ordinary and compact sizes, including 318 × 344, and at 125% and 200%. Both new sleep cases passed on the local Intel GPU and with software rendering. Built the corrected release package locally with `makepkg --nodeps --clean` because River and swaylock were staged for isolated tests outside the package database. The package checks passed. Compared all five binaries with the release build and ran both new cases again in the private fixture with the extracted executables on the Intel GPU. This verifies the package contents. The local build left the dedicated laptop on release 17 pending the physical retest below.

## Physical run and follow-up

The first build ran on the dedicated laptop’s built-in panel in a disposable active login on AC. The plugged-in timeout was one minute. A real 74-second idle blocker postponed the first request. On the second interval swaylock and River confirmed the lock before the delay was released. The kernel recorded 32 seconds in s2idle. The RTC alarm woke the laptop and the session acquired a new delay. This was unattended. No visual or password check was made.

The old timer started again while locked. About a minute after wake SSH stopped responding. The journal was unavailable until the laptop woke again. In private River, input while locked reproduced a second request, as did activity during preparation without a locker. Both regression tests failed before the return checks above and passed afterward.

## 2026-12-22 · Journal and retest

The kernel recorded the first return at 20:14:44 local time and another s2idle entry at 20:15:44. That second sleep ended at 22:16:43. The disposable supervisor logged two requests and two preparations under a single lock. The alarm had already fired by the second request.

Rebuilt the corrected code at `fc9d810` on the laptop with the normal package dependency checks. The five binaries in the package matched the release build. The two automated sleep cases and `sleep-settings` passed again on Iris Xe. The original package never reached the persistent trial.

The repeat used the same one-minute AC timeout. A 74-second idle block postponed the first timeout. The next one started a single sleep after swaylock and River confirmed the lock. The kernel recorded s2idle from 22:21:55 to 22:22:28, a 33-second sleep. A separate system blocker started at 22:22:39. At 22:23:38 the original locker was still running and the delay inhibitor had been renewed. Over those 70 seconds the supervisor logged no new automatic timer, postponement or request. The backup blocker did not need to stop a retry.

Ended the disposable session and removed the test blocker. The RTC alarm was off. Installed release 18 at the greeter and compared the binaries and lock artwork against the package. All 23 files passed the package check. The Plasma session entry was unchanged. Tap to click and dark app colors were preserved. Both sleep delays still default to Never. Kept release 17 for rollback. The physical run was unattended. Local password unlock, a fresh idle cycle after that unlock and HDMI remain hands-on checks.

### How to repeat safely

Use a disposable session with the same one-minute AC setting. Arrange a timed wake before starting it. In a separate service, wait 135 seconds of monotonic time from launch, then hold a system idle and sleep block until the session exits. The 74-second initial blocker places the first suspend near 120 seconds. The second blocker should be active about 15 seconds after wake, leaving enough time to verify it independently before the next deadline. If the first suspend never happens, stop and inspect the logs. Wait longer than the selected delay after wake. Expect one request, a renewed delay, no timer restart or further postponement while locked and a normal exit to the greeter. Check local unlock, a fresh idle period and [HDMI](../tracking/SECOND-DISPLAY.md) when available.
