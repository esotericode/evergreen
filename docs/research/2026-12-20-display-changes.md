# W09 · Two displays and unplugging a window

**2026-12-20 · M3 · [Interactions](../INTERACTIONS.md) · [Q4–Q6](../QUALITY.md)**

## What changed

Moving the display with the bar to the right exposed a session failure. The [panel](../../crates/evergreen-panel/src/main.rs) stayed on its first connected output. The manager picked the leftmost one for every window and readiness report. In a private River session the panel restarted and reserved its space again, yet the launcher timed out waiting for the reservation and closed the session. The same restart now reports the correct 1280 × 676 work area, and the original application accepts typing.

The [manager](../../crates/evergreen-wm/src/outputs.rs) follows the full-width reservation for new independent windows, the default layer output and the launcher's area reports. Until that reservation appears it uses connection order. This assumes the development session's single bar. A second shell reserving space can make the choice ambiguous.

Each window stays on its live River output as positions change. Translate the floating position, pending move and saved restore point by the change in output origin. Recompute snapped or maximized dimensions in that output's work area. Match dialogs by the existing parent links. A disappearing output sends its windows to the surviving primary. Reconnecting it leaves the windows in place. A fullscreen window leaves fullscreen during transfer or loss of its output.

**Super+Shift+Left or Right** moves the focused window and its linked dialogs. A single display leaves these shortcuts available to applications. With two displays, a [drag](../../crates/evergreen-wm/src/pointer.rs) can span both until release. Drop on the target display. A shared edge stays open for crossing and an exposed edge can show the normal snap outline. Resizing stays on the original display.

## Repeat in private

Follow [Build and test](../DEVELOPMENT.md). Use GTK 4, PyGObject, grim, wev, wlr-randr and wtype. Run on software and repeat with `EVERGREEN_TEST_RENDER_NODE` pointing to the intended render device.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture display_reordered gtk_display
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-f01
./scripts/measure-session smoke
```

The four new [session tests](../../crates/evergreen-session/tests/private.rs) set `EVERGREEN_TEST_OUTPUTS=2` only on their own private launchers. They arrange two 1280 × 720 outputs with 125% on the left and 100% on the right.

| Case | Observed on both renderers |
|---|---|
| Restart the bar on the right | The manager and client survived. Maximizing on the left used 1024 × 576. A snapped half there measured 512 × 576 and became 640 × 676 when the left display went away. |
| Unplug the bar with a GTK save prompt open | Both windows moved together in each direction. Their distinct colors and the active task remained visible on the surviving display. No duplicate bar appeared on reconnection. Escape returned typing to the owner. |
| Drag a GTK window through the shared edge | A 400 × 260 window stayed under the pointer, went fullscreen on the destination and restored on removal. Maximizing afterward respected the bar. |
| Preview, cancel and snap | The outer edge showed an outline that cleared at the seam. Escape restored the original window. A second drag snapped on the destination. Super+Down restored the previous offset on that display. |

While testing repeated drags the synthetic GTK gesture sometimes ignored a new press. The client trace showed two presses with a pointer leave between them. River held the original grab and the release occurred outside the client. The [fixture](../../crates/evergreen-session/tests/fixtures/drag.py) now resets its gesture when handing off the move. It still requires the second client move request.

## Built-in screen and a virtual neighbor

A release build ran in a disposable, unprivileged text login on the 1920 × 1080 panel with River 0.5.2, Mesa 26.3.1 and Rust 1.100.1. The GPU and built-in screen were physical. The second output and pointer and keyboard input were virtual. Use isolated networking, fresh profiles and synthetic files, with independent console recovery as in [the hardware guide](../DEVELOPMENT.md).

For this comparison only, a temporary River wrapper in the test login added `headless` to the usual `drm,libinput` backends and set `WLR_HEADLESS_OUTPUTS=1`. Confirm the real panel is enabled, owns the bar and has working input. Keep that panel enabled throughout. No change to the normal console launch path is required.

1. Place the virtual 1280 × 720 output at 0,0 with scale 1. Place the built-in display at 1280,0 with scale 1.25. A maximized KWrite 26.12.0 document had 1528 × 780 content above the bar. Super+Shift+Left moved it to 1272 × 680 on the virtual display.
2. Edit, press Alt+F4 and transfer the save prompt in both directions. Turn off the virtual output and set the surviving display's origin to 0,0. The owner and prompt were both visible. Reconnect the virtual output, cancel, type and save. The exact file contents included both edits.
3. Drag a KWrite title across the seam. The outline appeared at the outer left edge and cleared on the way back. Escape returned the 640 × 480 document to its original location. Repeating the drag and releasing snapped it to 632 × 680 content. Restoring kept the same offset on the new display, including after removal.
4. Repeat independently with Firefox 162.0.1 and Google Chrome stable 159.0.8154.112. Move the maximized browser to the virtual display, type on the local page and enter fullscreen. Remove that output. Both returned to the built-in display maximized at 1536 × 820 above the bar and accepted typing. Snap right and reconnect the virtual neighbor. Both stayed on the built-in display at the correct 768 × 820 size and accepted another key.

The console runs exited through the confirmation shortcut. KWrite logged no River frame deadline warnings in these checks. Each browser run logged one.

## Still open

Repeat with a physical second display, mixed refresh rates, dock and cable removal and hands-on pointer input. Only the virtual output was disabled on the laptop. The private tests cover removing the bar's output. The launcher can replace a panel in this arrangement. [Manager recovery](../../crates/evergreen-wm/src/recovery.rs) still requires a single output for a valid checkpoint. Stored display settings, multiple seats, XWayland and a session with every display disabled remain unverified.
