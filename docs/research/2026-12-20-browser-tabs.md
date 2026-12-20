# W08 · Browser tabs and popups

**2026-12-20 · M3 · [A1 and A2](../COMPATIBILITY.md) · [Q5](../QUALITY.md) · [Known limits](../LIMITS.md)**

## What works

In Firefox 162.0.1 and Google Chrome stable 159.0.8154.112, drag a tab out of its strip and release it over the editor. A separate window appears with its own task. Place it with Super+Right. Drag the tab back into the original strip to remove the extra task. Both tabs retained their page state. The original browser kept its position after KWrite in the task list.

| Native Wayland client | Last tab dragged back into the original window | Typing after the drop |
|---|---|---|
| Firefox | The detached window closed on drop. | The original browser received the next test key. |
| Google Chrome | The detached window closed while the button was still down. | The original window looked active, but the keyboard lost focus. Click its task button to minimize it and click again to restore. The next key reached the returned tab. |

**The window appears on release.** River 0.5.2 advertised no `xdg_toplevel_drag_manager_v1` in the [interface inventory](river-0.5.2.md) or the console trace. Both browsers began a Wayland data drag. Neither registered a separate managed window by the last sample before release. A drag image is distinct from a live window following the pointer. The maintainer deferred a live window following the pointer until protocol and browser support changes.

## Why Chrome needs a separate result

During reattachment Evergreen received the detached window's `closed` event and sent `focus_window` for the surviving window. The bar showed that window as active. At drop the keyboard left the old surface. No new keyboard enter followed for either application. In a separate probe a letter was lost, clicking the page repeated the focus request without restoring typing, and switching to KWrite and back restored it. A persistent virtual keyboard with a standard US layout showed the same loss as wtype.

The [management protocol](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) exposes focus requests. It gives the manager no matching keyboard delivery acknowledgement or browser tab drop event. The test can compare River's trace with the browser's private client log. The desktop cannot use those logs for policy. Keep [ordinary focus rules](../decisions/0006-new-window-focus.md) and upstream River unchanged. Forcing an extra focus change on every window close could interrupt unrelated applications. The observations establish the event order, leaving the internal cause open.

## Repeat the comparison

Use [Build and test](../DEVELOPMENT.md) with KWrite and each installed browser. Repeat with `EVERGREEN_TEST_RENDER_NODE` set to the intended render device.

```sh
./scripts/check-apps tabs-firefox
./scripts/check-apps tabs-chrome
```

The [fixture](../../scripts/tests/applications.py) uses fresh offline profiles and three local pages. The page color marks focus after two animation frames. Only a key received by a page changes its title marker. Check that marker on the intended River window. Use new trace events after a close because River can reuse protocol object IDs.

1. Snap KWrite right and the browser left. Open Beta from Alpha with T. Return to the first tab. Its label changes in the same window without a new task.
2. Drag Alpha out over KWrite. Check the new task, focus and typing. Send it to workspace 2 with Super+Shift+Page Down. Type in Beta, switch with Super+Page Down and type in Alpha after changing scale. Restore scale and snap Alpha right.
3. Send Alpha back with Super+Shift+Page Up, check the empty bar and switch back. Drag Alpha onto the original strip. Check the drop, closed window, retained page marker and active task. Reject a missing key. The Chrome recovery case is allowed only if the window closed during the drag, Evergreen requested focus on the survivor, the keyboard left and no window gained it within two seconds. It prints **DEGRADED** and requires successful minimize, restore and typing. A final PASS in that case covers recovery. Immediate keyboard focus remains open.
4. Right-click the page. Check the context menu's parent surface, unchanged task list, dismissal with Escape and typing. Press P to open Gamma as a small separate window. It must get a task and accept input. Alt+F4 must close just Gamma and return typing to Alpha. Close Alpha with Ctrl+W and check that Beta still has its earlier marker and takes the next key.

Early probes using only the active button and a keyboard enter could miss the first letter in a detached Firefox window. The test now checks the focused page's pixels as well, with one key per assertion. This covers input once the page is ready. Test immediate typing by hand separately.

## Physical display

The [console wrapper](../../scripts/test-console) ran the release build on a 1920 × 1080 built-in display with River 0.5.2, Mesa 26.3.1 and KWrite 26.12.0. Use a separate unprivileged text login, isolated networking and synthetic data. Input was scripted with a virtual pointer and keyboard. Adapt the fixture's coordinates to the logical output dimensions, use the actual output name and check the task fills relative to the bottom edge. Keep test logs private.

- Start at 100%, change to 125% on workspace 2, return to 100% and reattach. Repeat from 125% with a change to 200% and back. Both browsers matched the table. At 200%, half the screen was 480 logical pixels wide. A 500-pixel minimum can return a hidden browser to [floating placement](2026-12-20-snapping.md). Its tab strip remained reachable.
- Each final console run logged one River frame deadline warning. The sessions exited with the confirmation shortcut and returned to the original console. No external display, mixed-output drag, touchpad feel or other browser configuration was tested.
