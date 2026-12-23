# L37 · One look and one set of controls

**2026-12-23 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Design check

The maintainer asked for an audit of the whole interface: is it consistent, easy to use and good to look at? Every surface was captured at 200% on the Iris Xe laptop before and after the change. The set covers Start, the bar, its popups, window title bars and each Settings page in a normal and a snapped window. The densest pages were also viewed in the smallest one.

Each part worked. Together they had drifted, because features landed one at a time with their own colors, tab styles and wording. This change keeps every command, shortcut, saved value and Apply rule from [0007](../decisions/0007-settings-and-start.md).

| Where | Before | Now |
|---|---|---|
| Keyboard shortcuts in Start | Left out snapping, maximizing, closing, locking and signing out | Window commands on the left, desktop commands on the right, including sign-out |
| Pressed, hovered and selected controls | Different grays and blues in Start, the tray, the task list and Settings | One shared set in [theme.rs](../../crates/evergreen-settings/src/theme.rs) |
| Popup outlines and corners | Two outline grays, with corners from 3 to 12 | One outline. Corners are 4 for marks, 6 for controls and 8 for cards and popups |
| Crowded taskbar | Icons disappeared and the app name used up the label, as in “Field no…KWrite” | The icon stays and the label goes to the document name |
| Settings page names | Quick launch under Taskbar, Touchpad under Mouse & Touchpad, Default applications under Applications, none under Customization | The name of the category. A narrow page with tabs leaves it to the category list |
| Two-part pages | Small tabs in Customization, large cards in Applications | The same switch beside the page name. Applications also names each current app there |
| Choosing a delay | Eight buttons in Screen Lock, lists in Power | The same list on both pages |
| Settings footer | Its own wording on each page, repeating the saved value or listing keys | **Not applied** for a draft, a red line for a problem, otherwise empty where the page already shows the value |

The current app beside **Terminal** and **Web links** keeps the [L23](2026-12-22-settings-polish.md) intent that Applications says what is set. A wallpaper draft adds **All displays**, because one picture covers all of them.

An open delay list takes the first Escape. The next one reverts the draft. The arrow keys on Screen Lock still step through the delays without opening the list.

## Verification

Run on the Intel Iris Xe test laptop in private sessions with virtual outputs.

| Check | Software | Iris Xe |
|---|---:|---:|
| Formatting, Clippy, locked build | Passed | — |
| Unit tests | 197 | — |
| [Private session cases](../../crates/evergreen-session/tests/private.rs), Noto Sans | 100/100 | 100/100 |
| Private session cases, DejaVu | 98/100, 99/100 | — |
| Panel cases, Noto Sans | 37/37 | 37/37 |
| Panel cases, DejaVu | 37/37, 37/37 | — |

The software run with Noto Sans came before the last label change on the shortcuts page. The others used the final code.

**Intermittent failures with DejaVu.** Three cases failed once each across the two full runs.

- `gtk_tray_keyboard_attention_and_lost_selection` failed 6 of 12 repeats here and 5 of 12 on `d946852`.
- `launcher_applications_reorder_cancels_a_held_click` then passed 40 of 40 repeats here and on `d946852`. The single failure is unexplained.
- `manager_recovery_keeps_clients_and_focus_and_stops_after_one_attempt` has the lost click described in [L23](2026-12-22-settings-polish.md).

`check-apps` passed 80 cases with software rendering. They are the nine default cases, all 50 lock, idle, sleep and login-switch cases, both App colors cases, the three browser-choice cases, and 16 for the menu, tray, volume, quick launch and window controls. `browser-defaults` first failed because its click position belonged to the old Web links card. It passed with the new position. `lock-menu-search` and `sleep-settings` each failed once while another build was using the laptop, then passed three of three.

The hosted checks use DejaVu, which is wider than the laptop's Noto Sans. The first captures with DejaVu showed one key cap breaking onto a second line on the shortcuts page. Labels there are now shorter and a cap stays on one line. The launcher hover check sampled a point that the wider label covers, which also failed on `d946852` in this setup. It now samples above the label. A test session clears its environment, so setting `FONTCONFIG_FILE` has no effect. Replace the file for one run instead, with a `fonts.conf` that lists only DejaVu:

```sh
bwrap --dev-bind / / --ro-bind fonts.conf /etc/fonts/fonts.conf \
  cargo +stable test --locked -p evergreen-session --test private -- --ignored
```

Colors and positions sampled by the live tests moved with the design. The Screen Lock case now opens the list, closes it with Escape, picks **Never** by pointer, and saves a new delay after an outside repair of a broken file.

The first Iris Xe run failed one case, `launcher_applications_narrow_scroll_back_and_open`. The list had scrolled the selected row under a resting pointer, and that row now has its own tone. Software rendering kept the plain selected tone. Both are correct, so the check accepts either.

## Remaining

These need a decision or a larger change:

- **Leaving the desktop.** Sign-out exists only as Ctrl+Super+Escape twice. Restart, shut down and sleep have no command. A session entry in Start is the most useful next step for [M4](../../ROADMAP.md).
- **X11 terminals.** XTerm and UXTerm appear in the terminal list, but X11 applications cannot run in this session.
- **Status text.** Network and battery are words beside an icon-only speaker, and neither opens anything.
- **Task menu.** Maximize and Restore are missing for a visible window. The panel needs a new request to the manager.
- **Tray captions.** The Super+B caption opens at the right edge instead of above the selected icon.
- **Smallest Settings window.** Categories are icons whose names appear on hover.

Trial release 20 is installed. Nobody has checked it on the physical display yet. Right-to-left Settings were not checked. [Both hosted jobs](https://github.com/esotericode/evergreen/actions/runs/51400691434) passed at `c0bc48c` in [PR #46](https://github.com/esotericode/evergreen/pull/46).
