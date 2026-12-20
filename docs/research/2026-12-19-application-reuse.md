# B16 · Launching an application that reuses a window

**2026-12-19 · [M2](../../ROADMAP.md) · [Q1–Q3](../QUALITY.md) · [Activation policy](../decisions/0001-compositor.md)**

KDE System Monitor accepted a second launch while KWrite was active. It kept its original window and stayed in the background. If minimized, it stayed minimized. KWrite still received typing. Clicking System Monitor's task or choosing it with Super+T brought it forward. This is the expected behavior under the current focus rules. A successful launch can appear to have done nothing until the user selects the task.

## How the test distinguishes reuse from a failed launch

Run `./scripts/check-apps reuse` as described in [development](../DEVELOPMENT.md). Use the installed System Monitor desktop entry and KWrite. The [case](../../scripts/tests/applications.py) sets the second quick launch slot to that same desktop entry inside the disposable session. It leaves normal preferences alone.

1. Open System Monitor from the menu. Open a temporary document in KWrite and select its task. Record both River window identifiers and the unique owner of the System Monitor service on the private session bus.
2. Launch System Monitor again from the menu and via Super+2. For each request, match the caller and serial of the KDE `CommandLine` call with the original owner's reply. The monitor reads message headers only. A control run that skipped the first repeat launch timed out waiting for reply one, even though there were still two tasks.
3. After each reply, type a letter and save it in KWrite. Require exactly one more letter in the file, no unsolicited focus on the first task and no new River window. When the first task was minimized, check that River received no request to show it.
4. Click the original task after the menu launch. Use Super+T, Home and Enter after quick launch. Both must activate the original. Check for an explicit show request when restoring it. Return to KWrite by minimizing System Monitor before panel replacement and by selecting KWrite afterwards.
5. Replace just the panel with System Monitor minimized. Repeat both launch paths. Repeat the whole sequence at the narrow width. Expect eight replies and eight saved letters. Close each application with Alt+F4 and check the empty taskbar and session cleanup.

The test observes the installed KDE application on its private bus. Evergreen itself has no new dependency, D-Bus monitor or application-specific focus rule.

## Test results

The runtime binaries match [main after PR #8](https://github.com/esotericode/evergreen/pull/8) at `481a7d1`. The full set of 22 offline application cases passed on Intel. The dedicated Latitude 5520 ran CachyOS with Linux 7.3.9, i915, Intel Iris Xe, Mesa 26.3.1, River 0.5.2, Plasma System Monitor 6.8.4 and KWrite 26.12.0. The build used Rust 1.100.1.

| Setup | Result |
|---|---|
| Built-in display, DRM/KMS, 1920 × 1080 at 59.999 Hz | Two fresh sessions passed with injected input. The first kept both windows visible. The second included minimization and restore. Each had eight replies, eight saved edits, two panel replacements and a clean exit. Neither logged a River frame warning or a busy commit. |
| Intel GPU, offline virtual output | The final case passed four times at 125% and 200% in each run, including three consecutive repeats. No frame warnings in these runs. |
| Software rendering, offline virtual output | The final case passed at both scales. River logged two frame warnings during the session. |
| Browser comparison | `launch-firefox` and `launch-chrome` passed on Intel and software. The quick launch cases also passed on Intel. Firefox 162.0.1 and Google Chrome stable 159.0.8154.112 each created three separate windows when launched three times at 125%. The active window kept focus until explicit task selection. |

For the physical check follow the [dedicated console procedure](2026-12-19-physical-console.md) with a separate login and temporary config directory. Set `EVERGREEN_QUICK_LAUNCH=:org.kde.plasma-systemmonitor.desktop:` and `EVERGREEN_TEST_TRACE_STATE=1` for the wrapper. Start System Monitor at 100%, open the disposable document and switch to 125% (1536 × 864 logical pixels). For routine repeats, use [200% (960 × 540)](../QUALITY.md#physical-session-on-a-dedicated-test-machine). The original narrow run used 300% (640 × 360). Use the private session bus and display for all test clients. Verify the two task fills, saved contents and activation replies as above. The offline test additionally checks River object identities and show requests from the server trace.

## M2 review

- **Q1 and Q2.** [Duplicate identity](2026-12-19-task-recovery.md), [task order](2026-12-19-task-order.md), [Show Desktop](2026-12-19-show-desktop.md) and reuse now have repeatable checks. The two [browser cases](../COMPATIBILITY.md) cover creation, task selection and panel recovery. Browser reuse of an existing window for an external link remains a separate M3 check.
- **Q3.** [Search under load](2026-12-19-search-under-load.md), [crowded tasks](2026-12-19-task-overflow.md), [tray recovery](2026-12-19-tray-expander.md) and [mirroring](2026-12-19-mirrored-layout.md) have automated evidence. Repeat the combined workflow with the current bar. Manual touchpad feel, rapid typing after dismissal and perceived responsiveness remain open. Keep future Places, power and lock controls with their planned work.

M2 remains open for the final taskbar walkthrough. No release or multi-workspace claim follows from these runs.
