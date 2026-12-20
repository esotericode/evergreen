# B15 · Moving task buttons

**2026-12-19 · [M2](../../ROADMAP.md) · [Q1–Q3](../QUALITY.md) and [A1–A2](../COMPATIBILITY.md)**

Drag a window button onto a neighbouring task or across several tasks. A blue line marks the landing edge. Release to occupy that slot. The task menu offers Move left and Move right where a neighbour exists. Use Super+T and Shift+F10 to reach the same commands on a crowded bar. See the [interaction guide](../INTERACTIONS.md).

## Ordering and cancellation

The [manager](../../crates/evergreen-wm/src/panel.rs) keeps the ordered tasks. It shifts just the affected range and leaves window handles, stacking, visibility and focus history alone. Newly opened windows go last. The [panel](../../crates/evergreen-panel/src/tasks.rs) numbers duplicate labels in their current order. The numbers are visual aids. Each move names both windows by handle. A label edit can keep a drag valid. Changing the window set, order, focus or access cancels it. Leaving the row or returning to the source after leaving its button cancels without activating it.

The first fast drag test sometimes reached the other button without showing the insertion line. Waiting for a pressed frame hid the problem. The Iced shell adapter can supply a single cursor position for several events. The [task strip](../../crates/evergreen-panel/src/tasks/pointer.rs) now passes the position from each motion event to its mouse areas in sequence. The test moves immediately after pressing. Five consecutive runs passed on Intel before the destination-loss check was added.

Build the [private channel and recovery protocols](../ARCHITECTURE.md) together. The panel receives the order from the manager after replacement. With manager recovery enabled, a [checkpoint](../../crates/evergreen-state/src/layout.rs) records River identifiers and rectangles in task order. The new manager places its nodes before applying that order to matched windows. A new session starts fresh. Drag works between visible buttons. Use the task menu to move across overflow pages. Moves are disabled if the manager has truncated the list at 1,024 windows.

## Built-in display

The dedicated Latitude 5520 ran CachyOS 7.3.9, Intel Iris Xe with i915, Mesa 26.3.1 and River 0.5.2. The binaries were built with Rust 1.100.1. Follow the [physical console procedure](2026-12-19-physical-console.md) with an unprivileged test login, the private display and temporary home. Run once with the default layout and once with `EVERGREEN_TEST_RTL=1`. Use the [tray service](../../crates/evergreen-session/tests/fixtures/tray.py), including its stalled item, and the [GTK document fixture](../../crates/evergreen-session/tests/fixtures/tasks.py) with `2 --duplicates`. The display was physical. Input came from wtype and the [pointer helper](../../crates/evergreen-test-support/examples/app-pointer.rs). Each row passed in both layouts.

| Scale | Exercise | Observed result |
|---|---|---|
| 100% · 1920 × 1080 | Start a separate fixture with one differently named document. Drag the first duplicate to the third slot, type and drag it back. Close the extra fixture. | The active indicator followed the moved task. Document one received the key. |
| 125% · 1536 × 864 | Activate and minimize document two. Drag it to the first slot. Stop just the test panel. Restore from the replacement panel. | Document one kept focus while two stayed minimized. The first button restored document two and typing reached it. |
| 300% · 640 × 360 | Move document two by keyboard and drag it back. Replace the panel again, activate the tray item and click the second task. | Both buttons survived. The tray item activated once. Typing reached document one. |

Each run logged one River frame warning before the third task appeared. No additional warning appeared during the moves or panel replacements. Both sessions exited cleanly. Manual touchpad feel, sustained use and presentation latency remain open.

## Repeatable checks

Use the [development commands](../DEVELOPMENT.md) with a GPU render node and again without one for software rendering.

- The [session tests](../../crates/evergreen-session/tests/private.rs) move matching tasks by pointer and keyboard, move the fifth task through the overflow list and back, and check keyboard recipients. The hidden task remains in its new position across panel and manager replacement. Closing the destination during a held drag produces no extra action. The [direct panel case](../../crates/evergreen-panel/tests/support/state.rs) also submits stale revisions and missing destinations.
- The [offline cases](../../scripts/tests/applications.py) cover Firefox 162.0.1 and Google Chrome stable 159.0.8154.112 with separate profiles, plus KWrite 26.12.0 with and without the tray. Run `./scripts/check-apps` separately with `profiles`, `chrome`, `documents` and `tray`. At 125% and 200%, drag the active second button into the first slot. Neither client received another keyboard enter. Move back with Super+T and Menu. Only the original client regained focus. Clicking the two buttons reached the expected clients. The River warning count stayed unchanged across each pair of moves on both renderers.
- Formatting, Clippy, the locked build, 85 unit tests, 58 live session cases, 16 live panel cases and the permission case passed on both renderers. Seven panel cases overlap. Intel also passed the sandbox permission case, measurement smoke, the search syscall trace and all 21 offline cases including release search. The application cases used virtual outputs. For software testing with a private tool prefix, include the real tool binaries and libraries in the mounted prefix. Symlinks pointing outside it left grim unavailable in the initial run.

M2 remains open. Check application reuse separately from opening another window and review the remaining [physical input checks](../QUALITY.md).
