# Tray icons of Qt programs

Work ID: L65. Date: 2026-12-27. Follows [L60](2026-12-24-tray-menus.md). Found while making programs start at login.

## What was wrong

Since [L48](https://github.com/esotericode/evergreen/commit/2f3854a) on 2026-12-24, signed-in sessions load KDE’s theme for Qt programs. KDE’s library then provides their tray icons. It opens a second bus connection for the icon, but registers it from the first one. The panel demanded that both are the same and refused. A program with `QSystemTrayIcon` showed no icon at all, up to release 36. Programs that use KDE’s library themselves were refused from the start of the tray.

The check for application menus had passed, because private sessions did not load that theme until [L63](2026-12-26-dark-apps.md). On the test laptop it has failed since then, but L63 and L64 only ran it in the hosted checks. They had no KDE theme installed, so it passed there. Now they install it, and the check refuses to run without it.

Two more gaps showed up behind the first one:

- KDE’s library often sends the name of an icon and not its picture. The lookup library read the icon folders once, at the first icon. `~/.local/share/icons` does not exist until the first program installs itself for one user. Its icon was then missing until the next login, also in Start and on the taskbar.
- Programs can name their own icon folder, or the whole path of a file. The panel ignored both.

## Change

- The [tray](../../crates/evergreen-panel/src/tray/watcher.rs) accepts any service that an application owns, as Plasma does. The icon belongs to the owner and not to the caller. The bus itself is still refused.
- [Our own lookup](../../crates/evergreen-settings/src/icons.rs) replaces `freedesktop-icons` and the packages it needed. It follows the icon theme specification, looks at the folders each time and prefers the user’s. A missing icon is tried again when the list of applications changes.
- The tray follows `IconThemePath` and full paths. This changes an earlier rule never to open a supplied path. It opens only regular PNG and SVG files up to 2 MiB, and an SVG cannot load other files.

## Checks

`check-apps tray-menu` now uses a small Qt widgets program in place of a QML file. It runs with KDE’s theme and without it: icon, click, menu, check mark, submenu, keyboard, hiding, and a restart of the program. Three more icons come as pixels, as a full path and from a folder of their own. The icon folder is created while the panel runs.

For 143 icon names of installed programs, the old and new lookup find the same ones in the same time. Nine without a large version now use the closest size, where the old one took a smaller file.

109 session cases, 38 panel cases and 328 unit tests pass.

## Remaining

- Not tried with a real program in daily use, such as KDE Connect or arch-update.
- One GTK tray case and `battery` can fail while another build uses the whole computer. Both pass alone. Main and this change passed four of four rounds side by side under equal load.
- Icons in XPM format are not shown.
