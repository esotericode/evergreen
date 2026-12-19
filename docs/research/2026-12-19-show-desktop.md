# B08 · Show Desktop

**2026-12-19 · M2** · [Interaction rules](../INTERACTIONS.md) · [Q2](../QUALITY.md) · [Build and test](../DEVELOPMENT.md)

## How it works

Super+D and the last 12 logical pixels of the bar toggle the same [manager action](../../crates/evergreen-wm/src/desktop.rs). The edge turns blue when windows are temporarily hidden. An empty desktop with only manually minimized tasks has nothing to toggle. The manager keeps three distinct states for a window.

- A visible window participates in the next hide.
- A minimized window stays minimized.
- A window hidden by Show Desktop keeps its previous focus rank. Restoring that task individually or closing it removes it from the group.

The second toggle restores surviving windows without moving or resizing them. River keeps their nodes in place. More recent work stays ahead in focus order. The manager sends a flag to the panel and saves the group in the [recovery checkpoint](../ARCHITECTURE.md). Rebuild the manager, panel and launcher together.

## Reproduce on the dedicated laptop

Use the [console procedure](2026-12-19-session-review.md) with a separate login, synthetic profiles and a recovery console. This run used the [same Intel laptop](2026-12-19-physical-console.md), River 0.5.2, the internal 1920 × 1080 display at scale 1 and a 44-pixel panel. The session ran on the physical display. A virtual keyboard and pointer supplied the input.

1. Open Alacritty 0.17.0, open KWrite 26.12.0 and select KWrite. Press Super+D. Both windows disappeared, both tasks stayed on the bar and focus cleared. Clicking the last pixel at the bottom right brought back KWrite above Alacritty. Captures of the entire 1920 × 1036 work area matched byte for byte before and after.
2. Minimize KWrite first. Click the right edge, stop the test panel and wait for its replacement. Both tasks stayed hidden. Super+D returned only Alacritty.
3. Restore KWrite, hide both and launch Firefox 162.0.1. Restore the group. Firefox kept focus. Closing Firefox returned focus to KWrite and reproduced the original work area. River logged one [startup warning](2026-12-19-firefox-startup.md) while Firefox opened. The private portal also reported missing PipeWire. No further frame warnings or busy DRM commits appeared in this run.
4. Hide both windows and stop the test manager. Its replacement matched both identifiers, initially without focus. The corner restored KWrite above Alacritty with another identical work area capture. Hide both again and confirm session exit. The wrapper exited successfully and the original console returned.

## Repeatable checks and limits

Run `./scripts/check-session --gtk` with the Intel render node and again in software. Four [live cases](../../crates/evergreen-session/tests/private.rs) cover the two controls, the corner and its active indicator at 640 logical pixels, keyboard task selection, prior and later manual minimization, a closed hidden window, typing into new work and both process replacements. [Layout tests](../../crates/evergreen-state/src/layout.rs) cover invalid focus ranks, conflicting visibility and the maximum window count.

This run covers a single output. The narrow display was virtual at scale 2. Repeat by hand for touchpad accuracy and perceived latency. Recheck grouping and stacking with workspaces in M3 and with multiple outputs in M4. The [login and locking proposal](2026-12-19-login-and-lock.md) remains separate from these tests.
