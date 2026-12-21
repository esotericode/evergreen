# W25 · Browser tabs across displays

**2026-12-21 · [M3](../../ROADMAP.md) · [Q5 and Q6](../QUALITY.md)**

## Placement

On `9f721c2`, dragging a tab from the laptop to the external monitor opened its window back on the laptop in both browsers. The [W09 rule](2026-12-20-display-changes.md) put new independent windows on the display with the taskbar. Super+Shift+Right moved the window to the intended display.

The [manager](../../crates/evergreen-wm/src/outputs.rs) now chooses the display containing the pointer when it first assigns a new independent window to an output. This uses the logical position reported in River’s [management sequence](../../crates/evergreen-wm/protocols/river-window-management-v1.xml). A detached tab arrives as an ordinary window. Using the same rule for all applications avoids guessing from titles, timing or browser identity.

A keyboard launch can therefore open on the other monitor if the pointer is there. A slow application can appear on a different screen if you move the pointer before its window is announced. The bar display remains the fallback for a missing or unusable position, a locked session, a manager pointer operation or an ambiguous seat. Existing windows keep their live output. Dialogs follow their parent. Removal and recovery still use the primary for a missing display. The [focus rules](../decisions/0006-new-window-focus.md) are unchanged.

## Two physical displays

The dedicated Intel Iris Xe laptop ran the release build with Linux 7.3.9-1-cachyos, Mesa 26.3.2, libinput 1.33.1, River 0.5.2, wlroots 0.20.3, KWrite 26.12.0, Firefox 162.0.1 and Google Chrome Stable 159.0.8154.112. The built-in panel ran at 1920 × 1080, 125% and 60 Hz. HDMI was immediately to its right.

| HDMI | Browser | Before, window on HDMI | After, window on HDMI | First key on detachment | First key on return |
|---|---|---:|---:|---|---|
| 3840 × 2160, 200%, 60 Hz | Firefox | 0/1 | 2/2 | 2/2 | 2/2 |
| 3840 × 2160, 200%, 60 Hz | Chrome | 0/1 | 2/2 | 2/2 | 0/2 |
| 2560 × 1440, 100%, 120 Hz | Firefox | 0/1 | 2/2 | 1/2 | 2/2 |
| 2560 × 1440, 100%, 120 Hz | Chrome | 0/1 | 2/2 | 2/2 | 0/2 |

The last two columns cover the new build. Both tabs retained their markers in all eight runs. The second set of four also checked the exact keyboard surface against the browser's own Wayland trace. Inputs were scripted on the physical displays. Touchpad feel and dock removal remain untested here. Both browsers created a window only after release. Both console sessions exited normally.

**The keyboard issues remain.** In one Firefox run the detached surface received keyboard enter and the probe reached the browser. The page stayed blurred and its title did not change. At the same resolution another run succeeded. In Chrome the detached window closed while the mouse button was down. The surviving task looked active but received no keyboard enter or first key. These observations match [W22](2026-12-20-tab-focus.md). Press **Super+T**, check the intended task is outlined and press **Enter**. Check the text and retype any missed character. This recovered typing every time.

## How to repeat

Follow [Build and test](../DEVELOPMENT.md). Use software rendering and repeat with `EVERGREEN_TEST_RENDER_NODE` set to the GPU render node.

```sh
./scripts/check-apps tabs-firefox
./scripts/check-apps tabs-chrome
./scripts/check-apps tabs-display-firefox
./scripts/check-apps tabs-display-chrome
cargo +stable test --locked -p evergreen-session --test private -- --ignored display_reordered gtk_display
```

The first two cases exercise the existing workspace path. The added [application checks](../../scripts/tests/applications.py) use two 1280 × 720 logical outputs at 100% and 125%. Repeat on a [dedicated console](2026-12-19-physical-console.md) with disposable profiles and offline pages. Keep a separate recovery path.

1. Start on the display with the bar. Snap KWrite right and the browser left. Open the Alpha page, press T to open Beta and mark Beta with X.
2. Select Alpha, drag it across the seam and release over the other display. Check the entire window lands there without a transfer shortcut. Before clicking or reselecting, check the active task, keyboard enter, page focus and a single letter. A missed probe is recorded separately from recovery.
3. Maximize on the external display and mark Alpha with Y. Drag the tab back onto the original strip. Verify the original window kept its snap, the extra task disappeared and Alpha still shows Y. Check Q before any recovery.
4. Check the context menu and popup. Close Alpha with Ctrl+W. Verify Beta still shows X and accepts the next letter.

The [GTK case](../../crates/evergreen-session/tests/private.rs) failed on the old manager. It now opens a document on the monitor without the bar, moves the pointer away and verifies the save prompt stays with its owner. Escape returns typing to the document. In the initial physical comparison the runner read a prior editor's geometry on reuse of the console. Restricting the lookup to the current run fixed the check. The table includes only completed browser runs.

Both laptops passed formatting, Clippy with warnings denied, the locked build, 120 unit tests, 83 live session tests, 32 live panel tests, the permission test and measurement smoke. The Intel run used the sandboxed permission check. The new GTK case also passed three focused repeats on the primary laptop.

The expanded [application suite](../../scripts/check-m3) completed 22 workflows on software rendering (18 direct, four recovered) and 28 on Intel with `--full` (21 direct, seven recovered). Both runs needed recovery for windowed Firefox Alt+Tab cancellation and both Chrome tab cases. Software also needed recovery at Firefox detachment across displays. Intel ran the four additional [viewer and guest cases](2026-12-20-m3-exit.md) that needed recovery. No workflow was left incomplete.
