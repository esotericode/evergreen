# W03 · Drag to snap on one display

**2026-12-20 · [M3](../../ROADMAP.md) · [Q4 placement](../QUALITY.md)**

Drag a title or hold Super and drag with the left button. The [preview](../../crates/evergreen-wm/src/decorations/preview.rs) shows the outside of the frame that will fit above the panel. A two-pixel blue outline and light tint leave the application visible. The preview takes no input. Release applies the same [placement](../../crates/evergreen-wm/src/geometry.rs) as [keyboard snapping](2026-12-20-snapping.md) or [maximize](2026-12-20-maximize.md). Super+Down restores the original floating rectangle.

The [pointer rules](../../crates/evergreen-wm/src/pointer.rs) require four logical pixels of movement. Enter within eight pixels of the left, right or top of the work area. Stay on that edge until the pointer is at least 16 pixels away to tolerate small reversals near a corner. On direct entry the nearest edge wins, with the top winning ties. Leaving the work area clears the outline. If the target violates the application's size hints, continue moving normally. The thresholds still need hands-on review.

## Repeat on a private output

Use the [development setup](../DEVELOPMENT.md) with and without `EVERGREEN_TEST_RENDER_NODE`. Both paths passed.

```sh
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-apps drag-preview
./scripts/check-apps snap-firefox
./scripts/check-apps snap-chrome
./scripts/check-apps maximize-firefox
./scripts/check-apps maximize-chrome
./scripts/check-apps maximize-kwrite
./scripts/check-apps resize-title
```

- The [frame tests](../../crates/evergreen-panel/tests/support/frames.rs) sample the border, tint and adjacent pixels. They cover both kinds of title, changes of side, top placement, restoration, moving away, a fixed-size client and cancellation on Escape, exclusive layer focus or a scale change.
- The [KWrite case](../../scripts/tests/applications.py) holds the title at the left edge, withdraws, moves to the right and releases. It checks the original dimensions before release, then the new frame and exact restore. At 100%, 125% and 200% on a 1280 × 720 output, right-side content measured 632 × 636, 504 × 492 and 312 × 276.

## Two timing failures

**Restoring after a late redraw.** In a software run Firefox needed about 250 ms to answer a restore. At the first deadline River repeated 1280 × 676. Applying that size clamped the window to x = 0 and discarded the saved x = 76. When 1204 × 676 arrived it stayed at the left edge. A live test withholding the client's redraw for 250 ms reproduced the loss after dragging to maximize. The manager now preserves the origin through repeated old dimensions, accepts the first changed size including rounding, and finishes a position-only change immediately. It sends no retry requests. The regression test and ten consecutive Firefox runs passed. The injected stall can produce expected River frame warnings. The earlier physical Firefox timeout at 125% lacks a trace to establish the same cause.

**A missing virtual click.** The [maximize and recovery case](../../crates/evergreen-session/tests/private.rs) failed 17 of 20 isolated GPU runs. A server trace showed the first press arriving before the replacement panel bound its pointer. Only the release reached it. Creating the virtual device at the start of the test left it available throughout replacement. All 20 repeats passed with one click each. Immediate input on a newly attached physical mouse remains untested.

## Dedicated display

Arch Linux, Rust 1.100.1 release binaries, River 0.5.2, Mesa 26.3.1, internal 1920 × 1080 display. Scripted input used an isolated unprivileged [console](../DEVELOPMENT.md) and disposable documents and browser profiles.

| Application | Gesture | Result |
|---|---|---|
| KWrite 26.12.0 | Drag an Evergreen title at 100%, 125%, 175% and 200% | Left, withdraw, right, Escape. Then release left, drag to right, drag to top and restore. Matched the starting position and size. |
| Firefox 162.0.1 and Google Chrome 159.0.8154.112 | Super and left drag inside the browser | Left width 960 at 100%. Both sides 768 at 125%. Left 548 and right 549 at 175%. |
| Both browsers at 200% | Move from top to either side | Top preview available. Both 480-pixel halves below the 500-pixel minimum. No side preview. Escape kept the floating size. |

The final console run recorded one River redraw warning during each browser startup. Counts stayed flat during placement and cancellation. There were no busy display commits.

At 175% the last physical row of the outline blended with the background. Sampling inside the border showed the intended blue. The taskbar started at the expected row. Changing from 125% to 100% while holding a right preview canceled the operation and left KWrite in the same logical position.

### Input to manager submission

At 125%, hold a KWrite title, show and withdraw one warm-up preview, then alternate left and right with a return to the center between entries. Leave 110 ms between motions. With server-side Wayland tracing limited to the test River, pair each virtual pointer motion into the edge with the first manager `render_finish` after five synchronized preview commits. Across 50 entries the median was 2.53 ms, nearest-rank p95 was 3.09 ms and maximum was 3.29 ms. The trace adds overhead. These timestamps measure a submission proxy only. They cannot establish physical presentation latency or a pass against the [two-refresh target](../QUALITY.md).

## Remaining checks

Try slow corner approaches and quick reversals with the touchpad. The current preview requires one seat, one output and the viewporter. Shared monitor edges and crossing behavior are still open. A client can round or decline the proposed size. No output-sized preview buffer is allocated.
