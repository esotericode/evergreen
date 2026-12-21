# Quality and measurement

[Roadmap](../ROADMAP.md) · [Interaction guide](INTERACTIONS.md) · [Security](SECURITY.md)

Evergreen's main performance question is how long a person waits between an action and seeing its effect. An idle process count cannot answer it. The [first private measurements](research/2026-12-19-measurements.md) cover keyboard focus, a capture of the active task and the idle desktop. Physical input and display latency remain unmeasured. This plan sets the criteria for future acceptance.

## Periodic polish check-ins

After a group of related features is working, take a short pass through the whole workflow on a physical display when available. Compare it with [Grove](design/README.md) and watch for awkward spacing, unclear focus and visual jumps during use. Record what stood out and which refinements can wait. Fix defects that interfere with use as they arise. The [first check-in](research/2026-12-19-first-polish.md) covers the launcher, crowded bar and tray together. The [search checks](research/2026-12-19-search-under-load.md) cover filtering and time to captured results. The [mirrored layout preview](research/2026-12-19-mirrored-layout.md) covers both directions with injected input. See the [M2 review](research/2026-12-20-m2-review.md) for the combined checks, rapid resizing and keyboard delivery.

Repeat the [M3 check-in](research/2026-12-20-shell-polish.md) at 100%, 125% and 200%. Click both parts of Back and type again. Compare the same document in a snapped frame, the taskbar and Alt+Tab. Include two matching filenames, a minimized task, a second page and a save prompt. Check the pending choice against the window receiving the next key.

## Acceptance cases

For Q4–Q6, combine the [M3 application checks](../scripts/check-m3) with the session and panel suites and the [physical display walkthrough](research/2026-12-20-m3-checks.md). Report a workflow that needed recovery separately from one that worked on the first attempt. Record the effect on the user even when the final saved file is correct.

Keep these IDs stable so tests, regressions and progress entries can refer to them. Each case describes a group of behaviors. Mark partial coverage honestly. A passing unit test establishes only the policy it exercises.

