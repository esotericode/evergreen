# Dragging between programs, and dialogs nobody could see

Work ID: L73. Date: 2026-12-27. Part of the quality pass after release 38.

Files, text and pictures were dragged between real programs on the test laptop, side by side as with Super+Left and Super+Right, with movements like a hand.

## What was wrong

Text dragged from Chrome or Firefox into a Dolphin folder seemed to do nothing. Dolphin had asked for a file name, but its dialog was **behind Dolphin**. Only a new button on the taskbar showed it.

This was not about dragging. Every dialog of a window that is not in use opened there: a copy that finds an existing file, a download that asks something, a program that reports an error while you type elsewhere. The rule that [linked dialogs stay above their owner](2026-12-20-dialog-stacking.md) was applied once, when the program named the owner. The dialog had not drawn anything yet, so it was left out, and it was not looked at again.

## Change

- The [window manager](../../crates/evergreen-wm/src/main.rs) puts a dialog above its owner once it has something to show. The keyboard stays with the window in use. If that window covers the owner, the dialog is covered too, and the taskbar shows it as before.
- A dialog opens in the [middle of its owner](../../crates/evergreen-wm/src/geometry.rs) and inside the work area. Before, it opened in the middle of the display, so with two windows side by side half of it was under the other one.

## What works

| From | To | Result |
|---|---|---|
| File in Dolphin | Page in Chrome or Firefox | The page gets the file |
| File in Dolphin | Another Dolphin window | Menu with Move, Copy and Link |
| Picture in Chrome or Firefox | Dolphin | Menu with Copy and Link |
| Marked text in Chrome or Firefox | Dolphin | Dialog for the file name, visible now |
| File in Dolphin | Konsole and KWrite | Nothing happened, see below |

## Checks

A new session case opens a dialog from a document on the left while another window on the right has the keyboard. It expects the dialog on the left half only and the next key in the window on the right. It fails with the old stacking. A unit test covers the position on small and large owners. All 111 session cases pass.

## Typing right after Super

A second agent saw a letter reach the previous window if it is pressed at once after releasing Super. The time until the previous window loses the keyboard was measured 25 times each with release 38 on the test laptop:

| Situation | Median | Longest |
|---|---|---|
| Right after the start of the session | 14 ms | 20 ms |
| Idle | 13 ms | 20 ms |
| Every processor core busy | 34 ms | 57 ms |

The next key of a person usually comes later than that. Under full load a very fast typist could still lose a letter. Nothing changed for now, because each remedy that was considered has worse effects on other shortcuts.

## Remaining

- Konsole and KWrite accept the file while it is above them and then do nothing in the test session. They ask the portal for shared files, which cannot run there. This needs a try in a real login.
- The first letter after Super at full load, as measured above.
- Holding a dragged file over a taskbar button does not bring that window up.
