# A warning before the battery is empty

Work ID: L64. Date: 2026-12-27. Follows [L59](2026-12-24-tray-menus.md). First of the small things the maintainer chose from a comparison with Plasma.

## What happened before

Only the symbol changed its color. UPower acts by itself when the battery is empty: at 2% it waits 20 seconds and then does what `GetCriticalAction` answers. On both laptops that is `PowerOff`, because neither can hibernate. Evergreen said nothing, so unsaved work was lost.

The panel also ignored UPower’s level while a charger was connected. If all batteries lose charge although a charger is connected, UPower still turns the computer off. The popup said “Plugged in, not charging”.

## Change

The [panel](../../crates/evergreen-panel/src/battery/warning.rs) uses UPower’s own levels.

| Level, with the usual limits | Message |
|---|---|
| Low, 20% | Charge and time left. 12 seconds, then in the list behind the bell. |
| Critical, 5% | Says that the computer turns off or goes to sleep by itself. Stays, also over full screen and Do Not Disturb. |
| Action, 2% | “Turning off now”. A charger still stops it. |

All three are one card that gets worse. It goes away when the battery charges. Each level warns once, even if the charge moves around a limit. A charger that is too weak is named as the reason.

A wireless mouse, keyboard or headset gets one message when it is low. It is not repeated when the device sleeps and returns, until it was charged above 15%.

## Checks

`check-apps battery` runs the panel with a stand-in for UPower in a private session on the test laptop. It goes through every level, a charger, a weak charger, and a mouse that comes and goes. It also checks that no message takes the keyboard. Unit tests cover the texts and the rules. 109 session and 38 panel cases pass, and so do the checks for notifications, Wi-Fi and volume.

## Remaining

- Not tried with a battery that really runs empty, or with a real wireless device.
- Nothing shows on the lock screen. The computer still turns off there.
- UPower decides about limits and action, in `/etc/UPower/UPower.conf`. Evergreen has no setting for them.