| ID | Exercise | Pass condition |
|---|---|---|
| Q1 · Identity | Launch two overlapping documents with the same app ID. [Withhold a third window’s first frame](research/2026-12-20-review-focus.md), type and switch in both directions, then let it draw. Type and move the pointer over the overlap without clicking. Give them identical titles, rename one, close one while its task menu is open, reopen it. Also [relaunch a single-window application](research/2026-12-19-application-reuse.md) while typing in another window. | The [new window](research/2026-12-20-new-window-focus.md) receives both keyboard and pointer input. Separate tasks persist in order. Stale actions affect nothing. A new window cannot inherit an old close request. Confirm delivery on reuse, with no extra task or unintended focus change. |
| Q2 · Taskbar switching | Dismiss the launcher by clicking a window and immediately reopen it with one click. Click active and inactive tasks. [Drag a button and move it by keyboard](research/2026-12-19-task-order.md). Close the destination during a drag. Minimize, restore, use the keyboard to select a task, then toggle [Show Desktop](research/2026-12-19-show-desktop.md) from the keyboard and the right edge. Open a window between toggles. | Task moves preserve focus, stacking, geometry and minimized state. Losing the target cancels the move. Panel restart restores the correct list, with no duplicates. |
| Q3 · Shell | Open the menu while a [tray service stalls](research/2026-12-19-tray.md). Check re-registration and removal after panel restart. Test [hidden items](research/2026-12-19-tray-expander.md) at 640 logical pixels and full width. Change status and remove a selected owner. Add [many tasks and long labels](research/2026-12-19-task-overflow.md). Check the hidden count, the window receiving typing and a page change during a held click. Use only the keyboard and repeat with right-to-left text. | Immediate feedback, keyboard control of overflow and hidden items, stable targets, Escape returns focus. No lost tasks or unusable tray. |
| Q4 · Placement | [Snap adjacent windows](research/2026-12-20-snapping.md) on an odd-width display. [Drag past each edge](research/2026-12-20-free-drag.md), touch it with the pointer, withdraw, release and cancel. Grab a partly hidden window again. [Check the cursor](research/2026-12-20-cursors.md) after leaving an edge, Close, links and text, and after releasing or cancelling a resize. [Maximize, drag out, cancel, restore](research/2026-12-20-maximize.md) and try a nonresizable client. | The grab follows the pointer. A usable grip remains after release. Snapped frames meet above the bar. Normal geometry survives. |
| Q5 · Application behavior | Repeat the [two-window link case](research/2026-12-20-workspaces.md) with both browsers. Compare [a routine title change and an incoming link](research/2026-12-20-workspace-attention.md) before switching workspaces. Commit and cancel [Alt+Tab](research/2026-12-20-alt-tab.md) in windowed and fullscreen browsers. Compare [standalone Alt, ordinary cancellation and Shift+Escape](research/2026-12-20-browser-alt.md). Check browser focus, menu visibility and the first key received by the page separately. Move a window with a dialog, switch workspaces and restore a minimized task. Switch away from [a save prompt and both browsers’ file choosers](research/2026-12-20-dialog-stacking.md). Select the owner and check the next key after cancellation. Repeat with an empty [browser sign-in prompt](research/2026-12-20-browser-prompts.md). Verify the editor can save an edit while the prompt is pending. Detach and [reattach the last tab](research/2026-12-20-browser-tabs.md). Check the first key at detachment and on return. Compare [direct typing, keyboard selection and the Chrome minimize control](research/2026-12-20-tab-focus.md). Verify the other tab retains its earlier text. Check popup ownership. Try [Save As and decline an overwrite](research/2026-12-20-save-as.md). Test [viewer shortcuts](research/2026-12-20-viewer-shortcuts.md). Verify layout changes, host escape and typing after a fullscreen disconnect. Repeat in a [booted VM](research/2026-12-20-m3-review.md). Check [guest menu visibility and terminal text](research/2026-12-20-guest-desktop.md) separately from console key delivery. Compare unfiltered and filtered left Super. Verify deliberate menu access in both. | Correct focus after selection, original focus on cancellation, reachable dialogs, no lost tasks or input. Record activation, attention and recovery. |
| Q6 · Displays | Enter [fullscreen](research/2026-12-20-fullscreen.md) from floating, snapped and maximized states. Change scale, exit and type. Repeat [two-display moves, panel restart and unplug](research/2026-12-20-display-changes.md). Repeat [manager recovery](research/2026-12-20-display-recovery.md) with a save prompt on the secondary, then remove it during replacement. Check typing after dismissal. Repeat [virtual output loss with two dialogs open](research/2026-12-20-save-as.md). [Reconnect before dismissal](research/2026-12-20-display-reconnect.md) and check the saved file. Test mixed refresh rates, physical hotplug and dock removal. Test GTK, Qt and [XWayland windows](research/2026-12-20-xwayland.md). Check [dialog offsets](research/2026-12-20-xwayland-displays.md) on transfer and removal when both frames fit. | All work stays reachable. The bar moves or reserves correctly and returns after fullscreen. No stranded popups, invisible controls or duplicate decorations. |
| Q7 · Accessibility (deferred) | After all other committed work, test screen-reader output and commands separately. Exercise high contrast, reduced motion and larger text. | Announcements, actions and commands work. Information survives color, size and motion changes. |
| Q8 · Everyday services | Change wallpaper, audio and network state. Act on a notification. Exercise authentication prompts, clipboard, default applications, desktop icons, file picker and removable media. Disconnect a provider. | Operations reflect real provider state, denial or unavailability. Check notification delivery and focus separately. No freezes, duplicate actions or data loss. |
| Q9 · Trust | Cancel and grant a share, revoke it, close the source and restart a service. Lock, attach a display, suspend and resume. Test failure of the locker in isolation. | Observations satisfy the [declared trust model](SECURITY.md). No private content appears on lock or resume. A terminated share stops producing frames. |
| Q10 · Recovery | Restart the panel and manager separately, disconnect a bus service, edit quick launch preferences in TOML while the panel runs, try an invalid edit, interrupt a settings write and simulate a compositor failure in a disposable session. | Record which clients survive. Keep the last valid settings. No restart loop, data loss or misleading success state. A safe return path exists. |

Run the [combined taskbar walkthrough](research/2026-12-20-taskbar-walkthrough.md) with each browser for Q1–Q3. Confirm that a one-page list marks minimized tasks and shows the Enter action. Compare [first and settled menu frames](research/2026-12-20-menu-scale.md) after changing scale.

### Q3 · Grove layout and search

