# W22-R · Launcher clicks and windows waiting for a first frame

**2026-12-20 · [M3](../../ROADMAP.md) · [Q1, Q2 and Q5](../QUALITY.md) · Base `8f538b7`**

## Two reproduced desktop faults

**Reopening the launcher.** With the menu open, temporarily stop the test panel, click a window, type in it and click Evergreen once before resuming the panel. On the base build the window received the letter, but the launcher never reopened. The button processed its toggle before the asynchronous dismissal of the old popup.

The [search field](../../crates/evergreen-panel/src/launcher/search.rs) now records window focus loss in the widget input batch. The [panel](../../crates/evergreen-panel/src/main.rs) closes that stale popup and opens a fresh one on the next press. Each popup has its own flag and window ID. A delayed dismissal cannot close the replacement. The [live check](../../crates/evergreen-panel/tests/river.rs) also verifies that the new search accepts typing and a deliberate second toggle closes it.

**Waiting for a first frame.** Launch two windows, then let a third accept its initial configure without drawing. Previously the invisible client became active and Alt+Tab stopped responding even after clicking a visible window. River’s [dimensions event](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) precedes the first render in which the compositor can display the window.

The [manager](../../crates/evergreen-wm/src/main.rs) now requests a manage sequence once the first frame has a position. It applies [the launch policy](../decisions/0006-new-window-focus.md) before publishing that task or saving a recovery layout. A menu, drag or manager replacement can suppress automatic focus. The [switcher](../../crates/evergreen-wm/src/switcher.rs) counts only eligible tasks and uses the same set for its order. Minimized windows remain selectable. A stalled window can still cause River frame deadline warnings.

## How to check

Run [the private suites](../DEVELOPMENT.md) with software rendering and the intended GPU. For focused runs use these filters.

```sh
cargo +stable test --locked -p evergreen-panel --test river -- --ignored outside_click_dismisses stalled_first_frame drag_preview_clears_on_escape
cargo +stable test --locked -p evergreen-session --test private -- --ignored panel_state_keyboard_tasks_overflow panel_state_keyboard_tasks_scale gtk_fullscreen_yields
cargo +stable test --locked -p evergreen-session --test private -- --ignored snap_survives_minimize workspace_menus_can_send gtk_task_overflow_with_tray
```

- The [frame test](../../crates/evergreen-panel/tests/support/frames.rs) checks keyboard entry and an actual Z press, switches forward and backward, releases the delayed first buffer and checks the next switch. The capture check retries a frame with the previous scale inside the existing deadline. It still requires the expected dimensions and colors.
- The [session checks](../../crates/evergreen-session/tests/private.rs) wait for the intended client to receive a fresh keyboard enter after task selection or target loss. The scale loop also waits for that event. The GTK case checks the displayed fullscreen frame and fresh focus transitions around the launcher. The recovery case checks the replacement panel’s button hover before clicking. The workspace case waits for the current workspace highlight before moving up, since the search result and target share a row. No input is retried.
- On a [dedicated test console](2026-12-19-physical-console.md), open KWrite and a browser with a disposable local page whose title changes on Z and on blur. Check launch focus and Alt+Tab in both directions. Queue the outside click and the launcher toggle while the test panel is stopped. Confirm a single press reopens the menu, the next closes it and the page receives Z again. Limit process control to the disposable panel and retain a separate recovery path.

## Results

Both laptops passed the [normal checks](../DEVELOPMENT.md) on private outputs with software and Intel rendering respectively. The Firefox and Chrome checks for switching, fullscreen and moving tabs completed with the known Firefox and Chrome workarounds.

The release build passed three queued reopen and close cycles per browser at 100%, 125% and 200% on the 1920 × 1080 built-in display. That is 18 cycles with Firefox 162.0.1 and Chrome stable 159.0.8154.112 on River 0.5.2 and Intel graphics. Input was scripted. The stalled client and CPU load checks used private outputs.

With all eight CPU threads busy on the test laptop, each of the four reported cases passed ten times on private software outputs. The full live suites also exercised other cases under load. The table keeps every run in order.

| Session test changes | Parallelism | Panel | Session | Failures |
|---|---|---|---|---|
| Reported cases fixed | Default | 32/32 | 80/82 | GTK fullscreen and task menu scaling |
| Wait for GTK content and keyboard return after scaling | Default | 32/32 | 79/82 | GTK overflow, snap restore and workspace return |
| Same build | Three tests | 32/32 | 82/82 | None |
| Verify task hover and workspace selection | Default | 32/32 | 80/82 | GTK focus after Escape and missing hover after manager restart |
| Keep a keyboard connected and enter the replacement bar from the desktop | Default | 32/32 | 81/82 | GTK overflow |
| Use one keyboard for task selection and confirmation | Default | 32/32 | 82/82 | None |

Use `--test-threads=3` after `--ignored` to compare parallelism. The default checks are unchanged. The last stress run preceded a test cleanup to disconnect both virtual keyboards before shutting down River. With the hover and workspace waits, the three cases from the second run also passed together six times under load on the Intel GPU.

GTK overflow twice selected task 1 after the check saw task 2 highlighted. The test now uses one virtual keyboard for Super+T, Page Up and Enter. It completes the Page Up release before reading the highlight and still requires a Z in document 2. The reason the earlier selection changed remains open. If it recurs, capture the selected row, key events and accepted task handle together.

The GTK fullscreen test keeps a keyboard attached between wtype commands, as in the document tests. The snap test leaves the old button before restarting the manager and waits for a hover on returning. Hotplugging the sole keyboard and leaving a stationary pointer over a restarting bar are separate conditions worth checking on hardware.

The [fullscreen policy](2026-12-20-fullscreen.md), [browser recovery steps](2026-12-20-tab-focus.md) and [M4 session boundary](../../ROADMAP.md) are unchanged. A key sent during the interval before keyboard focus returns can still be lost.
