# Start button without words

**The tree was replaced by [three lines](2026-12-24-start-lines.md) on 2026-12-24.**

Work ID: L45. Date: 2026-12-23. Refines the button of the [Start menu](2026-12-23-start-menu.md).

The button showed three white stripes and the word “Evergreen”. The maintainer asked for a button without words that is not blank either. Out of five drawn symbols they chose stripes that widen into a tree, with a shape closer to a real tree and a somewhat larger button.

## Design check

| Question | Choice | Reason |
| --- | --- | --- |
| What does it show? | A tree cut into three slices, with a pointed top and edges that flare like branches | It still reads as a tree at 26 pixels. Straight bars looked like a stack, and four slices blurred together. |
| Which color? | Three greens, lightest at the top | Every other symbol of the shell is white or gray, so green marks the one that belongs to the desktop. The button keeps its fills for pointed at, pressed and open. |
| How large? | 60 by 34 pixels, before 124 by 34 | Wider than a quick launch button, so it stays the easiest target at that end. Window buttons gain 64 pixels. |
| And on a narrow bar? | 46 pixels under 840 logical pixels, as before | Two complete window buttons must fit at 640. |
| Where else is it? | On the About page in Settings, in place of the stripes | One [drawing](../../crates/evergreen-settings/src/theme.rs) serves both. |

It has no hover hint, because the request was for no words. Guides call it **Start**.

## Verification

All runs used virtual outputs on the Iris Xe laptop.

| Check | Result |
| --- | --- |
| Formatting, Clippy, locked build | Clean |
| Unit tests | 246 passed |
| Session cases in software and on the GPU | 103 of 103 each |
| Session cases with DejaVu | 101 of 103, see below |
| Panel cases in software, on the GPU and with DejaVu | 37 of 37 each |
| Notification cases | 4 of 4 on both renderers |
| `--locks` | 54 of 54 |
| Other `./scripts/check-apps` cases and the sandboxed `check-f01` | 34 of 34, and passed |

The positions in the [session cases](../../crates/evergreen-session/tests/private.rs) follow the narrower button. The hover check now also looks for the green of the tree.

Two cases failed once each with DejaVu: `panel_state_keyboard_tasks_expire_and_reset_on_restart` and `manager_recovery_keeps_clients_and_focus_and_stops_after_one_attempt`. Both click a window button right after the panel was paused or restarted, and the click had no effect. Repeated side by side with both fonts, they failed in 11 of 91 runs on `main` at `7961a53` and in 12 of 135 runs with the new button. The fault is older than this change and does not depend on the font.

## Remaining

- Find out why the first click after a panel pause or restart can get lost.
- Nobody has used the button in the trial yet.
