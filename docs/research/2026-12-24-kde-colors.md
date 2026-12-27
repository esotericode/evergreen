# KDE colors in an everyday account

Work ID: L48. Date: 2026-12-24. Follows [L47](2026-12-23-own-account.md).

The maintainer signed in with their usual account on the second laptop. Chrome had a blue title bar and ignored the dark theme. Konsole’s toolbar was light.

## Cause

Evergreen asked for dark colors correctly. The [settings portal](2026-12-22-app-colors.md) returned dark in that session. Neither program looked there.

- Konsole takes its colors from Qt. Qt loads KDE’s color plugin by itself only if the desktop is named KDE.
- Chrome was set to its Qt theme in this profile (`system_theme` 2). It draws its title bar with Qt’s style. Without the plugin that is Qt’s plain style, which is light with a blue title.

The dedicated trial account did not show this, because its Chrome profile uses the default theme.

## Change

The [launcher](../../crates/evergreen-session/src/trial.rs) sets `QT_QPA_PLATFORMTHEME=kde`, unless the login already names another Qt theme. Qt ignores the name if `plasma-integration` is not installed. It also adds `~/.config/kdedefaults` to the configuration path when it exists. Plasma keeps the choices of its global theme there.

## Checks

A private session on the second laptop used copies of the account’s KDE color files, Konsole 26.12.0 and a throwaway profile of Google Chrome 159.0.8154.112 with the Qt theme.

| Program | Before | After |
| --- | --- | --- |
| Chrome | Blue title bar, light toolbar, white empty page | Dark throughout |
| Konsole | Light toolbar | Dark toolbar with light symbols |

259 unit tests and the sound test passed. One new test covers the variables.

## Remaining

Solved in [L63](2026-12-26-dark-apps.md). At the time:

- KDE programs follow the color scheme chosen in Plasma, not **App colors** in Evergreen Settings. An account without a KDE scheme, such as the dedicated trial account, still gets light KDE programs.
- Other Qt programs, KDE’s file dialogs and Qt 5 were not checked.
