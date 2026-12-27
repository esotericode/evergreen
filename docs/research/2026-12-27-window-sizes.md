# Windows keep their size

Work ID: L74. Date: 2026-12-27. Part of the quality pass, tried with the programs of release 39.

One window at a time was opened on a plain wallpaper and its edges were measured from the picture after every action: snap left and right, maximize and restore with the keyboard, drag to an edge and pull off again, double-click the title, resize at a corner and at the side, minimize and bring back, full screen, send to the other workspace and back, close.

## What was wrong

- **Small GTK windows grew.** Meld opened 348 pixels high and came back from the maximized state with 400. GTK 3 adds the room for its shadow twice while it changes state, so for a moment it reports a minimum that is up to 52 pixels too large, and it applies that minimum to itself. Evergreen kept the larger size for good.
- **Firefox went to the right edge.** It opens maximized on a small display. On the first restore it ignores the size it is offered and uses its own. Evergreen had placed it for the offered size.

## Change

Both are in the [placement rules](../../crates/evergreen-wm/src/geometry.rs) of the window manager.

- If a larger minimum prevented the earlier size, Evergreen offers that size once more as soon as the minimum allows it, within a second. A program that really needs more room keeps it.
- If Evergreen had to guess the size, the window is centered at the size it chooses.

A first attempt offered the earlier size at once. GTK answered with the larger one, and River does not pass on the same offer twice.

## Results

| Title bar | Programs | Result |
|---|---|---|
| From Evergreen | Dolphin, Konsole, Alacritty, KWrite, KCalc, Gwenview, Haruna, mpv, Evergreen Settings | Every action as intended |
| Their own | Chrome, Firefox, Meld, Volume Control, CachyOS Hello | Every action as intended with the change |
| From Evergreen | KDE System Settings | Needs more than half of a 1280 × 720 display, so it stays where it is, as agreed |

The unit tests cover both cases and a program whose minimum really grew. All 111 session cases and 38 panel cases pass.

## Remaining

- A program that is wider than half of the display cannot be snapped, and nothing says so.
- LibreOffice, GIMP and Electron programs are being tried by the second agent.
