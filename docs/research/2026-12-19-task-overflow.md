# Crowded taskbars · B11

2026-12-19 · M2 · [Q1–Q3](../QUALITY.md) and [A1 and A2](../COMPATIBILITY.md) remain partial.

## How the bar fits windows

The [task strip](../../crates/evergreen-panel/src/tasks.rs) previously scrolled a row of 188 pixel buttons. It was possible to miss windows beyond the edge. The [layout](../../crates/evergreen-panel/src/tasks/layout.rs) now uses the actual space left by the launcher, quick launch buttons, tray and clock. It reduces the gap from five to two logical pixels and then reduces button widths to a minimum of 112. If more space is needed, it reserves 56 logical pixels for a count and shows whole buttons in manager order. The count covers the tasks outside the displayed range. The separate manager limit of 1,024 published windows still applies.

Clicking the count starts on the first task off the bar. Super+T starts on the active task or the first task if all are minimized. The list includes the visible tasks so activation and keyboard order agree. It shows up to five rows, the selection's position and a larger area for the title. The selection determines which buttons appear on the bar. On dismissal the manager's focus determines the visible range again. A changed window set cancels the menu. Changing pages while holding down the mouse button cancels that press.

The panel shapes mixed-direction text and shortens long labels in the middle at grapheme boundaries. The two Unicode libraries were already in the lockfile. The column estimate cannot predict the exact width of every glyph. Similar names can still shorten to the same text. The detail area can clip very long labels. An attention indicator for hidden tasks, fully mirrored layout and hover previews remain open.

## Physical display

Used the [dedicated console procedure](2026-12-19-session-review.md), River 0.5.2 and the [Intel laptop](2026-12-19-physical-console.md) with its internal 1920 × 1080 display. The input devices were virtual. The [GTK fixture](../../crates/evergreen-session/tests/fixtures/tasks.py) opened 16 numbered documents with alternating English and Arabic titles. The [tray fixture](../../crates/evergreen-session/tests/fixtures/tray.py) supplied ten items including a stalled request.

| Scale | Logical size | Visible tasks | Count | Observed action |
|---|---|---|---|---|
| 100% | 1920 × 1080 | 11 | +5 | Super+T and End reached document 16. Clicking the count and row three switched to document 3. Escape restored typing to 3 after another traversal. |
| 300% | 640 × 360 | 2 | +14 | Escape returned typing to 16. Clicking the count and Next, then pressing Enter, activated document 6. A tray click reached the intended provider. |
| 125% | 1536 × 864 | 8 | +8 | End selected 16, Menu showed its commands and Escape returned typing to 6. |

An initial capture showed the numeric filename at the end of an Arabic title in reverse order (`odt.02`). A first correction covered the shortened button. A display-only left-to-right mark now also keeps numeric filenames in order in the list, expanded title and command heading. Replacing the panel loaded the final build, restored 16 tasks and ten tray items and preserved activation. Captures at 125% and 300% showed the corrected text.

River logged one frame deadline before the first document appeared. No further deadline appeared while switching or changing scale. Stopping the fixtures returned both counts to zero. The console wrapper exited with status zero and the prior desktop resumed. This run covers one display and injected input. Manual pointing accuracy and end-to-end latency remain unmeasured.

## Regression checks

Follow [Development](../DEVELOPMENT.md) to repeat the [private cases](../../crates/evergreen-session/tests/private.rs). The five-window test checks the selected row and outline, the active button next to the count after Escape and dismissal if the intended Close target disappears. The mixed-title test checks the count at 640 logical pixels, a held click across pages, pointer activation of document 7, keyboard activation of document 2 and a tray click. It locates the count and compact tray in the same frame because scaling briefly displays an intermediate layout.

The B10 merge job initially missed a `y` in the first client's log after keyboard activation. A rerun of the unchanged merge passed. The original cause is unconfirmed. B11 sends the key once and waits for the receiving client to record it, also checking that the other client did not receive it.
