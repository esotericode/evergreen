# L17–L24 · Settings in the installed trial

**2026-12-22 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Design check for the picker error

“I want to use a picture from my computer.” Keep **Choose image…** and Ctrl+O in **Settings → Customization**. That is where the current picture, preview and Apply live. If the optional chooser is missing, name KDialog in the existing status line so the user knows what to install. Other failures should identify the chooser that could not open. Preserve the previous picture, including an unapplied preview. Cancelling the dialog should return quietly to the same page. Keep the built-in pictures usable and leave [Start](../decisions/0007-settings-and-start.md) alone.

## Dragging from Dolphin

**Failed.** The picker worked on the laptop. Dragging a PNG onto the Settings preview did not import it. The old missing-helper message recommended a drop, which is an unusable recovery path in this build.

Reproduction with synthetic input on Intel Meteor Lake and a private River display used the same image as the physical check. Place a copy of [Lagoon](../../crates/evergreen-settings/wallpapers/evergreen-lagoon.png) in an empty Pictures directory. Snap Dolphin left, Settings right, then drag the copy onto the preview. In a private server trace, Dolphin offered `text/uri-list`, Settings received a data-device enter and the source got a cancellation. No accept or receive followed that enter. The preview remained unchanged.

The [Settings listener](../../crates/evergreen-settings/src/main.rs) consumes Iced's file-drop event. [Iced 0.14.1's window adapter](https://docs.rs/iced_winit/0.14.1/src/iced_winit/conversion.rs.html) needs a Winit `DroppedFile` event. The locked Winit 0.30.13 Wayland backend does not emit it. The companion smithay-clipboard 0.7.3 data-device callbacks ignore drag enter and drop. See the [upstream Wayland work](https://github.com/rust-windowing/winit/issues/1881). Recheck the locked adapter on upgrade. Preserve the listener for backends that send the event. Do not advertise drops until a real transfer, preview, cancel, Apply and fresh login all work.

The corrected message was tested separately from the installed build on a private Meteor Lake output. In the [application runner](../../scripts/check-apps), bind a temporary executable over `/usr/bin/kdialog` inside the namespace only. Test a missing interpreter, exit 2 and exit 1. Select Drift without applying, press Ctrl+O, then snap left at 200% on a 1280 × 720 output. The first two messages named KDialog and fit beside Undo and Apply. Exit 1 preserved the draft quietly. Escape discarded the draft and the test left the settings file untouched.

## Installed package

The dedicated account kept its home. After a clean sign-out, upgraded 0.1.0-2 from `8ecf63b` to [0.1.0-7](2026-12-21-trial-entry.md) with the release sources at `82697f4`. Kept a rollback package after comparing its contents with the old installation. Validated the session entry and matched the four new executables to the release build. The chooser error text changed in source after this build. Plasma remained available.

- Used the built-in display, Intel Iris Xe, the actual login manager and physical keyboard. KWrite accepted the second letter without a click after Super+L and a local unlock. Both logins had an active delay inhibitor for sleep.
- In Customization, open a PNG through **Choose image…** and apply it. Verified the private imported bytes against the sample, then removed only the test source file from Pictures. In Applications, selected Konsole and Firefox. In Taskbar, changed the second position to KWrite, leaving the third set to Default terminal. Super+2 opened KWrite and Super+3 opened Konsole.
- Signed out and started a fresh Evergreen login. The saved settings, imported image and browser associations matched their pre-logout checksums. The new session launched KWrite and Konsole.
- The island wallpaper survived without the source PNG. The second login retained Firefox as Current, and `xdg-open https://example.com` in Konsole opened Firefox. This checks one real HTTPS launch. See [L22](2026-12-22-portal-links.md) for isolated comparisons of the two schemes and the Flatpak sender.

After verification, restored the original preferences. The association file matched its original checksum. Removed the test-generated settings file and the verified imported copy of the sample. Kept the upgraded trial and its home in place.

Physical HDMI checks remain in the [shared checklist](../tracking/SECOND-DISPLAY.md). The test used a PNG copy of a supplied wallpaper. The saved `custom-` key and matching imported file distinguished it from choosing the built-in tile. No automation sent input to the installed trial.
