# L31 · Dimming the built-in screen

**2026-12-22 · Trial release 15 · Code `479bdb8`**

## Design check

“I want the screen to dim on battery and stay bright at my desk.” Open **Settings → Power**. Choose **30 sec** in the battery row and leave **Plugged in** at **Never**. Both start at Never so upgrading leaves brightness alone. **In use** moves with the charger, independently of the row being edited. Compare both choices before applying. The saved value appears alongside an edit when space permits. A white outline identifies the keyboard target.

This is a persistent preference under [decision 0007](../decisions/0007-settings-and-start.md). Keeping the two rows together makes switching between power sources predictable. The [Power page](../../crates/evergreen-settings/src/power.rs) shares the interval buttons, selection colors, Undo and Apply with [Screen Lock](2026-12-22-screen-lock.md). The page disables its choices and explains why when it cannot identify a backlight or power source.

Checked the default window, maximized and snapped views at 100%, snapped views at 125% and 200%, and a 636 × 688 output at 200% on the development GPU. The shortest window keeps all seven categories reachable across the top. Compact controls retain both labels, all six choices, the power indicator and actions. In the UI test the pointer initially left the control before the selection was visible. Waiting for Apply to become active before moving on made the check reliable.

## What actually changes

The [session](../../crates/evergreen-session/src/dimming.rs) follows UPower’s OnBattery property, the active login and the validated [settings snapshot](../../crates/evergreen-settings/src/lib.rs). It arms a separate [Wayland idle notification](https://wayland.app/protocols/ext-idle-notify-v1) that respects playback inhibitors. An effective delay change cancels the old timer. The worker has no authority over the sleep delay or locker. It keeps running across panel or window manager restarts.

The [backlight controller](../../crates/evergreen-session/src/backlight.rs) requires one readable provider. It halves the requested level, with a floor of 10% of the range, and skips a change that would brighten the screen. This refers to driver units, not perceived luminance. The supervisor asks [login1 SetBrightness](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html) to make the change under its own login. It needs no privileged helper. The [kernel interface](https://docs.kernel.org/gpu/backlight.html) distinguishes the requested level from the hardware reading.

On activity, disabling the timer or orderly exit the worker tries to restore the original level. It checks the device name, inode, maximum and current requested value first. A different value belongs to the user or another controller. While inactive the session waits until it is active again. Transient restoration errors get a retry while the session is running. Hard termination, permanent service loss and a device that disappears can prevent restoration. A manual adjustment to exactly the dimmed value is indistinguishable from no adjustment.

## Evidence

- **Physical display** — 1920 × 1080 eDP on Intel Iris Xe, kernel 7.3.9-1-cachyos, River 0.5.2, systemd 262.3, UPower 1.91.6. In a disposable local login the single Intel backlight reported 45,200 of 96,000. A direct unprivileged request to 33,900 and back matched the requested and actual readings.
- **Scripted input** — With a 30-second plugged-in delay, keyboard activity restored 22,600 to 45,200. In a separate cycle an adjustment to 38,000 survived disabling dimming. Reset the test level to 45,200. Stopping the supervisor during another dim restored 45,200 before returning to the greeter.
- **Hands-on release check** — Started the packaged binaries on a disposable console and used Settings to save 30 seconds on battery and Never on AC. The maintainer unplugged the charger and saw the indicator change. Both readings fell from 45,200 to 22,600 after 30 seconds. Moving the touchpad without clicking restored 45,200 on battery. Reconnecting the charger moved the indicator back. The screen stayed bright beyond the former deadline. No lock occurred. The regular trial account retained its defaults and tap to click.
- **Regression checks** — [Build and test](../DEVELOPMENT.md) passed with Rust 1.100.1, 188 unit tests, a private provider check, 98 session cases, 37 panel cases and the sandbox permission case. The panel cases also passed with software rendering. All 45 isolated lock, idle, sleep and switch cases passed on Iris Xe. River still logged frame warnings in other cases. The final [sleep-dimming](../../scripts/tests/sleep.py) case passed with GPU and software rendering, both without frame warnings. It covers missing hardware, both profiles, mpv inhibition, a rejected first restore, retry and one unchanged five-minute lock timer.
- **Installation** — Verified the four packaged binaries against the release build and the installed copies. All 14 package entries passed verification. Plasma’s session file was unchanged. Retained [release 14 for rollback](2026-12-21-trial-entry.md). The maintainer tested the release on the disposable login. A fresh sign-in to the upgraded trial was outside this check.

## Follow-up

The [HDMI pass](../tracking/SECOND-DISPLAY.md) is queued. Multiple backlight providers, external brightness and cross-vendor behavior remain unverified. River advertised output power management v1. Test a reversible screen-off cycle separately before exposing that choice. Automatic sleep remains a later independent control.
