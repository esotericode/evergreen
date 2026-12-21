# W21 · The first key after cancelling Alt+Tab

**2026-12-20 · [M3](../../ROADMAP.md) · [Q5](../QUALITY.md)**

In windowed Firefox, cancelling a forward switch can leave the browser menu active. Release Alt and press Escape again to dismiss it. In scripted checks, pressing **Shift+Escape while still holding Alt** avoided the menu. Release both modifiers before typing. This is an existing behavior on the tested layout. Evergreen did not add a shortcut or change a browser preference.

## Physical keyboard

The [dedicated console](2026-12-19-physical-console.md) ran a release build on the built-in 1920 × 1080 display at 125% with the laptop keyboard, River 0.5.2 and temporary browser profiles. The operator tested the first letter with an offline counter. The [reusable page](../../scripts/tests/alt.html) also includes the Shift+Escape comparison for future runs. Open the file locally in each browser. Keep both windows open so Alt+Tab has two tasks.

1. Click in the page and press Z. Check that the counter advances by one.
2. Hold left Alt. Tap Tab, then Escape. Release Alt and press Z once. If the counter stays put, check for the browser's menu bar. Dismiss it with Escape and try Z again.
3. Tap Alt by itself and observe the menu. Dismiss it. Repeat step 2 with Shift+Escape, then repeat the original test in F11 fullscreen.

| Physical keys | Firefox 162.0.1 | Google Chrome stable 159.0.8154.112 |
|---|---|---|
| Escape in a normal window | Needed a second Escape | First Z counted |
| Escape in fullscreen | First Z counted | First Z counted |
| Alt alone | Showed the browser menu | No separate observation recorded |

Shift+Escape was tested with scripted input only. Check it by hand on the target keyboard, especially if Alt+Shift has another binding.

## Why the menu opens

The [switcher](../../crates/evergreen-wm/src/switcher.rs) leaves focus in the original application until the user commits. The [River XKB bindings](../../crates/evergreen-wm/protocols/river-xkb-bindings-v1.xml) consume Tab when the binding fires. While previewing, `ensure_next_key_eaten` consumes the next unbound non-modifier press, including Escape. The browser has already received Alt down. In the ordinary cancellation case it receives Alt up with no intervening Tab or Escape. The key sequence matches a standalone Alt tap.

The Firefox menu shifted the top of the test page from row 85 to 129 in both cases on the private output. The browser received the Z press and release, but the page's title marker did not change. No keyboard focus transfer occurred. A second Escape restored the page. With Shift+Escape, the browser also saw Shift change and the page accepted Z. Chrome's page stayed at row 87 in the comparison probes.

Keep standalone Alt available. The current binding interface has no request to retract the delivered press or mark it as used by a later binding. Taking Alt globally would also intercept intentional menu access. Avoid moving focus away and back or sending extra input to the application. Preserve the [W06 acceptance criteria](2026-12-20-alt-tab.md) when retesting plain Escape on future browser or River versions.

## Automated coverage

Use the [application runner prerequisites](../DEVELOPMENT.md). Run these on software and on the intended GPU.

```sh
./scripts/check-apps switch-firefox
./scripts/check-apps switch-chrome
```

The [check](../../scripts/tests/applications.py) uses a single [US virtual keyboard](../../crates/evergreen-test-support/src/keyboard.rs) through the switch and the first page key. It checks the browser's private Wayland trace separately from the page's response. Multiple keyboard objects can report the same event, so the check counts each serial once. It rejects a focus departure, leaked Tab or Escape, or missing Z. Only ordinary forward cancellation in Firefox allows recovery, and only when the modifier sequence and visible page displacement match the standalone control. It still requires working input after dismissal and reports `DEGRADED`. Reverse cancellation and Shift+Escape must both deliver the first page key.

Four runs per browser per renderer completed on the Intel Iris Xe test laptop and the primary laptop with software rendering. In all eight Firefox runs the ordinary windowed case needed recovery. Both browsers accepted the first letter after Shift+Escape and reverse cancellation. KWrite 26.12.0 kept both edits through the save prompt and minimize checks. Two negative controls failed as intended when the test sent R in place of Z and when it omitted Shift from the alternative cancellation.

### Built-in display with scripted input

The release build also ran the counter page in separate console sessions at 100%, 125% and 200% on the Intel Iris Xe panel. To repeat, open a disposable KWrite document and the local page in one browser. In the test copy only, mirror each counter change into the page title so the test can verify the result. After ordinary cancellation, press Z exactly once. If the counter stays put, verify the Z press and release in the test browser trace, press Escape again and confirm the next Z counts. Repeat Shift+Escape three times, then reverse cancellation and fullscreen cancellation once each. Close the browser and repeat with the other one.

Shift+Escape delivered the first letter in all 18 trials across both browsers and all three scales. Reverse and fullscreen cancellation also worked directly. The ordinary windowed Firefox case needed the second Escape at every scale. These sessions used a scripted US keyboard. They returned to the original console.
