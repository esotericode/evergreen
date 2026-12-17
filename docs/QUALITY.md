# Quality and measurement

[Roadmap](../ROADMAP.md) · [Interaction guide](INTERACTIONS.md) · [Security](SECURITY.md)

Evergreen's main performance question is how long a person waits between an action and seeing its effect. An idle process count cannot answer it. This is a test plan. No Evergreen benchmark or acceptance pass exists yet.

## Acceptance cases

Keep these IDs stable so tests, regressions and progress entries can refer to them. Each case describes a group of behaviors. Mark partial coverage honestly. A passing unit test establishes only the policy it exercises.

| ID | Exercise | Pass condition |
|---|---|---|
| Q1 · Identity | Launch two documents with the same app ID. Give them identical titles, rename one, close one while its task menu is open, reopen it. | Separate tasks persist in order. Stale actions affect nothing. A new window cannot inherit an old close request. |
| Q2 · Switching | Click active and inactive tasks. Minimize, restore, use Alt+Tab, cancel, then toggle Show Desktop twice. | Focus, active indication, geometry and prior minimized state agree. Panel restart restores the correct list, with no duplicates. |
| Q3 · Shell | Open the menu while a tray service stalls. Add many tasks, long labels and hidden items. Use only the keyboard and repeat with right-to-left text. | Immediate feedback, accessible overflow and hidden items, stable targets, Escape returns focus. No lost tasks or unusable tray. |
| Q4 · Placement | Snap adjacent windows on an odd-width display. Maximize, drag out, cancel, restore and try a nonresizable client. | No accidental overlap or gap from rounding. Work area and size limits respected. Normal geometry survives. |
| Q5 · Application behavior | Open an external link into each [priority browser](COMPATIBILITY.md) on another workspace. Test notifications, Save As, unsaved changes, authentication, browser tab detachment and a VM shortcut. | No inaccessible or misdirected dialog, unexpected focus theft or loss of input. Record activation, attention and application fallbacks against the accepted decision. |
| Q6 · Displays | Use mixed scales and refresh rates, rotation, fullscreen, hotplug and dock removal. Test GTK, Qt and XWayland windows. | All work stays reachable. The bar moves or reserves correctly. No stranded popups, invisible controls or duplicate decorations. |
| Q7 · Accessibility | Launch, switch, inspect a tray item and change a setting with keyboard and a screen reader. Use high contrast, reduced motion, larger fonts, alternate layouts and composed text. | Names, roles, states and focus changes are announced. Text input works. Information survives color and motion changes. |
| Q8 · Everyday services | Change audio and network state. Receive a notification. Use clipboard, default applications, desktop files, a file chooser and removable media. Disconnect a provider. | Operations reflect real provider state, denial or unavailability. No freezes, duplicate actions or data loss. |
| Q9 · Trust | Cancel and grant a share, revoke it, close the source and restart a service. Lock, attach a display, suspend and resume. Test failure of the locker in isolation. | Observations satisfy the [declared trust model](SECURITY.md). No private content appears on lock or resume. A terminated share stops producing frames. |
| Q10 · Recovery | Restart the panel and manager separately, disconnect a bus service, edit TOML live, interrupt a settings write and simulate a compositor failure in a disposable session. | Record which clients survive. No restart loop, invalid settings overwrite or misleading success state. A safe return path exists. |

### Q3 · Grove layout and search

Compare the native bar and launcher with the [Grove reference](design/README.md). Capture the open menu at normal and narrow widths, then repeat at fractional scale with longer translated labels. Check column edges, icon centers, text baselines, search and power control alignment, task button heights, visible focus and unclipped hit targets. Keep the menu anchored as the query changes.

Test the [menu examples](INTERACTIONS.md) using a synthetic home directory. Add a uniquely named file, open it, and put it in the recent list. Its name must still produce no result. A matching Places label should find the shortcut without reading the directory. Test a missing application and an unmatched URL. Check that Enter on a miss has no effect.

Instrument the input path for file, indexer, process and network calls. Filtering must issue none of them, even on a miss. Repeat offline while icons load and an optional provider stalls. Measure keystroke to displayed result separately from launching an application.

### Q7 · Appearance

On a fresh profile, check that Daybreak appears. Compare foreground contrast, focus and task states on all five [reference wallpapers](design/README.md). Switching backgrounds must leave the default shell neutral. Check high contrast, reduced motion and large text independently. Restart the session and verify that a chosen background survives.

## Where to run checks

- **Policy tests on each change.** Feed deterministic events into focus, eligibility, ordering, geometry, overflow and migration logic. Include rapid close and reopen, delayed acknowledgments, absent optional capabilities and malformed data.
- **Isolated integration.** Use a fresh temporary home, private runtime directory and session bus. Launch a nested or headless compositor and synthetic clients. Check the socket belongs to this run. Tear down only processes started by the test. Keep smoke tests independent of the developer's active desktop.
- **Real applications.** Record toolkit and application versions. Run [A1 and A2](COMPATIBILITY.md) in Google Chrome and Firefox independently. Also test an editor, terminal, GTK and Qt applications, XWayland legacy software and a sandboxed app. A simulated client and its real application workflow need separate results.
- **Physical devices.** Before a support claim, cover a modest integrated-GPU machine and a laptop with an external display. Add other GPUs, input devices and display classes as the support matrix grows. Record unavailable hardware as untested.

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

1. Fix hardware, kernel, drivers, distribution, power mode, resolution, refresh, scaling, installed applications and background workload. Record unavoidable differences, enabled effects and extensions. Compare equivalent tasks on stock GNOME and Plasma sessions.
2. Use a monotonic clock and a consistent start and end event. Record which process or session each figure includes. Use an external method for end-to-end physical input-to-display claims.
3. Separate warm-up from measured runs. For frequent actions aim for at least 100 samples across multiple sessions. Report sample count, median, p95 and worst case. For slow startup tests publish individual runs and spread. Include failures and timeouts.
4. Alternate baseline and candidate order. Repeat suspicious regressions under matched conditions. Treat a missed target as a prompt to investigate. Fix the cause or explain the tradeoff before changing a threshold.
5. Save sanitized raw data or a reproducible command, workload description and summary. A claim about one tested action applies only to that workload and environment.

## Evidence format

For each material result record the work ID, date, source revision or tested patch, configuration, reproduction steps, expected and actual behavior, pass/fail/blocked/untested, sample count where relevant, limitations and next action. Link from the [progress log](tracking/LOG.md). For a failure preserve a small reproduction and add regression coverage when fixing it. Keep private session data out of all evidence.
