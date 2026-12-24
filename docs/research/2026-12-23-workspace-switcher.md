# Workspace switcher on the taskbar

Work ID: L43. Date: 2026-12-23. Follows [decision 0008](../decisions/0008-start-favorites.md).

The workspace arrows left Start with its redesign. Super+Page Up, Super+Page Down, the task menu and search still switched, but nothing on screen showed which workspace was active or that a second one existed.

## Design check

| Question | Choice | Reason |
| --- | --- | --- |
| What does it show? | Both workspaces as **1** and **2**. The active one has the fill and outline of the active window button | It answers “where am I?” without a click, in a look the taskbar already uses. A single button that toggles would show only one half. |
| Where is it? | First in the group at the end of the bar, before the tray icons | Everything after it keeps its place. Window buttons already adapt to the width that is left. |
| What does a click do? | It switches to the workspace that was clicked | The active one ignores clicks, so a double click ends where the first click went. |
| What about narrow bars? | Hidden under 840 logical pixels | Two complete window buttons must fit at 640. The shortcuts and search remain. |
| Which request does it send? | The checked request that Show desktop uses, with the window list as displayed | The manager refuses it if that list has changed since. |
| While a menu is open? | The click closes the menu, like the rest of the bar | One rule for the whole bar. |

It has no window counts, previews, names or drag targets. The pair is fixed, so there is nothing to add or remove. **Move to workspace** stays in the task menu.

## Verification

All runs used virtual outputs on the Iris Xe laptop.

- 243 unit tests, 102 session cases and 37 panel cases passed in software. A new [case](../../crates/evergreen-session/tests/private.rs) clicks both buttons, clicks the current one twice and follows the shortcuts.
- `./scripts/check-apps volume` found a fault. After a change to 200%, a click on the speaker sometimes opened the notifications. The [bar](../../crates/evergreen-panel/src/main.rs) learned its new width only after it had been laid out once. In between, the contents for a wide bar stood on a narrow one, and with the two new buttons they no longer fit. The bar now chooses its contents from the width of the layout itself.

| `volume`, ten runs at a time | Passed |
| --- | --- |
| `main` at `281d154` | 20 of 20 |
| With the switcher, before the fix | 16 of 20 |
| With the switcher and the fix | 40 of 40 |

## Remaining

- Keyboard navigation along the taskbar with Super+T and Super+B skips the pair. The shortcuts do the same job directly.
- Nobody has used it in the trial yet.
