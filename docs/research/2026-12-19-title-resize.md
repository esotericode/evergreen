# S04-R1 · Keep title text stable while resizing

**2026-12-19 · M2 · [Window frames](../ARCHITECTURE.md)**

The visible desktop preview exposed a defect in the original [S04 frames](2026-12-18-frames.md). During a fast resize, Evergreen changed the destination width of a single image containing the title and close button. The compositor scaled the old lettering horizontally until the painter delivered a matching image. A check after pointer release missed the distortion.

## Correction

The [painter](../../crates/evergreen-wm/src/decorations/paint.rs) measures and draws a single line independent of window width. Its shared memory pool holds the title and a square close mark. The [manager](../../crates/evergreen-wm/src/decorations.rs) crops each in its own viewport. A solid strip fills the space between them. All three strips commit with the same River transaction. Keeping them adjacent avoids depending on the unspecified stacking order of [River decorations](../../crates/evergreen-wm/protocols/river-window-management-v1.xml).

The title stays anchored to the left and the close control follows the right edge. At fractional scale the manager rounds the output-relative left and right edges separately before selecting the pixels to display. Rounding the width alone left a one-pixel discrepancy when the left edge landed between physical pixels. The [input code](../../crates/evergreen-wm/src/decorations/input.rs) translates each strip’s pointer coordinates back to the full bar for drag, resize and close.

## Repeat the regression

Follow [Build and test](../DEVELOPMENT.md). Use an ordinary account with a private River session. Set the render node for the intended GPU and repeat without it for software rendering.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-panel --test river -- --ignored --nocapture frames::
```

The [live test](../../crates/evergreen-panel/tests/support/frames.rs) holds the bottom-right corner and checks the first screenshot it captures with each requested content width. It compares the visible prefix and close mark to their original pixels while the pointer is still down. It also checks that changing only width schedules no new title paint that reaches the display. The test includes widths from 132 through 135, widths too small for the label or spacer, and a return to 352. The output runs at 100% and 125%.

Before the fix the comparison failed twice at width 132. An intermediate version passed large steps but failed at 133 on the fractional output, including after moving the window one logical pixel. The final comparison passed with Intel graphics and software rendering. Hover, canceled and accepted close, client-drawn controls, decoration changes and a live scale change also passed.

## KWrite comparison

The extra stress run used KWrite 26.12.0 and Qt 6.12.1 with a synthetic `Draft.txt` in the offline [documents case](../../scripts/tests/applications.py). A temporary variant of the [pointer helper](../../crates/evergreen-test-support/examples/app-pointer.rs) held the right edge, moving it between widths 640 and 320 in steps of ten logical pixels, 10 ms apart. It made four round trips with 256 motion events. During the drag, repeated `grim` captures of a 220×32 area starting at the content’s left edge and 34 pixels above it were compared with the resting title. The stress loop was a separate experiment. The permanent regression above runs in CI.

| Build | Title samples differing from rest | River frame warnings in this case |
|---|---|---|
| `9566ed7` | 11 of 177 | 0 |
| With S04-R1 | 0 of 177 | 0 |

Both returned to the resting image on release. Samples cover only the captured area and times. They do not count displayed frames. This failure was reproducible without [browser startup warnings](2026-12-19-firefox-startup.md).

The tests used a ThinkPad T14 Gen 5, Intel Core Ultra 5 135U integrated graphics, i915, Mesa 26.3.2, CachyOS 7.3.9-1-cachyos, Rust 1.100.1 and upstream River 0.5.2. The KWrite runs verified GPU activity for River and the panel. The test display and input were virtual. A dedicated physical seat and mixed-scale outputs remain unverified. Applications that draw their own title bars retain control of their rendering.

## S04-R2 · Center the title line

The first resize check compared a moving title with its resting image on the same build. It missed a change in the resting position. At 100%, the same `Draft.txt` caption in KWrite moved down nine pixels between `9566ed7` and `fe2eb07`. The horizontal position stayed the same. The new paragraph drawing path took the provided point as the top of the line. Passing the bar’s midpoint there put the whole line too low.

Following [Grove](../design/README.md), keep the caption left aligned with a 12 logical pixel inset. Center its measured line height in the 36 logical pixel bar. This leaves room for accents and descenders while keeping the baseline independent of the letters in a particular title. The cropped region can still change while the user drags.

The extended [frame regression](../../crates/evergreen-panel/tests/support/frames.rs) checks the space above and below the title and close mark independently. It failed on the earlier renderer with 22 pixels above and four below the text. The corrected renderer passed the same command at 100% and 125% on Intel and in software. At 100% the KWrite caption matched the original resting capture exactly. All 175 title samples from a repeat of the rapid drag matched the corrected resting capture.

An extra check in the same private GPU environment opened five temporary KWrite documents at 100%, 125%, 150% and 200%. The names were `Draft.txt`, `DESIGN NOTES.txt`, `Typography and layout.txt`, `Été à Reykjavík.txt` and `Resize check.txt`. At each scale the shared KWrite suffix occupied the same rows across all five names. Its vertical center was within one physical pixel of the close mark. The full title’s ink naturally extended higher or lower depending on the letters.
