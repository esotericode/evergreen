# W05 · Returning to a document with an open dialog

**2026-12-20 · M3 · One display · [Interaction rules](../INTERACTIONS.md)**

## What went wrong

Two new checks failed on the W04 tree. In the [overlap case](../../crates/evergreen-panel/tests/support/frames.rs), clicking the exposed part of a document put it in front of its own child. The pointer hit the document at an overlap where it should have hit the child. With a [GTK save prompt](../../crates/evergreen-session/tests/private.rs) open, switching away and choosing the document activated window 2. The prompt was still open as window 3.

## Rule and limits

River's [parent event](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) describes an acyclic window tree. It recommends drawing children above their owners. It gives no reliable indication of which children block their owners. The [manager](../../crates/evergreen-wm/src/stacking.rs) uses visible parent links and the seat's focus history. It keeps the last-used branch on top. Selecting an inactive owner from the taskbar or Super+T resumes its last-used visible descendant if that descendant had focus more recently than the owner. Dismissing the resumed dialog returns through the selected owners before unrelated tasks.

A background child that never had focus cannot claim the next key simply by linking to the selected window. Clicking the document directly still selects it. Each toplevel keeps a button so you can explicitly reach a nonblocking tool, an unlinked chooser or a surviving child. Close and Minimize stay tied to the selected handle. The [new-window rule](../decisions/0006-new-window-focus.md), [close exception](2026-12-19-close-focus.md), panel protocol and recovery format are unchanged.

## Reproduce on private outputs

Follow the [build and application setup](../DEVELOPMENT.md). Use a private home and the GTK portal backend. Run once with software rendering and once with the intended GPU render node.

```sh
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-f01
./scripts/measure-session smoke
./scripts/check-apps dialog-firefox
./scripts/check-apps dialog-chrome
```

- The overlap case checks pointer hits separately from focus. The child stays above the document and two unrelated tasks keep their relative order. Unmapping the owner leaves the child selectable. Unit cases cover siblings, nested prompts, inactive children and focus return.
- The GTK case switches to another app and verifies its typing, then resumes the prompt by clicking the owner and again by keyboard. Escape cancels and the document receives the next key. An early run clicked before the prompt's button had been painted. The test now waits for that paint and for the owner's focus notification. Ten consecutive focused runs passed.
- The [real application cases](../../scripts/tests/applications.py) check River's parent link, the active task, actual browser key handlers and the saved file. The GTK portal chooser lives in a separate process. Both browsers provided a usable link.

Software and GPU runs passed formatting, Clippy with warnings denied, locked builds, 104 unit tests, 63 private session cases, 28 panel cases, the permission case and the switch smoke test. Eighteen panel cases also run in the session suite. The GPU permission check used the sandbox. Each final dialog case passed three consecutive runs on each renderer. Both paths also passed `walkthrough-firefox`, `walkthrough-chrome`, `fullscreen-firefox`, `fullscreen-chrome`, `snap-firefox`, `snap-chrome`, `launch-kwrite`, `recover`, `panel125`, `documents`, `profiles` and `chrome`.

### Why Escape has its own test helper

On software rendering, `wtype` Escape left both choosers open on W04 and W05, even before switching tasks. The Wayland trace showed the key press and release. Holding the key for 80 ms with `wtype` also left them open. With a standard US XKB map, a press and release in one flush still failed. A separate press, 80 ms hold and release worked, including with zero timestamps in a diagnostic run. These observations narrow the test conditions. They do not identify which part of the input stack explains the difference.

The [test-only helper](../../crates/evergreen-test-support/examples/app-escape.rs) uses that keymap and hold on the private socket. The test still requires the chooser to close and the page to receive typing. A separate cycle checks Alt+F4. Both test libraries were already locked in the workspace.

## Built-in display

Arch Linux, Rust 1.100.1, River 0.5.2, Mesa 26.3.1, KWrite 26.12.0, xdg-desktop-portal 1.22.2 and its GTK backend 1.15.3. The release build ran on the 1920 × 1080 panel at 125% in a [dedicated console session](2026-12-19-session-review.md). The session used disposable profiles, a local page, a private bus and isolated networking. Input was scripted on the live display.

1. Open a disposable text file containing `Original` in KWrite. Open a browser with a local page that acknowledges keys.
2. Press Ctrl+O. Select KWrite, then the browser. Expect the chooser to be active. Press Escape and type in the page. Repeat with Alt+F4.
3. Put `a` at the start of the document. Press Alt+F4. Leave the prompt open, switch to the browser and type. Select the KWrite task. Expect the prompt to regain focus.
4. Press Escape, type `b` and save. Check for `abOriginal` in the file. Close KWrite and verify another key in the page.

| Browser | Chooser resumed and closed | Page received next key | Save cancellation and both edits |
|---|---|---|---|
| Firefox 162.0.1 | Escape and Alt+F4 | Both times | Passed |
| Google Chrome 159.0.8154.112 | Escape and Alt+F4 | Both times | Passed |

The final session logged three River frame deadline warnings while one task was listed and none during the dialog switches. The wrapper exited normally and the original console returned. The test used virtual input. Check the built-in keyboard and touchpad by hand in the next pass. Mixed outputs, workspace moves, Save As, authentication prompts and XWayland remain open under [Q5 and Q6](../QUALITY.md).
