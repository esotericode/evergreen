# L40 · Missed notifications

**2026-12-23 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Why now

A [card](2026-12-23-notifications.md) that timed out was gone. Someone who looked away for ten seconds could not find out what it said. An urgent card stayed until someone clicked its cross, so it could not be dismissed without a pointer. There was also no way to keep messages off the screen during a call.

## Design check

“Something popped up. What was it?” The first place to look is the corner where it appeared, next to the clock. Windows, Plasma and GNOME all keep their list there. A bell is the usual sign for it.

| Question | Answer |
|---|---|
| Where is the list? | Behind a bell beside the speaker and the clock. It opens in the same corner as the cards. The speaker stays where it was, and Super+B, End, Enter still opens the volume. |
| How do I open it without a pointer? | **Super+N**, with the newest message selected. The bell is also part of the Super+B order. |
| How do I notice that I missed something? | A blue dot on the bell, until the list is opened. |
| What does it hold? | Everything nobody acted on, newest first, with the time it arrived. Up to ten lines of a message instead of three. |
| Can I still answer? | Yes. A click or Enter opens the message, and its buttons work, as long as the app is running. |
| What about cards that are still on screen? | They move into the list when it opens. They have been seen then, so they do not come back afterwards. This is how the keyboard reaches an urgent card. |
| How long are messages kept? | Until they are opened, dismissed, withdrawn by the app or cleared, or until sign-out. The newest 50 are kept. No time limit, since the reader may be back only after a weekend. |
| What if a message arrives while I read? | It joins the list without a card. The selection and the text being read stay where they are. Clicks are ignored for half a second after rows move. |
| Who else can read it? | The list is in the panel’s memory only. Locking closes it. Nothing is written to a file or a log. |

**Do Not Disturb** is the last row of the list, close to the bell. New messages then go straight to the list, and only urgent ones appear. The bell gets a stroke through it, so the state is visible without opening anything. It ends at sign-out, so nobody misses messages for days after forgetting about it.

An app can mark a message as transient, meaning it should not be kept. Such a message is shown once and never listed. With Do Not Disturb on, it is dropped.

After a long time behind the lock screen, up to six messages take their turn as cards. Earlier ones go straight to the list. Before, up to 32 took turns, which could fill the corner for half a minute.

## How it works

1. The [stack](../../crates/evergreen-panel/src/notifications.rs) no longer closes a card when its time is up. It marks the card as kept and unread. The notification stays open on the bus, so a later click still reaches the app. The service now advertises `persistence`, the [specification’s](https://specifications.freedesktop.org/notification/latest/) name for this.
2. The [list](../../crates/evergreen-panel/src/notifications/list.rs) holds the selection, the scroll position and the keyboard rules. The selection follows the message, not the row. If the app withdraws the selected message or changes its buttons, the selection is dropped, so the next Enter does nothing.
3. The [view](../../crates/evergreen-panel/src/notifications/view.rs) draws the same cards in both places. The surface is as tall as its rows, within what the taskbar leaves free.
4. Super+N adds one target to the private channel between the manager and the panel, which is now version 16.

On a bar narrower than 840 pixels, one status icon stays beside the chevron instead of two. A chevron never stands in for a single icon, since it needs the same room. This makes room for the bell and leaves the window buttons as they were. The narrow layout used to start at 760 pixels.

## Verification

Run on the Intel Iris Xe test laptop in private sessions with virtual outputs.

| Check | Software | Iris Xe |
|---|---:|---:|
| Formatting, Clippy, locked build | Passed | — |
| Unit tests | 228 | — |
| [Private session cases](../../crates/evergreen-session/tests/private.rs), Noto Sans | 103/103 | 103/103 |
| Private session cases, DejaVu | 103/103 | — |
| Panel cases, Noto Sans | 37/37 | 37/37 |
| Panel cases, DejaVu | 37/37 | — |
| `notification-list`, `notifications`, `notifications-firefox`, `notifications-chrome` | 4/4 | 4/4 |
| `check-apps --locks` cases, run in parallel groups | 54/54 | — |
| Other `check-apps` cases | 34/34 | — |
| Sandboxed permission check | Passed | — |

**An earlier round had five failures.** 29 of the 34 other `check-apps` cases passed in it. `tray`, `volume` and `profiles` used fixed positions that no longer matched the narrower window buttons and the new bell. The [tests](../../scripts/tests/applications.py) now use positions inside the buttons. `dialog-chrome` failed once and passed when repeated, as it has before. `panel125` is described under [Remaining](#remaining). The table shows the round after these corrections.

**Two hosted failures.** `notification-list` failed in the [first complete run](https://github.com/esotericode/evergreen/actions/runs/51451223698) because the test did not wait. A second message arrived before the panel had handled Home, so Home selected that one. On two cores with six copies at once, the old test failed the same way in 2 of 6 runs. With that corrected, 3 of 12 runs typed before the window had the keyboard back. The test now waits for both and passed 18 of 18 under the same load.

`app_colors_keep_wallpaper_and_color_drafts_separate` failed on the [commit before](https://github.com/esotericode/evergreen/actions/runs/51451169638) and passed on the next, which has the same code. It typed in Start and saw no highlighted result within eight seconds. This is not explained. That search passed 122 of 122 times on `main` at `01f99ae` and 145 of 145 times here, with up to four copies sharing one core. The run already had the first-search fix from [PR #50](https://github.com/esotericode/evergreen/pull/50), so that fix may not cover every cause.

[`notification-list`](../../scripts/tests/notifications.py) runs on a private bus. It opens and closes the empty list with the bell, answers a timed-out message and an urgent one by keyboard, dismisses one with Delete, and sends messages while the list is open. It withdraws the selected message, turns Do Not Disturb on with the pointer and off with the keyboard, locks the screen with the list open, clears everything through Super+B and restarts the panel.

The list was viewed with short, long and Arabic text, with buttons, on a mirrored desktop, at 200% and with DejaVu.

## Remaining

- **First click after a panel crash.** On a busy computer, the first taskbar click after the panel was killed can do nothing. In side-by-side runs `panel125` lost it in 7 of 16 runs on `main` at `01f99ae` and in 4 of 16 here. The cause is not confirmed. [`Change::Down`](../../crates/evergreen-panel/src/tasks.rs) ignores a press on a button drawn from an older window state, so start there.
- **Everyday use.** Nobody has used it in the trial yet. Chat and mail apps may update or withdraw their messages in ways the scripts do not.
- **Panel restart.** The list is lost with the panel. Writing it to a file would leave private text on the disk.
- **Bringing the app forward.** As with cards, a click reaches the app, but River 0.5.2 leaves its window where it is.
- **Grouping.** Messages from one app are not grouped.
