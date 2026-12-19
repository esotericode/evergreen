# B04 · Select a task from the keyboard

**2026-12-19 · M2 · [Q1](../QUALITY.md) · [A1 and A2](../COMPATIBILITY.md) partial**

Use [Super+T](../INTERACTIONS.md) in a private session with at least one window. The blue outline marks the selected button. The popup shows its label and position in the task list. Arrow keys wrap. Home and End jump to either end. Enter activates or restores. Choosing the active window keeps it visible. Menu or Shift+F10 opens [task commands](2026-12-19-task-menu.md) without preselecting one.

## Focus and scrolling

Changing the mapped bar to on-demand keyboard input did not transfer focus in the first River test. The [panel](../../crates/evergreen-panel/src/main.rs) now uses the transient task menu layer. An early KWrite test missed an arrow after the outline appeared. The [buttons](../../crates/evergreen-panel/src/tasks.rs) now wait for the manager to report layer focus before showing the outline. Four repeated KWrite runs then passed at 125% and 200%.

The [shortcut](../../crates/evergreen-wm/src/shortcuts.rs) uses the [version 4 manager channel](../ARCHITECTURE.md). Rebuild the manager and panel together. Selection uses the opening set of window handles. Only a confirmed choice can send a command. A vanished window, lost connection or gap in updates cancels the selection. With all windows minimized, Super+T starts at the first task and Escape leaves all of them hidden.

At 640 × 360 logical pixels with five matching titles, Home followed by Escape originally returned typing to window five but left its button off screen. The panel now looks up the original handle and scrolls just enough to reveal the surviving button. The test also highlights Close on the first task, removes that client separately and checks that subsequent typing reaches window five without another action.

## Intel rendering

On a ThinkPad T14 Gen 5 with Core Ultra 5 135U integrated graphics, i915 and Mesa 26.3.2, a 288 × 62 logical pixel popup worked in software but repeatedly triggered a Linux DMA-BUF protocol error on the GPU. River reported code 6, invalid buffer stride or height for plane 0. The panel failed during surface configuration and restarted. A 288 × 64 variant also failed. The cause remains open.

The keyboard popup now opens at 256 × 64 and grows vertically for commands. The pointer menu retains its 208 pixel width. The live scale test opens both views with a single panel process, alternating the two command shortcuts and the two- and three-command menus. It checks the outline and popup in captured frames, allowing for resampling and fractional rounding. The requested scales were 100%, 110%, 112.5%, 120%, 125%, 130%, 133⅓%, 140%, 150%, 160%, 175%, 180%, 190% and 200%. All passed on Intel and in software. Other graphics stacks and sizes need separate checks.

## Repeat the checks

Follow the [private setup](../DEVELOPMENT.md) with River 0.5.2 and Rust 1.100.1. Choose the intended render node and repeat with the variable unset for software rendering.

```sh
export EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128
./scripts/check-session --gtk
./scripts/check-apps documents
./scripts/check-apps profiles
./scripts/check-apps chrome
```

- The four new [session tests](../../crates/evergreen-session/tests/private.rs) cover activation, cancellation, minimize and restore, scaling, scrolling, target loss, a press delayed over a second and panel replacement during selection. The existing recovery case also checks keyboard entry with every task minimized.
- The [application cases](../../scripts/tests/applications.py) passed with KWrite 26.12.0, Firefox 162.0.1 and Google Chrome 159.0.8154.112 on both renderers. Each used two matching titles at 125% after panel replacement and at 200% after closing and reopening a window. Captures showed selection moving while the other client had yet to receive keyboard focus. Client traces confirmed Escape returned to the original window and Enter switched in both directions.
- A concurrent software run timed out waiting for keyboard leave in the existing confirmed-exit case. The test now waits for visible launcher hover before clicking and still requires keyboard leave and clean exit. Focused and full reruns passed on both renderers. This does not establish the cause of the timeout.

River still logged occasional frame deadlines and inactive text input updates during the wider suite. Keep [S04-F1 and F04](../../STATUS.md) open. The laptop ran the processes natively with disposable headless outputs and virtual input. Physical presentation, real key timing, other layouts and multiple seats remain unverified.
