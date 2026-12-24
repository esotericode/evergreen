# L42 · Start with favorites beside every application

**2026-12-23 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md) · [Decision 0008](../decisions/0008-start-favorites.md)**

## Why now

The maintainer asked for a Start menu that makes more sense and looks better. The old one spread its content over four pages: home, all applications, shortcuts and power. Opening an application that was not in the first three rows took a click on **All applications**, a scroll and another click. Half of the home page went to commands that also have a key, and nothing on it could be chosen by the user.

## Design check

| Question | Answer |
|---|---|
| Where are my applications? | All of them are visible from A to Z as soon as Start opens. |
| How do I keep one close? | Point at it and click its star, or press **Ctrl+D** on the selected row. It joins the end of the favorites. |
| What if I click the star by mistake? | Click again. The row stays where it is until Start closes, so the same click undoes it. |
| What is there on the first day? | One application for each everyday task that the taskbar does not cover: mail, documents, notes, photos, video, calculator and system monitor, as far as they are installed. |
| What does Enter do after typing? | It opens the best match, which is already selected. |
| Can Enter restart the computer? | Only after the full name, or after choosing the row with an arrow. |
| Where is Power? | In the same corner as before. It opens a small menu above its button instead of a page. |
| Where did the other commands go? | Search finds them. The shortcuts are a page in [Settings](../INTERACTIONS.md). |

## Rules worth knowing

- **Ranking.** An exact name comes first, then favorites, quick launch and the terminal, then names that start with the text, then other words of a name or its role, then keywords. Letters in the middle of a word count only when nothing else matches. Session actions come after every application unless their name is complete.
- **Everyday words** come from the category in the desktop file, so `file` finds the file manager and `photo` the image viewer without a list of known programs.
- **Keys.** The ends of a list hold. Wrapping would have put Shut down one Up away from the best match for `s`. Tab changes the column, or moves through the results.
- **Rows stay under the pointer.** Saving a favorite reloads the list of applications. If nothing else changed, no row moves until Start closes. Suggestions also change only while it is closed.
- **One layout.** The menu is 528 pixels wide on every display. A short display shows fewer rows, from ten down to four.
- **The file.** `start.toml` holds up to 32 desktop IDs. An application that is missing keeps its place in the file. If another program changed the list in the meantime, nothing is overwritten and Start shows the message in place of the heading.

## What the review found

The design was reviewed three times before it was finished: for its appearance, in everyday tasks and by trying to break its rules. No one outside the project took part. They led to these changes:

- Outer margins of 8 pixels everywhere, and the same outline on Power and Lock as on the Evergreen button.
- No wrapping, and no effect for a press on a session action within 400 ms of opening the Power menu. A slipped double click cannot reach Sleep.
- After saving a star, the reload cleared the row under the pointer. A second click would have opened the application.
- After a wheel step, the wrong row could stay marked, because Iced remembers the pointer by position in the list. The drawn part of the list now moves in steps of eight rows.
- A press outside the search field took its focus, and keys sent right after it were lost.
- Start and Settings could block each other’s save. Both now wait for up to a second.

## Verification

All runs used virtual outputs on the Iris Xe laptop. Nothing touched a signed-in session.

| Check | Result |
| --- | --- |
| Formatting, Clippy, locked build | Clean |
| Unit tests | 243 passed |
| Session cases in software and on the GPU | 101 of 101 each |
| Session cases with DejaVu | 100 of 101, see below |
| Panel cases in software, on the GPU and with DejaVu | 37 of 37 each |
| Notification cases | 4 of 4 on both renderers |
| `--locks` | 52 of 54, see below |
| Other `./scripts/check-apps` cases and the sandboxed `check-f01` | 33 of 34, see below, and passed |

- **DejaVu** found a real fault. “Keyboard Shortcuts” wrapped in the Settings sidebar and pushed About down. The row now says **Shortcuts**, and the page keeps its full title. All 13 Settings cases then passed with that font.
- **`power-restart`** failed because of its test. It looked for the notice where the wider menu now is, and pressed Alt+F1 before the closing menu had returned the keyboard. The manager ignores the shortcut in that moment, as before. With the [test](../../scripts/tests/sleep.py) corrected it passed 32 of 32.
- **`sleep-prompt`** sometimes misses the cleared state of the password field. It failed in 2 of 6 runs on `main` and 3 of 12 here.
- **`profiles`** failed once in the busy round and then passed 5 of 5.
- A session case about search selected its result too early on the GPU in 2 of 20 runs, because the test took the text for a miss as the result. It now tells them apart and passed 32 of 32.

Pictures of the menu at 100%, 200% and 640×360, from right to left and with DejaVu were compared with the design. From right to left, the scrollbar had shifted the favorites against Settings below them, and the word Power stood at the wrong end of its button. Both are fixed.

## Remaining

- **Touch** cannot add a favorite, because the star appears under a pointer. It can only scroll the list by its bar.
- **Workspaces** have no visible control until the taskbar gets its switcher. Super+Page Up, Super+Page Down, the task menu and search work.
- **Folders** such as Documents are not found by search yet. Opening one needs a safe way to pick the file manager.
- **Later ideas:** Super alone to open Start, reordering favorites, a menu on right-click and letters that jump through the list.
- Nobody has used it in the trial yet.
