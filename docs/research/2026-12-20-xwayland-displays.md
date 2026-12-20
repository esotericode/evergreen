# W17 · Keeping a save prompt with its document

**2026-12-20 · [M3](../../ROADMAP.md) · [Q5 and Q6](../QUALITY.md)**

## What went wrong

A KWrite X11 save prompt opened centered over its document. Super+Shift+Right moved both windows to a smaller display. The prompt still had focus and accepted Escape, but on the laptop it had slipped to the document’s bottom-right corner. The [manager](../../crates/evergreen-wm/src/outputs.rs) translated each window by the change in display origin and then fitted it independently. The larger document needed a bigger correction.

The private test measures the offset from the document content origin to the prompt content origin in logical pixels. A size check and a typing check alone both missed this problem.

| Private test step | Expected offset | Reproduced before correction | Final result |
|---|---|---|---|
| Transfer from 1280 × 720 to 1024 × 576 | 143, 178 | 143, 200 on the merged tree | 143, 178 |
| Remove the secondary and shrink the primary work area to 1024 × 532 | 143, 178 | 143, 222 with only the shortcut fixed | 143, 178 |

## Placement rule

When a floating document and its dialogs can fit together, move all of them by the smallest common correction. This preserves the position chosen by the application or the user. The manager intersects the allowed shifts after accounting for each title bar and border. On removal, each displaced family is handled separately. Nested dialogs are visited iteratively.

A snapped, maximized, fullscreen or unsettled window still uses its own placement rules. If the group cannot fit as a whole, each member is fitted separately. A [pointer drag](2026-12-20-free-drag.md) still follows the grab. The [manager recovery path](2026-12-20-display-recovery.md) is separate from a running manager handling an unplug.

## Repeat with private displays

Follow the [application prerequisites](../DEVELOPMENT.md). Use a River build with XWayland, xterm, KWrite, wlr-randr with JSON and custom modes, and the standard keyboard layouts. Choose the intended GPU with `EVERGREEN_TEST_RENDER_NODE` or unset it for software rendering.

```sh
./scripts/check-apps xwayland
./scripts/check-apps xwayland-unplug
./scripts/check-apps save-as-unplug
```

The [offline fixture](../../scripts/tests/applications.py) extends the [W12 X11 workflow](2026-12-20-xwayland.md) and shares the output controls with the [native Save As check](2026-12-20-save-as.md). The normal desktop still starts River with XWayland disabled.

1. Use a native KWrite document on workspace 1. Snap, restore and switch to an X11 terminal. Verify three lines typed across workspaces. Close the terminal and return to workspace 1.
2. Open an X11 KWrite document, edit it and request close. Confirm River reports the correct parent. Switch away and select the owner from the bar. Send the resumed save prompt to workspace 2 and follow it.
3. Enable a virtual 1280 × 720 output at 125% and 75 Hz to the right. Move the pair with Super+Shift+Right. Check frame bounds, the focused task and a sample of the painted active title before removing the output.
4. Disable the secondary. In the private test, simultaneously change the primary from 100% to 125% at 60 Hz. Check the same offsets and sizes above the surviving bar, then restore the scale. Require one frame request per window and no replacement nodes during transfer or recovery.
5. Press Escape. Check the editor’s active title and save one more character. The X11 document must contain `abOriginal` and the native document `acOriginal`, each with a newline. Check process, directory and X11 socket cleanup.

## Physical display

The test laptop ran Linux 7.3.9-1-cachyos, Intel Iris Xe with i915, Mesa 26.3.1, River 0.5.2, XWayland 26.1.0, xterm 414, KWrite 26.12.0, Qt 6.12.1 and wlr-randr 0.5.0. The release build used the [dedicated console](2026-12-19-physical-console.md) and the isolated [W12 setup](2026-12-20-xwayland.md) with [one virtual neighbor](2026-12-20-display-changes.md). The built-in 1920 × 1080 display ran at 59.999 Hz. Leave its scale fixed during each removal and adjust the test coordinates to its logical size.

All three runs at 100%, 125% and 200% passed. Before the correction, the 100% run returned the save prompt to x=666, y=448. It now returns to x=523, y=270, centered over the document. The captures show one title bar per window and all three prompt actions. Text inside the scaled X11 client looked softer than the Evergreen title. KWrite again reported a queued notification during shutdown. There were zero River frame deadline warnings in each final display run. The original console returned and the test X11 socket disappeared.

Only the built-in screen was physical. Input was scripted. The virtual output exercises reported scale and refresh changes. A physical dock, cable removal, presentation timing across two panels and hands-on input remain unverified.

## Regression results

The new removal case passed five consecutive runs on Intel and five with software rendering, all with zero River frame deadline warnings. Both X11 cases ran on the dedicated laptop. The software comparison for the other cases ran on the primary laptop.

Both paths passed formatting, Clippy with warnings denied, locked builds, 120 unit tests, 82 live session tests, 30 panel tests, permissions and the measurement smoke check. Twenty panel tests overlap. The laptop GPU run used `--sandbox` for permissions. Three new geometry tests cover shared movement, mixed frames and fallback when a single shift cannot work.

To repeat the 15 application cases, choose the renderer as above and run the following from the repository root.

```sh
set -e
for name in xwayland xwayland-unplug save-as-unplug save-as documents drag-preview \
    dialog-firefox dialog-chrome switch-firefox switch-chrome snap-firefox snap-chrome \
    fullscreen-firefox fullscreen-chrome maximize-kwrite
do
    ./scripts/check-apps "$name"
done
```

All 15 completed on each renderer. Firefox 162.0.1 needed the [second Escape](2026-12-20-alt-tab.md) after cancelling Alt+Tab in a window. The Google Chrome 159.0.8154.112 switching check passed directly. The Intel browser cases each logged one River frame deadline warning.
