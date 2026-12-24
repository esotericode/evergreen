# Battery symbol, application menus and hidden icons

Work IDs: L59, L60, L61. Date: 2026-12-24. [M4](../../ROADMAP.md), [Q8](../QUALITY.md).

After a day on their own laptop the maintainer named three gaps. The battery was a percentage in words. A right click on a tray icon did nothing. Hidden icons only appeared once there were more than five.

## Design check

| Question | Choice | Reason |
| --- | --- | --- |
| What shows the charge? | A battery that fills up, between the speaker and the clock | One look is enough. The number is one click away. |
| How do I see that it charges? | The fill turns blue and a bolt takes the place of the terminal | A bolt in the middle hid the fill. |
| When does it warn? | Amber when low, red when critical, only on battery | UPower decides what is low, so every desktop on the computer agrees. |
| What does a click say? | The percentage and the time left, or the time until full | Nothing to set here, so nothing else is offered. |
| Whose menu opens on a right click? | The one of the application, drawn by Evergreen | It looks and works like the other menus, also with the keyboard. |
| Where do submenus open? | In place, with a row to go back | There is no second window to steer into. |
| What if an application has no menu? | **Open**, which is the same as a click | A right click always answers. |
| What if it does not answer? | A line that says so, after 1.2 seconds | The taskbar never waits for an application. |
| How do I hide an icon? | **Hide icon** at the end of its menu. In the list behind the arrow it says **Show on taskbar** | The choice is where the icon is. No settings page is needed. |
| Does it stay hidden? | Yes, also after the application or the computer starts again | Otherwise it would have to be done every day. |

## How it works

1. The [battery](../../crates/evergreen-panel/src/battery.rs) is the display device of UPower. Computers without one show no symbol. If a battery stops answering, its symbol stays and turns dim.
2. The [menu client](../../crates/evergreen-panel/src/tray/dbusmenu.rs) speaks `com.canonical.dbusmenu`. It asks for one level at a time and only while the menu is open.
3. The [menu](../../crates/evergreen-panel/src/tray/app_menu.rs) follows changes while it is open. Rows belong to the entry and not to the position, so a press never reaches another command.
4. Some applications refuse a normal click. Evergreen then opens their menu, and remembers that for the next click.
5. Chrome and Electron applications leave the title empty. Their name comes from the tool tip.
6. All of those also use the same icon name. The [identity](../../crates/evergreen-panel/src/tray/identity.rs) of an icon is therefore the program and the name together.
7. Hidden icons are kept in `tray.toml` next to `settings.toml`. It uses the [file handling](../../crates/evergreen-settings/src/lists.rs) of the favorites: one change at a time, and nothing is overwritten that the panel has not read.

Icons that an application marks as passive still go behind the arrow, and so do those after the fifth. These have no **Show on taskbar**, because it would change nothing.

## Limits

- Pictures and key hints in application menus are left out.
- An application that only draws its own menu gets **Open** and **Hide icon**. Evergreen does not ask it to draw one, since it could not place that window.
- Two copies of one program with the same icon name are hidden together. So are two Flatpak applications with the same icon name, because the bus only sees Flatpak’s own helper.
- A test program made with Qt’s widget menus ended itself when it was asked for a submenu. The same single request from `gdbus` ends it too, so this is a fault in Qt.

## Results

| Check | Result |
| --- | --- |
| Battery: charging, full, low, critical, in use, removed, service stopped | Passed, also at 125% and 200% |
| Menu of a real Qt program, by pointer and keyboard | Passed with software rendering, on the GPU and from right to left |
| Hide the icon, start the program again, bring the icon back | Passed. The icon stayed hidden in between |
| A program that refuses clicks, one without a menu, one that never answers | Menu, **Open**, and the line that says so |
| 310 unit tests, 38 panel cases, 109 session cases | Passed |

## Remaining

- Nobody has used it in a real session yet. Try the icons of a chat application, a music player and a cloud client.
- Look at the battery symbol through one day with and without the charger.
