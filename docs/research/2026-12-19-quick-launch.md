# B07 · Quick launch alongside running windows

**2026-12-19 · M2 · [Grove](../decisions/0004-grove.md) · [Q3](../QUALITY.md) partial**

Click a shortcut or use Super+1, Super+2 or Super+3. The defaults are Dolphin, Firefox and the terminal selected for the menu. These are starter choices for the private session. They leave system file and browser preferences alone. Choose other installed desktop IDs with [EVERGREEN_QUICK_LAUNCH](../DEVELOPMENT.md). A missing entry leaves a muted number in its place so the other keys keep their meanings.

A shortcut always requests a launch. The application decides whether to open another window. Each actual window gets its own [task button](../INTERACTIONS.md). The manager identifies the windows even when several belong to one application or the panel restarts.

## Implementation and checks

- The [panel](../../crates/evergreen-panel/src/quick.rs) shares the [menu catalog and launch worker](../../crates/evergreen-panel/src/applications.rs). Replacing the entry during a press or leaving the button cancels that click. The [manager](../../crates/evergreen-wm/src/shortcuts.rs) sends only the numbered position. Both ends need [channel version 6](../ARCHITECTURE.md). A key press keeps its original one-second deadline through launch.
- The [icon worker](../../crates/evergreen-panel/src/quick/icons.rs) uses freedesktop-icons, image and resvg. It reads up to 2 MiB plus a byte to detect oversize files, limits PNG dimensions to 1024 × 1024, disables SVG image references and fits the result within 48 × 48. The application initial stands in for missing or unsupported icons. No application artwork ships here.
- The four new [private tests](../../crates/evergreen-session/tests/private.rs) exercise repeated launches, independent tasks, changing a target during a click, menu focus, expired keys, gaps and panel replacement at narrow width. Unit cases also check invalid desktop IDs, cancelled hints, broken icons, size limits and alpha conversion.
- An early inline hint covered the first task when the pointer rested on a launcher. Both browsers had focus but the visible task check timed out. Hints now appear after 600 ms on a separate input-transparent surface above the bar.
- A software run exposed an intermittent [menu](../../crates/evergreen-panel/src/launcher.rs) problem at 200%. Two quick Page Down presses selected row 11 but the viewport could still show the first five rows. Each keyboard scroll now uses a fresh widget ID. A regression test delivers the previous scroll report after the second key. All 11 launcher and quick launch cases passed 12 consecutive software runs after the fix.

## Native application results

On a ThinkPad T14 Gen 5 running CachyOS, the Intel GPU used i915 and Mesa 26.3.2. Rust 1.100.1, [upstream River](../decisions/0001-compositor.md) 0.5.2, Iced 0.14.0 and iced_exwlshell 0.21.4. The [offline runner](../../scripts/check-apps) used disposable homes, virtual outputs and virtual input. Repeat each case separately as described in [Build and test](../DEVELOPMENT.md).

At 125%, click once, press the corresponding number shortcut, replace the panel and click again. Each application opened a new focused window with zero, one and two windows already open in its test profile. The first two handles survived panel replacement. Alt+F4 removed one task at a time and focus returned to the preceding window.

| Case | Installed version | Position | Intel result | River frame warnings in that run |
|---|---|---|---|---|
| `quick-dolphin` | Dolphin 26.12.0 | 1, default | Passed | 0 |
| `quick-firefox` | Firefox 162.0.1 | 2, default | Passed | 1 |
| `quick-chrome` | Google Chrome 159.0.8154.112 | 2, explicit | Passed | 1 |
| `quick-kwrite` | KWrite 26.12.0 | 2, explicit | Passed | 0 |

Alacritty 0.17.0 and Konsole 26.12.0 each opened from the menu and again with Super+3, received typing and exited. All six checks also passed in software. The browser counts describe [River deadline messages](2026-12-19-firefox-startup.md). They do not measure visible frame loss.

Reviewed captures with two KWrite documents at 100%, 125% and 200% on a 1280 × 720 output. At 640 logical pixels wide the Evergreen mark remains, the word disappears and both labeled tasks still fit. The existing inactive text input diagnostic also appeared during capture.

## Limits

The tests exercised real rendering and applications with simulated displays and input. Physical timing and direct input remain unverified. These profiles all created new windows. Reuse of a single window, menu launches with existing windows and default browser handling remain open in the [browser matrix](../COMPATIBILITY.md). Preferences are read at startup. Live editing, broader icon theme coverage, long and right-to-left labels and the tray remain future work.

## B07-F1 · Immediate typing after Escape

The [first hosted run](https://github.com/esotericode/evergreen/actions/runs/50521871282) saw only one edit and clear instead of two in the plain text check. Locally, removing the delay between Escape and the next letter on reopening reproduced a missing edit and let an extra key reach the client. The hosted trace does not identify the exact event order.

Iced's text input releases focus on Escape. The previous panel requested focus again through a later operation. A letter in the same input batch could be lost. The [search field](../../crates/evergreen-panel/src/launcher/search.rs) now handles Escape synchronously and queues it with the edits. The [live test](../../crates/evergreen-panel/tests/river.rs) keeps the original spaced sequence on first open and the immediate sequence on reopening. Both require two edits, two clears and exactly one key in the underlying client after dismissal.

The plain and Hangul tests passed together three times on Intel and seven times in software. A [session case](../../crates/evergreen-session/tests/private.rs) also cleared a miss and immediately found the terminal. The earlier F04 composition and timeout reports remain open. The inactive input diagnostic still appears during composition.
