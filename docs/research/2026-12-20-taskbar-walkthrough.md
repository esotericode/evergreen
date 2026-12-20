# B17 · Complete taskbar walkthrough

**2026-12-20 · [M2](../../ROADMAP.md) · [Q1–Q3](../QUALITY.md) · [Chrome and Firefox](../COMPATIBILITY.md)**

Two KWrite windows named Draft.txt, one browser window and a tray owner with a stalled item stayed usable together across a change of scale and two panel replacements. At 640 logical pixels the list offered disabled Prev and Next buttons for three tasks, even though all three fit. The bar marked a minimized task with a dash but its list row looked like every other window.

The [task list](../../crates/evergreen-panel/src/tasks.rs) now shares the bar's dash. A single page shows its position and an Enter hint for Activate or Restore. Larger lists keep pagination. The first automated check sampled one pixel below the dash. Checking the line around the middle of the row and the Enter hint worked on both renderers.

## Repeat the combined case

Use the [offline setup](../DEVELOPMENT.md) and run the two cases separately. Set `EVERGREEN_TEST_RENDER_NODE` for the intended GPU. Omit the variable for software rendering.

```sh
./scripts/check-apps walkthrough-firefox
./scripts/check-apps walkthrough-chrome
```

The [runner](../../scripts/tests/applications.py) uses two directories containing Draft.txt with the text `Original` and a local page whose title changes on a key press. The [tray owner](../../crates/evergreen-session/tests/fixtures/tray.py) leaves a property request unanswered on one item while serving another.

1. Start at 125% on the first editor. Open the menu with Alt+F1, search for KWrite and press Escape twice. Wait for keyboard focus to return. Insert `a` at the beginning and save. Check the contents of both files.
2. Use Super+T, End and Enter to reach the browser, including when it is hidden behind the task count. Press `z` and `r`. Verify the page title changes and returns to the original. Use Super+T, Home and Enter to reach the first editor.
3. Click the second editor twice to focus and then minimize it. Drag it into the first slot. The other editor stays active. Stop just the disposable panel. Expect three tasks after replacement, the same order and one minimized editor.
4. Wait for the tray owner to re-register and click the healthy item once. Toggle Show Desktop twice with Super+D. The previously minimized window must stay minimized. Restore it with Super+T, Home and Enter. Insert `b` at the beginning and save.
5. Repeat at 200% with the same windows, now in the opposite order. The virtual output gives 640 × 360 logical pixels and the [test laptop](../QUALITY.md#physical-session-on-a-dedicated-test-machine) gives 960 × 540. The final first file must contain `baOriginal` and the second `abOriginal`. There should be exactly two tray activations.

## Results

- **Physical display.** Used the [dedicated console](2026-12-19-physical-console.md) with an unprivileged test login, synthetic files, isolated networking for the test clients and injected input. The Latitude 5520 ran CachyOS, Linux 7.3.9, Intel Iris Xe with i915, Mesa 26.3.1, River 0.5.2 and Rust 1.100.1. The built-in 1920 × 1080 display ran at 59.999 Hz. KWrite 26.12.0 passed separately with Firefox 162.0.1 and Google Chrome stable 159.0.8154.112 at 125% and 300%. Both files matched, both panels recovered in each run and both sessions exited cleanly. Each run logged one River frame warning before the first three-window update and none during the walkthrough. No busy DRM commits were logged.
- **Visual review.** At 1536 × 864 logical pixels the bar showed both numbered editors and the browser. At 640 × 360 it showed two editor buttons and `+1`. The two-column menu kept the same divider, icon positions and bottom search field. The compact list showed both numbers, the minimized mark and Enter Restore. The long names on the bar were shortened. See the [first-frame issue](2026-12-20-menu-scale.md).
- **Virtual outputs.** Both cases passed at 125% and 200% on Intel and in software. Existing tests for larger lists, keyboard selection and the mirrored layout also passed. The full set of 24 offline application cases passed on Intel.

## Follow-up at 200% on the laptop

Both browser runs passed at 125% and 200% with injected input. The physical test used the normal task button positions at both scales. All three tasks fit at 960 × 540, so the virtual 640 × 360 case still checks the overflow list. At 200% the replacement panel left a 960 × 496 work area. Both runs saved the expected text in each file, recovered twice and exited cleanly. Each logged one early River frame warning before the first three-window update and none during the walkthrough.

## Remaining M2 checks

[Duplicate task identity](2026-12-19-task-recovery.md), [ordering](2026-12-19-task-order.md), [single-window reuse](2026-12-19-application-reuse.md) and both browser recovery paths have automated coverage. The physical runs used a virtual pointer and keyboard. For a hands-on pass, drag a minimized task with the touchpad and type immediately after dismissing search under load. Check the first key, the focus indicator and the feel of the drag. The automated case waits for confirmed focus and cannot settle those questions. Repeat the rapid title-bar resize check. Keep M2 open during the menu scale investigation.
