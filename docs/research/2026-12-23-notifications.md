# L39 · Notifications

**2026-12-23 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Why now

Apps had no way to tell the user anything. Worse, they could get stuck trying. Plasma installs an [activation file](https://dbus.freedesktop.org/doc/dbus-specification.html#message-bus-starting-services) for `org.freedesktop.Notifications` that waits for Plasma’s own service. On a private bus on the test laptop with nothing owning that name, `notify-send` was still waiting when it was stopped after 60 seconds. An app that waits for the reply on its main thread would freeze for that long.

## Design check

Someone is typing when a download finishes or a message arrives. They want to know what happened, perhaps act on it, and otherwise carry on. So a notification must be easy to read at a glance, easy to ignore and impossible to trigger by accident.

| Question | Answer |
|---|---|
| Where does it appear? | In the corner above the clock, next to the tray. The newest is at the bottom. On a right-to-left desktop the corner is on the left. |
| Does it interrupt typing? | No. It never takes the keyboard and never brings a window forward. |
| How long does it stay? | 6 to 12 seconds, depending on the length of the text. An app may ask for 4 to 30 seconds. Something urgent stays until dismissed. |
| What if many arrive? | Three are visible, or two on a low screen. With others waiting, each has at least three seconds. Urgent ones never take the last place. |
| What does a click do? | It runs the app’s own action, if it offered one and is still running. Otherwise the card is not a button. The cross always dismisses. |
| Can a click go astray? | A card ignores clicks for its first half second, so one meant for the window below does nothing. While the pointer moves over the cards they hold still for up to ten seconds. |
| What about a full screen video or presentation? | Notifications wait. Something urgent still shows. |
| What does the lock screen show? | Nothing, not even a count. They appear after unlocking, with their full time. |
| And an open tray popup or task menu? | It goes first, since it can share the corner. Start stays beside the cards, except on a narrow screen. |

The urgent style uses a red outline and the word **Urgent**, so it does not depend on color.

**Not decided here.** A card that times out is gone. A list of missed notifications, keyboard access to it and Do Not Disturb belong together. They followed in [L40](2026-12-23-missed-notifications.md).

## How it works

1. The [service](../../crates/evergreen-panel/src/notifications/service.rs) in the panel owns the name on the login’s bus and follows version 1.2 of the [specification](https://specifications.freedesktop.org/notification/latest/). It replies before anything is drawn. Each notification gets exactly one closing signal.
2. The [content filter](../../crates/evergreen-panel/src/notifications/content.rs) keeps plain text up to 200 characters for the title and 600 for the message. It drops control characters and directional overrides. Markup is shown as typed, and the service does not advertise it, so well-behaved apps send plain text.
3. Pictures come from pixels in the message, up to 1024 × 1024, or an installed icon by name. File paths are ignored, as in the [tray](2026-12-19-tray.md). Without a picture the card shows the app’s own icon, or a bell.
4. The [stack](../../crates/evergreen-panel/src/notifications.rs) decides what is visible. Its clock stops while cards are hidden or held.
5. The [cards](../../crates/evergreen-panel/src/notifications/view.rs) measure their text first, so the surface is never larger than what is on it.

The manager now reports a full screen window to the panel, which raises the private channel to version 15. If the bus closes or something else owns the name, a card says that notifications have stopped.

## Verification

Run on the Intel Iris Xe test laptop in private sessions with virtual outputs.

| Check | Software | Iris Xe |
|---|---:|---:|
| Formatting, Clippy, locked build | Passed | — |
| Unit tests | 218 | — |
| [Service test](../../crates/evergreen-panel/src/notifications/service/tests.rs) on a private bus | 1/1 | — |
| [Private session cases](../../crates/evergreen-session/tests/private.rs), Noto Sans | 103/103 | 103/103 |
| Private session cases, DejaVu | 103/103 | — |
| Panel cases, Noto Sans | 37/37 | 37/37 |
| Panel cases, DejaVu | 37/37 | — |
| `notifications`, `notifications-firefox` and `notifications-chrome` | 3/3 | 3/3 |
| `check-apps --locks` cases, run in parallel groups | 54/54 | — |
| Other `check-apps` cases, run in parallel groups | 36/37 | — |
| Sandboxed permission check | Passed | — |

The one failure was `notifications-firefox`. No message had reached the desktop after the test pressed a key in a page that had just loaded. The test could not tell a lost key from a lost message. It now repeats a harmless key until the page confirms it, then sends once. In 10 of 48 runs the page had not reacted to the first key in time. With that change 54 Firefox and 18 Chrome runs passed, eight at a time, without losing a message.

[`notifications`](../../scripts/tests/notifications.py) sends through `notify-send` and `gdbus`. It checks the reply time, typing underneath, expiry, the cross, two named choices, the card itself, the half-second guard, replacement, withdrawal, a sender that leaves, broken pictures, odd types and markup, a moving and a resting pointer, five messages at once, a task menu, the lock screen and a crashed panel. The browser cases send from a local page in Firefox and Chrome, open it by clicking the card, and check full screen with an ordinary and an urgent message.

The hosted `notifications` case first failed every time while the laptop always passed. The host runs Ubuntu, whose AppArmor profile for `/usr/bin/notify-send` applies by path, also inside the Arch container. It kept the program off the test’s private bus. The test now sends from a copy at another path and stops at once if the sender fails.

Cards were viewed with short, long, Arabic and emoji text, with buttons, and from both browsers.

Two findings changed the design during testing. A pointer that only rested in the corner held the cards for ten seconds, so now only movement counts. Right-aligned Arabic titles disappeared, so the block is aligned instead of the text inside it.

## Remaining

- **Missed notifications.** Done in [L40](2026-12-23-missed-notifications.md), which also dismisses an urgent card by keyboard.
- **Bringing the app forward.** River 0.5.2 [ignores such requests](2026-12-17-integration.md). A click reaches the app, but its window stays where it is. Use the taskbar.
- **Pictures by path.** Some apps send a photo as a file. The card shows the app’s icon instead.
- **Sandboxed apps.** Flatpak apps use a portal. That route has not been tried.
- **Software rendering.** The gaps and round corners around cards are black, as on every other Evergreen menu there.
- **Sound.** Notifications are silent.
