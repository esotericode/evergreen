# Building and testing Evergreen

[Status](../STATUS.md) · [Architecture](ARCHITECTURE.md) · [Testing preference](QUALITY.md) · [Panel results](research/2026-12-18-panel.md) · [Composition and Arch VM](research/2026-12-18-composition.md)

[evergreen-session](../crates/evergreen-session/src/main.rs) starts River, [evergreen-wm](../crates/evergreen-wm/src/main.rs) and [evergreen-panel](../crates/evergreen-panel/src/main.rs) together in a private development session. The manager draws title bars for floating windows that request them. The panel provides a clock, [quick launch](research/2026-12-19-quick-launch.md), an [application launcher](research/2026-12-19-applications.md) and labeled buttons for focusing, minimizing, restoring and closing windows. A control at the far right shows the desktop. For persistent testing on Arch, the [trial entry](research/2026-12-21-trial-entry.md) starts a separate desktop from the greeter for the dedicated `evergreen-trial` account. See [STATUS](../STATUS.md) for the installed build and next check.

## Test environment

Use the [designated test laptop](QUALITY.md) first. Keep the [trial package](research/2026-12-21-trial-entry.md) up to date on that machine as tested changes land. You can stop the trial session for upgrades and install development and test dependencies there. Keep its home and preferences intact. Use disposable logins or isolated sessions for automation. Development work and installation of build tools are also authorized on the primary laptop. SSH can drive the build, private tests and setup of a local test login. For direct output the [console wrapper](../scripts/test-console) must run inside that active login with its real terminal attached. Verify a separate recovery path first.

## Build

Use the latest stable Rust with rustup, rustfmt and Clippy. The initial Arch environment includes `base-devel`, `pkgconf`, `libpulse`, `wayland`, `libxkbcommon`, `fontconfig`, a usable font such as `ttf-dejavu`, and the graphics drivers for the host. The desktop sources use a single [Cargo workspace](../Cargo.toml). Keep the [vendored Wayland event loop](../vendor/README.md) with the sources when copying a build tree. From the checkout, run

```sh
rustc +stable -Vv
cargo +stable -V
cargo +stable build --workspace --locked
cargo +stable test --workspace --locked
```

The ordinary test command runs the unit tests and skips the live River sessions. The [live test helper](../crates/evergreen-test-support/src/lib.rs) asks Cargo for locked builds of companion binaries and uses the paths Cargo reports. It uses Cargo’s runtime package directory, so a helper built in a second checkout can find the current workspace when the two share a target directory. Use separate target directories when comparing revisions to keep the builds independent. The checks below run those sessions explicitly. For smaller local builds, set `CARGO_PROFILE_DEV_DEBUG=0` before building. Keep debug information when investigating crashes.

## Start a private session · S01 through S09

Use Linux with `/proc`, a writable `/tmp`, upstream River with window management, layer shell and XKB bindings, and `dbus-daemon`. Run as an ordinary user. Build **the whole workspace** first so the launcher, manager, panel, Settings and appearance provider are current and in the same directory. From the checkout, try a software smoke run and then the native GPU path with the render node for your GPU.

```sh
cargo +stable build --workspace --locked
session="${CARGO_TARGET_DIR:-target}/debug/evergreen-session"
"$session" --private --smoke
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 "$session" --private --smoke
```

Expect `ready 1280x720 work=1280x676 panel=44 restart=0` followed by a clean exit. The native path requests River GLES2 and Iced Vulkan. Both paths default to one headless output. Nothing appears on the personal desktop.

Set `EVERGREEN_TEST_OUTPUTS=2` for a private session with [two virtual displays](research/2026-12-20-display-changes.md). Try `EVERGREEN_TEST_OUTPUTS=2 "$session" --private -- wlr-randr` to list them. The launcher accepts 1 or 2 in private mode. The console session continues to use the physical devices.

- Use `"$session" --private` to keep it running. Press Ctrl+C in the launching terminal to stop. SIGTERM and SIGHUP also request cleanup.
- Use `"$session" --private -- wev` to run a trusted foreground client. Arguments after `--` go directly to the program. Use a name on PATH or an absolute path. It starts in a disposable home with standard input closed to the terminal. Finishing the command ends the session. An unsuccessful exit reports failure.
- Use only synthetic data. The private home, runtime directory, Wayland socket and session bus keep the test separate from the login desktop. Programs still have the operator’s [native permissions](SECURITY.md). Shutdown stops the whole test tree and removes the temporary home, including any files saved there.

A clean panel exit also ends the session. After an abnormal panel exit, the launcher waits for its reservation to disappear and tries to restore it. The limit is two panel restarts in any 60 seconds. By default, failure to start, a third panel crash within that interval or loss of River, the manager or the private bus ends the test with an error. See the [recovery evidence and limits](research/2026-12-18-session.md).

Before announcing either kind of replacement, the launcher [checks the private display](../crates/evergreen-session/src/recovery.rs). River must answer a Wayland sync request within two seconds. A disconnected or unresponsive display ends the session. This check runs only during recovery.

To opt into [manager replacement](research/2026-12-18-manager-recovery.md) with live windows, run

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 "$session" --private --recover-manager -- wev
```

Use a disposable session only. The replacement needs a valid checkpoint. [An empty desktop qualifies](research/2026-12-19-recovery-review.md). Restoring existing windows relies on matching River identifiers. A window on a [missing display](research/2026-12-20-display-recovery.md) returns to a surviving one. The dedicated test console and trial enable manager recovery. If the window set changed, click a surviving task to choose where to type. A second manager failure within 60 seconds ends the run. Run `./scripts/check-apps recovery-window` to exercise both restart limits and a fresh checkpoint across a real minute. No application is relaunched. See the targeted tests below to exercise failure without manually signalling processes.

### Test a dedicated local console · H01

Follow the [console procedure](research/2026-12-19-session-review.md) on dedicated hardware. The [test wrapper](../scripts/test-console) requires a separate local text login, a second way to stop the test and synthetic files. It never switches seats or changes the display manager. Use the [laptop test scales](QUALITY.md#physical-session-on-a-dedicated-test-machine). See the [first physical runs](research/2026-12-19-physical-console.md) for Firefox, recovery and input limitations.

For physical hotplug, start the console in the host network namespace. [systemd.exec(5)](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html#PrivateNetwork=) explains why `PrivateNetwork=yes` prevents delivery of udev device events. Compare the connector status in `/sys/class/drm/` with `wlr-randr` inside the test login before attributing a missed unplug to the desktop. Follow the [W20 setup](research/2026-12-20-m3-checks.md) and the [W23 cable and keyboard steps](research/2026-12-20-display-reconnect.md). Keep the isolation in the private application and viewer checks.

### Control windows or end a private session

Use only input devices attached to the disposable session. The tests below attach a virtual keyboard and pointer. **Keep test input away from your login desktop.**

- Drag a window's title bar to move it and its edges or corners to resize. Evergreen draws these controls when requested and leaves the application's own frame intact when the application prefers it. On Evergreen's frame, press and release **×** to request normal close. Release away from the button to cancel.
- For a window without controls, hold **Super** and drag with the **left button** to move or the **right button** to resize from the nearest corner. Release the button to finish or press **Escape** during the drag to cancel.
- Click the three lines on the taskbar, tap **Super** or press **Alt+F1**. Choose a row or type a name in the [menu](INTERACTIONS.md). Use the arrows, Tab, Page Up and Page Down to select a row. Enter launches it. Type `term` for the terminal shortcut. Click a star to add a favorite. Escape clears a filter and closes the menu in separate steps.
- Launch an application from its shortcut or press **Super+1**, **Super+2** or **Super+3**. Hover over a shortcut to see its name.
- Open two overlapping windows. The [new window](research/2026-12-20-new-window-focus.md) should come forward and receive typing without a click. Close it and check that typing returns to the first. A dialog of the active window or a [prompt from a window you just asked to close](research/2026-12-19-close-focus.md) may take focus.
- Click the active task to minimize it. Click its button again to restore it. A short dash marks a minimized window.
- Toggle [Show Desktop](research/2026-12-19-show-desktop.md) with **Super+D** or the right edge of the bar.
- Open two documents. Send the focused document to the other [workspace](research/2026-12-20-workspaces.md) with Super+Shift+Page Down. Switch with Super+Page Down. Type `workspace` in the [menu](INTERACTIONS.md) to switch from there. Try each workspace’s Show Desktop group and move an open save prompt. Confirm the saved files contain the intended edits.
- Hold [Alt+Tab](research/2026-12-20-alt-tab.md) with two or more tasks. Press Tab again or Shift+Tab to move the highlight. Check that typing stays with the original app on Escape and follows the selected window on Alt release. Windowed Firefox can open its own menu bar on cancellation. Press Escape again if it appears. This shortcut requires version 3 of River's XKB bindings.
- Press [Super+T](research/2026-12-19-keyboard-tasks.md) and look for the blue outline. Move with the arrows or Home and End. Enter activates or restores, Menu or Shift+F10 shows commands and Escape returns to your application.
- Right-click a task to open the [task menu](research/2026-12-19-task-menu.md). Click a command or use Up, Down and Enter. Escape cancels. Close lets the application decide whether to ask about unsaved work.
- Press **F11** in Firefox or Google Chrome. Verify that [fullscreen](research/2026-12-20-fullscreen.md) covers the taskbar. Exit with F11 or Super+Down. Check the previous placement, active task and keyboard input.
- **Alt+F4** asks the focused application to close normally. It may ask to save. Cancel to keep working. With the launcher menu focused, dismiss it with Escape first.
- For **private session exit**, press **Ctrl+Super+Escape**, release Escape and press the chord again on the same seat within three seconds. The first press prints a warning in the launching terminal. Let it expire to stay in the session. The panel can be frozen or have its menu open.
- On confirmation the manager restores minimized windows and asks each open window to close normally. A new window such as a save prompt cancels the exit. If any window stays open for three seconds the request expires. Close or cancel pending dialogs and start again. Applications that have already closed stay closed. A successful exit stops remaining test helpers and removes the temporary home.
- Ctrl+C in the launching terminal remains the independent stop path. As with a normal panel exit or completion of the foreground command, this tears down the whole test tree without waiting for application prompts. Use synthetic files only.

See the [shortcut tests and limits](research/2026-12-18-shortcuts.md) before trying a new backend. This is a developer shortcut for the private launcher. It is disabled in the standalone manager.

### Check the launcher

Install `wev`, `wtype`, `grim`, `wlr-randr`, `wl-clipboard`, `dbus-send`, coreutils and a POSIX shell. Run the [session script](../scripts/check-session) from the checkout.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-session
```

