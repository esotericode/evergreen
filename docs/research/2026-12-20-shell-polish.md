# W14 · Grove menu and window switching

2026-12-20 · [Interaction guide](../INTERACTIONS.md) · [Quality checks](../QUALITY.md)

## What changed

On the built-in display at 125%, the old Back button looked pressed at rest. Its chevron and page title crowded each other. Alt+Tab gave the app suffix as much space as the document title. On the bar, even a short filename such as `Field notes.txt` lost its ending to the editor name.

- The [menu](../../crates/evergreen-panel/src/launcher.rs) keeps the same 480 × 264 footprint and result positions. A full arrow and Back share a 32-pixel-high target. The header uses equal side slots so the count can change without shifting the page title. The heading grows into the top margin. A rule separates navigation from results. Page links have chevrons. Workspaces and Keyboard shortcuts use the same key styling as the task selector.
- The [switcher](../../crates/evergreen-panel/src/tasks/switcher.rs) uses the menu’s surface and outline. A 32-pixel icon sits beside a semibold title and a smaller app name when available. For a linked prompt the second line identifies the owner. The selection outline, position, minimized label and duplicate numbers have separate roles. Five 52-pixel rows and two 44-pixel bands occupy 464 × 348 logical pixels. The layer stays transparent to input.
- The [taskbar](../../crates/evergreen-panel/src/tasks.rs) can drop a repeated app name when the icon is visible. Compare the suffix after a dash with the cached desktop entry name and full name. This handles Firefox and Mozilla Firefox without application-specific rules. Preserve distinguishing suffixes within an app. Leave the window title, activation handle and duplicate numbering untouched.
- A [width check](../../crates/evergreen-panel/src/tasks/layout.rs) uses the same font as the row when a near-fit title would otherwise be shortened. It shapes at most one extra candidate of up to 256 bytes. The 200% check exposed this case with four tasks. The full filename now fits. Long names still use an estimate, keep both ends and can clip with unusually wide glyphs.

## Repeat on a physical display

Use the [dedicated test console](../DEVELOPMENT.md) with temporary files, a private bus and fresh browser profiles. Build release binaries with `cargo +stable build --release --workspace --locked --bins`. Compare with [Grove](../design/README.md). Repeat at 100%, 125% and 200%. The original comparison used W13 at `9ed4e75` at 125%.

1. Open Evergreen with Alt+F1. Open All applications, click Back and type immediately. Compare the two-column view with its original capture. Inspect Keyboard shortcuts, Workspaces and About. Try one match and a miss. Check the search position, empty state and both the resting and hovered Back control.
2. Open `Field notes.txt` in KWrite and a local page titled Trail guide in Firefox. Snap left and right. Hold Alt, tap Tab and release on the editor. Maximize and restore it. At 100% and 125% the two apps fit side by side. At 200% Firefox remained floating as expected from its [minimum width](2026-12-20-snapping.md). The editor still snapped.
3. Minimize a second document, open one with a long filename and cycle twice before cancelling. Check the buttons and workspace indicator. Switch to the second workspace, inspect Workspaces and return. Open another `Field notes.txt` from a different directory and one more document. Cycle forward and backward across the page boundary. The two numbered documents remained distinct. The minimized task was last, marked Minimized.
4. Open an unsaved document and request Close. The [GTK fixture](../../crates/evergreen-session/tests/fixtures/document.py) supplies a generic prompt title. Check the owner line in Alt+Tab. Cancel the switch, dismiss the prompt and type `z`. Verify the owner received the key. Close the session and check that the original console returns.

The final passes used a physical 1920 × 1080 panel and GPU with scripted input. All three completed. At each scale the captured home menu and bar region were byte-identical before navigation and after Back. The prompt test confirmed delivery of the key on every pass. Each console run logged six River frame deadline warnings. In the last trace the warnings occurred around Firefox startup, opening the GTK owner and prompt, and teardown. They do not measure the number of visibly damaged frames. No warning was logged during the menu sequence. Captures cannot establish how motion or input latency feels.

## Regression checks

Arch Linux, Rust 1.100.1, River 0.5.2, Mesa 26.3.1, KWrite 26.12.0, GTK 4.24.2, Firefox 162.0.1 and Google Chrome 159.0.8154.112. Use the [development guide](../DEVELOPMENT.md) for dependencies and isolation.

- The nine focused [live checks](../../crates/evergreen-session/tests/private.rs) cover both parts of Back, scrolling and search, mirrored navigation, workspaces, switching, cancellation and panel interruption. The [browser checks](../../scripts/tests/applications.py) still sample the selection outline and its disappearance.
- `./scripts/check-session --gtk`, `./scripts/check-f04`, `./scripts/check-f01`, `./scripts/check-search` and `./scripts/measure-session smoke` passed on software and GPU. Formatting, Clippy with warnings denied, locked builds, 117 unit tests, 82 session cases, 30 panel cases and one permission case passed on each. Twenty panel cases overlap. The GPU permission check used `--sandbox`.
- With `./scripts/check-apps search`, the 95th percentile from command to captured result across 30 samples per case was 33.9 ms for a match and 33.4 ms for a miss on software. On GPU it was 36.3 ms and 33.4 ms respectively. Menu edits made no file, process, descriptor or network calls in the trace.
- Both renderers passed 15 [application workflows](../../scripts/check-apps). Run `switch-`, `walkthrough-`, `dialog-`, `workspace-` and `launch-` with each of `firefox` and `chrome`, plus `launch-kwrite`, `search`, `tray`, `panel` and `panel125`. On the test laptop the additional `xwayland` and `viewer` cases passed their recovery checks. [Remote Viewer](2026-12-20-viewer-shortcuts.md) still requested fullscreen exit on the first F11 after host restore.

## Remaining checks

Keep [M3](../../ROADMAP.md) open for physical keyboard and touchpad use, mixed-scale docking and the remaining Q4–Q6 review. Check the first key after cancelling Alt+Tab in [windowed Firefox](2026-12-20-alt-tab.md). Its application menu still needed a second Escape in both private runs. Existing applications on another workspace still require explicit selection after an [incoming link](2026-12-20-workspace-attention.md).
