# W10 · Recovering windows on two displays

**2026-12-20 · M3 · [Display changes](2026-12-20-display-changes.md) · [Q6](../QUALITY.md)**

## Failure and fix

On `750c06a` the [manager](../../crates/evergreen-wm/src/recovery.rs) excluded every layout with more than one output from both saving and restoring. Both new save-prompt tests timed out waiting for a recoverable two-window layout. A crash in that state could end the session.

The replacement connects to the same running River. Each window still needs its exact River identifier. Each output has a corresponding registry global supplied by [River's wl_output event](../../crates/evergreen-wm/protocols/river-window-management-v1.xml). Store those numbers in a table in each [checkpoint](../../crates/evergreen-state/src/layout.rs). A window records its entry in that table and its normal position relative to the output. On receipt, look up the saved global among the replacement's live outputs. The table index has no meaning outside its own packet.

Use the current origin and work area even when scale or arrangement changed. If the saved global is gone, use a surviving primary. Keep linked windows together and fit the recovered rectangle. A new connection to the same physical monitor can have a different global. Evergreen makes no attempt to recognize hardware or send windows back later.

The launcher and manager now use version 9 of the private layout and invalidation messages. Rebuild them together. The panel channel stays at 11. The 192 KiB packet limit, single unlocked seat, one replacement and exact live set requirement for restoring focus still apply. Invalid references and duplicate or zero output globals fail validation. No hardware serials or titles enter the checkpoint. Encoding stays outside the River transaction. No recovery file is written.

## Reproduce

Use the [private test prerequisites](../DEVELOPMENT.md), including GTK 4, PyGObject, grim, wlr-randr and wtype. Run on software, then repeat with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture gtk_display_manager_recovery
cargo +stable test --locked -p evergreen-panel --test river -- --ignored --nocapture state::manager_replacement
```

The [session cases](../../crates/evergreen-session/tests/private.rs) use a 125% left output and a 100% right output with the bar. For a change during replacement the test pauses its own launcher, stops its manager, reconfigures the outputs and resumes the launcher. The [direct manager test](../../crates/evergreen-panel/tests/support/state.rs) changes the window set and checks that a reused handle does not restore stale focus or authorize an old command.

| Case | Observed |
|---|---|
| Save prompt on the left | Both windows remained on the left. One bar showed the selected prompt on the right. Escape dismissed it and the document received the next key. |
| Left output removed during replacement | The original application survived. Both windows and the selected task were on the remaining display. The document received typing after dismissal. The close request ran once. |
| Snapped window on the other workspace | Swapping outputs and changing the secondary to 100% kept the current workspace empty. Switching back restored the right half at 640 × 720 in place of 512 × 576. Pointer events confirmed the new global position and the original floating offset after Super+Down. |

## Dedicated laptop

Used an unprivileged test login, the release build and a disposable offline session. The physical 1920 × 1080 panel was at 125% with a virtual 1280 × 720 neighbor to its left. River 0.5.2 used DRM and libinput alongside the headless backend. Applications were KWrite from Kate 26.12.0, Firefox 162.0.1 and Google Chrome 159.0.8154.112. Input was synthetic. The checks stopped only the manager belonging to the test launcher. Each run confirmed that River and the bus kept their process IDs, the manager and panel changed, and the panel showed the expected active task.

- Open an edited document on the neighbor and ask to close it. Replace the manager with the prompt open. Repeat with the neighbor disabled during replacement. Both times the editor and prompt kept their sizes and offsets. Cancel, type and save. Both saved files contained the exact edits from before and after replacement.
- Maximize a browser on the neighbor and move it to the other workspace. Firefox kept its 1280 × 720 placement. For Chrome, remove the neighbor during replacement. Chrome maximized to 1536 × 820 above the surviving bar. Both workspaces stayed separate and both browsers accepted typing after switching back.
- Leave KWrite with unsaved text on the neighbor and maximize a browser on the laptop. Repeat separately with Firefox and Chrome. Both windows kept their exact positions and sizes in each run. Type into the browser, switch with Alt+Tab, type in the editor and save. Both documents retained all edits. The task order stayed intact.

The two editor-only runs logged zero River redraw warnings. Each Firefox run logged one and each Chrome run logged two. These are session totals, with no attribution to the recovery step. A real external display, dock removal, mixed refresh and lock transitions remain unverified. A checkpoint can lag a change still in flight. Losing River or the bus still ends the session.

## Regression results

On both renderers, `./scripts/check-session --gtk`, `./scripts/check-f04`, `./scripts/check-f01` and `./scripts/measure-session smoke` passed. The laptop permission check included `--sandbox`. Counts were 115 unit tests, 81 live session cases, 30 live panel cases and one permission case. The 20 panel cases in the session script overlap the panel suite. Both renderers also passed 14 application workflows covering manager loss with and without recovery, panel restart at 125%, drag preview and both browsers for dialogs, workspaces, snapping, fullscreen and the walkthrough.

The software workspace-menu test twice failed to reach workspace 2 when it sent a search or navigation key and Return together. Recovery was disabled in that test. The test now waits for the highlighted search result and target workspace before confirming each choice. The precise cause of the missed action remains unconfirmed. With those waits, the menu test and the four focused recovery cases above passed ten consecutive rounds on each renderer.