Omit the variable for software rendering. That path also selects Cairo and disables Vulkan for GTK clients on the private Pixman output. The script checks formatting, Clippy, the locked build, 218 unit tests, two private provider tests, 76 [live session cases](../crates/evergreen-session/tests/private.rs) and 27 panel cases covering a stalled first frame, cursor changes, dialog stacking, fullscreen, focus during a drag, Alt+F4, move, resize, maximize, restore, snapping, both types of frame, title changes, stale panel requests and manager replacement.

For the [trial polish check](research/2026-12-21-trial-polish.md), compare the full list and `term` at 100%, 125% and 200%. Expect the same search position. Check ten rows on a 1080p screen at each scale and five on a 720p screen at 200%. Run `./scripts/check-apps search` for hit and miss timings.

For workspaces, run `cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture workspace_` after building the workspace. Expect six cases with GTK. Repeat when updating the [Wayland adapter](../vendor/README.md).

For a focused [menu](research/2026-12-23-start-menu.md) and [switcher](research/2026-12-20-shell-polish.md) check, run `cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture a_star alt_tab workspace_menu mirrored_launcher launcher_applications_narrow launcher_terminal_navigation`. The star case adds, removes and restores a favorite without moving the pointer, then types without a click. The `start` module in that file and `first_result` in [applications.py](../scripts/tests/applications.py) hold every position in the menu. Change them together with its layout.

The [two-display checks](research/2026-12-20-display-changes.md) include panel restart after reordering outputs and four GTK cases for dialog transfer, crossing a boundary, snapping, cancellation and removal during fullscreen or after a drop spanning both displays. Another GTK case checks [initial placement](research/2026-12-21-tab-displays.md) on the display under the pointer and a save prompt after moving the pointer away. Three more GTK cases cover [manager replacement](research/2026-12-20-display-recovery.md) with stable, missing and rearranged displays.

Five of the twenty-six extra cases focus on a [Gio tray service](../crates/evergreen-session/tests/fixtures/tray.py) to exercise a stalled read, registration, hidden items at two widths, keyboard and pointer activation, status changes, loss of selection and recovery. Two combine the tray with eight [English and Arabic document titles](../crates/evergreen-session/tests/fixtures/tasks.py). The [search fixture](../crates/evergreen-session/tests/fixtures/search.py) opens a file and checks its recent-list entry while a tray owner stalls. The [duplicate task check](research/2026-12-19-task-recovery.md) changes or removes a window while Close is held. The fullscreen case checks launcher access and recovery of a snapped GTK window. The [owner selection case](research/2026-12-20-dialog-stacking.md) resumes a save prompt by task button and Super+T. Two workspace cases move a prompt with its owner and confirm exit with an unsaved document on the other workspace. The remaining cases cover Alt+F4, closing active and inactive tasks, focus after cancelled exit, manager replacement with an [unsaved document](../crates/evergreen-session/tests/fixtures/document.py) and [client-requested move and resize](../crates/evergreen-session/tests/fixtures/drag.py). Install GTK 4 and Python with PyGObject (`gtk4` and `python-gobject` on Arch). They are test dependencies only.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-session --gtk
```

Use a work branch for changes. Open a pull request and wait for both jobs in Private session to pass on the current revision before merging into main. The [GitHub workflow](../.github/workflows/session.yml) runs this extended check with software rendering as an ordinary user on Arch Linux for pull requests and pushes to main. It also runs `./scripts/check-f04`, `./scripts/check-f01` and the short S08 measurement check. The separate locks job checks [isolated audio](research/2026-12-22-trial-audio.md) and runs `./scripts/check-apps --locks` and `./scripts/check-apps recovery-window` with software rendering. Hardware rendering, the optional F01 sandbox and the isolated systemd check remain separate.

### Test crowded tasks · B11

Build the workspace together, then run the two focused [overflow checks](research/2026-12-19-task-overflow.md) with the dependencies above.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored \
    panel_state_keyboard_tasks_overflow gtk_task_overflow
```

For a manual run inside the disposable console session, open a terminal in the checkout and run `python3 -u crates/evergreen-session/tests/fixtures/tasks.py 16`. Add the crowded tray below. The count should match the number of windows missing from the task strip, including the test terminals. Click the count, select a row and type `z` in the document. Check the document number printed in the terminal. Use Super+T, End and Escape and confirm that typing still goes to the same document. Repeat at fractional scale and a narrow logical width.

### Test status items · B09 and B10

The supervised panel starts a watcher on the private session bus. A tray item appears next to the clock. Click it to ask the owner to activate. A missing icon or a timed-out read shows an amber exclamation mark. A new icon signal can recover it. Use Super+B to select the first control. When items are hidden, press Enter on the chevron or click it to open the [grid](research/2026-12-19-tray-expander.md). Test the arrows, Home, End, Enter and Escape.

Use `./scripts/check-session --gtk` for the registration and recovery test. The keyboard checks wait for a new focus change and a visible outline before sending the next key. For a quick repeat after the workspace build, run

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored gtk_tray
```

To reproduce a crowded tray, run the following inside the disposable Evergreen session from the checkout. Leave it running while testing. Use a fresh working directory so the fixture sees only your control files.

```sh
fixture="$PWD/crates/evergreen-session/tests/fixtures/tray.py"
work=$(mktemp -d)
echo "$work"
(cd "$work" && python3 -u "$fixture" --many)
```

In another test terminal, change to the printed directory. Run `touch NeedsAttention` and then `touch Passive` to move Messages between the bar and the grid. Wait for the status line after each change. Run `sleep 10 && touch drop-service`, then press Super+B, Enter and End before the delay expires. With only this fixture running, Test service is the last item. When it disappears, expect dismissal and focus return. Use `touch drop-owner` to remove the remaining items, then stop the fixture with Ctrl+C.

For a separate [Qt toolkit probe](../crates/evergreen-session/tests/fixtures/tray-qt.cpp), install `qt6-base` and build the test program into the development directory. Run it as the foreground client in a private session.

```sh
g++ -std=c++20 -fPIC crates/evergreen-session/tests/fixtures/tray-qt.cpp \
    -o target/debug/qt-tray $(pkg-config --cflags --libs Qt6Widgets)
target/debug/evergreen-session --private -- "$PWD/target/debug/qt-tray"
```

Use the [console procedure](research/2026-12-19-session-review.md) to repeat on a real display. Launch the probe from a terminal inside that session with its absolute path. Expect one blue check mark that turns green on click. Stop the probe with Ctrl+C in its terminal or let it exit after four minutes. See [results and limits](research/2026-12-19-tray.md).

### Show Desktop · B08

Press Super+D or click the last 12 logical pixels at the right end of the bar, including the bottom corner. The edge lights up while windows are hidden. Use either control again to bring them back. Try [the two-window and restart cases](research/2026-12-19-show-desktop.md) with a window minimized first, then with an application opened between toggles. Build all three components together after the protocol change.

### Evergreen Settings and the desktop background · L16–L17

Build the whole workspace. The supervised panel discovers `evergreen-settings` beside its own binary. Open **Evergreen Settings → Customization** and follow the [keyboard and pointer guide](INTERACTIONS.md). Try a supplied wallpaper, then **Choose image…** (Ctrl+O). The trial uses the optional `kdialog` package for browsing. Use the picker for local files. [Dragging from Dolphin](research/2026-12-22-settings-login.md) fails with the current Wayland backend. Choose PNG, JPEG or WebP, up to 32 MiB, 24 million pixels and 16,384 pixels per side. Select a regular file directly. Symlinks are rejected.

Apply imports the previewed bytes, including any embedded metadata, to a private file in the `wallpapers` directory beside `settings.toml`. The original can move or disappear. A generated `custom-…` value refers to the copy. Keep that directory with backups. Old imports are retained. A missing or damaged copy leaves a running desktop on the last image or a fresh one on Daybreak. Select a valid replacement to recover.

In a supervised session, set `wallpaper = "summit"` at the top level of the [settings file](../crates/evergreen-settings/defaults.toml) described below. Use `daybreak` (default), `drift`, `canopy`, `lagoon` or `summit`. The [five originals](design/README.md) ship in the panel binary. A running session applies a valid change on every screen. Omitting the key restores Daybreak. Invalid names and file paths trigger the existing settings error and retain the last valid snapshot. Standalone panel tests leave the host background alone.

After a locked workspace build, run the [L16](research/2026-12-21-daybreak.md) and [L17](research/2026-12-21-settings.md) tests with the same render node selection as the session checks.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture wallpaper_
```

Expect a separate Settings window, preview cancellation, an invalid edit and repair, rapid keyboard selection at 200%, a 125% and 100% pair, a restart with the selected image, a portrait crop, and a keyboard search that survives a wallpaper change. Track the [physical monitor checks](tracking/SECOND-DISPLAY.md) separately.

### Check app colors · L34

For [App colors](research/2026-12-22-app-colors.md), run `./scripts/check-apps appearance-firefox` and `./scripts/check-apps appearance-chrome` separately. Both exercise the package’s private Settings provider with the real public portal. Check a saved preference in the installed trial with the command in the report. A plain private River session only tests the editor and the saved file.

### Test tap to click · L29

Open **Evergreen Settings → Mouse & Touchpad** in a physical login. Press Space to change the proposed value, then Escape to undo it. Press Space again, apply with Enter and try the [one- and two-finger checks](research/2026-12-22-touchpad.md). A headless session should report no supported touchpad. It must preserve any existing preference. Check this path with `./scripts/check-session`.

Set the top-level boolean `tap_to_click = true` or `false` in the TOML file below to change tapping externally. Omit it to use the device default. The [probe](../crates/evergreen-settings/examples/check-tapping.rs) reports River’s actual state. Run it as an ordinary user in the target Wayland session.