Compare the native bar and launcher with the [Grove reference](design/README.md). In M2, inject long and right-to-left labels and exercise mirrored layout without requiring translation catalogs. Capture the open menu at normal and narrow widths and at fractional scale. Compare the [first menu frame](research/2026-12-20-menu-scale.md) with the settled text after reopening and changing scale. Check column edges, icon centers, text baselines, search and power control alignment, task button heights, visible focus and unclipped hit targets. Keep the menu anchored as the query changes. Repeat with installed translations when adding a locale.

Keep the [Hangul input test](research/2026-12-18-composition.md) for composition, cancellation and focus return. Expand coverage to other layouts or input methods for a specific use case or regression.

Test the [menu examples](INTERACTIONS.md) using a synthetic home directory. Add a uniquely named file, open it, and put it in the recent list. Its name must still produce no result. A matching Places label should find the shortcut without reading the directory. Test a missing application and an unmatched URL. Check that Enter on a miss has no effect.

Instrument the input path for file, indexer, process and network calls. Filtering must issue none of them, even on a miss. Repeat offline while icons load and an optional provider stalls. Measure keystroke to displayed result separately from launching an application.

### Q7 · Accessibility (last priority)

**Deferred.** Begin only after M0–M5 and all other committed desktop work. Q7 does not block the initial release. Keep results unverified until tested.

