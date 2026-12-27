# Every program opens, or says why not

Work ID: L68. Date: 2026-12-27. Follows [L66](2026-12-27-startup-programs.md).

The maintainer asked for a quality pass over what is there. This one opened every installed program of the test laptop from Start, by name, in a private session with the environment, services, language and GPU of a real login. Earlier checks lacked parts of that, which hid the [dark colors](2026-12-26-dark-apps.md) and the [tray icons](2026-12-27-tray-icons.md).

## What was wrong

| Seen | Cause |
|---|---|
| “No matches” for Cachy-Update, btop++, Vim and Micro | Start left out every entry with `Terminal=true` |
| No icon in the taskbar for CachyOS Hello | Windows were matched with the name of the desktop file only |
| A click on XTerm, UXTerm, TigerVNC or FLUID did nothing | They need X11 and end with an error, which only went to a log |

## Change

- **Programs for a terminal** open in the terminal chosen in Settings, otherwise in the first one. The [desktop entry](../../crates/evergreen-settings/src/desktop.rs) of the terminal names its option for a command (`X-TerminalArgExec`). Without one it is `-e`. This also holds for programs that start at login. They are not suggested as favorites, cannot be the web browser and do not open folders. Without a terminal they stay out of the list.
- **Icons** are found by the desktop ID, then by `StartupWMClass`, then by both without regard to case. This also covers Alt+Tab.
- **A program that ends with an error** within 20 seconds, before any new window appeared, gets a notification: “XTerm did not open”. If a window was there, the panel says nothing, because the program could speak for itself. A replaced window manager counts its windows from the start again, and the panel takes that into account.

## Checks

`check-apps programs` brings its own entries: one for a terminal, one with another window name and one that fails. Release 37 does not pass it. Startup programs still start if `settings.toml` is damaged; only the choice of the terminal is lost. That was tried once in a private session. Unit tests cover the command line, a terminal that disappears while Start is open, and the order of names.

31 programs were opened with the new build and looked at. All of them show a window with the right colors, and all but one an icon. The window with Chrome’s terms, once in a new profile, does not tell its name.

## Remaining

- While `settings.toml` is damaged, Settings and the taskbar say so, and Settings saves nothing. The file has to be corrected by hand. Release 37 does the same.
- Info Center, Menu Editor, Emoji Selector and one of two System Settings entries are only for Plasma, by their own wish. They stay hidden.
- Programs that need X11 still do not run. The notification does not say that this is the reason.
- Spectacle opens and explains that it needs KWin. Evergreen has its own [screenshots](2026-12-24-screenshots.md).
- A program in Alacritty is called “Alacritty” in the taskbar if it does not set a title.
