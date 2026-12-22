# L19 · Quick launch in Taskbar settings

**2026-12-21 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Design check before implementation

“I want Super+2 to open Konsole” changes a numbered position on the taskbar. A person should be able to compare all three positions and leave a gap without renumbering the others. **Evergreen Settings → Taskbar → Quick launch** puts each app next to the key that launches it. This keeps a click on the actual taskbar button immediate. Start still opens apps and Settings. See [0007](../decisions/0007-settings-and-start.md).

Choosing a result returns to the row with the draft intact. **Back** or Escape cancels the chooser. Escape on the overview restores the three saved assignments. **Apply** commits the page and leaves Settings open, so the user can try each shortcut. See the [keyboard and pointer guide](../INTERACTIONS.md).

## Implementation and tradeoffs

- The [editor](../../crates/evergreen-settings/src/quick.rs) filters the cached app list by name or desktop ID. The first design showed filenames for every app. The revised layout uses the same icons as the taskbar, with app roles where available. Duplicate names retain the ID. Missing icons have a fallback. An unavailable saved assignment identifies the missing desktop entry.
- Choosing a named terminal pins it. **Default terminal** follows [Applications](2026-12-21-default-terminal.md). **No shortcut** leaves the position empty. A catalog refresh retains a highlighted search result by ID or clears it if the target disappears. A fresh catalog invalidates existing pointer presses.
- The [settings writer](../../crates/evergreen-settings/src/lib.rs) checks changed app IDs and compares the three positions under the directory lock. A stored missing ID can remain when another position changes. The writer edits individual array values, preserves comments and unrelated fields, and fills gaps in short lists. Invalid files block saving. A conflicting external change replaces the draft and shows a message. A noncooperating external editor can still race the final rename.
- The [icon cache and decoders](../../crates/evergreen-settings/src/icons.rs) now serve both binaries. Each cache keeps the previous limits of 256 names and one background batch of up to eight. Settings starts loading on opening Taskbar. The [panel adapter](../../crates/evergreen-panel/src/quick/icons.rs) retains the mapping from window IDs to app entries. No new dependency version was needed.

## Verification

Use the [development guide](../DEVELOPMENT.md) with Rust 1.100.1 and River 0.5.2. The local checks used software rendering. The test laptop used its Intel GPU and virtual outputs in disposable sessions. No test input went to the personal trial.

| Check | Result |
|---|---|
| [Private cases](../../crates/evergreen-session/tests/private.rs) filtered by `quick_settings` | Both passed five consecutive runs each on software and Intel. Assigned a different app, cleared the middle slot and changed the terminal after Apply. Verified which processes started and which received typing. Also covered pointer selection, cancellation, missing apps, an external conflict and preserving comments. |
| [Release 6](2026-12-21-trial-entry.md) | Compared all four unpacked binaries with the build. The chooser created no settings file before Apply. After assigning Super+2 to Konsole 26.12.0, it and Super+3’s Alacritty 0.17.0 each wrote their own marker. Reopening Settings showed the same choices. Inspected 100%, 125% and a half-width 200% snap. |
| Large app list | Added 1,024 disposable desktop entries. Searched for the final app, assigned it and removed it during another search. Its saved ID remained visible as unavailable. Clearing that position left its neighbors intact. |
| [Application checks](../../scripts/check-apps) on Intel | Quick launches passed for Dolphin, KWrite, Firefox 162 and Google Chrome 159. Loaded Start search passed with 28 results before the delayed icon appeared. For 30 hits, median command to capture was 23.7 ms and p95 was 32.9 ms. These are Start timings, separate from chooser usability. |
| Regression checks | Formatting, Clippy with warnings denied, locked build, 157 unit tests, one provider, 93 session cases including GTK, 32 distinct panel cases and sandbox permissions passed on both renderers. The [synthetic trace](../../scripts/check-search) ran on the laptop because the local environment lacked strace. It found no file, network, process or descriptor calls during the marked Start edits. |

The first pointer assertion sampled the highlight with the cursor still hovering. The first save assertion could observe the disabled button before the file write. The tests now move the pointer away and check publication or the changed file. A remote command ended after the session tests completed. The two remaining scripts passed on a separate run.

All 43 isolated locking, seat, idle and sleep checks passed. The deliberate [unlock gap](2026-12-21-locked-recovery.md) needed its documented second lock cycle in the suite and on a separate repeat. Browser checks reported occasional frame deadlines and River logged an inactive input diagnostic during the package check. Both terminals accepted input.

The installed trial remains at 0.1.0-2. Check discovery and login persistence after a clean upgrade. Batch physical HDMI checks in the [second-display session](../tracking/SECOND-DISPLAY.md).
