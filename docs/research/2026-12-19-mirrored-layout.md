# B13 · Mirrored launcher and taskbar

2026-12-19 · M2 · [Interaction rules](../INTERACTIONS.md) · [Test commands](../DEVELOPMENT.md)

Tested the B13 changes above `a8a3686` on the dedicated Latitude 5520 running CachyOS, Linux 7.3.9, Mesa 26.3.1, Intel Iris Xe, River 0.5.2 and Rust 1.100.1.

## Scope

Set `EVERGREEN_TEST_RTL=1` for the private launcher or the dedicated console check. The [session](../../crates/evergreen-session/src/main.rs) gives each panel the same explicit layout choice. Left-to-right remains the default. Installed translations, language detection and alternate keyboard layouts belong to M4.

The [direction helper](../../crates/evergreen-panel/src/direction.rs) puts controls in visual order and measures popup offsets from the starting edge of the bar. It converts the physical bounds Iced reports for a task button or strip before placing the menu. The manager's window order, shortcut indices, duplicate numbers and tray identities stay unchanged. Left and Right follow the screen for tasks and the tray. Up, Down, Home, End, page keys and text editing keep their existing meanings.

The [launcher](../../crates/evergreen-panel/src/launcher.rs) exchanges columns, reverses directional arrows and moves search to the starting edge. Icon artwork, text and key sequences keep their original orientation. Iced's vertical scrollbar stays on the right in both layouts. The preview does not mirror application content or window decorations. The current menu still lacks the future account, lock and power controls.

## A title that lost its beginning

At 640 logical pixels a [task button](../../crates/evergreen-panel/src/tasks.rs) showed a filename suffix and an ellipsis with no Arabic word. At 125% only part of the word survived. The same text was intact in the task list. Right-aligning the full-width paragraph pushed glyphs outside the clipped area. Aligning a container around the shaped word fixed both sizes. The single-line task menu heading now also uses middle shortening for long names in either direction.

The [mixed-title fixture](../../crates/evergreen-session/tests/fixtures/tasks.py) can give the second document the short title **تقرير**. The new live test measures lettering inside the active button after selecting that document. Restoring the original full-width alignment reproduced the failure on Intel. The corrected build passed on Intel and software.

## Physical display

Used the [dedicated console procedure](2026-12-19-physical-console.md), debug builds, synthetic documents and virtual keyboard and pointer input on the built-in 1920 × 1080 display. Eight GTK windows and ten status items included a tray owner that withheld replies. Captures came from the test session only.

| Scale | Observed behavior |
|---|---|
| 100% | The right-hand launcher stayed above its button on home and search. Super+T, Left and Enter selected document two. The next test character reached it. Quick launch stayed separate from eight visible task buttons. |
| 125% | The right-click menu lined up with its button and preserved the numbered filename ending. The tray popup opened at the left. Left moved to the adjacent hidden icon and Enter activated the expected owner. |
| 300% (640 × 360 logical) | Two task buttons and a count of six fit. Clicking the count selected the first hidden document. End and Enter reached document eight. The last partial tray row started at the right. The replacement panel restored all eight tasks, the selected document and tray registrations. Clicking the bottom left corner twice returned typing to document eight. |

The final console run logged one River frame deadline during setup and another during exit. The wrapper returned zero and the original console resumed. Hands-on keyboard, touchpad and presentation checks remain open.

## Repeatable checks

The two [private session cases](../../crates/evergreen-session/tests/private.rs) check the launcher at 100%, 125% and 200% on a 1280 × 720 virtual output and exercise the crowded bar at 640 logical pixels. The first trial exposed two test mistakes. A scale change can show the previous tray capacity briefly, and rounding logical coordinates can skip a single physical pixel in the divider. The checks now wait for the new bar and inspect the physical pixels around the expected divider. Both cases passed with Intel and software rendering.

Keep [Q3](../QUALITY.md) open for manual use. Repeat with real translations and input methods in M4. The next M2 check combines application identity, late changes and recovery on the complete bar.
