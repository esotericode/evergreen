# W04 · Fullscreen on one display

**2026-12-20 · M3 · [Interaction rules](../INTERACTIONS.md) · [Placement](../ARCHITECTURE.md)**

## What changed

The [window manager](../../crates/evergreen-wm/src/main.rs) now honors fullscreen for a focused window on a single display. On `84efac0` (the same tree as the merge at `7d03531`) the new live test timed out waiting for the client to receive fullscreen state. River needs both the [state notification and output request](../../crates/evergreen-wm/protocols/river-window-management-v1.xml). Exit restores the window and the visible bar together. An explicit move to a new task, a focused dialog or opening the launcher takes priority over fullscreen.

A second failure appeared when a client withheld its response on exit for 250 ms. River repeated the output size. Treating it as the restored window's size lost the saved position of (529, 280). The [geometry code](../../crates/evergreen-wm/src/geometry.rs) now recognizes the previous buffer and keeps the original target until a new size arrives. The same delayed client returned to (529, 280) at 320 × 200. The test deliberately crosses River's redraw deadline.

## Reproduce on private outputs

Use the [build and test guide](../DEVELOPMENT.md) for prerequisites, the GPU render node and the optional permission sandbox.

```sh
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-f01
./scripts/measure-session smoke
./scripts/check-apps fullscreen-firefox
./scripts/check-apps fullscreen-chrome
```

- [Live frame cases](../../crates/evergreen-panel/tests/support/frames.rs) cover application and Evergreen frames, exact position after a move, repeated entry, start in fullscreen, a background request, a focused dialog, delayed exit and a scale change during fullscreen. At 125% a right-snapped window with an Evergreen frame returned to a 504 × 492 content area at (516, 36), then to its original 320 × 200.
- The [GTK session test](../../crates/evergreen-session/tests/private.rs) opens the launcher from fullscreen, then restarts the manager while fullscreen over a snapped placement. The bar and snapped window came back. Super+Down restored the original 400 × 260 window.
- The [offline browser tests](../../scripts/tests/applications.py) sample web page pixels over the bar, check the restored rectangle and active button, and send keys that change the page title. Each browser completed seven exits on software rendering and seven on the test GPU. These include a floating window, a right half with Super+Down and F11, and maximized windows at 100%, 125%, 200% and back at 100%. Firefox can start maximized. Wait for the client's response to the first restore before recording its normal size.
- Both paths also passed `snap-firefox`, `snap-chrome`, `maximize-firefox`, `maximize-chrome`, `drag-preview`, `launch-kwrite` and `recover`. The last case deliberately terminates the manager and checks the expected session outcome.

Formatting, Clippy with warnings denied, locked builds, 101 unit tests, 62 session cases, 27 panel cases, one permission test and switch smoke passed on both paths. The session script also runs 17 of the panel cases. The dedicated GPU run used the optional sandbox for permissions.

## Input tests under load

Under heavy CPU load on the development laptop, two runs of `gtk_tray_keyboard_attention_and_lost_selection` and one of `gtk_mirrored_tasks_tray_and_desktop_follow_the_visible_controls` timed out during keyboard navigation. These cases do not request fullscreen. Waiting for the complete inline row alone did not prevent a later timeout when expanding the grid. The tests now also wait for a fresh focus change after Super+B as well as the visible selection. The next software run passed all 62 session cases. A separate `focus_recovery_when_menu_target_closes` run timed out waiting for River to report the menu losing focus. All 27 panel tests passed with `RUST_TEST_THREADS=3 ./scripts/check-f04`. The GPU suite passed without limiting concurrency. Both tray cases and the GTK fullscreen case each passed five additional runs on each machine. The menu dismissal case also passed five local repeats. The cause of the timeouts remains unconfirmed. Keep the keyboard and icon assertions intact and capture key delivery if the failures recur.

## Built-in display

The release build ran under a separate unprivileged [console login](2026-12-19-session-review.md) with a private bus, network isolation, disposable browser profiles and a local test page. Arch Linux, Rust 1.100.1, River 0.5.2, Mesa 26.3.1. The built-in 1920 × 1080 display ran at 125%. The logical output was 1536 × 864 and the 44-pixel taskbar left 1536 × 820 for maximized windows.

| Native Wayland browser | Initial size | Right half | Maximized | F11 exits with typing |
|---|---|---|---|---|
| Firefox 162.0.1 | 1281 × 777 | 768 × 820 | 1536 × 820 | 3 of 3 |
| Google Chrome 159.0.8154.112 | 1018 × 802 | 768 × 820 | 1536 × 820 | 3 of 3 |

For each placement press F11, check that the page fills the display including the bottom edge, and press F11 again. Verify the previous window size, active task and a key in the page. Use Super+Right and Super+Up to change placement between cycles. Finish with Super+Down and compare with the first size. The scripted run checked client window geometry, captured pixels, panel focus reports and title changes. It recorded two River frame warnings and no busy display commits. The session exited normally.

These tests cover one display with scripted input. Physical presentation latency, manual feel, mixed monitors and legacy applications remain open. The broader [Q4–Q6 checks](../QUALITY.md) still apply.
