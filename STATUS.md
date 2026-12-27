# Current status and handoff

**2026-12-27 · [M4](ROADMAP.md) in progress · everything up to L76 is merged, and release 41 with a few small fixes on top is installed for the maintainer to try · a quality pass over what is there is under way, latest results [L71](docs/research/2026-12-27-pasting.md), [L72](docs/research/2026-12-27-settings-pages.md), [L73](docs/research/2026-12-27-dragging-and-dialogs.md) and [L74](docs/research/2026-12-27-window-sizes.md) · pointer speed (L67) waits**

Both laptops have **Evergreen (Trial) 0.1.0-41** from `374de2f`. All 26 installed files passed verification on each. For [rollback](docs/research/2026-12-21-trial-entry.md) both keep release 40 (`e504513`). A second agent reviews and fixes on branches named `partner/`. Only one of the two merges. L31–L35 merged in [PR #43](https://github.com/esotericode/evergreen/pull/43), L37 in [PR #46](https://github.com/esotericode/evergreen/pull/46), L38 in [PR #47](https://github.com/esotericode/evergreen/pull/47), L36 in [PR #48](https://github.com/esotericode/evergreen/pull/48) and L39 in [PR #49](https://github.com/esotericode/evergreen/pull/49), with a [first-search fix](docs/tracking/LOG.md) in [PR #50](https://github.com/esotericode/evergreen/pull/50). [L40](docs/research/2026-12-23-missed-notifications.md), the list of missed notifications, is in [PR #51](https://github.com/esotericode/evergreen/pull/51). [PR #52](https://github.com/esotericode/evergreen/pull/52) fixed a fault of release 24: after typing `restart` in Start, Backspace left Restart selected. The new Start menu is in [PR #53](https://github.com/esotericode/evergreen/pull/53), the switcher in [PR #54](https://github.com/esotericode/evergreen/pull/54), folders in [PR #55](https://github.com/esotericode/evergreen/pull/55), the new Start button in [PR #56](https://github.com/esotericode/evergreen/pull/56) the favorites fix in [PR #57](https://github.com/esotericode/evergreen/pull/57) and Wi-Fi in [PR #58](https://github.com/esotericode/evergreen/pull/58). The [progress log](docs/tracking/LOG.md) records the work and dated test reports.

## Resume here

**Try the merged work on the laptops.** Trial release 33 has password prompts, faster menus, more keys, screenshots and Bluetooth beside everything from the releases before it:

1. Open **Start**. Point at an application and click its [star](docs/research/2026-12-23-start-menu.md). Expect it on the card at the left, also after signing out and in.
2. Type `documents` and press Enter. Expect the [folder](docs/research/2026-12-23-folders.md) in the file manager.
3. Click **2** on the [taskbar](docs/research/2026-12-23-workspace-switcher.md), open something there and click **1**. Expect your earlier windows.
4. Leave an unsaved KWrite document open and choose **Start → Power → Restart**. Expect its save prompt and a notice that the [restart was cancelled](docs/research/2026-12-23-session-actions.md).
5. Choose **Sleep**, wake the laptop and unlock. Expect the same windows.
6. Tap each [volume key](docs/research/2026-12-23-volume-keys.md) once at a comfortable level. Expect one 5% step or one mute change for each tap.
7. Send yourself a message from a browser or chat app. Expect a [card](docs/research/2026-12-23-notifications.md) above the clock that opens the message when clicked.
8. Let a message time out. Expect a blue dot on the [bell](docs/research/2026-12-23-missed-notifications.md). Press **Super+N**, then Enter to open it. Turn **Do Not Disturb** on, send another one and expect it only in the list.
9. Click the [network symbol](docs/research/2026-12-23-wifi.md) beside the speaker. Join a phone hotspot with a wrong and then the right password. Expect the password to stay for correction, then **Connected**. Disconnect and return to your usual network.
10. Run `pkexec id` in a terminal and expect the [password prompt](docs/research/2026-12-24-password-prompts.md).
11. Tap **Super** for Start and press **Print** for a [screenshot](docs/research/2026-12-24-screenshots.md). Try the [microphone and media keys](docs/research/2026-12-24-keys.md).
12. Open the [Bluetooth list](docs/research/2026-12-24-bluetooth.md) beside the network symbol. Connect a known device and pair a new one. Nobody has used it with a real device yet.
13. Close everything, then try **Sign out**, **Restart** and **Shut down** once each.

**L42 · Start with favorites beside every application.** The maintainer [chose this design](docs/decisions/0008-start-favorites.md) on 2026-12-23. The [report](docs/research/2026-12-23-start-menu.md) has the rules and the results. It is in [PR #53](https://github.com/esotericode/evergreen/pull/53). Two small parts belong to it:

- **L43 · Workspace switcher on the taskbar.** Done on virtual displays. **1** and **2** stand before the tray icons, and one click switches. See the [design check and results](docs/research/2026-12-23-workspace-switcher.md).
- **L44 · Folders in search.** Done on virtual displays. Home, Documents, Downloads, Music, Pictures and Videos are found by name and open in the file manager. See the [rules and results](docs/research/2026-12-23-folders.md).

**L45 · Start button without words.** Merged, and since redrawn in L49. See the [design check and results](docs/research/2026-12-23-start-button.md).

**L46 · A removed favorite leaves at once.** Asked for after trying release 26. The star on the card now takes the row away and the next one moves up. Merged and in trial release 27. See the [rules](docs/research/2026-12-23-start-menu.md).

**L41 · Join a Wi-Fi network.** Merged. Done on virtual displays and with the real NetworkManager in a virtual machine. A symbol beside the speaker opens the networks nearby. The password goes into the row itself, and only NetworkManager stores it. See the [design check, privacy choices and results](docs/research/2026-12-23-wifi.md). It is in trial release 27.

**L47 · Evergreen in an everyday account.** The maintainer asked to use it on a second laptop with their usual account. An account now has to be [prepared](docs/OWN-ACCOUNT.md) with one file, and it must not be signed in to another desktop. Without the browser setting in that guide, Google Chrome [deletes the logins](docs/research/2026-12-23-own-account.md) it saved under Plasma. Merged in [PR #59](https://github.com/esotericode/evergreen/pull/59) and installed on that laptop as trial release 28.

**L48 · KDE colors.** On the first login, Chrome had a blue title bar and Konsole a light toolbar. Evergreen now [asks Qt for KDE’s colors](docs/research/2026-12-24-kde-colors.md). Merged in [PR #60](https://github.com/esotericode/evergreen/pull/60) and installed on that laptop as trial release 29.

**L49 · Three lines on the Start button.** They [replace the tree](docs/research/2026-12-24-start-lines.md), also on the About page. Merged in [PR #61](https://github.com/esotericode/evergreen/pull/61). The second laptop has trial release 30.

**L55 · Bluetooth.** A symbol beside the network opens [your devices](docs/research/2026-12-24-bluetooth.md) to connect, pair and forget. Checked with a stand-in, and with the real BlueZ in a virtual machine, not with a real device yet. The same branch fixes two older faults: lists that could stay too small, and a crash of the panel after a wrong Wi-Fi password. Merged in [PR #67](https://github.com/esotericode/evergreen/pull/67).

**L56 · Held keys and `--help`.** A key could count twice if the panel was busy when it went up, and a held Escape cleared the search and then closed Start. Both are fixed in the [Wayland adapter](vendor/README.md). `--help` started most of Evergreen’s programs for real, also in a session that was in use. They now answer and end. A second copy of the App colors service can no longer take the place of the first. Merged in [PR #68](https://github.com/esotericode/evergreen/pull/68).

**L57 · Newer libraries, one copy less.** 17 libraries moved to the versions of 2026-12-24. The [local copy](vendor/README.md) of iced_exwlshell is gone at the maintainer’s wish. It [saved 3 to 4 ms](docs/research/2026-12-24-panel-work.md) for each menu, too little for the upkeep. Merged in [PR #69](https://github.com/esotericode/evergreen/pull/69).

**L58 · Dates with jiff.** chrono is [no longer maintained](https://rustsec.org/advisories/RUSTSEC-2026-0543.html). The clock, the times of notifications and the names of screenshots now use [jiff](docs/tracking/LOG.md). The clock follows a new time zone at once instead of after a second. Merged in [PR #70](https://github.com/esotericode/evergreen/pull/70).

**L62 · Copy and paste.** Konsole could [keep pasting its own old text](docs/research/2026-12-26-clipboard.md) after a copy in ChatGPT. Fixed. Copies now also [outlive their application](docs/decisions/0011-clipboard.md), and the middle button pastes in GTK applications and Chrome too. `check-apps copy-grid-editors`, `copy-grid-terminals` and `copy-grid-files` try every pair of applications. On `fix/l62-clipboard`.

**L63 · Colors of applications.** KDE, Qt and GTK 3 programs were light in an account that never ran Plasma, and never followed App colors. [Now they do](docs/research/2026-12-26-dark-apps.md). `check-apps colors-kde` and `colors-others` measure it. Merged with L62, both in release 36.

**L64 · Battery warnings.** UPower turns the computer off at 2% and Evergreen said nothing. [Now it does](docs/research/2026-12-27-battery-warning.md), also for wireless devices and chargers that are too weak. `check-apps battery`. Merged as #74.

**L65 · Tray icons of Qt programs.** The tray refused every icon from KDE’s library, which signed-in sessions use for all Qt programs. [Fixed](docs/research/2026-12-27-tray-icons.md), and icons of programs installed while the desktop runs are found. `check-apps tray-menu` measures it with a real Qt program. Merged as #75.

**L66 · Startup programs.** What packages and applications ask to start at login [now starts](docs/research/2026-12-27-startup-programs.md), once and with a list under Settings → Startup. `check-apps startup`. Merged as #76.

**L68 · Every program opens, or says why not.** Start finds programs that need a terminal, the taskbar knows more window names, and a program that fails is announced. [Report](docs/research/2026-12-27-starting-programs.md). `check-apps programs`. On `fix/l68-starting-programs`.

**L69 · Files open in the program made for them.** Pictures opened in Chrome and text in a terminal editor, because Evergreen named no default programs. [Report](docs/research/2026-12-27-default-programs.md). In release 38.

**L70 · Notifications without formatting codes.** `<b>` and `&amp;` of careless programs no longer show. [Report](docs/research/2026-12-27-notification-text.md). In release 38.

**L71 · Pasting never holds up the desktop.** Pasting from a frozen program stopped the taskbar, and screenshots could not be pasted into a folder. [Report](docs/research/2026-12-27-pasting.md). On `fix/l71-paste`.

**L59–L61 · A tray to work with.** Asked for after a day on the second laptop. The battery is a [symbol that fills up](docs/research/2026-12-24-tray-menus.md) instead of a percentage in words. A right click on a tray icon opens the menu of its application. **Hide icon** in that menu moves the icon behind the arrow, where it stays. Merged in [PR #71](https://github.com/esotericode/evergreen/pull/71).

**L54 · Screenshots.** Print freezes the displays for a [picture of an area or a whole display](docs/research/2026-12-24-screenshots.md). It is saved and can be pasted right away. Merged in [PR #66](https://github.com/esotericode/evergreen/pull/66).

**L53 · Super, media and microphone keys.** A tap on Super [opens or closes Start](docs/research/2026-12-24-keys.md). The microphone key says what it did, and the media keys reach the player that played last. Merged in [PR #65](https://github.com/esotericode/evergreen/pull/65).

**L51–L52 · A faster Start.** The panel did [too much work](docs/research/2026-12-24-panel-work.md) for each menu: an invisible surface over the whole screen, and a second setup of every new window. The first is gone for good. The second came back with L57. Start opens in about 15 ms on the test laptop, instead of the 32 of release 30. Merged in [PR #62](https://github.com/esotericode/evergreen/pull/62) and [PR #64](https://github.com/esotericode/evergreen/pull/64). The priority rules of L51 were removed again before any installation, because the maintainer does not want priorities changed.

**L50 · Password prompts for admin tasks.** Evergreen now [asks for the password](docs/research/2026-12-24-password-prompts.md) when a program needs an administrator. Checked with the real polkit in a virtual machine. Merged in [PR #63](https://github.com/esotericode/evergreen/pull/63).

**Next: a list of the small things** that Plasma does in the background and Evergreen does not. The maintainer chose, in this order: battery warning, startup programs, pointer speed and scroll direction, USB drives, display settings. No other features until those work. When exwlshellev and iced_exwlshell have a release after 0.21.4, take it: it brings sharper panels at 125% and half of the L56 fix.

- Prefer the test laptop’s GPU. Use disposable sessions and synthetic data. Never change the laptop’s own connection from a test, since that is also how it is reached. Keep the dedicated trial home intact, sign out before upgrading, retain the previous package and keep Plasma available.

## What works in the current trial

| Area | Evidence and remaining checks |
|---|---|
| L31–L32 · Power | The charger changed the active profile. [Dimming](docs/research/2026-12-22-idle-dimming.md) halved the backlight and touchpad motion restored it. After [screen off](docs/research/2026-12-22-screen-off.md), the touchpad woke the laptop to the green lock screen. River logged a lock-surface timeout while dark. |
| L33 · Automatic sleep | The [corrected build](docs/research/2026-12-22-automatic-sleep.md) slept for 33 seconds and stayed locked for 70 seconds after timed wake without suspending again. Check local unlock, the next edit and a fresh idle interval. All six Power delays default to **Never**. |
| L34 · App colors | The maintainer confirmed [Firefox and Google Chrome](docs/research/2026-12-22-app-colors.md) both followed Light and Dark live with visible controls. Dark is the default request. Apps can override it. |
| L35 · Brightness | Scripted keys changed the [physical backlight](docs/research/2026-12-22-brightness-keys.md) at 100%, 125% and 200%. A release 19 sign-in and actual Fn keys still need a hands-on check. Watch for a firmware double step. |

Earlier checks cover [speaker playback](docs/research/2026-12-22-trial-audio.md), [tray volume](docs/research/2026-12-22-tray-volume.md), [touchpad taps](docs/research/2026-12-22-touchpad.md), [title buttons](docs/research/2026-12-22-title-buttons.md), [repeated launches](docs/research/2026-12-22-window-cascade.md) and [Settings persistence](docs/research/2026-12-22-settings-login.md). Use **Choose image…** for custom wallpaper. Dropping a picture from Dolphin still fails.

## Keep open

- **Trial safety.** Use non-sensitive copies and save frequently. [Screen Lock](docs/research/2026-12-22-screen-lock.md) defaults to five minutes. Dark displays provide no privacy guarantee. Lock explicitly and wait for cover before switching users. [Rapid return](docs/research/2026-12-21-session-switch.md) can precede confirmation. A failed lock or fatal session error can cost unsaved work. See [security](docs/SECURITY.md) and [known limits](docs/LIMITS.md).
- **Hardware.** Batch physical HDMI checks in the [second-display session](docs/tracking/SECOND-DISPLAY.md). A multi-device dock is still untested. Continue built-in and virtual output checks. Multiple touchpads and physical touchpad hotplug remain open.
- **Compatibility.** [M3 was accepted with exceptions](docs/research/2026-12-21-m3-compatibility.md). Recheck Chrome tab reattachment and Firefox Alt+Tab cancellation after relevant changes. Track [intermittent composition failures](docs/research/2026-12-18-floating.md) and sustained [frame delays](docs/research/2026-12-19-firefox-startup.md). Prefer 100% or 125% on Meteor Lake pending [uncommon-scale retests](docs/research/2026-12-22-settings-review.md).
- **M4 exit.** [Q8–Q10](docs/QUALITY.md) remain open. Further work includes desktop files and [portal consent and revocation in both browsers](docs/COMPATIBILITY.md). Keep [F05](LICENSE.md) open before external distribution.

## Regression checks

[Development guide](docs/DEVELOPMENT.md) · [GitHub workflow](.github/workflows/session.yml) · [Decision register](docs/decisions/README.md)

- `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` cover 259 unit tests, three private service tests, 104 live session cases (77 without GTK), 37 live panel cases and one permission case. Twenty-seven panel cases overlap. Add `--sandbox` to F01 where supported.
- `./scripts/check-apps --locks` covers 54 isolated lock, idle, display, sleep, power and login-switch cases. `./scripts/check-apps recovery-window` checks two manager replacements and three panel restarts over a minute. These checks use isolated sessions. The [L02 input check](docs/research/2026-12-21-locked-recovery.md) now waits for KWrite to observe Super release before measuring locked input.
- [Browser and editor checks](scripts/check-m3) cover 22 cases, or 28 with `--full` on a prepared KVM host. Report first-attempt failures separately from successful recovery.
