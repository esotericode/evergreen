# Bluetooth from the taskbar

Work ID: L55. Date: 2026-12-24. [M4](../../ROADMAP.md), [Q8](../QUALITY.md).

Connecting headphones took `bluetoothctl` or another desktop. The list follows the [Wi-Fi list](2026-12-23-wifi.md), so there is nothing new to learn.

## Design check

“I want my headphones.” They are paired already and only have to be connected. Pairing something new is rare.

| Question | Choice | Reason |
| --- | --- | --- |
| What stands on the bar? | A symbol between the bell and the network. Two dots mean connected, a stroke means off. No adapter, no symbol | It says what is needed and takes no room on other computers. |
| What does a click open? | Your devices, connected ones first. New ones nearby stand below **Look for new devices** | The usual case is one click away. |
| When does it search? | On request, for a minute. By itself only while you have no devices | A search slows down connected headphones and makes the computer call out. |
| How do I pair? | One click on a new device. If there is a number to compare or a code to type, the row itself asks | No second window, and the name stays above the question. |
| Can a device ask first? | No. Only a device that you are pairing from the list can ask | A stranger nearby must not open questions on the screen. |
| How do I remove one? | The bin or Delete, then **Forget** | It has to be paired again afterwards, so it asks. |
| What does the switch do? | It uses the kernel’s radio switch | The system remembers it over a restart, and other desktops show the same state. |
| What if the list changes while I aim? | Rows keep their places and ignore presses for 0.4 seconds after they moved | Devices appear all the time during a search. |

## How it works

1. The [worker](../../crates/evergreen-panel/src/bluetooth/service.rs) listens to BlueZ and reads its objects in one call after each burst of signals. It does not start BlueZ and waits until it is there.
2. The [reading](../../crates/evergreen-panel/src/bluetooth/state.rs) turns that reply into the symbol and the list. Devices without a name are left out.
3. The [agent](../../crates/evergreen-panel/src/bluetooth/agent.rs) answers questions about pairing. It listens to BlueZ only and refuses everything about other devices.
4. The [radio switch](../../crates/evergreen-panel/src/bluetooth/radio.rs) is the soft block of `/dev/rfkill`. On some laptops the adapter disappears while it is set. The switch stays in the list then.
5. The [list](../../crates/evergreen-panel/src/bluetooth.rs) holds the order, the selection and the questions. The [view](../../crates/evergreen-panel/src/bluetooth/view.rs) draws it.

## Two faults that were there before

**A list could stay too small.** In the virtual machine the question about the number was sometimes cut off, with its buttons out of sight. The Wayland log shows why. The panel asked for a height of 242 and then for 156, although 156 was the older one. Each height was its own Iced task, and Iced runs tasks side by side. The lists of networks and notifications, the notification cards and the window menu sent their changes in the same way. Now [one change is on its way at a time](../../crates/evergreen-panel/src/order.rs), and a newer one replaces one that still waits.

**The Wi-Fi list could stop the panel.** Enter a wrong password, close the list before the answer, open it again, close the form with Escape and click the network. The panel ended and the session started it again. Iced keeps the state of a row by its key and does not expect the row to turn from a form into a button. Each row now sits in a [container](../../crates/evergreen-panel/src/controls.rs) that stays the same. The session tests now fail if a panel ended like this, since the restart hid it.

## Verification

Tests never touched the laptop’s own radio. They used a [stand-in](../../crates/evergreen-panel/examples/fake-bluetooth.rs) for BlueZ on a private bus and a made-up radio switch, or a virtual machine.

| Check | Software | Iris Xe |
| --- | ---: | ---: |
| Formatting, Clippy, locked build | Passed | — |
| Panel unit tests, with 4 on a private bus | 131 | — |
| Session cases | 108/108, four cores and DejaVu only | 108/108 |
| Panel cases | 37/37 | — |
| `check-apps bluetooth`, final version | 4/4 like the hosted runner, 8/8 with all fonts | — |
| `check-apps` for Wi-Fi, volume, volume keys, tray, notifications, notification list and password | 7/7 | Wi-Fi 2/2 |

[`./scripts/check-apps bluetooth`](../../scripts/tests/bluetooth.py) connects a mouse, fails to reach a speaker, disconnects headphones, pairs a phone by its number and a keyboard by its code, forgets a device, switches the radio off and on, unplugs the adapter and stops the service. Half of it runs by keyboard. It found three faults before the list was finished:

- The search did not start when the list opened without any devices.
- After a code was typed, the row went on asking while the device connected. Escape cancelled the new pairing then. The case failed in 3 of 6 runs because of this. The question now ends when the device is paired.
- With the arrows, the selection started again at the top while a search was running.

A second Enter could also have agreed to a number that appeared under it. **Pair** now ignores Enter for 0.4 seconds, like a click.

**The real BlueZ.** A disposable virtual machine without a network card ran BlueZ 5.88 and two simulated adapters from BlueZ’s own `btvirt`. The complete session ran in an ordinary login, and `bluetoothctl` played the other device:

| Check | Result |
| --- | --- |
| First opening | The search starts, and the other device appears |
| Pair | Both sides ask about the number. Paired, trusted and connected after both agree |
| Refuse with Escape | Not paired |
| Forget | Gone from BlueZ after the question |
| Switch off and on | BlueZ reports `off-blocked`, then `on`. No administrator password needed |
| BlueZ restarts | The symbol returns |
| The question about the number, repeated | Cut off in 3 of 32 rounds before the fix, complete in 42 of 42 after it |

When the list shrinks, it covers the edge of the taskbar for one frame of about 14 milliseconds. The Wi-Fi list does the same.

## Remaining

- Nobody has used it with a real device. Try headphones, a mouse, a keyboard and a phone, then sleep and a restart.
- Devices with a fixed PIN such as 0000, or with one to type on the computer, cannot be paired.
- Files cannot be sent or received, and a second adapter is only used while the first is off.
