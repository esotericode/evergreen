# Current status and handoff

**2026-12-23 · [M4](ROADMAP.md) in progress · [L37 · UI audit](docs/research/2026-12-23-ui-consistency.md) in [PR #46](https://github.com/esotericode/evergreen/pull/46) · [L38 · Power page](docs/research/2026-12-23-session-actions.md) on `feat/l38-session-actions` · L36 ready**

The test laptop has **Evergreen (Trial) 0.1.0-20** from `462edac` on `ui/consistency`. All 23 installed files passed verification. Release 19 (`5c2adcb`) is available for [rollback](docs/research/2026-12-21-trial-entry.md). L31–L35 merged in [PR #43](https://github.com/esotericode/evergreen/pull/43). The [progress log](docs/tracking/LOG.md) records the work and dated test reports.

## Resume here

**L37 · Judge the new look.** Sign in to the trial. The [audit report](docs/research/2026-12-23-ui-consistency.md) lists what changed in Start, the taskbar and Settings. The maintainer merges [PR #46](https://github.com/esotericode/evergreen/pull/46).

**L38 · Try Power on the laptop.** Start → **Power** offers Sleep, Sign out, Restart and Shut down. The [report](docs/research/2026-12-23-session-actions.md) covers the design and the private tests. The branch builds on L37 and merges after it. Trial release 20 does not include it. Build and install a new release while signed out, then:

1. Leave an unsaved KWrite document open and choose **Restart**. Expect its save prompt and a notice that the restart was cancelled.
2. Choose **Sleep**, wake the laptop and unlock. Expect the same windows.
3. Close everything, then try **Sign out**, **Restart** and **Shut down** once each.

**L36 · Add output volume and mute keys.** Start from the integrated code on a work branch. Read [AGENTS.md](AGENTS.md), the [interaction guide](docs/INTERACTIONS.md) and [design checklist](docs/QUALITY.md). Follow the [build and audio test instructions](docs/DEVELOPMENT.md) and run the existing baseline.

```sh
./scripts/check-apps volume
```

Expect `PASS volume` for keyboard and pointer adjustments, mute and output changes on virtual devices. Keep unattended tests off real speakers.

- Review the [key bindings](crates/evergreen-wm/src/shortcuts.rs), [brightness meter](crates/evergreen-panel/src/feedback.rs), [audio worker](crates/evergreen-panel/src/audio.rs) and [tray volume control](crates/evergreen-panel/src/volume.rs). Keep the current app focused. Show the confirmed level on the active output.
- Extend the [isolated volume test](scripts/tests/volume.py) for one mute toggle per press, held keys, replacement or loss of the output during repeat, and immediate typing. Check the lock boundary, the existing popup and recovery after the audio service returns.
- Prefer the test laptop’s GPU. Use disposable sessions and synthetic data. Keep the dedicated trial home intact, sign out before upgrading, retain the previous package and keep Plasma available. Ask the operator to set a comfortable level before audible checks.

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

- `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` cover 206 unit tests, one private provider test, 103 live session cases (76 without GTK), 37 live panel cases and one permission case. Twenty-seven panel cases overlap. Add `--sandbox` to F01 where supported.
- `./scripts/check-apps --locks` covers 54 isolated lock, idle, display, sleep, power and login-switch cases. `./scripts/check-apps recovery-window` checks two manager replacements and three panel restarts over a minute. These checks use isolated sessions. The [L02 input check](docs/research/2026-12-21-locked-recovery.md) now waits for KWrite to observe Super release before measuring locked input.
- [Browser and editor checks](scripts/check-m3) cover 22 cases, or 28 with `--full` on a prepared KVM host. Report first-attempt failures separately from successful recovery.