```sh
cargo +stable run --locked -p evergreen-settings --example check-tapping
```

On a **disposable physical console only**, start with one touchpad, tapping off by default, left/right/middle tap mapping and no saved preference. Append `-- --test-console` to enable tapping, confirm it through two connections and restore the default. This mode changes the device and assumes the disposable session can be ended if interrupted.

### Choose and test quick launch shortcuts · B07 and L19

Open **Evergreen Settings → Taskbar → Quick launch**. Follow the [pointer and keyboard guide](INTERACTIONS.md) to replace one shortcut, clear another and make the third follow the terminal setting. Verify the three keys before and after **Apply**. An unavailable app stays in its original position. Choosing a named terminal pins that app. Choosing **Default terminal** follows changes under Applications.

Build the manager, session and panel together for private channel version 16 and recovery version 10. Copy or edit the [TOML defaults](../crates/evergreen-settings/defaults.toml) at `$XDG_CONFIG_HOME/evergreen/settings.toml`, falling back to `$HOME/.config/evergreen/settings.toml`. Use the dedicated account’s path for the console test. For `--private`, use the disposable home under the printed session directory. Its settings disappear when the session ends. Create the directory if missing. The favorites in Start are in `start.toml` in the same directory, as a list of desktop IDs: `favorites = ["org.kde.kate.desktop"]`. Start applies a valid change at once and keeps the last good list otherwise. Remove the line to get the suggestions back.

```toml
terminal = "Alacritty.desktop"
quick_launch = ["org.kde.dolphin.desktop", "google-chrome.desktop", "@terminal"]
```

Use up to three installed desktop IDs. An empty string leaves a gap. Missing or hidden targets are disabled and omitted positions stay empty. `@terminal` follows the terminal preference. Changes apply live, including a save by atomic rename. Malformed TOML, unknown keys, invalid IDs and files over 64 KiB show an error on the bar and keep the running panel’s previous values. On first start with invalid settings the panel uses the defaults. Removing the file restores the startup choices. Only **Apply** in Settings writes the file. It preserves comments and other fields, adding `schema_version = 1` on the first edit of an unversioned file. Repair errors in your editor before retrying. Make a backup before downgrading to an earlier build that rejects unfamiliar keys.

The old `EVERGREEN_QUICK_LAUNCH` colon-separated list and `EVERGREEN_TERMINAL_DESKTOP` remain compatible as fallbacks for omitted keys. The built-in Settings app receives both fallbacks so it can show the same shortcuts and terminal as the panel. The panel strips both variables when launching other applications. Without overrides the positions are Dolphin, Firefox and the selected terminal.

The following filters select eight private cases including the [two Taskbar editor tests](research/2026-12-21-taskbar-settings.md) and the terminal reset test. Check pointer and keyboard launches, held clicks, unavailable entries, key expiry, live settings, narrow layout and panel recovery with the [session tests](../crates/evergreen-session/tests/private.rs).

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-session --test private -- --ignored quick_launch quick_settings
```

### Verify focus after Close and menu dismissal · Q3-R

Use the GTK prerequisites above. These commands cover the [two exit orders and task-menu Close](research/2026-12-19-close-focus.md), followed by plain text and Korean composition. Install the F04 input method tools for the second command.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored gtk_cancel_returns gtk_exit_prompt gtk_task_menu_close
cargo +stable test --locked -p evergreen-panel --test river -- --ignored panel_reservation_and_focus panel_composition_and_focus
```

Expect four session cases and two panel cases. In the [slow-close fixture](../crates/evergreen-session/tests/fixtures/slow-close.py), the second task waits for the test to observe the focused save prompt before it exits. The panel tests require keyboard leave and return and exactly one press reaching the client. To check the interval before focus returns, dismiss the menu and type immediately in a disposable editor under load. Record missing or duplicate characters separately from the automated result.

### Review the launcher and bar · Q3

In a [dedicated session](research/2026-12-19-session-review.md), open the menu with Alt+F1. Try typing before and after moving through the list and the favorites. Leave the pointer over a selected row while navigating with the keyboard. Look for a blue selection even before the pointer moves. Open an editor. Search for Show desktop and press Enter. Reopen the menu, choose Restore windows and type into the editor. The [automated case](../crates/evergreen-session/tests/private.rs) uses two disposable clients and checks which receives the key.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-session --test private -- --ignored launcher_desktop_actions
```

Repeat with a [crowded bar](research/2026-12-19-first-polish.md). Select the last task and compare the visible buttons before opening the launcher, while it has focus and after dismissal. Repeat with Super+B. Check the normal bar on the laptop at 125% and 200%. Check the compact bar on a virtual output at 640 logical pixels.

### Exercise mirrored layout · B13

Run the two [live cases](../crates/evergreen-session/tests/private.rs) with the GTK dependencies above. They select the layout themselves. The launcher case also runs without GTK.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored mirrored_
```

For visual checks, prefix the usual private session or [dedicated console](research/2026-12-19-physical-console.md) command with `EVERGREEN_TEST_RTL=1`. The session passes `--rtl` only to its own panel, including on replacement. Omit the variable to use the default layout. Labels, input language and application windows keep their current language and layout.

