# Programs that start when you sign in

Work ID: L66. Date: 2026-12-27. Follows [L65](2026-12-27-tray-icons.md), which it needs for the tray icons. Second of the small things the maintainer chose from a comparison with Plasma.

## What happened before

Packages and applications ask to start at login with an entry in `/etc/xdg/autostart` or `~/.config/autostart`. Evergreen ignored them. On this project’s laptops that means no update notice in the tray, no KDE Connect, and on the test laptop no input method. “Start at login” in a chat program had no effect.

## Change

The [panel](../../crates/evergreen-panel/src/startup.rs) starts these programs, by the rules of the desktop application autostart specification:

- An entry of the user replaces one of the system with the same name. `Hidden`, `OnlyShowIn`, `NotShowIn` and `TryExec` count, and so does GNOME’s `X-GNOME-Autostart-enabled=false`.
- They start when the tray is ready, or after 10 seconds without one. An icon is not lost because its program was faster.
- They start once for each login. The session tells only its first panel to do it, so a replaced panel does not start them again.
- They run like applications from Start: in a systemd scope of their own, with the same cleaned environment. They end with the login.

Left out: `pam_kwallet_init`, because the session already opens KWallet. Plasma’s own helpers name Plasma in `OnlyShowIn`.

**Settings → Startup** lists them with a checkbox and can add any installed application. Changes are for Evergreen only and are kept in `~/.config/evergreen/startup.toml`. The entries of other desktops are not touched. If that file is broken, nothing starts, because something in it may have been switched off.

## Checks

`check-apps startup` starts a private session with four entries. The two that belong there start once, after the tray and with a clean environment. A crash of the panel does not start them again. Then it switches one off in Settings, adds an application and removes it again, by keyboard. Unit tests cover the rules and the page. 109 session cases, 38 panel cases and 332 unit tests pass.

## Remaining

- Not tried yet with the real programs in a signed-in session. Release 37 will show it.
- `X-GNOME-Autostart-Delay`, KDE’s start phases and `X-KDE-autostart-condition` are ignored.
- A startup program that opens a window gets the focus, like any new window.
- Scripts in Plasma’s own `autostart-scripts` folders do not run.
