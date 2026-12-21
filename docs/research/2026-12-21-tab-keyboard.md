# W26 · Keyboard input after a tab drag

**2026-12-21 · [M3](../../ROADMAP.md) · [Q5](../QUALITY.md) · [Placement results](2026-12-21-tab-displays.md)**

**Keep the browser limitations visible and stop here for now.** Both tab issues occurred with one virtual keyboard connected throughout each trial. Creating a new input device per key cannot be the sole explanation. Keep [upstream River](../decisions/0001-compositor.md) and [window focus policy](../decisions/0006-new-window-focus.md) unchanged.

- **Firefox on detachment.** In a missed case, the new window receives the keyboard and the browser receives the key, but the page remains blurred and its title stays unchanged. Repeating window focus requests cannot guarantee page focus.
- **Chrome on reattachment.** The detached window closes while the button is still down. The manager requests focus on the survivor. The keyboard leaves the old surface without entering the survivor. See the [grab sequence](2026-12-20-tab-focus.md) and [earlier standard keyboard probe](2026-12-20-browser-tabs.md).
- **Recovery.** Press Super+T, verify the selected browser and press Enter. Check the text before retyping a missed letter. This recovered typing and preserved both tab markers in every completed scripted case that needed it.
- **Alt+Tab.** Windowed Firefox can still open its menu on Alt release. Press Escape again. The [existing cancellation comparison](2026-12-20-browser-alt.md) explains why swallowing Alt would also break deliberate menu access.

River’s [management protocol](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) has no browser drop completion event, confirmation of client keyboard delivery or indication of page focus. A timed focus change after ordinary window closure risks interrupting unrelated typing. Revisit on browser or River updates, a reliable new signal, failed recovery or a report of lost edits.

## Scripted checks

The numbers below count cases needing explicit recovery after detachment in Firefox or after reattachment in Chrome. Each column is a separate set of runs. All Firefox reattachments and Chrome detachments accepted their first probe.

| Setup | Firefox per key | Firefox continuous | Chrome per key | Chrome continuous |
|---|---:|---:|---:|---:|
| Virtual displays, software rendering | 2/2 | 2/2 | 2/2 | 2/2 |
| Virtual displays, Intel rendering | 2/2 | 2/2 | 2/2 | 2/2 |
| Physical laptop and HDMI, Intel rendering | 0/1 | 0/1 | 1/1 | 1/1 |

The paired runs used the [W25 browser versions](2026-12-21-tab-displays.md) and separate offline profiles. The virtual outputs used 100% and 125%. On the dedicated laptop the release build used the built-in 1920 × 1080 screen at 125% and the 3840 × 2160 HDMI monitor at 200%. All physical display runs used Intel Iris Xe, Mesa 26.3.2, River 0.5.2 and wlroots 0.20.3. These small samples establish reproducibility. They cannot measure how often this happens in ordinary use.

## Physical keyboard

The first hand drag left the exact moment of reattachment uncertain, so it is excluded. In the controlled repeat, a scripted pointer moved **Move me** to HDMI and back. The taskbar went from one browser window to two and back to one. Captures showed **Move me** selected beside **Stay here** with X at zero. The tester then pressed X once on the laptop keyboard without clicking.

| Browser | X after reattachment | Recovery |
|---|---|---|
| Firefox 162.0.1 | 1 | None needed |
| Google Chrome Stable 159.0.8154.112 | 0 | Scripted Super+T, Enter, then R gave R = 1 and X = 0. |

This was one trial per browser. It confirms that a real key can be missed in Chrome. It leaves the physical first key after Firefox detachment unverified. The assisted session used the same three counters as the [offline page](../../scripts/tests/tab-keys.html) with simplified instructions. The disposable console sessions ended normally and the previous desktop resumed.

## Regression checks

Both laptops passed `./scripts/check-session --gtk` and `./scripts/check-f04` with 120 unit tests, 83 live session cases and 32 panel cases. The suites overlap on 22 panel cases. The `switch-firefox` and `switch-chrome` cases in [check-apps](../../scripts/check-apps) confirmed the windowed Firefox Alt+Tab limitation on both machines. Shift+Escape while holding Alt and fullscreen cancellation worked directly, as did Chrome. These cancellation checks used scripted input.

## Reproduce the comparison

Follow [Build and test](../DEVELOPMENT.md). Use fresh profiles and idle systems. Keep both outputs in the same positions between trials. Reverse the order of the drivers for the second pair.

```sh
./scripts/check-apps tabs-display-firefox
./scripts/check-apps tabs-keyboard-firefox
./scripts/check-apps tabs-display-chrome
./scripts/check-apps tabs-keyboard-chrome
```

The [existing cases](2026-12-21-tab-displays.md) call wtype per key. The new cases use [app-switch](../../crates/evergreen-test-support/examples/app-switch.rs) with a US layout and the same virtual keyboard from before the editor opens through browser teardown. The [browser driver](../../scripts/tests/applications.py) checks for a Q release at Linux keycode 16 and rejects virtual keyboard creation, destruction or a new keymap during the tab sequence.

Two initial Firefox runs with the persistent keyboard missed unrelated checks for newly opened pages, one on Beta and one in the Gamma popup. The new driver sent input earlier. It now matches the wtype control's 100 ms delay before each letter and Super shortcut. Key press duration and process startup still differ. A missed letter is never retried to claim a first-key pass.

Both variants match the browser's keyboard enter to the window that published Alpha's title. They check page focus and require a title change on the expected River window. A keyboard enter alone cannot establish that a web page received input. The existing two-second probe still distinguishes a blurred Firefox page from a missing keyboard enter in Chrome. A recovery keeps the **DEGRADED** result. Wrong targets, missing edits and failed recovery fail the test.

## Repeat by hand

Use a [dedicated console](2026-12-19-physical-console.md), disposable profiles and local copies of [tab-keys.html](../../scripts/tests/tab-keys.html). Open the file twice per browser. Append `?stay` to the first URL and leave that tab in place. Use the second tab for the drag.

1. Drag **Move me** to the second screen, release and press Z once without clicking.
2. Drag it back beside **Stay here**. Once both tabs share one strip and the extra window closes, press X once without clicking.
3. If X missed, press Super+T, verify the browser is selected and press Enter. Press R once. Check the counters in both tabs.

The page counts only Z, X and R on that page. It ignores auto-repeat and shortcut modifiers. Reload to clear it.
