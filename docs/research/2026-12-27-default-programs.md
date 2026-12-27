# Files open in the program made for them

Work ID: L69. Date: 2026-12-27. Follows [L68](2026-12-27-starting-programs.md).

The quality pass opened and saved files in real programs, in a private session like a real login. Opening and saving inside KWrite, Gwenview, Firefox and Chrome works. Opening a file from outside often chose the wrong program.

## What was wrong

| File | Evergreen, release 37 | Plasma |
|---|---|---|
| Pictures | Chrome or Firefox | Gwenview |
| Text, Markdown, CSV | micro, in a terminal | Kate |
| JSON | Firefox | Kate |
| XML | Chrome | Chrome |
| Python, shell scripts | micro, Vim | micro, Vim |
| FLAC | Firefox | Firefox |

`xdg-open` showed nothing at all for the files that belong to micro or Vim. The owner’s account on the test laptop had the same defaults as a new one.

A desktop names its default programs in a list. Plasma has `kde-mimeapps.list`, and Evergreen had none. Then the order in a generated cache decides.

## Change

The package installs [`evergreen-mimeapps.list`](../../packaging/arch/evergreen-mimeapps.list) in `/usr/share/applications`. It covers text and source code, tables, pictures, videos, music, PDF, archives and folders. The first installed program of each line counts. Names of programs that are not installed here come from the file lists of the Arch packages.

- What a person chooses, for example in Dolphin, is saved in their own `mimeapps.list` and comes first.
- Web pages, links and email are not in the list. [Settings](2026-12-21-browser-defaults.md) chooses the browser.
- Types with special programs, such as calendars, contacts, translations, TeX and subtitles, are left out. PDF names document viewers only, so a browser still opens them if there is none.

## Checks

`check-apps programs` asks `xdg-mime` and GLib for ten types and tries a choice of the person. Text, a picture, JSON, Python and a folder were opened with `xdg-open`, and text and a picture from Dolphin, with and without the list, and looked at.

## Remaining

- `xdg-open` cannot open a file in a program that needs a terminal. The list avoids that for common files.
- Dolphin opens such programs in Konsole, also if another terminal is chosen in Settings.
- There is no page in Settings for default programs other than the browser and the terminal.
