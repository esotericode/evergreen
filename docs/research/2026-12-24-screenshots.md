# Screenshots

Work ID: L54. Date: 2026-12-24. The Print key did nothing, and a picture of the screen needed a program that Evergreen does not bring along.

## Design check

**Print** freezes what every display shows and dims it. Then there are three ways to go on:

| Action | Result |
|---|---|
| Drag over an area | That area |
| Click, Enter or Print again | The whole display under the pointer |
| Escape | Nothing |

An open menu or tooltip stays in the picture, because the picture was taken before the menu closed. The dragged area shows its original brightness, so its edges are easy to judge. A hint above the taskbar explains the choice and goes away once a drag starts.

The picture goes to two places at once. It can be pasted right away, and it is a PNG file in the `Screenshots` folder inside your own Pictures folder. A card with a small preview says so. A click on the card opens the folder. If the disk is full, the card says that the picture was not saved but can still be pasted.

**Take a screenshot** in Start’s search does the same without the key. It waits until Start has closed.

There is no editor, no delay and no choice of a single window. A drag covers most of that, and a full set of tools belongs in an app.

## How it works

1. The [manager](../../crates/evergreen-wm/src/shortcuts.rs) sends the key to the panel with the volume and media keys. The private channel is now version 18.
2. The [panel copies](../../crates/evergreen-panel/src/screenshot/capture.rs) all displays through `ext-image-copy-capture-v1`, the standard Wayland protocol for this. It uses a short connection of its own and turns rotated displays upright.
3. One [picker](../../crates/evergreen-panel/src/screenshot/area.rs) per display shows the copy. A drag counts in pixels of the display, so the file is as sharp as the screen at any scale.
4. A thread writes the file and [offers the picture](../../crates/evergreen-panel/src/screenshot/clipboard.rs) through `ext-data-control-v1`. The offer lasts until something else is copied or you sign out.

Existing files are never replaced. A second picture in the same second gets a number. Locking the screen ends the choice and drops the copies.

## Two flaws on the GPU

Both were found by watching one color of the display while the picker opened.

- Iced loads a picture above 2 MB in the background. The first frame had only the shade, and the display flashed darker for 30 ms. The picker now loads the picture before its first frame.
- The GPU mixes colors in linear light, so the same shade looked much weaker than with software rendering. Each has its own value now, and the result is equal.

## Checks

- 283 unit tests and 37 panel cases with a private River passed. All 108 session cases passed on the GPU of the test laptop. With software rendering 107 passed in the full run, and the last one passed 9 times out of 9 on its own.
- One new session case drags an area over an open menu, takes a whole display with a second press and with a click, and cancels. It compares each file with the display pixel by pixel, pastes it and opens the folder from the card.
- Another one drags on a display that is turned by 90° and scaled to 125%, up to its edge and beyond it. The area on screen and in the file match the display.
- In a release build the picker appears about 70 ms after the key at 1920×1200, and after 160 ms at 3840×2160. The file is complete 30 ms or 90 ms after the choice.
- A mouse button that is already down when the key is pressed takes no picture when it is released.

The hosted runs found three more things. The new case looked for the hint at a place that a narrower font leaves empty, so it failed wherever only DejaVu is installed. It now looks in the middle. Print had to arrive within 350 ms, a limit made for volume keys that repeat while held. Keys that act once now have a second, as the other shortcuts do. The password agent looked up the account before it queued a question, so a later question could come up first. It now queues at once.

A third hosted run passed everything but one step of the new case: Start did not open after Escape had closed the chooser. The step pressed Super at once, and the desktop drops such a tap until the panel knows that the keyboard is free again. The case now waits for each chooser to close and pauses like a person. The failure did not come back here, also not with the panel stopped for up to 0.9 seconds, so this cause is likely but not proven. Ten copies on two cores showed something else: with software rendering, single pixels at the edge of an icon in Start get a little brighter each time the menu is painted. This is not visible to a person and comes from Iced. The comparison allows four such pixels. After that 20 of 20 copies passed.

The full runs also explained an unreliable older case. The power settings case took **Sleep unavailable** for **Dimming unavailable** and went on too early. It now watches the control itself and passed 12 times out of 12 under load.

## Remaining

- Nobody has pressed the physical key yet. Some laptops only have it together with Fn.
- A video under a hardware overlay or a protected window has not been tried.
- An area cannot span two displays.
