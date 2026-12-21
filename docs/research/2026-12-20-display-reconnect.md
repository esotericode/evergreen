# W23 · Reconnect a display without losing the save prompt

**2026-12-20 · [M3](../../ROADMAP.md) · [Q5 and Q6](../QUALITY.md) · Desktop from [PR #25](https://github.com/esotericode/evergreen/pull/25)**

KWrite kept its unsaved document, prompt and keyboard focus through a live HDMI cable pull and reconnect. The prompt stayed on the laptop when the monitor returned. Escape, the first letter and Save all worked without a click. The [existing placement policy](../INTERACTIONS.md) handled this case. No desktop code changed.

## Physical cable check

Use the [dedicated test login](../DEVELOPMENT.md) with a disposable home, an independent way to exit and access to device events. Follow the [two-display setup](2026-12-20-m3-checks.md). Tell the operator when the script will close KWrite and return to the previous desktop. Confirm a normal shutdown from the exit status and session log. The release build used Intel Iris Xe, Linux 7.3.9, Mesa 26.3.1, River 0.5.2, wlroots 0.20.3, KWrite 26.12.0 and Qt 6.12.1. Set the built-in 1920 × 1080 screen to 125%. Place the 3840 × 2160 HDMI display to its right at 100%. Both ran at 60 Hz.

1. Open a disposable document containing `Original` and a newline. Put the cursor at the start. Use Super+Shift+Right to transfer it to HDMI, type `a` and press Alt+F4. Leave the save prompt open.
2. Unplug HDMI. Check both windows, the selected task and the bar on the laptop. Reconnect the cable without clicking or changing the layout. Wait for the other screen to return.
3. Press Escape once, type `b` and press Ctrl+S. Verify `abOriginal` and the newline in the file. Confirm the document button is active.

Setup and the first edit used scripted input. The operator unplugged and reconnected the cable, checked both screens and performed step 3 with the physical keyboard. The observer checked the saved bytes. The display count went from two to one and back to two with the same session, compositor, manager and panel. No output command was issued to make either cable transition take effect.

| Stage | Editor origin | Prompt origin | Active task |
|---|---|---|---|
| HDMI connected | 1984, 186 | 3279, 1034 | Prompt |
| HDMI removed | 448, 186 | 1178, 692 | Prompt |
| HDMI returned at 4K | 448, 186 | 1178, 692 | Prompt |
| Escape and Save | 448, 186 | Closed | Editor |

Coordinates are logical content origins. The initial spacing was too wide to fit both windows on the 1536 × 820 work area. The 354 × 124 prompt reached the lower right corner with its four-pixel border immediately above the 44-pixel bar. The 640 × 480 editor stayed central. Both remained reachable.

## Changing modes with the cable connected

After that save, scripted input transferred the editor to the reconnected monitor, typed `c` and opened a second save prompt. Disable HDMI through wlr-randr, verify both frames and re-enable it to the right. Check that only an explicit Super+Shift+Right moves the pair back. Repeat for each [advertised mode](2026-12-20-m3-checks.md).

- 2560 × 1440 at 119.998 Hz and 100%.
- 3840 × 2160 at 60 Hz and 200%.

Both returns kept the same laptop positions. The active prompt was visible, the bar selected it and the corresponding area on the returned output was blank. Both transfers succeeded. Escape returned focus to the editor on HDMI. Typing `d` and saving produced `abcdOriginal` and a newline. The test exited normally and removed its temporary home. River reported seven inactive text input updates and no frame deadline warnings. Neither edit needed a second keypress.

## Physical reconnect with an overwrite warning

Repeat in a fresh session with the external display at 4K and 200%. Keep the laptop at 125%. Use two disposable files containing `Original` and `Keep` respectively, each followed by a newline. Type `a` at the start of the first file. Open Save As, enter the second file’s name and press Enter. Once the overwrite warning opens, transfer the group with Super+Shift+Right. Unplug HDMI and reconnect while the warning is still active. Decline the overwrite with Escape, save under a new name and type `b` followed by Ctrl+S.

The operator changed the cable. Keyboard input was scripted. The editor, chooser and warning fit together on both displays. Removal translated all three 1536 logical pixels left. After the cable returned, their laptop origins were unchanged at (448, 186), (452, 207) and (643, 364). The warning retained the active title and task button. Keyboard focus returned first to the chooser, then to the editor. The original and declined target were byte-for-byte unchanged. Only the copy contained `abOriginal` and a newline. No shell component restarted. After the file checks, the controller closed KWrite and confirmed session exit. The wrapper returned status zero and the original desktop resumed. River logged ten inactive text input updates and no frame deadline warnings.

**Scale was reset.** The monitor returned at 3840 × 2160 and 60 Hz with 100% scaling. Its logical dimensions changed from 1920 × 1080 to 3840 × 2160. The console test had set 200% with wlr-randr at startup. Evergreen has no service yet to restore that choice. When implementing [display settings](../ARCHITECTURE.md) in M4, repeat the cable check with a saved scale and confirm both the scale and laptop window positions. Keep a usable fallback for an unrecognized display.

## Automated regression

Run the [private application checks](../DEVELOPMENT.md) with software rendering and the intended GPU.

```sh
./scripts/check-apps save-as
./scripts/check-apps save-as-unplug
cargo +stable test --locked -p evergreen-session --test private -- --ignored display_reordered gtk_display
```

The [KWrite case](../../scripts/tests/applications.py) opens two same-named documents. It moves a document, Save As and an overwrite warning to a virtual 1280 × 720 output at 125% and 75 Hz. After returning them to the primary screen it re-enables the other output at 1920 × 1080, 200% and 120 Hz. The test waits for new logical dimensions and a completed River render, checks the mode, verifies the three rectangles and samples the active title and taskbar. Escape must return keyboard focus to the chooser while both displays are still active. The test then restores the single-output layout and checks the [saved files](2026-12-20-save-as.md).

The extended case passed three times on the primary laptop with software rendering and three times on Intel graphics on the test laptop. Both passed the ordinary Save As case and all eight two-display session cases. The Intel [X11 removal check](2026-12-20-xwayland-displays.md) also passed. In a separate negative control a forced transfer back to the returned output failed the position assertion as expected.

## Remaining limits

No multi-device dock was available. For Q6, connect a monitor and a keyboard or mouse through one dock. Disconnect the dock with the prompt open, use the built-in devices and reconnect before dismissal. Verify that all devices return, that the active task and one bar remain reachable, and that the first edit is saved to the intended file. Record display and input recovery separately.
