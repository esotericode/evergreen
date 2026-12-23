# Current status and handoff

**2026-12-23 · [M4](ROADMAP.md) in progress · L37 and L38 merged · [L36 · Volume keys](docs/research/2026-12-23-volume-keys.md) on `feat/l36-volume-keys` · L39 next**

The test laptop has **Evergreen (Trial) 0.1.0-20** from `462edac`. All 23 installed files passed verification. Release 19 (`5c2adcb`) is available for [rollback](docs/research/2026-12-21-trial-entry.md). L31–L35 merged in [PR #43](https://github.com/esotericode/evergreen/pull/43), L37 in [PR #46](https://github.com/esotericode/evergreen/pull/46) and L38 in [PR #47](https://github.com/esotericode/evergreen/pull/47). The [progress log](docs/tracking/LOG.md) records the work and dated test reports.

## Resume here

**Try the merged work on the laptop.** Trial release 20 has the [new look](docs/research/2026-12-23-ui-consistency.md) only. Build and install a new release while signed out. Then:

1. Leave an unsaved KWrite document open and choose **Start → Power → Restart**. Expect its save prompt and a notice that the [restart was cancelled](docs/research/2026-12-23-session-actions.md).
2. Choose **Sleep**, wake the laptop and unlock. Expect the same windows.
3. Tap each [volume key](docs/research/2026-12-23-volume-keys.md) once at a comfortable level. Expect one 5% step or one mute change for each tap.
4. Close everything, then try **Sign out**, **Restart** and **Shut down** once each.

**Check Restore under load.** `./scripts/check-apps buttons-breeze-firefox` fails in [most runs](docs/research/2026-12-23-volume-keys.md) when six copies run together, also before L36. Firefox does not return to its earlier size after Restore. Find out whether the desktop or the test is at fault.

**L39 · Show notifications.** Applications cannot tell the user anything yet, so a finished download or a new message goes unseen. Start with the design check in [AGENTS.md](AGENTS.md) and the [interaction guide](docs/INTERACTIONS.md). [0003](docs/decisions/0003-shell-platform.md) makes notifications part of the shell. Decide what stays visible after a notification leaves, how it behaves over a fullscreen window and what the lock screen hides.

- Own `org.freedesktop.Notifications` on the login’s bus before any application starts. With Plasma installed, an activation file for that name only waits for Plasma. Check whether a sender in Evergreen stalls on it today.
- Reuse the [notice surface](crates/evergreen-panel/src/feedback.rs) and the shared [theme](crates/evergreen-settings/src/theme.rs). A notification must not take the keyboard.
- Prefer the test laptop’s GPU. Use disposable sessions and synthetic data. Keep the dedicated trial home intact, sign out before upgrading, retain the previous package and keep Plasma available.

## What works in the current trial

| Area | Evidence and remaining checks |
|---|---|
| L31–L32 · Power | The charger changed the active profile. [Dimming](docs/research/2026-12-22-idle-dimming.md) halved the backlight and touchpad motion restored it. After [screen off](docs/research/2026-12-22-screen-off.md), the touchpad woke the laptop to the green lock screen. River logged a lock-surface timeout while dark. |
| L33 · Automatic sleep | The [corrected build](docs/research/2026-12-22-automatic-sleep.md) slept for 33 seconds and stayed locked for 70 seconds after timed wake without suspending again. Check local unlock, the next edit and a fresh idle interval. All six Power delays default to **Never**. |
| L34 · App colors | The maintainer confirmed [Firefox and Google Chrome](docs/research/2026-12-22-app-colors.md) both followed Light and Dark live with visible controls. Dark is the default request. Apps can override it. |
| L35 · Brightness | Scripted keys changed the [physical backlight](docs/research/2026-12-22-brightness-keys.md) at 100%, 125% and 200%. A release 19 sign-in and actual Fn keys still need a hands-on check. Watch for a firmware double step. |

Earlier checks cover [speaker playback](docs/research/2026-12-22-trial-audio.md), [tray volume](docs/research/2026-12-22-tray-volume.md), [touchpad taps](docs/research/2026-12-22-touchpad.md), [title buttons](docs/research/2026-12-22-title-buttons.md), [repeated launches](docs/research/2026-12-22-window-cascade.md) and [Settings persistence](docs/research/2026-12-22-settings-login.md). Use **Choose image…** for custom wallpaper. Dropping a picture from Dolphin still fails.

## Keep open

- **Trial safety.** Use non-sensitive copies and save frequently. [Screen Lock](docs/research/2026-12-22-screen-lock.md) defaults to five minutes. Dark displays provide no privacy guarantee. Lock explicitly and wait for cover before switching users. [Rapid return](docs/research/2026-12-21-session-switch.md) can precede confirmation. A failed lock or fatal session error can cost unsaved work. See [security](docs/SECURITY.md) and [known limits](docs/LIMITS.md).
- **Hardware.** Batch physical HDMI checks in the [second-display session](docs/tracking/SECOND-DISPLAY.md). A multi-device dock is still untested. Continue built-in and virtual output checks. Multiple touchpads and physical touchpad hotplug remain open.
- **Compatibility.** [M3 was accepted with exceptions](docs/research/2026-12-21-m3-compatibility.md). Recheck Chrome tab reattachment and Firefox Alt+Tab cancellation after relevant changes. Track [intermittent composition failures](docs/research/2026-12-18-floating.md) and sustained [frame delays](docs/research/2026-12-19-firefox-startup.md). Prefer 100% or 125% on Meteor Lake pending [uncommon-scale retests](docs/research/2026-12-22-settings-review.md).
- **M4 exit.** [Q8–Q10](docs/QUALITY.md) remain open. Further work includes Wi-Fi, Bluetooth, notifications, authentication prompts, desktop files and [portal consent and revocation in both browsers](docs/COMPATIBILITY.md). Keep [F05](LICENSE.md) open before external distribution.

## Regression checks

[Development guide](docs/DEVELOPMENT.md) · [GitHub workflow](.github/workflows/session.yml) · [Decision register](docs/decisions/README.md)

- `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` cover 208 unit tests, one private provider test, 103 live session cases (76 without GTK), 37 live panel cases and one permission case. Twenty-seven panel cases overlap. Add `--sandbox` to F01 where supported.
- `./scripts/check-apps --locks` covers 54 isolated lock, idle, display, sleep, power and login-switch cases. `./scripts/check-apps recovery-window` checks two manager replacements and three panel restarts over a minute. These checks use isolated sessions. The [L02 input check](docs/research/2026-12-21-locked-recovery.md) now waits for KWrite to observe Super release before measuring locked input.
- [Browser and editor checks](scripts/check-m3) cover 22 cases, or 28 with `--full` on a prepared KVM host. Report first-attempt failures separately from successful recovery.
