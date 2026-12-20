# W07 · Two workspaces on one display

**2026-12-20 · M3 · [Interactions](../INTERACTIONS.md) · [Application checks](../COMPATIBILITY.md) · [Activation policy](../decisions/0001-compositor.md)**

## What the user can do

Switch with Super+Page Down or Super+Page Up. Both directions wrap between two fixed workspaces. The Desktop column in Evergreen shows the current number. Open **Workspaces** and select a destination with a click or the arrows and Enter. Escape returns to the menu. Super+Shift+Page Up or Page Down sends the focused window to the other workspace. The task menu gives the destination number explicitly and can move a minimized window.

The [manager](../../crates/evergreen-wm/src/workspaces.rs) moves the owner, siblings and nested dialogs together. You stay on the source workspace. Moved windows retain their relative focus history at the recent end of the destination history. Other windows keep their previous order. A document arriving under Show Desktop on the destination remains usable. A task sent from a Show Desktop group arrives minimized. Switching alone leaves both groups intact.

The [panel](../../crates/evergreen-panel/src/tasks.rs) shows only local tasks. Workspace membership is separate from minimization. An empty workspace clears application focus. Only a confirmed session exit collects hidden documents onto the active workspace to make embedded and separate save prompts reachable. Vetoing exit leaves them there.

Build the session, manager and panel together. The [state channel](../../crates/evergreen-state/src/lib.rs) uses version 11. The [recovery checkpoint](../../crates/evergreen-state/src/layout.rs) uses version 8. The two histories refer to distinct live windows. Positive Show Desktop ranks need only be unique within a workspace. A different live set on recovery discards both histories and deferred ranks.

## Reproduce in private sessions

Follow [Build and test](../DEVELOPMENT.md). Run once with software rendering and repeat with `EVERGREEN_TEST_RENDER_NODE` pointing to the intended render node.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture workspace_
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-f01
./scripts/measure-session smoke
./scripts/check-apps workspace-firefox
./scripts/check-apps workspace-chrome
```

On the W06 baseline, pressing Super+Page Down left two tasks and focus on the first window. The new [six live cases](../../crates/evergreen-session/tests/private.rs) cover an empty workspace and a minimized task, independent Show Desktop groups, panel and manager replacement, both focus histories, sending a minimized task through the menu, switching out of an empty workspace, moving a GTK prompt with its owner and cancelling exit with a document on the other workspace.

The first task menu placement displaced the keyboard shortcut sequence for reordering. The five-task overflow case caught it on both renderers. Putting the new command ahead of Move left and Move right restored the existing two Up presses from the bottom. The overflow test, pointer checks and reorder checks passed again.

## F01 · External link comparison

The [application test](../../scripts/tests/applications.py) creates a disposable HTTP association for one browser in an offline namespace. A loopback server gives two pages and an incoming link distinct titles. Open the first browser window, KWrite and a second window in the same browser profile. Send the second window to workspace 2. From the test client, call `gio open` once while KWrite has focus on workspace 1.

| Application | Link recipient | What remained visible | Explicit selection |
|---|---|---|---|
| Firefox 162.0.1 | Second window on workspace 2 | KWrite and the first browser on workspace 1. No attention indication. | Task click and Super+T each restored the minimized recipient and typing reached the new page. |
| Google Chrome 159.0.8154.112 | Second window on workspace 2 | Same outcome. KWrite kept typing. | Both paths reached the new page. |

The trace contained an activation token request. Neither run issued a new manager focus request during delivery. The editor saved the expected letter. The test matches synthetic titles to live River objects to check delivery. Evergreen never uses a title to authorize focus. After selecting the browser again with Super+T, the test terminates the browser before confirmation. Enter sends no stale action. Switching back reaches the editor.

This is a **silent background open**. The taskbar and keyboard provide recovery once the user checks the other workspace. They give no indication of where to look. Do not resend the link or guess which window received it. A reliable attention signal remains an M3 question. Different profile settings, alternate associations, portals and notification activation are separate cases.

## Built-in display

The release build ran on the test laptop’s 1920 × 1080 display with River 0.5.2, Mesa 26.3.1, Rust 1.100.1 and KWrite 26.12.0. A dedicated unprivileged text login ran the [console wrapper](../../scripts/test-console) with isolated networking, a private bus, synthetic documents and fresh profiles. Input came from a virtual keyboard and pointer. The display and GPU were physical.

1. Open two KWrite files named Draft.txt in separate directories. Send the second to workspace 2. At 100%, 125% and 200%, switch back and forth, toggle Show Desktop on workspace 2 and save distinct letters on each workspace. Only the intended file changed each time. At 125% the menu showed the current workspace and the keyboard selected the other one.
2. Edit the first document and press Alt+F4. Send its focused save prompt to workspace 2. The source bar cleared. Switching showed all three tasks with focus on the prompt. Escape returned to the owner. Saving included both edits. River recorded no frame deadline warnings in this run.
3. Repeat the link test for each browser at 125%, adapting the private fixture’s pointer and pixel coordinates to the display. Both matched the table above. Each logged one River frame deadline warning. Chrome’s secondary invocations also printed zygote pipe diagnostics. The page, focus, closure and exit checks passed. Each successful run exited by the confirmation shortcut and returned to the original console.

The first two direct Firefox launches from the test driver failed before a window appeared. GTK aborted in its SVG loader. The driver ran beside the launcher and inherited the [text login’s ambient capability](2026-12-19-physical-console.md). Clearing that set for the driver, as the session already does for its own children, allowed the comparison to run. Keep the icon loader sandbox enabled.

## Limits

One physical output and one seat. No physical keyboard or touchpad assessment, mixed displays, XWayland, timing guarantee or dynamic workspace creation. The [windowed Firefox Alt-menu issue](2026-12-20-alt-tab.md) remains open. These checks do not close M3.
