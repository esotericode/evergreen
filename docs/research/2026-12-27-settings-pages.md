# Every page of Settings, used like a person would

Work ID: L72. Date: 2026-12-27. Part of the quality pass after release 38.

All nine pages were opened at 1920×1200 and 1280×720 in a session like a real login. Nothing is cut off. Then each choice was made with keys and pointer, and its effect was looked at outside Settings.

## What was wrong

| Seen | Cause |
|---|---|
| Uninstalling the chosen terminal took every program that needs one out of Start, `btop` for example. Super+3 did nothing. | A chosen terminal was never replaced by another one. That rule is from the time when only one button used it. |
| With no terminal at all, Settings offered such programs for the taskbar and Startup. They could not open. | Start left them out, Settings did not. |
| In Startup, the selection moved to another program when one was installed or removed above it. The next Space or Enter then changed the wrong one. | The list remembered the number of the row. |
| About showed `Version 0.1.0` for every release. | Releases differ only in the number of the package. |
| Ctrl+O for a picture did nothing with a Greek or Russian keyboard layout. | It compared the letter. The other shortcuts use the position of the key. |

## Change

- If the chosen terminal is missing, the first installed one [stands in](../../crates/evergreen-settings/src/desktop.rs), as with **Automatic**. Settings still says **Unavailable. Choose another.** and the choice stays in the file, so it counts again after a new installation.
- Settings and Start leave out the same programs.
- The [Startup page](../../crates/evergreen-settings/src/startup.rs) keeps its selection on the same program. If that one is gone, nothing is selected until the next arrow key. The same goes for the list of applications to add, also when the file is edited elsewhere. A click names its program, not its row.
- What **Automatic** shows and what opens follow one rule, also if the session names a terminal that is not installed.
- About shows the release. The [package](../../packaging/arch/PKGBUILD) passes its number to the build. A build without one shows the version alone.

## Checks

Unit tests cover the missing terminal in Start and Settings, programs without a terminal and the changing list. Two session cases had held on to the old rule, that no other terminal may be used without asking. They now expect the replacement, and that Settings keeps the choice until somebody makes a new one. Tried with real programs on the test laptop:

- Konsole chosen, then Super+3 and `btop` from Start. Both use Konsole. After the choice points to a terminal that is not there, both use Alacritty.
- A picture chosen with Ctrl+O and the KDE dialog, then applied.
- KCalc on Super+2 and in Startup, both saved and the first one opened.
- Pasting in the chooser, also from a program that hangs, and with the middle button.

A second agent tested the first version on its own and found three cases it had missed: a selected program that is removed, an edit of the file while the list to add from is open, and a session default that is not installed. All are among the tests now.

## Remaining

- XTerm and UXTerm are in the list of terminals although X11 programs do not run in Evergreen.
- The power page could not be tried, because the test session has no access to the real power controls.
- A damaged `settings.toml` has to be corrected by hand. Evergreen reports it and never overwrites it.
