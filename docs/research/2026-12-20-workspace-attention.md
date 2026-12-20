# W11 · A link can open on the other workspace without an alert

**2026-12-20 · M3 · [Two workspaces](2026-12-20-workspaces.md) · [Activation policy](../decisions/0001-compositor.md)**

Firefox and Google Chrome both opened the link in an existing window on workspace 2. KWrite kept keyboard focus on workspace 1. Nothing on the taskbar told the user where the link went. Switch with Super+Page Down and choose the browser by its task button or Super+T. Opening the same link again can create a duplicate tab.

## Compare two changes to the same hidden window

Follow [Build and test](../DEVELOPMENT.md). Run each case with software rendering and again with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU.

```sh
./scripts/check-apps workspace-firefox
./scripts/check-apps workspace-chrome
```

The [fixture](../../scripts/tests/applications.py) uses a fresh profile, a temporary HTTP association and a loopback server inside an offline namespace. Open a browser window, KWrite and a second browser window in the same profile. Send the second window to workspace 2. Wait for the editor to regain focus.

1. Release a pending page request that changes only the hidden page’s title. The page stays in the same tab.
2. Dispatch a link once with `gio open` from the test client while the editor has focus. Match the new page to a live window by its synthetic title. Record the actual recipient even if a browser changes its routing preference.
3. Compare the browser’s outgoing activation requests and the window and seat events River sends the manager. Each observation starts at a fresh trace offset and ends before typing in the editor. Print method names only. Compare the first 700 logical pixels of the 44-pixel bar with the initial capture, excluding the clock.

| Action in each browser | Browser requests on `xdg_activation_v1` | Events on the receiving River window | River seat events | Launcher and task pixels |
|---|---|---|---|---|
| Page changes its own title | None | `title` | None | Unchanged |
| External link arrives | `get_activation_token`, `activate` | `title` | None | Unchanged |

The second window stayed on workspace 2. The manager issued no focus change. KWrite saved the expected edit. After a workspace switch, a task click and Super+T each restored the minimized browser and typing reached the incoming page. Closing the browser during selection left no stale action for Enter. A pass covers delivery, preserved focus and manual recovery. **Visible attention remains unresolved.**

## Why keep manual selection

The browser’s request goes to River. The [manager protocol](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) has no event for that request. Its `window_interaction` event describes user input. The laptop advertised both foreign toplevel interfaces. The wlr interface reports whether a window is already active. Neither window list reports a pending activation. This agrees with the earlier [River source check](2026-12-17-integration.md).

An alert based on a title change would also fire for the control. A title can change on every new message or media track, and two pages can have the same title. Keep diagnostics confined to synthetic tests. Preserve [explicit selection for existing windows](../decisions/0006-new-window-focus.md). On a River update, repeat both cases and check for a distinct event tied to the receiving window before adding an indicator. Keep the control quiet and preserve the editor’s focus.

## Test conditions and limits

River 0.5.2, Firefox 162.0.1, Google Chrome 159.0.8154.112, KWrite 26.12.0 and Mesa 26.3.1 on the test laptop. The release checks used the built-in 1920 × 1080 display at 100%, 125% and 200% in a dedicated [test console](../../scripts/test-console) with private networking, synthetic input and coordinates adjusted to the display. All six sessions returned to the original console. Each logged one River frame deadline warning except Chrome at 100%, which logged two. Chrome’s secondary invocations also logged zygote pipe errors. Both workflows completed at each scale.

The captures sample a specific taskbar region and can miss brief changes between frames. Other associations, profiles, notifications and portal dispatch can behave differently. Retest notification actions separately in M4.