1. **Widget output and actions.** With Orca, launch from the panel, type in menu search, switch tasks, inspect the tray and change a setting. Check names, roles, states, full titles, selection and focus return against the AT-SPI tree. Recheck [Iced’s integration](research/2026-12-17-integration.md) on the versions then in use.
2. **Screen-reader commands.** In a disposable session press the Orca modifier plus H to enter [Learn Mode](https://help.gnome.org/orca/howto_learn_modes.html). Press a sample key, then Escape. Check the key is announced without reaching the focused field and ordinary typing resumes afterward. Repeat in the panel and a separate Wayland application. Record shortcut conflicts and failures separately from widget output. Use synthetic input and retain no keystroke logs.
3. **Display preferences.** Test high contrast, larger text and reduced motion independently. Verify that controls, focus and task states remain distinguishable over all five [wallpapers](design/README.md).

### Q8 · Wallpaper and preferences

On a fresh profile, check that Daybreak appears. Switch between bright and dark backgrounds. Check that the shell stays neutral, labels stay legible and keyboard focus stays visible. Make a graphical change with comments and unrelated keys in the TOML file. Check that the edit preserves them and that the chosen background survives a restart.

## Where to run checks

**Maintainer preference · 2026-12-18. Prefer real hardware.** Run each check on the actual devices it exercises whenever practical, in a dedicated test session. If a full physical session is unavailable, use the closest safe setup, starting with native builds and the host GPU. Keep containers and VMs for repeatable comparisons. Record the hardware used, anything simulated and the physical checks still needed.

**Dedicated test laptop · 2026-12-19.** Use this machine for routine development and physical tests. The maintainer authorizes SSH, administrator access and installation of packages, applications and diagnostic tools as needed there. Verify the host before making changes. Use the [dedicated console procedure](research/2026-12-19-session-review.md) to exercise the actual seat, switch between test and recovery consoles, and return to the prior login. Keep Evergreen itself unprivileged. The primary laptop may also be used for development, installation of build tools and dependencies, and isolated checks. Use the dedicated laptop for console takeovers and disruptive hardware tests. Keep automation away from personal desktops. Record which inputs were synthetic even when using a real screen.

- **Policy tests on each change.** Feed deterministic events into focus, eligibility, ordering, geometry, overflow and migration logic. Include rapid close and reopen, delayed acknowledgments, absent optional capabilities and malformed data.
- **Native GPU first on equipped hosts.** Build on the host and run River with a private display using the hardware renderer. Verify the device and GPU activity for the compositor and the client independently. Exercise mixed scales and output changes. Keep the software-rendered checks for comparison. See the [Intel laptop run](research/2026-12-18-native-gpu.md).
- **Isolated integration.** Use a fresh temporary home, private runtime directory and session bus. Launch a nested or headless compositor and synthetic clients. Check the socket belongs to this run. Tear down only processes started by the test. Keep smoke tests independent of the developer's active desktop.
- **Real applications.** Record toolkit and application versions. Run [A1 and A2](COMPATIBILITY.md) in Google Chrome and Firefox independently. Also test an editor, terminal, GTK and Qt applications, XWayland legacy software and a sandboxed app. A simulated client and its real application workflow need separate results.
- **Physical devices.** Before a support claim, cover a modest integrated-GPU machine and a laptop with an external display. Add other GPUs, input devices and display classes as the support matrix grows. Record unavailable hardware as untested.

### Physical session on a dedicated test machine

Repeat the [H01 check](research/2026-12-19-session-review.md) against the [first built-in display results](research/2026-12-19-physical-console.md). Start a separate test login on a local virtual terminal with a fresh test account and synthetic files. Leave the ordinary login configuration intact. Confirm the exit shortcut and an independent recovery path before testing. Run the same build directly on the seat with DRM/KMS and libinput. Record the actual backend, outputs, scale, refresh rates and driver versions. Stop if the session cannot acquire its own seat safely.

Use 100%, 125% and 200% for a full scale check on the laptop. For a two-scale walkthrough, use 125% and 200%. At 200% the built-in 1920 × 1080 display gives 960 × 540 logical pixels. To exercise the compact bar at 640 × 360, use a virtual 1280 × 720 output at 200%.

For hotplug, use a test login that [receives device events](DEVELOPMENT.md). First verify the built-in panel, keyboard and touchpad. Repeat Q4–Q6 with a real external monitor. Unplug it with a save prompt open. Reconnect before dismissal and verify the prompt stays active, the bar and document stay put and the first edit is saved. Repeat with a dock and an input device when available. Test Q9 lock and suspend only in a dedicated session with no personal work at risk. Record each unrun case separately. Keep a disposable Arch installation for reference runs.

## Responsiveness experiments

**Initial engineering targets for review after M1.** These numbers are hypotheses for a reference machine. Calibrate them against real baselines and document any change. They are neither measured results nor release guarantees.

| Workload | Measurement and starting target |
|---|---|
| Warm menu, task press and snap preview | Measure from input receipt to first relevant presentation. Aim for p95 within two refresh intervals at a fixed refresh rate, about 33 ms at 60 Hz. Label a client-submit timestamp as a proxy if presentation is unavailable. |
| Switch to a visible, responsive window | Record time to focused state and time to a presented active indication separately. Investigate warm p95 over 50 ms. Separate client repaint from shell feedback. |
| Cold login and launch | Measure launch to interactive shell, first menu and first application frame independently. Track cold and warm samples separately. Never hide initialization behind an unresponsive surface. |
| Idle and background | Settle for two minutes, then sample five minutes. Record CPU time, wakeups, proportional memory and power when measurable. Trace any persistent redraws or polling on a static desktop. |
| Contention and churn | Repeat while opening many windows, changing titles, disconnecting services and saturating a test client. Record missed frames, stalls, queue growth and retained memory after cleanup. |

### Fair comparisons

During development, measure affected Evergreen workflows against a known good build and investigate regressions. Reserve the full GNOME and KDE Plasma comparison for [M5 release checks](../ROADMAP.md).

1. Fix hardware, kernel, drivers, distribution, power mode, resolution, refresh, scaling, installed applications and background workload. Record unavoidable differences, enabled effects and extensions. Compare equivalent tasks on stock GNOME and Plasma sessions.
2. Use a monotonic clock and a consistent start and end event. Record which process or session each figure includes. Use an external method for end-to-end physical input-to-display claims.
3. Separate warm-up from measured runs. For frequent actions aim for at least 100 samples across multiple sessions. Report sample count, median, p95 and worst case. For slow startup tests publish individual runs and spread. Include failures and timeouts.
4. Alternate baseline and candidate order. Repeat suspicious regressions under matched conditions. Treat a missed target as a prompt to investigate. Fix the cause or explain the tradeoff before changing a threshold.
5. Save sanitized raw data or a reproducible command, workload description and summary. A claim about one tested action applies only to that workload and environment.

## Evidence format

For each material result record the work ID, date, source revision or tested patch, configuration, reproduction steps, expected and actual behavior, pass/fail/blocked/untested, sample count where relevant, limitations and next action. Link from the [progress log](tracking/LOG.md). For a failure preserve a small reproduction and add regression coverage when fixing it. Keep private session data out of all evidence.
