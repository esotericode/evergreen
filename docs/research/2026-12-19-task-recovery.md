# B14 · Task identity and panel recovery

**2026-12-19 · [M2](../../ROADMAP.md) review · [Q1–Q3](../QUALITY.md) and [A1–A2](../COMPATIBILITY.md)**

The panel has to distinguish two windows even when their labels match, a menu holds keyboard focus or the panel restarts. These checks extend B13 with the D06 priorities at `35ad96e`. The runtime binaries are unchanged.

## Duplicate windows

The [GTK case](../../crates/evergreen-session/tests/private.rs) uses two [documents](../../crates/evergreen-session/tests/fixtures/tasks.py) named Draft.txt at 1280 × 720 and 640 × 360 logical pixels. Visit both tasks before closing one. The [focus history](../../crates/evergreen-wm/src/policy.rs) can restore only a previously visited window. In an initial trial the surviving task had never received focus, so the seat had no previous task to restore.

1. Hold the pointer down on Close in the first task's menu. Rename that window from the client. Both duplicate numbers disappear. Release the button. Only the renamed document gets a close request.
2. Open a new duplicate. Hold Close on the first task again. Destroy the target in the client, wait for one unnumbered survivor, then open a fourth document with the same title. Release the pointer. The panel sends no further action and a single key reaches document three.

The [offline tray case](../../scripts/tests/applications.py) uses separate KWrite documents, one responding tray item and one stalled item. Replace the panel at 125% while a document is minimized. Restore it, close its neighbour and reopen a matching document. Replace the panel again at 640 logical pixels. The same owner registers with each watcher. One click activates the healthy item once, changes its icon and leaves both tasks usable. The first test used fixed badge coordinates that missed after the tray shrank the buttons. It now locates the rendered numbers before clicking.

## Built-in display

The dedicated Latitude 5520 ran CachyOS 7.3.9, Intel Iris Xe with i915 and Mesa 26.3.1, River 0.5.2 and a Rust 1.100.1 debug build. Follow the [console procedure](2026-12-19-physical-console.md). Use a separate test login and the session's disposable home, bus and Wayland socket. The display was physical. Pointer and keyboard input were injected.

| Scale | Exercise and result |
|---|---|
| 100% | Two matching GTK tasks shared the bar with the [tray fixture](../../crates/evergreen-session/tests/fixtures/tray.py). Rename the first with its menu open, then click Close. Only document one received Close. Typing reached two. |
| 125% | Open document three, activate and minimize it, then stop the test panel. Its replacement showed the hidden task. Restoring it sent typing to three. |
| 300% | At 640 × 360 logical pixels, remove document two with its menu open. Open four and replace the panel again. Both buttons returned. One tray click produced one activation and the fourth document received typing after selection. |

The session logged one River frame deadline before the first task action and no busy DRM commits. The exit shortcut worked, the wrapper returned zero, the temporary session directory disappeared and the original login resumed. The two held releases were tested on private virtual outputs.

## Browser checks

On the same laptop the [offline runner](../../scripts/check-apps) used virtual outputs with real Intel rendering, disposable profiles, Firefox 162.0.1 and Google Chrome stable 159.0.8154.112. Run the [development commands](../DEVELOPMENT.md) for both browsers and the tray. Also repeat `launch-firefox`, `launch-chrome`, `quick-firefox` and `quick-chrome` individually.

- **Independent profiles.** Both windows start on the same local page. A key in the second changes its title. Opening its task menu makes the page lose focus and change title again. Escape returns keyboard focus to that same browser. A second key restores the original title and both duplicate numbers. Loading the file directly avoids two problems in the initial probe. Chrome lost characters from an injected address and a new Firefox tab did not reliably change the window title.
- **Installed launchers.** At 125%, launch from the menu three times, then repeat in a fresh session with quick launch. In both browsers each invocation created a new window. Only the first launch took focus automatically. The first two windows kept their identities through panel replacement. Closing all three left an empty bar. The observed creation of new windows leaves single-window reuse unverified.
- **Recovery.** The two-profile checks verify focus through each client's Wayland events. Minimize one task at 125%, replace the panel, restore it, close the other by menu and reopen at 640 logical pixels. Both browsers passed. The [startup frame warnings](2026-12-19-firefox-startup.md) remain under observation.

## M2 review

| Case | Evidence and remaining work |
|---|---|
| Q1 · Identity | The new tests cover renaming, removal and reuse during a held press. Task order stayed stable. Deliberate reordering by drag and keyboard remains open in the [interaction guide](../INTERACTIONS.md). |
| Q2 · Switching | Task clicks, Super+T, cancellation, minimize and restore passed. The [Show Desktop cases](2026-12-19-show-desktop.md) also passed again with both renderers. |
| Q3 · Shell | The tray recovered alongside real documents. Keep [search](2026-12-19-search-under-load.md), [crowded taskbar](2026-12-19-task-overflow.md) and [mirrored layout](2026-12-19-mirrored-layout.md) checks. Manual input, perceived responsiveness and the future Places and power controls remain unverified. [D06](../../ROADMAP.md) makes additional translations and wider keyboard testing demand-driven. |
| A1 and A2 | The tested launch, identity and recovery paths passed separately. Check deliberate task reordering with both browsers next. External links across workspaces and portal checks remain in their later milestones. |

Keep M2 open. Run the remaining checks against the complete bar before advancing.
