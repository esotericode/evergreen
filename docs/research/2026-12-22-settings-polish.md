# L23 · A calmer Settings window

**2026-12-22 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Design check

“Change my wallpaper.” “Use Konsole.” “Put Firefox on Super+1.” Someone opens Start, looks under **Desktop** for Settings, picks a category and sees the present choice before touching anything. The first version answered these tasks, but looked unlike Start and gave a row of text tabs, a list and a small preview equal weight. This change keeps every preference, page name, shortcut and Apply rule from [0007](../decisions/0007-settings-and-start.md) and changes how they are presented.

- **Categories down the side.** Four labeled icons stay in place while the page changes. Below 660 logical pixels they move to the top as text tabs, so a snapped half still has room.
- **The wallpaper is the subject.** A large preview with a miniature taskbar sits over a strip of all pictures. The ring marks the previewed picture. The check mark stays on the current one.
- **Applications says what is set.** Terminal and Web links are two tiles that name their current application, above one list.
- **One meaning for each mark.** Blue fill is where Enter acts. A check mark is the chosen value. While searching for a shortcut, the highlighted result has no check until it is chosen.
- **Undo is visible.** Escape already reverted a draft. An Undo button now appears beside Apply while there is something to revert.
- **Settings in Start.** It takes the row that About Evergreen used, because Settings has an About page. Searching for `about` still finds the menu page, which also returns to the row if Settings is not installed.

Nothing is applied sooner than before. Cancelling, closing with a draft and conflicts with outside edits behave as they did.

## How it is built

- [theme.rs](../../crates/evergreen-settings/src/theme.rs) holds the tones, scrollbar and line drawing shared by Settings, Start and the bar. The panel’s own copies of those values are gone. No tone in the bar changed.
- [chrome.rs](../../crates/evergreen-settings/src/chrome.rs) holds the page frame, rows, cards and footer for Settings. The window opens at 816 × 580. Its minimum size is unchanged.
- [Icon lookup](../../crates/evergreen-settings/src/icons.rs) tries Breeze and Adwaita after hicolor. Konsole and Settings itself name icons that only a full theme provides, and both appeared without one. A letter still stands in when no installed theme has the icon, as for XTerm here.

## Verification

Run on the Intel Iris Xe test laptop in private sessions with virtual outputs.

| Check | Software | Iris Xe |
|---|---:|---:|
| Formatting, Clippy, locked build | Passed | — |
| Unit tests | 166 | — |
| [Private session cases](../../crates/evergreen-session/tests/private.rs) | 95/95 | Settings only |
| Settings cases, repeated twice on the final code | 9/9, 9/9 | 9/9, 9/9 |
| Panel cases | 32/32 | — |
| Sandbox permissions | 1/1 | — |
| [Browser choice](../../scripts/tests/browser-defaults.py) through the real window | Passed | Passed |

`check-apps` also passed `panel`, `lock-menu`, `lock-menu-rtl`, `lock-menu-keys`, `lock-menu-search`, `quick-firefox`, `quick-dolphin`, `konsole` and `search` with software rendering. Every page was viewed at 200% on a 2560 × 1440 output in a normal and a maximized window, in a snapped half, and in the 640 × 360 logical space of a small screen at 200%.

The Settings cases sample new positions. Opening the shortcut chooser is now recognized by its search field, because the page behind it has the same tone where the first result appears. The first Iris Xe run failed one Settings case: the test sampled the inner row of the ring around a picture, which a graphics card smooths. It now samples the outer row, which is exact in both renderers.

**An existing intermittent failure.** An earlier full run failed `manager_recovery_keeps_clients_and_focus_and_stops_after_one_attempt`. Its log shows no focus change after the click on the first task. Alone it passed 12 of 12. With eight copies at once, unmodified `031c80d` failed 5 of 40 runs at the same check and this branch 0 of 40. This change does not address the cause.

## Remaining

- Physical display, real login and the installed trial are untouched. Judge the result by eye there.
- Right-to-left layout was checked for Start only.
- Without Breeze or Adwaita installed, more applications show a letter.

