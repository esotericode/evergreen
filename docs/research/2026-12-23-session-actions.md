# L38 · Sleep, sign out, restart and shut down

**2026-12-23 · [M4](../../ROADMAP.md) · [Q8 and Q9](../QUALITY.md)**

## Design check

“I am done for today. Let me turn this off.” Until now the only way out was Ctrl+Super+Escape twice, which nobody finds by looking. Restart, shut down and sleep had no command at all. People look for these in Start, so that is where they are.

**Power** is the last row of the Desktop column and opens its own page. It replaces **Close menu**, which repeated what Escape, a click outside and a second click on Evergreen already do. The menu keeps its size.

| Question | Answer |
|---|---|
| Can a slip turn off the computer? | Nothing is selected when the page opens. The place where **Power** was is empty there, so a double click lands on nothing. A second Return does nothing either. |
| Is unsaved work safe? | Every window is asked to close and can show its save prompt. A window that stays open cancels the action. |
| What if the computer cannot do it? | The login service is asked before any window closes. A refusal leaves the desktop as it was. |
| How do I know why nothing happened? | A notice above the taskbar stays for five seconds, such as “Shutdown cancelled. A window is still open.” |
| Can I type it? | Yes. `restart` or `reboot`, then Enter. A partial word lists the action without selecting it. |

There is no second confirmation. The save prompts protect the work, and a page of its own already separates these actions from everyday ones.

The [design study](../design/README.md) shows a shut down button with a small menu beside it. One labeled row takes fewer precise clicks and never puts shutdown one click from the search field.

## How it works

1. The [panel](../../crates/evergreen-panel/src/launcher.rs) names the action to the manager. The request is tied to the current connection and unlocked period.
2. The manager starts Lock and Sign out itself. It passes Sleep, Restart and Shut down to the [supervisor](../../crates/evergreen-session/src/power.rs).
3. The supervisor calls `CanSuspend`, `CanReboot` or `CanPowerOff` on login1, then `ListInhibitors`. Only a plain `yes` without a blocking inhibitor goes ahead. Delay inhibitors, such as Evergreen’s own sleep guard, do not block.
4. Sleep calls `Suspend`. The existing [sleep guard](2026-12-21-sleep-lock.md) locks first.
5. For Restart and Shut down the [manager](../../crates/evergreen-wm/src/leave.rs) waits for the menu to give up the keyboard, then asks every window to close. This is the same path as signing out.
6. When no window is left, the supervisor stops its children and calls `Reboot` or `PowerOff`. None of these calls can open a password prompt.

A frozen application causes no events at all. The close deadline used to be checked only when something else happened, so an old request could end the session much later. The deadline now schedules its own check.

## A key order bug

The new cases failed at first. Return went through the search field while the arrow keys took a second route, so fast typing could deliver Return before the arrow that chose the row. On this page that would start the wrong action. The [search field](../../crates/evergreen-panel/src/launcher/search.rs) now sends both in the order typed. This also affected the older menu pages.

## Verification

Run on the Intel Iris Xe test laptop in private sessions with virtual outputs.

| Check | Software | Iris Xe |
|---|---:|---:|
| Formatting, Clippy, locked build | Passed | — |
| Unit tests | 206 | — |
| [Private session cases](../../crates/evergreen-session/tests/private.rs), Noto Sans | 103/103 | 103/103 |
| Private session cases, DejaVu | 103/103 | — |
| Panel cases, Noto Sans | 37/37 | 37/37 |
| Panel cases, DejaVu | 37/37 | — |
| `check-apps --locks` cases, run in parallel groups | 54/54 | — |
| Other `check-apps` cases | 32/33 | — |
| Sandboxed permission check | Passed | — |

The Noto Sans runs came before `main` was merged in, which changes one display test. The DejaVu run came after. The Power page, its search results and the notice were also viewed at 100%, 200% and 400%.

**Intermittent failure.** `dialog-chrome` timed out once, waiting for Chrome to become active after Escape closes its file dialog. It depends on load and is not new. With six cases at a time it failed 3 of 24 repeats here and 5 of 24 at `c0bc48c`, without this feature. With four at a time both passed 12 of 12. The cause is not known yet.

The four `power-*` cases run against a fake login1 on a private bus. They cover a blocking application, an authentication challenge, a rejected restart, a frozen window that wakes after the cancellation, and sleep while a video holds an idle inhibitor. Three live cases cover sign-out by pointer, a GTK save prompt that cancels it, and a silent window.

## Remaining

- **Hosted checks.** [Both jobs](https://github.com/esotericode/evergreen/actions/runs/51407776663) passed in [PR #47](https://github.com/esotericode/evergreen/pull/47), and [again on `main`](https://github.com/esotericode/evergreen/actions/runs/51411108619) after the merge.
- **Real hardware.** Nothing here has slept, restarted or turned off a computer. Try all four from the trial login.
- **Slow applications.** A window has three seconds to close. An application that needs longer cancels the action, and choosing it again works once the window is gone.
- **Another signed-in user.** Restart and Shut down are refused with “Restart needs an administrator.” Evergreen has no password prompt for this yet.
- **Which application blocks.** The notice says that one does, without its name.
- **Failed final request.** If login1 rejects the restart after every window has closed, the session has already ended and the login screen appears. The reason is only in the log.
