# Copying between applications · L62

**2026-12-26** · [Status](../../STATUS.md) · [Decision 0011](../decisions/0011-clipboard.md) · [Limits](../LIMITS.md)

## The report

The maintainer copied text in the ChatGPT desktop application and pasted it into Konsole. Konsole pasted text that had been copied in Konsole earlier. Every further try gave the same old text.

## The cause

Three programs have to disagree for this, and each one follows its own rules.

1. A program copies with the number of the key press or click that asked for it. A program inside a terminal can also copy by itself, with the escape code OSC 52. Konsole then uses the number of the last key it received. If another application copied since, that number is too old.
2. [wlroots 0.20.3](https://gitlab.freedesktop.org/wlroots/wlroots/-/blob/0.20.3/types/data_device/wlr_data_device.c), the library under River, refuses such a copy. It writes that to a debug log and does not tell the application. The newest source is the same. [KWin](https://invent.kde.org/plasma/kwin/-/blob/master/src/wayland/seat.cpp) cancels the refused copy, so the application knows.
3. [Qt 6.12.1](https://github.com/qt/qtbase/blob/v6.12.1/src/plugins/platforms/wayland/qwaylandclipboard.cpp) prefers its own copy for as long as nobody cancels it. It keeps pasting its old text, whatever is copied elsewhere.

The protocol log of the reproduction shows it: ChatGPT copied with number 696, Konsole then asked with 626 and never got an answer. Two later copies in ChatGPT reached River, and Konsole pasted its own text both times.

It is not known which copy of the maintainer’s was refused. Claude Code ran in that terminal. Marking text in it with its default settings sends no escape code.

## What changed

The maintainer then asked for copy and paste that works in general, so the checks cover every kind of application.

- The [session](../../crates/evergreen-session/src/main.rs) sets `QT_WAYLAND_USE_DATA_CONTROL=1`. Qt then uses the protocol of clipboard managers, which has no numbers and always cancels. Sandboxed programs do not get that protocol and keep the old behavior.
- The [panel](../../crates/evergreen-panel/src/clipboard.rs) keeps the last copy in memory and offers it again after its application closed. Before, the text was gone. Taking over makes River refuse older copies, so the panel does it only when nobody else has anything to offer and a window just closed.
- GNOME 51 turned pasting with the middle button off for GTK applications and Chrome. Under Evergreen it worked in Qt applications, Firefox and terminals, and did nothing in the others. The [defaults for Evergreen](../../packaging/arch/50_evergreen.gschema.override) turn it on everywhere. A setting of the user’s own still wins.

Chrome empties the clipboard for a moment before each new copy. A keeper that steps in there would bring back the reported fault. The panel waits 0.3 seconds.

## Checks

On the test laptop, in private sessions with software rendering:

| Check | Result |
|---|---|
| ChatGPT application and Konsole, Konsole copies while ChatGPT has the keyboard | Old text twice before, right twice with the change. Right also after closing ChatGPT. |
| `check-apps copy-konsole-chrome` and `copy-alacritty-chrome` | Pass. Without the Qt setting the first fails at `after-late` with the old text. |
| `check-apps copy-grid-editors` | KWrite, Firefox, Chrome, GTK 4 and GTK 3. All 20 pairs pass. |
| `check-apps copy-grid-terminals` | Konsole, Alacritty, KWrite, Chrome and GTK 4. All 20 pairs pass. |
| `check-apps copy-grid-files` | Files copied and moved between Dolphin windows, a PNG picture and 5.4 MB of text. |

Each grid also marks text for the middle button, pastes into the search field of Start and copies from it, and closes every application right after it copied. What was copied has to survive that. `copy-konsole-chrome` makes sure that `wl-copy --clear` stays cleared.

Two traps for the next test. `wtype` brings a new keyboard layout for each call, and GTK 3 then ignores shortcuts, so the grids use one standard keyboard. Selecting text to delete it marks it too.

## Remaining

- A Qt program in the background can now replace a newer copy. The last one wins, as on X11.
- A copy that outlived its application is lost if the panel restarts.
- Not tried: Flatpak applications, LibreOffice, GIMP, and pasting into the password prompt.
- River takes no reports written with AI, so nothing was sent upstream.