Open Evergreen at the right edge. Repeat at each [laptop test scale](QUALITY.md#physical-session-on-a-dedicated-test-machine) and on a virtual output at 640 logical pixels. Type, clear, then scroll the list. Compare the right edge of the rows, the headings and the search field. Use Super+T and Left to select the second task from the first. Right-click a task, check its title and press Escape. Use Super+B to open the hidden icons and try a partially filled row. Verify the left corner hides and restores the same windows. See the [observations and remaining checks](research/2026-12-19-mirrored-layout.md).

### Test the applications menu · B06

The four `launcher_applications` cases use disposable desktop entries in a private session. They check duplicate names, removal during search, a held click during a list change and scrolling at 200%. Run them after building the workspace with the launcher prerequisites above.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-session --test private -- --ignored launcher_applications
```

### Check menu search under load · B12

Run as an ordinary user. The [trace](../scripts/check-search) needs Python 3 and strace with permission to trace a child. It runs a synthetic unit test with an empty home and fails if the panel makes file, network, process or descriptor calls during the marked edits. The trace file is temporary. The GTK case checks the visible result and Enter on a miss. It runs as part of `./scripts/check-session --gtk`.

```sh
./scripts/check-search
cargo +stable test --locked -p evergreen-session --test private -- --ignored gtk_launcher_search
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-apps search
```

The last command uses the [offline runner](../scripts/check-apps) and PyGObject. Omit the render variable to use software. It builds in release mode and publishes 1,024 entries during a search. Expect an initially unselected row, 30 misses alternating with 30 selected results after three warm-up pairs, a loaded icon and `PASS search`. Check the number of results seen before the icon appeared. A zero count means the timing run missed that overlap. The [measurements](research/2026-12-19-search-under-load.md) include input injection and capture.

### Choose and test a terminal · B05 and L18

In **Evergreen Settings → Applications → Terminal**, choose a different terminal, click **Apply**, then use Start or an `@terminal` shortcut. Try **Automatic** to remove the override. This changes only Evergreen’s shortcuts. A separate shortcut pinned to a specific app keeps launching that app.

After building the workspace, run the [two private Settings cases](research/2026-12-21-default-terminal.md). They use disposable desktop entries and check the actual app launched, external edits, cancellation, a removed app and returning to Automatic.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture terminal_settings
```

The panel reads XDG application directories at startup and watches for changes. It picks the first eligible terminal by desktop ID in lexical order. Set `terminal` in the TOML file to select an exact desktop ID. An unavailable preference leaves Terminal disabled and hides the programs that need one. The private session sees system entries and its own temporary home. It does not import the login user’s local application directory.

```sh
EVERGREEN_TERMINAL_DESKTOP=org.kde.konsole.desktop "$session" --private
```

Run `./scripts/check-apps cascade-konsole` at 1920×1080 and `./scripts/check-apps cascade-alacritty` at 1280×720 for [repeated launches](research/2026-12-22-window-cascade.md). The harness sets the virtual resolution. Each case launches ten windows with Super+3, checks that all ten fit at distinct positions without moving earlier windows, then selects each older title and exits its shell. Run with and without `EVERGREEN_TEST_RENDER_NODE`.

The three automated `launcher_terminal` cases create disposable desktop entries. They need no installed terminal. To check a real installation, run `./scripts/check-apps alacritty` or `./scripts/check-apps konsole` with the isolation tools below. Set `EVERGREEN_TEST_RENDER_NODE` for GPU rendering. Each test expects the chosen terminal to open from the menu and again with Super+3. It must receive typing, exit and leave an empty bar after each launch. See [results and limits](research/2026-12-19-terminal.md).

### Check real applications and session cleanup

On an Arch host, install Firefox, KWrite (provided by `kate`), Python 3 and Bubblewrap alongside the launcher tools above. Use an ordinary account with unprivileged user namespaces and Linux PID descriptors. The [script](../scripts/check-apps) builds the locked debug binaries. It expects the usual Cargo output layout under `target` or `CARGO_TARGET_DIR`.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-apps
```

Choose the correct render node. The GPU check requires readable per-process DRM engine times. Omit the variable for a software run. The isolated processes see system programs in `/usr/bin`. If you keep test tools outside `/usr`, set `EVERGREEN_TEST_TOOLS` to a dedicated prefix containing only those tools under `bin` and their private libraries. The script mounts it read-only at `/tools`.

For [L21 browser selection](research/2026-12-21-web-links.md), run the following after a locked workspace build. Expect two private cases covering independent drafts, cancellation, conflicting edits, a removed browser and restoring Automatic at 200%.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture web_settings
```

For the [L20 dispatch check](research/2026-12-21-browser-defaults.md) through Settings, add actual Google Chrome stable, `python-gobject`, `xdg-utils`, `kio` (for `kde-open`) and `wl-clipboard` (for `wl-paste`). The test expects the Arch desktop IDs `firefox.desktop` and `google-chrome.desktop`. Run the complete wrapper to isolate the browser profiles, clipboard, network and default applications.

```sh
./scripts/check-apps browser-defaults
```

The runner gives Settings a catalog with just the two installed browsers and a separate Evergreen settings root. It uses the Applications page to change the account’s web links. Expect nine HTTP and HTTPS pairs. GIO, xdg-open and kde-open each reach Firefox, then Chrome, then Firefox again. The test checks the address of an intentionally unreachable HTTPS URL and chooses Automatic to restore the inherited choices while retaining the local HTML setting. It never needs an internet connection. Repeat with the render node above for a hardware run.

For [L22](research/2026-12-22-portal-links.md) on Arch x86-64 also install `flatpak`, `xdg-desktop-portal`, `xdg-desktop-portal-gtk`, `dbus` and `coreutils`. The runner needs nested unprivileged Bubblewrap, `dbus-update-activation-environment`, `dbus-monitor` and `stdbuf`. It builds the test app and runtime offline. Use only these wrappers so the test Flatpak repository and portal configuration disappear with the disposable home.

```sh
./scripts/check-apps browser-portal
./scripts/check-apps browser-no-provider
```

Expect twelve HTTP and HTTPS pairs with GTK, including three from the Flatpak. Cancelling Open With should return focus to Chrome without opening the URL. With the chooser backend disabled expect three pairs of `UnknownMethod` errors and nine successful native pairs. A missing test dependency or timeout fails the run. Repeat both cases with the render node above.

#### Screen Lock, Power and brightness · L30–L33 and L35

To repeat the three [Settings integration cases](../crates/evergreen-session/tests/private.rs) for Power and App colors, build the workspace and run

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture app_colors_keep_wallpaper power_settings_
```

Expect three passes. Repeat with software rendering and the CI font set (DejaVu) when changing the layout. A session ignores `FONTCONFIG_FILE`, so [replace the font file for one run](research/2026-12-23-ui-consistency.md). Sample the selected tab away from text and shared edges. Check the saved TOML as well as the Apply button. It can be disabled while a write is still pending.

For [Screen Lock](research/2026-12-22-screen-lock.md), run `cargo +stable test --locked -p evergreen-session --test private -- --ignored screen_lock_settings` after building. Check the page with another draft open, cancel, save and repair a broken edit. Run `./scripts/check-apps sleep-settings` for nine locker cycles with a private login1 fixture, a disposable document and a synthetic locker. It never sleeps the machine or attempts authentication.

The trial reads `automatic_lock` (default `true`) and `idle_lock_minutes` (default `5`) from the [settings file](../crates/evergreen-settings/defaults.toml). Valid intervals are 1, 2, 5, 10, 15, 30 and 60 minutes. Zero turns off the idle timer. Setting `automatic_lock = false` disables idle, pre-sleep and login-switch locking together. Keep defaults for ordinary trial testing. The [disposable console](../scripts/test-console) can use `--test-lock --lock-settings` for the same policy, with the test account’s configuration root. For a short fixed timer use `--idle-seconds` as described below.

For [Power](research/2026-12-22-idle-dimming.md), run `cargo +stable test --locked -p evergreen-session --test private -- --ignored power_settings` after building. Verify a charger change preserves the draft, Undo, external edits and the disabled state without a provider. Run `./scripts/check-apps sleep-dimming` for a real 30-second River timeout with mpv inhibition, a synthetic backlight, a failed restore and a successful retry. Allow about 65 seconds. No host brightness or sleep changes are involved.

The trial and `./scripts/test-console target/release --test-lock --lock-settings` use UPower for the active profile. Dimming also needs login1 and one readable backlight. The [settings file](../crates/evergreen-settings/defaults.toml) accepts `dim_battery_seconds` and `dim_plugged_seconds`. Choose 30, 60, 120, 300, 600 or zero (Never, the default for both). Keep real backlight tests on a disposable login and record the starting brightness.

[Screen off](research/2026-12-22-screen-off.md) uses River’s output power protocol independently of the backlight. Set `off_battery_seconds` or `off_plugged_seconds` to 0 (Never), 30, 60, 120, 300, 600, 900, 1800 or 3600. Run `./scripts/check-apps sleep-screen-off` to verify two virtual displays, a change to Never and removal while locked. The surviving display should wake under lock. The `sleep-dimming` case checks playback inhibition and keyboard wake with both timers enabled. Each takes just over a minute.

[Automatic sleep](research/2026-12-22-automatic-sleep.md) uses `sleep_battery_seconds` and `sleep_plugged_seconds`. Choose 0 (Never, the default), 60, 120, 300, 600, 900, 1800 or 3600. Run `./scripts/check-apps sleep-auto` and `./scripts/check-apps sleep-auto-policy` for isolated checks of inhibition, denial, activity during a pending check, both lock policies and return from sleep. Only the private mock uses accelerated sleep intervals. A local console with these settings enabled can suspend the entire machine.

Run `./scripts/check-apps sleep-brightness` and `./scripts/check-apps sleep-brightness-dim` for [brightness keys and the meter](research/2026-12-22-brightness-keys.md). The latter waits for 30 seconds of inactivity. The tests use the private login1 fixture and files under the temporary home. The trial and disposable console instead use the actual panel, so record and restore its initial brightness.

Run `./scripts/check-apps power-restart`, `power-shutdown`, `power-sleep` and `power-failed` for the [Power page](research/2026-12-23-session-actions.md). They use the private login1 fixture, which records each request and never reaches the real service. Keep these actions off the system bus in any new test.

#### Lock, sleep and session recovery checks

Run `./scripts/check-apps --locks` for the 54 isolated cases covering locking, idle, display power, sleep and [login switching](research/2026-12-21-session-switch.md). Install the dependencies through L05 below, including KWrite, the Arch `breeze` package for its Alt+F1 checks and mpv. The runner stops at the first failure. Run one named case to investigate.

The [packaged lock screen](research/2026-12-21-trial-entry.md) checks also require `rsvg-convert` (Arch `librsvg`) and DejaVu Sans. Run `./scripts/check-apps sleep-prompt` for the actual swaylock indicator, a synthetic key and Escape, and an added display at two scales. Run `./scripts/check-apps sleep-prompt-fallback` with intentionally unreadable artwork. Both use a private sleep service and check lock confirmation and delay renewal. Neither submits a password. Direct development builds without `lock-prompt.png` beside the launcher retain the solid green screen.

For [L01](research/2026-12-21-session-lock.md), install swaylock with `--ready-fd`, wev, Grim, wlr-randr and wtype alongside the private session tools. Both commands run in isolated sessions. They require no password and end their own sessions without unlocking.

```sh
./scripts/check-apps lock
./scripts/check-apps lock-manager
```

- `lock` checks confirmation, a second display with the locker paused, panel restart, denial of a competing request, locker loss and replacement. Expect status 0.
- `lock-manager` stops the manager after a confirmed lock and a saved layout. Expect one replacement, the original locker, a covered display, no app input, an empty task list and status 0.

For [L02](research/2026-12-21-locked-recovery.md), add KWrite. The following checks use a [test-only lock client](../crates/evergreen-test-support/examples/lock-cycle.rs) on private virtual outputs. Each cycle deliberately leaves River to blank the outputs, which can log a lock surface timeout. No credentials are involved.

```sh
./scripts/check-apps lock-resume
./scripts/check-apps lock-unplug
./scripts/check-apps lock-changed
./scripts/check-apps lock-gap
```

Expect KWrite to save both edits after manager loss. The [editor fixture](../scripts/tests/applications.py) waits for the release of Super after each placement shortcut before it starts counting input. The replacement checks still reject any editor key or focus entry during the lock. The cases cover an unchanged window, removal of the display holding it, another window closing and an unlock between managers. The last case reports `DEGRADED` when it needs a second test lock cycle to recover. All cases require clean shutdown. Never use the test client on a login display.

For [L03](research/2026-12-21-lock-supervision.md), keep the same dependencies. These private cases exercise the Super+L binding, a foreground locker across manager loss, a delayed start, a missed unlock and bounded failure. Use no passwords in these fixtures.

```sh
./scripts/check-apps lock-normal
./scripts/check-apps lock-supervised
./scripts/check-apps lock-early
./scripts/check-apps lock-retry
./scripts/check-apps lock-failure
```

For the [L10 menu control](research/2026-12-21-menu-lock.md), install `breeze` for KWrite’s Alt+F1 cases. The icon package alone is insufficient. [Without the style](research/2026-12-21-trial-recovery.md), the first letter after unlock can miss the document. The runner also checks Super+L and the standard pointer case with optional Qt styles hidden. Expect one locker, task hiding and a saved KWrite edit on each run. The pointer cases also drag off Lock before clicking it.

```sh
./scripts/check-apps lock-menu
./scripts/check-apps lock-menu-rtl
./scripts/check-apps lock-menu-keys
./scripts/check-apps lock-menu-search
```

The physical authentication procedure is separate. On a dedicated test login with a disposable password, run `./scripts/test-console target/release --test-lock` from its local text console. Use a release build of the whole workspace and the distribution’s `/usr/bin/swaylock`. Have a second way to end the session. Keep input and protocol tracing off. Press Super+L, verify both displays are covered, verify an ordinary successful unlock first. Test rejection separately with a fresh disposable login and respect the system’s failed-attempt policy. Follow the [L03 checklist](research/2026-12-21-lock-supervision.md). The ten-minute limit applies even under lock.

For [L04](research/2026-12-21-idle-lock.md), add mpv with Wayland shared memory output and the lavfi test source. Run the following cases to isolate idle behavior. Each uses a two-second timeout in an offline River session.

```sh
./scripts/check-apps idle-activity
./scripts/check-apps idle-video
./scripts/check-apps idle-manual
./scripts/check-apps idle-rearm
./scripts/check-apps idle-handoff
./scripts/check-apps idle-failure
```

Expect input to postpone locking and playing video to inhibit it. Pause to resume the timeout. Super+L must still work while playing. The other cases check a fresh interval after a synthetic unlock, a running timer across manager replacement and bounded retry after failed startup.

For the physical check, use the dedicated login and precautions above. Run `./scripts/test-console target/release --test-lock --idle-seconds 20`. In a disposable document, type a letter, wait for both displays to lock, unlock locally, type a second letter without clicking and save. Leave the computer untouched for another full interval. Verify the second lock and the saved file. Omit `--idle-seconds` for manual locking alone. The default launcher leaves idle locking off.

For [L05](research/2026-12-21-sleep-lock.md), add PyGObject with Gio. The private tests use an isolated mock login1 service and never suspend the host.

```sh
./scripts/check-apps sleep-lock
./scripts/check-apps sleep-renew
./scripts/check-apps sleep-reauth
./scripts/check-apps sleep-video
./scripts/check-apps sleep-delayed
./scripts/check-apps sleep-cycle
./scripts/check-apps sleep-failure
./scripts/check-apps sleep-save
./scripts/check-apps sleep-deadline
./scripts/check-apps sleep-early
./scripts/check-apps sleep-lost
./scripts/check-apps sleep-no-lock
```

The [L06 recovery tests](research/2026-12-21-trial-home.md) need KWrite for `sleep-save` and `sleep-reauth` and wev for the two stalled locker cases. Only `sleep-deadline`, `sleep-early` and `sleep-lost` expect a fatal launcher exit. For a real suspend, first save work in every session on the dedicated machine. Arrange an independent wake and return path. Use a disposable local login as for L03. Run `./scripts/test-console target/release --test-lock --lock-before-sleep`. A lost sleep guard or failed confirmation can end this test session and discard unsaved files. Keep tracing off. Verify an Evergreen sleep delay with `systemd-inhibit --list`. Follow the [physical procedure](research/2026-12-21-sleep-lock.md). Do not exercise failure injection during physical sleep.

For [L11](research/2026-12-21-session-switch.md), use the same private bus and KWrite. The runner simulates switching sessions. No physical login, real passwords or system suspend are involved.

```sh
./scripts/check-apps seat-return
./scripts/check-apps seat-fast
./scripts/check-apps seat-locked
./scripts/check-apps seat-delayed
./scripts/check-apps seat-relock
./scripts/check-apps seat-sleep
```

Expect the trial to stay covered after return and to preserve the draft through test authentication. Check the locker replacement and sleep delay separately. For a physical repeat, use the dedicated login with an operator and an independent recovery path. Keep the other session locked.

For [L12](research/2026-12-21-hdmi-resume.md), use KWrite and the private login1 setup above. Neither command suspends the host. Run the [physical procedure](research/2026-12-21-hdmi-resume.md) separately on the dedicated laptop.

```sh
./scripts/check-apps sleep-replug
./scripts/check-apps sleep-draft
```

Both checks simulate wake, disable the external output while locked and re-enable it with a different mode and scale. Expect one locker and a renewed sleep delay. The first samples both outputs using swaylock. The second uses the test lock client to verify the restored window, keyboard focus and exact contents of the draft.

#### Persistent trial, audio and applications

For [persistent files](research/2026-12-21-trial-home.md) use the dedicated `evergreen-trial` account. From the top-level shell on its own active text console, run `exec /usr/lib/evergreen-trial/evergreen-session --trial` after building and installing the [local Arch package](research/2026-12-21-trial-entry.md). The launcher must replace the login shell so that even a failed session cannot drop back to that prompt. The package also provides a separate Wayland session entry. Never point the login menu at `scripts/test-console` or `--private`. Check the package removal steps before installation.

For the [L13 personal trial](research/2026-12-21-hdmi-resume.md), keep the dedicated login and its home across sessions. Sign in through the existing greeter. Use an isolated session or a different machine for automated testing. Before updating the package, arrange a normal logout from Evergreen so that a restarted component cannot load a different build mid-session.

For [L26 playback](research/2026-12-22-trial-audio.md) and the [L27 panel monitor](research/2026-12-22-output-monitor.md) use an ordinary user on Arch with user namespaces, `bubblewrap`, `dbus`, `coreutils`, `python`, `pipewire`, `pipewire-audio`, `pipewire-pulse`, `wireplumber` and `libpulse`. No trial account or sound device is needed. Run the Rust test from the checkout so the [fixture](../scripts/tests/audio.py) starts with isolated devices, sockets and services.

```sh
cargo +stable test --locked -p evergreen-session --bin evergreen-session -- --ignored --nocapture --exact trial::tests::trial_audio
```

Expect one passing test and four playback confirmations. Cargo builds the [panel probe](../crates/evergreen-panel/examples/audio-monitor.rs) as part of this test. It should report `offline` on a stalled service and `none` when there is no usable device. The observer and both reference clients must agree on the default output, stereo level and mute state. Removing the virtual headphones must restore the muted desk output. Fresh playback must succeed after restarting the services.

For [L28 tray volume](research/2026-12-22-tray-volume.md), use the same prerequisites plus the private River tools including `wev`, `wtype`, `grim` and `wlr-randr`.

```sh
./scripts/check-apps volume
./scripts/check-apps volume-keys
```

Expect `PASS volume` and `PASS volume-keys`. The [test](../scripts/tests/volume.py) starts virtual speakers and headphones. A [test-only wrapper](../scripts/tests/system-panel) connects the panel to the disposable Pulse socket and the private system bus. The test checks pointer and keyboard adjustments, mute, focus return, changing the output during a drag, device removal and the popup at 100%, 125% and 200%. The second case covers the [volume and mute keys](research/2026-12-23-volume-keys.md), including held keys, output changes, an amplified output, a service restart and the lock screen. It needs swaylock. The host audio service and devices stay outside the sandbox. Set `EVERGREEN_TEST_RENDER_NODE` as above to repeat on a GPU.

For [L39 notifications](research/2026-12-23-notifications.md) and the [L40 list](research/2026-12-23-missed-notifications.md) add `notify-send` from libnotify, `gdbus`, `wev` and swaylock. The browser cases need Firefox and Google Chrome.

```sh
./scripts/check-apps notifications
./scripts/check-apps notification-list
./scripts/check-apps notifications-firefox
./scripts/check-apps notifications-chrome
```

Expect `PASS` for each. The [test](../scripts/tests/notifications.py) sends on a private bus and never reaches the desktop you are using.

For [L41 Wi-Fi](research/2026-12-23-wifi.md) use the prerequisites of the volume cases.

```sh
./scripts/check-apps wifi
```

Expect `PASS wifi`. The [test](../scripts/tests/wifi.py) runs a [stand-in](../crates/evergreen-panel/examples/fake-network.rs) for NetworkManager on a private bus. It joins networks by pointer and keyboard with right and wrong passwords, disconnects, switches to a cable and stops the service. It never reaches the computer’s own NetworkManager.

For [L55 Bluetooth](research/2026-12-24-bluetooth.md) use the same prerequisites.

```sh
./scripts/check-apps bluetooth
```

Expect `PASS bluetooth`. The [test](../scripts/tests/bluetooth.py) runs a [stand-in](../crates/evergreen-panel/examples/fake-bluetooth.rs) for BlueZ on a private bus. It connects, pairs, refuses and forgets devices by pointer and keyboard, switches Bluetooth off and on, unplugs the adapter and stops the service. It never reaches the computer’s own adapter.

For the [L59 battery symbol](research/2026-12-24-tray-menus.md) use the same prerequisites.

```sh
./scripts/check-apps battery
```

Expect `PASS battery`. The [test](../scripts/tests/battery.py) has its own stand-in for UPower. It charges, drains, [warns](research/2026-12-27-battery-warning.md), removes the battery and stops the service. A stand-in for a wireless mouse comes and goes.

For [L60 and L61, application menus and hidden icons](research/2026-12-24-tray-menus.md), use the same prerequisites, `g++`, `pkgconf` and `plasma-integration`.

```sh
./scripts/check-apps tray-menu
```

Expect `PASS tray-menu`. The [test](../scripts/tests/tray-menu.py) opens the menu of a real Qt program by pointer and keyboard. It hides the icon, starts the program again and brings the icon back. Stand-ins cover a program that refuses clicks, one without a menu and one that never answers.

For [L66, startup programs](research/2026-12-27-startup-programs.md), use the same prerequisites and KWrite.

```sh
./scripts/check-apps startup
```

Expect `PASS startup`. The [test](../scripts/tests/startup.py) brings its own entries, replaces the panel and uses Settings by keyboard.

For [L68, starting programs](research/2026-12-27-starting-programs.md), use the same prerequisites and Alacritty.

```sh
./scripts/check-apps programs
```

Expect `PASS programs`. The [test](../scripts/tests/programs.py) opens a program that needs a terminal, one with another window name and one that fails. It also asks which program opens common files, for [L69](research/2026-12-27-default-programs.md). Edit [`evergreen-mimeapps.list`](../packaging/arch/evergreen-mimeapps.list) to change that.

For [L62, copy and paste](research/2026-12-26-clipboard.md), use the same prerequisites with `wl-clipboard`, `python-gobject`, GTK 3 and 4, Konsole, Alacritty, KWrite, Dolphin, Firefox and Google Chrome.

```sh
./scripts/check-apps copy-konsole-chrome
./scripts/check-apps copy-alacritty-chrome
./scripts/check-apps copy-grid-editors
./scripts/check-apps copy-grid-terminals
./scripts/check-apps copy-grid-files
```

Expect `PASS` for each. A [grid](../scripts/tests/copy-grid.py) takes about a minute and copies from every application to every other one. The first two [cases](../scripts/tests/terminal-copy.py) let the terminal copy late, while the browser has the keyboard. Every field of Evergreen is a [shared one](../crates/evergreen-settings/src/field.rs). Do not use the text input of the library directly, because it waits for other programs on the thread that draws.

For [L63, colors of applications](research/2026-12-26-dark-apps.md), use the same prerequisites with Ark, KCalc, Qt Designer, `plasma-integration` and `xdg-desktop-portal-gtk`.

```sh
./scripts/check-apps colors-kde
./scripts/check-apps colors-others
```

Expect `PASS` for each. The [check](../scripts/tests/colors-grid.py) prints the brightness of title, toolbar and content without a setting, then for Light and Dark.

For [L50 password prompts](research/2026-12-24-password-prompts.md) use the same prerequisites and `gdbus`.

```sh
./scripts/check-apps password
```

Expect `PASS password`. The [test](../scripts/tests/password.py) stands in for polkit and its root helper on a private bus. It types made-up passwords, cancels, withdraws questions, asks as a stranger and stops the agent. It never reaches the computer’s own polkit.

For [L09](research/2026-12-21-trial-status.md) and L41 the trial login uses NetworkManager and UPower. To test service transitions without touching either daemon, run `./scripts/check-session --gtk`. In addition to the River cases this exercises both providers on a temporary D-Bus. Expect each to recover when its service returns.

For [L08](research/2026-12-21-browser-form.md) add GTK 4 with PyGObject, KWrite, both browsers, `dbus-monitor`, `dbus-send`, `stdbuf`, `xdg-desktop-portal` and `xdg-desktop-portal-gtk`. The second pair also needs `xdg-desktop-portal-lxqt`. Use the disposable session only. Its synthetic clipboard, private bus and lock fixture must stay separate from real logins.

```sh
./scripts/check-apps form-firefox
./scripts/check-apps form-chrome
./scripts/check-apps form-lxqt-firefox
./scripts/check-apps form-lxqt-chrome
```

Require both OpenFile calls through the requested provider, an exact clipboard round trip and one verified download. The panel restarts during the synthetic lock.

For the [M3 review](research/2026-12-21-m3-compatibility.md), use [`./scripts/check-m3`](../scripts/check-m3). It runs 22 placement, browser and editor workflows with the same renderer setting and offline isolation. Install the prerequisites for both browsers, the GTK chooser and the editor below. Use `./scripts/check-m3 --full` on a prepared KVM host to add the two XWayland, one VNC and three VM cases. Only the VM cases expose `/dev/kvm`.

The summary groups completed workflows by whether the test needed an extra recovery action (`DEGRADED`). A separate list records other observations (`LIMIT`) in either group. A missing tool, failed assertion or missing completion line makes the command exit unsuccessfully after the remaining cases run. Use `./scripts/check-apps NAME` to investigate one result. Run the session, panel and permission suites separately. Use the physical walkthrough separately for input feel and hotplug.

For `./scripts/check-apps` without arguments, expect nine `PASS` lines. The [test](../scripts/tests/applications.py) checks real clients, task buttons, keyboard focus, recovery and process cleanup. Each case runs offline with a temporary home, private bus and synthetic data. Protocol traces disappear with the namespace. Run separately from CI. To repeat just one case, append its name.

- `panel` and `panel125` check panel replacement with Firefox and KWrite open. The five [fatal cases](research/2026-12-19-m1-exit.md) are `panel-limit`, `manager`, `recover`, `river` and `bus`. Each requires the expected launcher error after the final injected fault.
- `documents` opens matching KWrite documents. `profiles` opens two independent offline Firefox profiles. Both check [numbered buttons](research/2026-12-19-buttons.md), switching, minimize and restore, panel restart with one window hidden, task menu close at 125% and reopening a window on a narrow display. Both test Super+T, Escape and Enter at 125% and 200%. Each needs only the named application.
- `tray` adds a [Gio fixture](../crates/evergreen-session/tests/fixtures/tray.py) to the KWrite case. Install PyGObject. Expect the same owner to register its healthy and stalled items on the original panel and two replacements. Check one activation at 640 logical pixels.
- `launch-firefox`, `launch-kwrite` and `launch-chrome` each use the installed desktop entry from the [menu](research/2026-12-19-applications.md) at 125%. Launch each application with zero, one and two windows already open, restarting the panel after the second window appears. Each new window should take focus without a taskbar click. Close each window with Alt+F4 and check that the bar is empty. Each case needs the named program and its normal desktop entry. All Chrome cases require the installation below.
- Run `./scripts/check-apps drag-preview` with KWrite. Check the [grab offset on either side](research/2026-12-20-free-drag.md), the [left and right outlines](research/2026-12-20-snap-preview.md), withdrawal, release and restore at 100%, 125% and 200%. One live River frame test deliberately stalls its client for 250 ms to verify restore after a missed redraw deadline. River can log imperfect frames during that case.
- Run `./scripts/check-apps snap-firefox` and `./scripts/check-apps snap-chrome` with KWrite and the named browser. The [snapping checks](research/2026-12-20-snapping.md) compare adjacent frames before and after width and scale changes, including odd logical widths. They also check switching sides and restoring the editor after maximizing.
- Run `./scripts/check-apps viewer` with `virt-viewer`, `tigervnc`, `xorg-xev`, `xkeyboard-config` and KWrite. The [shortcut check](research/2026-12-20-viewer-shortcuts.md) creates an empty VNC desktop inside the isolated runner. A `DEGRADED` line means the viewer requested another exit after a host restore. The test checks the second F11 and verifies host typing after disconnect.
- Compare `./scripts/check-apps vm-desktop` and `./scripts/check-apps vm-filter` for the [graphical guest](research/2026-12-20-guest-desktop.md). Add `icewm`, `xorg-server`, `xf86-input-evdev`, `xorg-xkbcomp`, `xorg-xprop`, `xorg-xwininfo`, `xorg-fonts-misc`, `ttf-dejavu`, `xterm` and `zstd` to the VM prerequisites below. The running kernel needs the Bochs DRM module packaged as `bochs.ko.zst`. The first case reports and recovers from a guest Start menu on host workspace switching or restore. The second fails if that happens. Both require deliberate guest menu access and typing after disconnect.
- Run `./scripts/check-apps vm` for the [Linux guest over SPICE](research/2026-12-20-m3-review.md). Use an x86-64 test host with user access to `/dev/kvm`, a readable `/usr/lib/modules/$(uname -r)/vmlinuz` and a kernel with built-in virtual and serial consoles. Install `virt-viewer`, `spice-gtk`, `kate`, `xkeyboard-config`, `qemu-system-x86`, `qemu-ui-spice-core`, `cpio` and a static `busybox` with `showkey`. Allow 512 MiB for the guest. The script builds a disposable initramfs. Expect key events from the guest in both windowed and fullscreen modes and a saved host edit after disconnect. This optional check runs separately from the default cases.
- Run `./scripts/check-apps xwayland` with a River build supporting XWayland, `xorg-xwayland`, `xterm`, a monospace font and KWrite. The [legacy client check](research/2026-12-20-xwayland.md) requires three lines in xterm and independent edits in both editors. Add `./scripts/check-apps xwayland-unplug` with wlr-randr 0.5.0 for [display removal](research/2026-12-20-xwayland-displays.md). Expect the save prompt to stay in place relative to its document and Escape to return typing to the X11 editor. Both tests enable XWayland only in the isolated session and check socket cleanup. The normal launcher still disables XWayland.
- Compare the two-display cases below with `./scripts/check-apps tabs-keyboard-firefox` and `./scripts/check-apps tabs-keyboard-chrome`. These [keyboard controls](research/2026-12-21-tab-keyboard.md) use one US keyboard throughout. Run them separately from check-m3. For physical keys, open [the offline counters](../scripts/tests/tab-keys.html) in two tabs, adding `?stay` to the first URL.
- Run `./scripts/check-apps tabs-display-firefox` and `./scripts/check-apps tabs-display-chrome` for the [two-display version](research/2026-12-21-tab-displays.md). The detached window must open on the second display without a keyboard transfer. Check the first key, maximize there, drag the tab back and verify both pages. See the same walkthrough for physical displays.
- Run `./scripts/check-apps tabs-firefox` and `./scripts/check-apps tabs-chrome` with KWrite. The [tab checks](research/2026-12-20-browser-tabs.md) cover detachment, workspace and scale changes, reattachment, a context menu and a popup window. They compare [the first letter before and after Super+T and Enter](research/2026-12-20-tab-focus.md). Run `./scripts/check-apps tabs-restore-chrome` separately for the minimize and restore control. **DEGRADED** identifies the failed step even when recovery passes.
- Run `./scripts/check-apps workspace-firefox` and `./scripts/check-apps workspace-chrome` with KWrite and `gio`. The [link comparison](research/2026-12-20-workspaces.md) sets an HTTP association inside the disposable home and uses only the isolated loopback interface. Compare the [title-only and link traces](research/2026-12-20-workspace-attention.md). Expect the editor to keep focus, the selected page to accept typing through both recovery paths and a vanished target to cancel selection.
- Run `./scripts/check-apps switch-firefox` and `./scripts/check-apps switch-chrome` with KWrite. The [switching cases](research/2026-12-20-alt-tab.md) check the highlighted row, fullscreen cancellation, a save prompt, a minimized editor and the final file. [W21](research/2026-12-20-browser-alt.md) compares standalone Alt with forward and reverse cancellation, including Shift+Escape. A Firefox menu matching the standalone control still requires a separate recovery result. Check by hand with the [local counter page](../scripts/tests/alt.html) in both browsers.
- Run `./scripts/check-apps save-as` with KWrite and `xkeyboard-config`. [Save As](research/2026-12-20-save-as.md) checks the pending filename, returning to an overwrite warning and the actual contents of two drafts and a copy. Run `./scripts/check-apps save-as-unplug` to [remove and reconnect a second virtual output](research/2026-12-20-display-reconnect.md) with both dialogs open. Expect unchanged positions on reconnect and keyboard focus back in the chooser after declining overwrite. The latter case needs `wlr-randr` with `--json` and custom modes. Both use temporary files.
- Run `./scripts/check-apps save-as-devices` separately from check-m3 with the same prerequisites as save-as-unplug. This [keyboard and display removal check](research/2026-12-21-m3-compatibility.md) uses virtual devices. Expect the surviving keyboard to save an edit and the replacement keyboard to dismiss the warning on the first Escape. A physical dock still needs its own test.
- Run `./scripts/check-apps auth-firefox` and `./scripts/check-apps auth-chrome` with KWrite and the standard keyboard layouts. Each [browser prompt check](research/2026-12-20-browser-prompts.md) uses a fresh profile and an HTTP challenge on private loopback. Keep both fields empty. Expect two tasks, an edit saved in KWrite while the prompt is pending and the first page key after one Escape. The test rejects any request carrying credentials.
- Run `./scripts/check-apps dialog-firefox` and `./scripts/check-apps dialog-chrome` with KWrite and the GTK portal backend (`xdg-desktop-portal` and `xdg-desktop-portal-gtk` on Arch). These [dialog checks](research/2026-12-20-dialog-stacking.md) require the file chooser to report its browser parent. Each switches away from the chooser and the editor's save prompt, selects their owners and checks typing in the page and the saved file. The chooser runs twice, once with [a standard-layout Escape key](../crates/evergreen-test-support/examples/app-escape.rs) and once with Alt+F4. The Escape test uses libxkbcommon and the system XKB data (`libxkbcommon` and `xkeyboard-config` on Arch).
- Run `./scripts/check-apps fullscreen-firefox` and `./scripts/check-apps fullscreen-chrome`. Each [browser check](research/2026-12-20-fullscreen.md) verifies page pixels over the bar and typing after exit. It uses F11 from floating, snapped and maximized states and also exits with Super+Down from a snapped window.
- Run `./scripts/check-apps buttons-kwrite`, `buttons-chrome`, `buttons-system-chrome`, `buttons-firefox` and `buttons-breeze-firefox` (with `breeze-gtk` and `dconf`) separately to click the [window controls](research/2026-12-22-title-buttons.md) at 100%. Each case checks frame ownership, visible contrast at rest, maximize, minimize, taskbar activation, restore and close. Browsers also open a narrow utility and check that focus returns after closing it. The browsers use disposable profiles, `glib-compile-schemas`, `gsettings-desktop-schemas` and the packaged Evergreen default inside the sandbox. If a browser changes its control spacing, inspect the actual buttons before adjusting the test.
- Run `./scripts/check-apps maximize-kwrite`, `./scripts/check-apps maximize-firefox` and `./scripts/check-apps maximize-chrome` separately with the named applications. Each [placement check](research/2026-12-20-maximize.md) compares the frame before and after repeated maximize and restore at 100%, 125% and 200%. It also checks the state requests when both rectangles are the same.
- Run `./scripts/check-apps resize-title` with KWrite and grim for [rapid resizing](research/2026-12-20-m2-review.md). At 100%, 125% and 200% the title must match the resting image throughout four round trips. Expect multiple visible widths and a return to the original size. This checks KWrite with Evergreen decorations. Browser-drawn title bars are separate.
- `walkthrough-firefox` and `walkthrough-chrome` each need KWrite, PyGObject and the named browser. Run both [B17 walkthroughs](research/2026-12-20-taskbar-walkthrough.md) separately. Each exercises menu search, a stalled tray item, two identically named documents, a local browser page, task reordering, Show Desktop and two panel replacements. Expect the browser to acknowledge typing and each edit to reach exactly one file at 125% and 200%.
- `reuse` requires KDE System Monitor (`plasma-systemmonitor`), KWrite, `dbus-send`, `dbus-monitor` and `stdbuf`. Run `./scripts/check-apps reuse` to exercise both launch paths at 125% and 200%. Expect [eight replies from the original process](research/2026-12-19-application-reuse.md), eight edits saved in the other window and two panel replacements. The monitor checks message headers on the disposable bus. Keep it inside that session.
- `quick-dolphin`, `quick-firefox`, `quick-chrome` and `quick-kwrite` each require the named application. The [quick launch cases](research/2026-12-19-quick-launch.md) start three windows at 125% using a click, the number shortcut and a click after panel replacement. Check that each new window becomes active without selecting its task. Verify surviving handles and normal close.
- Run `./scripts/check-apps chrome` separately for [Google Chrome stable](research/2026-12-19-minimize.md). Set the same render variable to use the GPU. This optional case expects `google-chrome-stable` in `/usr/bin` and mounts `/opt/google/chrome` read-only. It runs the same checks with two temporary profiles, no network and the browser sandbox enabled.

### Measure task switching and idle activity · S08

Use Linux with Python 3, readable `/proc` for your own processes, River, D-Bus and `wtype`. From the checkout, run the [measurement tool](../scripts/measure-session) as an ordinary user. It builds the matching binaries with the locked workspace. For a quick functional check, run `./scripts/measure-session smoke`. This uses the development profile, a short idle sample and four switches. CI checks correctness only.

For the [full workload](research/2026-12-19-measurements.md), choose the intended GPU node. Run each command separately with other builds and test sessions stopped. Keep the power mode and background workload stable.

```sh
export EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128
./scripts/measure-session switch
./scripts/measure-session duplicates
./scripts/measure-session eager
./scripts/measure-session idle
```

The GPU check requires nonzero DRM engine time on that device for River and the panel. Omit the export for a separate software run. The full commands use release builds and write JSON lines to standard output. Redirect each to a separate file outside the checkout to retain samples. Check the exit code and the completion records before using any results.

- `switch` runs three new sessions with eight warm-up presses and 40 timed switches each. It waits for output changes and checks both task buttons. `duplicates` repeats that workload with identical window titles. `eager` uses distinct titles and requests captures immediately to check how observation affects timing. All three report microseconds to keyboard focus and to a capture showing the new selection. Physical presentation time remains unmeasured.
- `idle` starts a desktop without applications and settles for two minutes. It samples the launcher, manager, panel, River and private bus at the start and every 30 seconds for five minutes. CPU and scheduler counters are cumulative since the first observation. Proportional memory is instantaneous. Missing or unreliable scheduler counters appear as `null`.

### Check display changes and task clicks · S07-R1

Use the same tools as the session script. The [review regressions](research/2026-12-19-recovery-review.md) change only the disposable display.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture display_changes
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-panel --test river -- --ignored --nocapture state::activation_survives
```

Expect two launcher cases and one activation case. The first two check uninterrupted typing during repeated scale changes and after restarting the panel at a new scale and resolution. The third holds a task request across a title update and checks that the next key goes to the intended window. Build the launcher and manager from the same revision because the private geometry and recovery messages changed.

### Check optional systemd startup · S07

The direct launcher works without a systemd user manager. The optional [unit](../systemd/user/evergreen-private.service) uses `--systemd-scopes`. Each panel launch runs through `systemd-run --user --scope` under `app.slice`, bound to the lifetime of the private service. Application output goes to the service’s journal streams and may include sensitive data. Use only synthetic profiles. To inspect it in the test account, use `journalctl --user -u evergreen-private.service`. The isolated check below uses append files in place of the journal and checks both streams, distinct cgroups, private environment, panel replacement and shutdown. The session suite above checks the notification messages with temporary sockets. To exercise the [actual unit](../systemd/user/evergreen-private.service) under a separate user manager, run the [isolated check](../scripts/check-systemd) from the checkout.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-systemd
```

Omit the render variable for software. Use the Arch setup above with systemd, Python 3, Bubblewrap, `dbus-daemon`, River, `wev` and `wtype`. Run as a regular user with a home under `/home`, unprivileged user namespaces and a writable delegated cgroup v2 subtree. If delegation is unavailable, use a [disposable Arch VM](research/2026-12-18-systemd.md). Keep the login manager and its bus out of the test.

The script builds the workspace unless given `--bin-dir DIRECTORY` for an explicit build. It mounts only the four Evergreen executables from that directory. For standalone test tools outside `/usr`, set `EVERGREEN_TEST_TOOLS` to a dedicated prefix with a `bin` subdirectory. It appears at `/tools` in the test. Expect a successful smoke run, one session across repeated starts, two deliberate failures and recovery with a live client followed by complete shutdown. The script installs nothing into your account.

#### Try the unit manually in a disposable VM account

Use a clean account with River and the other tools in `/usr/bin`. Run these commands **only in that account**. The unit starts a headless private desktop with no foreground application. Stopping it discards the temporary home and can lose unsaved work.

```sh
cargo +stable build --workspace --locked
bin="${CARGO_TARGET_DIR:-target}/debug"
install -d "$HOME/.local/lib/evergreen"
install -m755 "$bin/evergreen-session" "$bin/evergreen-wm" "$bin/evergreen-panel" "$bin/evergreen-settings" "$HOME/.local/lib/evergreen/"
install -Dm644 systemd/user/evergreen-private.service "$HOME/.config/systemd/user/evergreen-private.service"
systemctl --user daemon-reload
systemctl --user start evergreen-private.service
systemctl --user show evergreen-private.service -p MainPID -p ActiveState -p StatusText
systemctl --user stop evergreen-private.service
```

Expect `ActiveState=active` and `StatusText=ready 1280x720 work=1280x676 panel=44 restart=0` before stopping. Starting the unit again while active reuses the same launcher. The unit has no automatic login start. For a recovery check with a foreground client, use the isolated script above. The installed unit keeps the direct launcher's default of shutting down on manager loss.

### Check manager replacement · S06

Use the launcher prerequisites above, including GTK for the save prompt case. Without GTK, append `--skip gtk_` to the first command. Omit the render variable for software rendering.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture manager_recovery_
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-panel --test river -- --ignored --nocapture state::manager_replacement
```

Expect seven launcher cases with GTK or three without, plus one direct replacement case. The display tests need grim and wlr-randr. The tests stop only their own child processes. Check [results and limits](research/2026-12-18-manager-recovery.md) before relying on the opt-in path.

### Check task buttons and panel recovery · S05, B02–B04 and B14–B15

Use the same tools as the session script. Build the launcher, manager and panel together when updating. Older builds use incompatible panel and recovery protocols. To check [panel state](research/2026-12-18-panel-state.md) and [minimized windows](research/2026-12-19-minimize.md), run

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture panel_state_
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-panel --test river -- --ignored --nocapture state::rejects_stale_actions
```

The [keyboard task menu test](../crates/evergreen-session/tests/private.rs) exercises Shift+F10 on the active task and Home then Menu on the other task. Routine GPU runs cover 100%, 125%, 150%, 175% and 200%. Software runs keep all 14 scales. To opt into the wider GPU check after a graphics update, use a private session on the intended render node.

```sh
EVERGREEN_TEST_ALL_SCALES=1 EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture panel_state_keyboard_tasks_scale_and_menu
```

Expect one panel process throughout. The [known Meteor Lake failure](research/2026-12-22-settings-review.md) remains visible in the extended check. A routine pass says nothing about the additional levels.

Expect eight launcher cases and one direct panel case. Four cover keyboard selection, task commands across display scales, scrolling and cancellation, target loss, expired shortcuts and panel replacement. The launcher cases check where typing goes after pressing each button, minimizing every window and replacing the panel and manager. They also check that a disappearing menu target cannot transfer its action to an identically titled replacement. The [task order case](research/2026-12-19-task-order.md) drags without pausing after pressing, moves a minimized task by keyboard, replaces the panel and manager, then closes the destination during a drag. The direct case submits obsolete actions and stalls a reader while ordinary window controls stay live. For diagnostics, set `EVERGREEN_TEST_TRACE_STATE=1` before starting the private launcher. It reports counts, focus position, revisions and acceptance without labels.

For the [B14](research/2026-12-19-task-recovery.md) and [B15](research/2026-12-19-task-order.md) checks, install the GTK and application dependencies above. Run the following commands with the same render node or omit the export for software.

```sh
export EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128
cargo +stable test --locked -p evergreen-session --test private -- --ignored gtk_duplicate_menu panel_state_task_order panel_state_keyboard_tasks_overflow
./scripts/check-apps documents
./scripts/check-apps tray
./scripts/check-apps profiles
./scripts/check-apps chrome
```

The GTK case holds Close during a rename and then during a replacement at 1280 and 640 logical pixels. Only the renamed original should get a close request. The replacement should receive typing as a new window. Releasing the button must send no action to it. Each browser case loads the same local page in two profiles. Opening the second task menu changes its title. Escape should return typing to the second browser. Check the drag and keyboard move in both browsers and KWrite at 125% and 200%. A drag should leave keyboard focus alone. The task menu should return it to the same application. Check that both buttons still work independently.

### Check window frames · S04

After installing the session prerequisites, run the [frame checks](../crates/evergreen-panel/tests/support/frames.rs) with the following command. Omit the render node for software rendering.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-panel --test river -- --ignored --nocapture frames::
```

Expect 14 passing tests, including [free dragging](research/2026-12-20-free-drag.md). The frame ownership test runs two private sessions. At 1× and 1.25×, two windows with identical titles request different frames. The test samples pixels with `grim` on the private display only. It checks that the title and close mark are vertically centered at rest and during a [held resize](research/2026-12-19-title-resize.md). It compares their pixels across large changes, one-pixel steps and recovery from a width too small for text. It also checks both windows' input, changes frame preference on a live window, changes scale and checks a title update. See [results and limitations](research/2026-12-18-frames.md).

## Compare client permissions · F01

The [F01 script](../scripts/check-f01) builds the manager and runs the [permission test](../crates/evergreen-panel/tests/permissions.rs). It needs River, D-Bus, coreutils, Grim, wev and wtype. Use a render node for the intended GPU. Omit the environment variable to use Pixman. Run the extra sandbox case on an Arch-style system with Bubblewrap, unprivileged user namespaces and system libraries under `/usr/lib`.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-f01
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-f01 --sandbox
```

The [shared harness](../crates/evergreen-panel/tests/support/mod.rs) creates a disposable headless River and ignores inherited displays. Expect `ordinary_and_context_clients ... ok`. The test lists interface versions, compares frames in memory, checks key delivery and closes the restricted listener. With `--sandbox` it also isolates the three restricted clients from the ordinary socket. A missing test tool, unrelated process failure or timeout fails the test.

Optional local shortcuts on the prepared laptop include `../evergreen-dev/test-f01` and `../evergreen-dev/test-f01 --sandbox`. Compare with `../evergreen-dev/test-f01 --arch`. See the [F01 report](research/2026-12-18-permissions.md) for the separate ScreenCast experiment, prerequisites and limitations. The script does not exercise portals or browsers. The earlier portal experiment used a separate local fixture that is unavailable from a clean checkout. It is outside the required test suite.

## Run the private panel and recovery tests · F04 and F02

Prefer a native build and the real GPU. Use the render node for the intended GPU, with GLES2 and a working Vulkan driver. The example assumes the first render node on the prepared laptop. Install upstream River with its window management protocol, D-Bus, `grim`, `wlr-randr`, `wev`, `wtype` and `stdbuf` from coreutils. For the composition test, install `fcitx5` and `fcitx5-hangul`. These are test tools. The panel runs without an input method. Install a Korean font such as `noto-fonts-cjk` to inspect the glyphs visually.

The [tests](../crates/evergreen-panel/tests/river.rs) use synthetic input exclusively in their own sessions. Run from the repository root.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-f04
```

Run `./scripts/check-f04` without the variable to compare Pixman and tiny-skia. On the prepared laptop the local wrappers are `../evergreen-dev/test-f04` and `../evergreen-dev/test-f04 --arch` respectively. They supply the tools and caches for this checkout. The [script](../scripts/check-f04) itself has no dependency on those wrappers.

The script checks formatting and Clippy, builds the workspace and runs 218 unit tests. It then runs 37 live tests covering [launcher and first-frame focus](research/2026-12-20-review-focus.md), [cursor restoration](research/2026-12-20-cursors.md), [free movement](research/2026-12-20-free-drag.md), fullscreen, dialogs, launch focus, drag previews, snapping, maximize and restore, manager replacement, panel state, both frame types, [cascading windows](research/2026-12-22-window-cascade.md), floating windows, a shrinking display, Alt+F4, panel space, composition, outside clicks, focus return, loss of the previous window, panel restart and display removal. Each test starts its own headless River, private runtime directory, temporary home and D-Bus session. It discovers the socket inside that directory and clears inherited display variables before launching clients. The composition test writes a [temporary Fcitx profile](../crates/evergreen-panel/tests/fixtures/fcitx5-profile) and selects Hangul on the private bus.

The tests use virtual outputs even when the renderer is hardware accelerated. Child processes are stopped on normal return or test failure. No display manager configuration is needed. River 0.5.2 logs an [inactive text input diagnostic](research/2026-12-18-composition.md) on menu dismissal with Fcitx. Check that all 37 tests pass, including reopening the menu and accepting a task press across a title change.

To check [the first menu frame](research/2026-12-20-menu-scale.md) alone, run

```sh
cargo +stable test --locked -p evergreen-panel --test river -- --ignored scale::menu_first_buffer_tracks_the_bar
```

The [test](../crates/evergreen-panel/tests/support/scale.rs) records only the private panel’s Wayland traffic in a temporary directory. It checks the first attached menu buffer and a typed key at 100%, 125%, 200%, a second open at 200% and a return to 100%. Use the [laptop checks](QUALITY.md#physical-session-on-a-dedicated-test-machine) to compare visible text separately.

## Repeat the Arch reference checks

Use an Arch host such as the dedicated laptop or an Arch VM with the packages above. From a fresh checkout as an ordinary user, run the following without a render node for the software path. The repository scripts are sufficient. A network connection or a populated Cargo cache is needed for the first build.

```sh
(
    set -e
    unset EVERGREEN_TEST_RENDER_NODE
    ./scripts/check-session
    ./scripts/check-f04
    ./scripts/check-f01
    for pass in 1 2 3; do
        cargo +stable test --locked -p evergreen-panel --test river -- --ignored --nocapture
    done
)
```

On the prepared laptop, the optional local helper `../evergreen-dev/test-vm` boots an offline Arch VM from cached packages, builds a fresh copy of the workspace, runs the session, panel and permission checks, then repeats the panel tests three more times. The VM shuts down after the run. Look for `EVERGREEN_GUEST_RESULT=0` and a successful wrapper exit. See the [reference run](research/2026-12-18-composition.md) for its limits.

## What to look for

The panel should reserve 44 logical pixels at both scales. A click on Evergreen opens a transient menu. Typing filters its entries in memory. Escape clears a nonempty filter and keeps the search field ready for immediate typing. Escape with an empty filter dismisses the menu and returns focus. Both cases run again after reopening the menu. On the second pass the [plain text test](../crates/evergreen-panel/tests/river.rs) sends the next letter immediately after Escape. Expect both edits and both clears, with only the final key after dismissal reaching the client. During composition, the unfinished text should appear without filtering the entries. Backspace cancels the first consonant. Return commits the next syllable and updates the filter.

In the [floating window tests](research/2026-12-18-floating.md), moving the top window exposes the other one. After cancelling a resize, the window should regain its previous size and position. Closing it during a move should leave the survivor ready for pointer and keyboard input.

Type `exit` in the menu and press Enter for a normal panel exit. The tests also exercise abrupt panel loss. The work area must return to its original size.

With a query present, click a different application. The menu should disappear and the application should receive the click and the next key. Clicking unused space on the desktop or bar should also close the menu. See the [review checks](research/2026-12-18-review.md) for clock changes, test isolation and known diagnostics.

For the [recovery checks](research/2026-12-18-recovery.md), a window that opens under the menu should receive no typing intended for the previous window. Removing the bar’s output should close the menu and place one bar on the survivor. To run just the four recovery cases, use the following command.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-panel --test river -- recovery --ignored --nocapture
```

For a hardware claim, verify actual GPU activity independently of the requested backend. Use the [dedicated physical session plan](QUALITY.md) before claiming display scanout, input or power support. Avoid using the development binaries as a daily login session.

## Protocol sources

The [window management](../crates/evergreen-wm/protocols/river-window-management-v1.xml), [layer shell](../crates/evergreen-wm/protocols/river-layer-shell-v1.xml) and [XKB bindings](../crates/evergreen-wm/protocols/river-xkb-bindings-v1.xml) descriptions are unmodified files from the Arch `river 0.5.2-1` package under `usr/share/river-protocols/stable/`. Each carries its upstream MIT notice. [wayland-scanner bindings](../crates/evergreen-wm/src/protocol.rs) are generated during compilation. The [input management](../crates/evergreen-settings/protocols/river-input-management-v1.xml) and [libinput configuration](../crates/evergreen-settings/protocols/river-libinput-config-v1.xml) descriptions match the same directory in the installed `river 0.5.2-1.1` package, including their MIT notices. [Touchpad bindings](../crates/evergreen-settings/src/touchpad.rs) also use the scanner. Review protocol version changes and rerun the integration checks when updating the files.
