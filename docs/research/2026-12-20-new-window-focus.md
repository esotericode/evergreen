# H01-F · New windows come to the front

**2026-12-20 · M3 · [Decision 0006](../decisions/0006-new-window-focus.md)**

## Reproduction

On the W03 console at 125%, launching more programs left the first task active as the count grew from one to three. The manager deliberately placed new windows beneath current work under [B07-R](2026-12-19-session-review.md). Tests selected each new task before trying to use it.

The new [overlap test](../../crates/evergreen-session/tests/private.rs) failed on the W03 manager at `31f87a8` with `count=2 focus=1`. Two independent `wev` windows share the same identity. The second must receive a key and pointer entry over the overlap without a click. Close it with Alt+F4 and check that the first receives the next key.

## Repeat on private outputs

Follow [Build and test](../DEVELOPMENT.md) for dependencies, GPU selection and the optional permission sandbox. The [frame cases](../../crates/evergreen-panel/tests/support/frames.rs) also open dialogs of active and background windows and a new independent window during a drag.

```sh
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-f01
./scripts/measure-session smoke
for app in kwrite firefox chrome; do
    ./scripts/check-apps "launch-$app" || exit 1
    ./scripts/check-apps "quick-$app" || exit 1
done
./scripts/check-apps quick-dolphin
./scripts/check-apps reuse
```

Software and GPU runs passed formatting, Clippy, locked builds, 100 unit tests, 61 session cases, 24 panel cases and one permission case. The session script also runs 14 of the panel cases. The test laptop used `--sandbox` for permissions. The switch smoke check passed from the new initial focus.

All 23 [application cases](../../scripts/tests/applications.py) passed on both paths. The seven launch cases above opened three windows each at 125%, replaced the panel after the second, and required each new window to become active without a task action. KDE System Monitor acknowledged eight requests to its existing instance while typing stayed in KWrite. The remaining cases were `walkthrough-firefox`, `walkthrough-chrome`, `documents`, `profiles`, `chrome`, `snap-firefox`, `snap-chrome`, `tray`, `panel`, `panel125`, `manager`, `recover`, `river`, `bus` and `panel-limit`.

## Built-in display

A separate unprivileged [console session](2026-12-19-session-review.md) used the release build on Arch Linux at 1920 × 1080 and 125% with Rust 1.100.1, River 0.5.2 and Mesa 26.3.1. Input was scripted on the physical display.

1. Use Alt+F1, search for KWrite and press Enter. Open Firefox with Super+2. Use the menu for Google Chrome and then another KWrite window.
2. After each launch, check the active task indicator and manager focus. Both advanced from the first task to the fourth with no task selection.
3. Press Alt+F4 four times. Focus returned through Chrome, Firefox and KWrite, then cleared. The private session exited normally.

KWrite 26.12.0, Firefox 162.0.1 and Google Chrome 159.0.8154.112 passed. River logged a frame warning at each browser startup. No busy display commits were recorded. The console run checked focus reports and taskbar pixels. The private overlap test checked stacking and key delivery. Existing browser link targets and behavior across workspaces remain [separate checks](../COMPATIBILITY.md).
