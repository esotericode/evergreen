# W28 · Window controls

2026-12-22 · Trial 0.1.0-12 · `bcbb263`

## Design check

“I want to put this window away, fill the screen or close it.” The first place to look is the upper right of the window. Keep one title bar. Use Minimize, Maximize or Restore, then Close. Leave the rest of the title available for dragging and double-clicking. Raise on press, activate only on a matching release, and allow an application to ask about unsaved work. Minimize returns focus through normal task history. Maximize and Restore keep focus on the window. [Keyboard controls](../INTERACTIONS.md) remain available.

- Each [button](../../crates/evergreen-wm/src/decorations/buttons.rs) gets a 36 × 36 logical square. The top four pixels of a floating frame still resize. A maximized frame takes clicks all the way to the top edge. Close has red hover and pressed feedback. The others use neutral grays.
- Use the actual work area and client size limits. A fixed window that cannot fill the work area has no Maximize button. A parented dialog omits Minimize. A resizable dialog can still maximize. Without the taskbar connection the manager keeps Minimize out of the frame.
- At 180 logical pixels of outer width all three buttons fit with a 72-pixel grip. From 144 to 179, prefer Minimize alongside Close because double-clicking still maximizes. Keep Restore if already maximized. At 60 to 143 only Close remains. Below 60 reserve the entire title for dragging. Tiny windows still have Alt+F4 and the taskbar.
- [Rendering](../ARCHITECTURE.md) uses a shared row of symbols for each of 100%, 125%, 150%, 175% and 200%. Other scales use the nearest row. The text keeps its own scale. Hovering, pressing or changing width needs no new title raster.

## Client-drawn frames

Fresh Google Chrome and Firefox profiles in a clean session both showed only Close. The system schema supplied `appmenu:close`. A GTK configuration file alone did not override that default in these Wayland checks. The [Arch package](../../packaging/arch/PKGBUILD) now installs a [desktop-specific default](../../packaging/arch/50_evergreen.gschema.override) for applications that use the window button layout. No browser profiles or personal settings are edited. The [manager](../../crates/evergreen-wm/src/main.rs) now handles River's minimize request for the selected window with the same focus and task checks as a frame click.

On the test laptop, a memory-backed lookup after installation returned `:minimize,maximize,close` under Evergreen and the previous `appmenu:close` under KDE and without a desktop name. The trial account kept its existing `icon:minimize,maximize,close` setting. Other clients decide which controls they show. The package does not add an extra frame around them.

## Checks

- The [River frame tests](../../crates/evergreen-panel/tests/support/frames.rs) covered an abandoned press over another control, live frame changes, a client shrinking from 320 to 24 pixels during a Close press, an 88-pixel utility, a fixed-size parent and child, top-edge activation and both minimize paths. All 19 passed three times on Iris Xe and once with software rendering. The full Meteor Lake checks passed formatting, Clippy, locked builds, 178 unit tests, one private provider case, 96 session and 35 panel tests plus the sandbox permission check. The 25 panel cases in the session script overlap.
- On the test laptop with River 0.5.2, [five application checks](../DEVELOPMENT.md) clicked actual buttons in KWrite, Google Chrome 159.0.8154.112 with both frame choices and Firefox 162.0.1 with the default and Breeze themes. All passed on Intel and software. Verify maximize, minimize, taskbar activation, return to the saved size and close. A fresh Firefox profile could briefly supply 1204 × 700 above a 676-pixel work area. Waiting for the fitted frame fixed an initial test timeout. Six consecutive reruns passed.
- Intel checks also passed browser snapping, dialogs, fullscreen and keyboard placement. River reported up to two imperfect-frame warnings in the browser runs. The KWrite rapid-resize check had zero. Its title matched at 33 visible widths at each of 100%, 125% and 200%.
- The browser checks also opened a 190-pixel-wide utility with a long title. An initial Firefox probe timed out without opening the popup. The committed check at `3101602` waits for the page fill before opening the popup. Chrome requested Evergreen decorations and Firefox supplied its own. Both kept three controls visible. Clicking Close returned keyboard focus to the owner.
- On the physical 1920 × 1080 panel, an isolated login ran the release build of Settings. The floating title pixels matched after restoring. The maximized top strip matched after minimizing and selecting the taskbar entry. Clicking Close exited Settings normally. The installed trial then passed package integrity checks, matched the release binaries and kept tap to click enabled.

## Installed trial

Dolphin passed the hands-on touchpad sequence, including minimizing from maximized, returning from the taskbar, restoring and closing. Chrome's controls looked correct.

### Black Firefox buttons in the Breeze theme

On first use of the updated trial, Firefox's tab strip appeared black. The tester could still highlight Close by hovering. GSettings, the settings portal and GTK 3 all reported three controls. A check of the corner confirmed that the symbols were invisible at rest. Separate fresh profiles with Breeze and Breeze Dark at 1920 × 1080 showed three visible symbols.

The existing GTK 3 `gtk.css` imported a generated `colors.css` that set all six active, backdrop and insensitive title foreground and background entries to `#000000`. Reproducing those entries in a disposable Breeze profile produced the same black strip. Matching the six `theme_titlebar_…_breeze` entries to their `theme_header_…_breeze` counterparts restored the light background and dark controls. The normal foreground was `#232629` and background was `#eff0f1`.

`./scripts/check-apps buttons-breeze-firefox` uses Breeze’s narrower button spacing. Set the desktop theme inside the sandbox as well as the process theme. Setting only `GTK_THEME` left Firefox using the default spacing in a first test. Each application case now requires a visible light-to-dark range inside all three targets at rest before clicking. This catches invisible controls, without claiming to measure perceived contrast. In a private session with the faulty palette, the test failed at the first visibility check. With the repaired colors it passed.

This repair was local to the trial account. Its original GTK 3 palette is backed up under `$XDG_STATE_HOME/evergreen/w28/colors.css.before`. Only those six colors changed. After reopening Firefox in the installed trial, the tester confirmed that all three controls were visible and working. The package leaves theme files alone. If the issue returns after a theme switch, check whether the theme generator rewrote matching foreground and background colors. Preserve a copy before repairing a broken palette. A package downgrade alone does not change these colors.

## Follow-up

Release 11 is retained for [rollback](2026-12-21-trial-entry.md). Repeat the [mixed-display check](../tracking/SECOND-DISPLAY.md) with HDMI. Hosted CI and a physical second display were outside this pass.
