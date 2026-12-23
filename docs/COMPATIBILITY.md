# Firefox and Google Chrome compatibility

[Product](PRODUCT.md) · [Platform decisions](decisions/0003-shell-platform.md) · [Quality cases](QUALITY.md)

**Required workflows · partial coverage.** A user should be able to snap a browser beside an editor, open a link from another application and find the right window again without disturbing the rest of the desktop.

## Coverage

| ID | Target | Required behavior |
|---|---|---|
| A1 | Google Chrome stable | Launch the actual Google Chrome package, exercise two windows and distinct profiles, open external links, handle downloads and recover focus. Keep Chromium results separate. |
| A2 | Firefox stable | Repeat the same scenarios using Firefox. Verify it can be the default browser. Check context menus, auxiliary windows, full screen and drag-out tabs independently. |

A1 and A2 are both core release checks. Test the Wayland path first. Record any XWayland fallback explicitly. Keep GTK, Qt, legacy clients, sandboxed apps and the configured terminal in the broader [test matrix](QUALITY.md).

**H01 · [Built-in display](research/2026-12-19-physical-console.md).** Firefox and Google Chrome opened from the menu. Repeat Firefox from quick launch on a dedicated local login. A headless pass from SSH missed a login-specific GTK crash.

**B02–B04 · A1 and A2 partial.** [Google Chrome stable and Firefox](research/2026-12-19-minimize.md) each passed the native Wayland taskbar checks with two independent offline profiles. Matching titles kept separate [numbered buttons](research/2026-12-19-buttons.md) through switching, minimize, panel replacement and restore. [Close from the task menu](research/2026-12-19-task-menu.md) went to the intended browser window at 125% scale. Its neighbour survived the close and reopen. [Super+T](research/2026-12-19-keyboard-tasks.md) selected either window by keyboard at 125% after panel replacement and at 200% after reopening. Escape returned to the original window. Enter switched focus in both directions. Repeat with `./scripts/check-apps chrome` and `./scripts/check-apps profiles` using the [private test setup](DEVELOPMENT.md).

**B06 · [Application menu](research/2026-12-19-applications.md).** With no existing browser windows, Firefox and Google Chrome each opened from its installed entry at 125%, took focus, showed one active task and closed with Alt+F4. Run `./scripts/check-apps launch-firefox` and `./scripts/check-apps launch-chrome` separately.

**B07 · [Quick launch](research/2026-12-19-quick-launch.md).** Firefox and Google Chrome each opened a new window with zero, one and two existing windows using the same disposable profile. The initial run gave every window focus. After [B07-R](research/2026-12-19-session-review.md), each window got its own task at 125%. The first took focus automatically. The next two left keyboard focus with the current window until their task buttons were clicked. The original pair survived panel replacement. Alt+F4 removed all three tasks one by one. Repeat with `./scripts/check-apps quick-firefox` and `./scripts/check-apps quick-chrome`.

**B14 · [Launch and recovery](research/2026-12-19-task-recovery.md).** At 125% the installed menu entries also opened three windows in each browser. New windows left focus with the current task. Separate profiles changed their titles while a task menu was open and accepted typing in the correct window after Escape.

**B15 · [Reordering](research/2026-12-19-task-order.md).** Both browsers kept the same keyboard recipient during a drag. Moving back with the keyboard restored the same button order at 125% and 200%. After each pair of moves, clicking each duplicate reached its own profile. Default browser handling, links and downloads remain open.

**B16 · [Application reuse](research/2026-12-19-application-reuse.md).** The browser launch cases created new windows again. As a separate check, KDE System Monitor acknowledged eight launches through its original instance while KWrite retained typing. Both the task button and Super+T reached the reused window, including after panel replacement. Keep browser link reuse in the M3 matrix.

**B17 · [Combined taskbar walkthrough](research/2026-12-20-taskbar-walkthrough.md).** Firefox and Google Chrome each received typing through Super+T alongside two matching KWrite tasks and a stalled tray service. Both sessions kept working after two panel replacements at normal and compact widths. Repeat with `./scripts/check-apps walkthrough-firefox` and `./scripts/check-apps walkthrough-chrome`.

**B19 · [M2 review](research/2026-12-20-m2-review.md).** Both browsers passed the identity, launch, switching and recovery cases on the merged desktop. See the [M3 link comparison](research/2026-12-20-workspaces.md) for the subsequent two-workspace result.

**W01 · [Maximize and restore](research/2026-12-20-maximize.md).** Firefox and Google Chrome each passed the offline placement checks at 100%, 125% and 200%. On the dedicated display a Firefox restore timed out once at 125%. A repeat and ten more cycles passed. Keep the timeout open for investigation if it recurs.

**W02 · [Side by side](research/2026-12-20-snapping.md).** Both browsers snapped alongside KWrite on the dedicated display through 175% scale. At 200% the 480-pixel half was narrower than either browser's 500-pixel minimum. Both returned to floating sizes. Repeat with `./scripts/check-apps snap-firefox` and `./scripts/check-apps snap-chrome` on private outputs.

**W03 · [Drag previews](research/2026-12-20-snap-preview.md).** Super and a left drag placed both browsers on either side at 125% and 175%. At 200% the top preview remained available and neither side offered an undersized window. A slow Firefox restore exposed a lost horizontal position. The manager now retains the restore point when River repeats the old size.

**H01-F · [New window focus](research/2026-12-20-new-window-focus.md).** This replaces the B07-R and B14 launch behavior above. Each new Firefox and Google Chrome window opened in front from both the menu and quick launch at 125%. Reusing an existing window remains a separate activation case.

**W04 · [Fullscreen and return](research/2026-12-20-fullscreen.md).** Firefox and Google Chrome filled the display on F11 and returned to their previous placement. Both accepted typing after exit. Private outputs covered 100%, 125% and 200%. The built-in display covered floating, snapped and maximized windows at 125%.

**W05 · [Dialog focus](research/2026-12-20-dialog-stacking.md).** Selecting Firefox or Google Chrome brought back its open file chooser. Escape and Alt+F4 each dismissed just the chooser and the next key reached the page. Selecting KWrite returned to its save prompt. Escape cancelled the prompt and the saved document contained both edits. Covered private outputs and the built-in display at 125%.

**W06 · [Alt+Tab](research/2026-12-20-alt-tab.md).** Firefox and Google Chrome kept fullscreen on Escape, switched to a KWrite save prompt and restored the editor on commitment. With windowed Firefox 162.0.1, cancelling and releasing Alt opened Firefox's menu bar. The browser kept keyboard focus but the page missed the next key. A second Escape closed the bar. Chrome 159.0.8154.112 and fullscreen Firefox accepted the first key. [Physical keys](research/2026-12-20-browser-alt.md) reproduced these results. In scripted tests, cancelling with Shift+Escape while still holding Alt also kept the first letter in the page in windowed Firefox.

**W07 · [Cross-workspace links](research/2026-12-20-workspaces.md).** With two windows in one browser profile, Firefox and Chrome both opened a GIO-dispatched link in the window on workspace 2. KWrite kept typing on workspace 1. No attention indicator appeared there. Switching workspaces and selecting the minimized task by click or Super+T restored the correct page. Closing the browser during task selection cancelled the selection.

**W08, W22 and W24 · [Tabs and popups](research/2026-12-20-browser-tabs.md).** Both native browsers detached a tab on release and accepted it back after workspace and scale changes. Firefox took the first key after reattachment. Chrome lost it. On detachment, a Firefox page sometimes lacked focus with [both Intel and software rendering](research/2026-12-20-m3-exit.md). [Super+T then Enter](research/2026-12-20-tab-focus.md) restored typing in both cases. The context menu stayed with its owner and the separate popup window got a task.

**W25 · [Tabs across displays](research/2026-12-21-tab-displays.md).** Dragging a tab from the laptop to HDMI opened the new window on HDMI in both browsers. Both retained the two page markers when dragging back. Firefox accepted the first key on return. Chrome needed Super+T then Enter. Physical displays and scripted input covered 1440p at 100% and 4K at 200%.

**W26 · [Physical keyboard](research/2026-12-21-tab-keyboard.md).** After a verified return to the original tab strip, Firefox counted the first physical X and Chrome missed it. Reselecting Chrome with Super+T and Enter restored typing. Both Chrome’s reattachment issue and Firefox’s occasional detachment issue also reproduced with one virtual keyboard connected throughout the drag.

**W28 · [Title-bar controls](research/2026-12-22-title-buttons.md).** The [application checks](DEVELOPMENT.md) click Minimize, Maximize, Restore and Close in Firefox and Google Chrome. They cover both native Chrome and its system title-bar option. Each passed on Intel and software with a clean profile. Check the actual login too. The trial had [black controls on a black tab strip](research/2026-12-22-title-buttons.md) in Firefox until its generated GTK 3 palette was repaired.

**W27 · [Compatibility review](research/2026-12-21-m3-compatibility.md).** Both browsers completed placement, dialog and fullscreen checks without recovery on Intel and software rendering. Both needed keyboard recovery after moving a tab between displays. The background link and windowed Firefox cancellation limits remain.

**W09 and W24 · [Two displays](research/2026-12-20-display-changes.md).** Both browsers returned to the built-in panel maximized and accepted typing after removal of their virtual fullscreen display. A later reconnection preserved a right snap. [Both browsers also passed on physical screens](research/2026-12-20-m3-exit.md) when HDMI was disabled at 1440p and re-enabled at 4K. The cable stayed connected.

**W23 · [HDMI reconnect](research/2026-12-20-display-reconnect.md).** KWrite’s save prompt stayed active on the laptop after the 4K screen reconnected. Escape returned typing to the document. A separate Save As check preserved an overwrite warning and only changed the new copy. The 4K monitor returned at 100% after a manual 200% setting. A multi-device dock remains untested.

**W10 · [Manager replacement](research/2026-12-20-display-recovery.md).** Firefox and Chrome each kept their position opposite KWrite and accepted typing after manager loss. Alt+Tab returned to the editor with its unsaved text intact. A browser on the other workspace stayed there through replacement.

**W11 · [Link attention](research/2026-12-20-workspace-attention.md).** Both browsers requested activation for the incoming link. River sent Evergreen only a title change, just as it did for a routine page update. The launcher and task buttons looked identical in both captures. Manual selection worked at 100%, 125% and 200% on the built-in display.

**W18 · [Browser sign-in prompts](research/2026-12-20-browser-prompts.md).** Firefox and Chrome showed the HTTP challenge inside the existing browser window. Selecting KWrite let it save an edit. Selecting the browser again showed the pending prompt. One Escape returned typing to the page.

**L08 · [Clipboard and file selection](research/2026-12-21-browser-form.md).** Firefox and Chrome exchanged Unicode text with KWrite, pasted a PNG, cancelled and reopened a file chooser, then downloaded the exact draft. Both GTK and LXQt handled OpenFile. The private sessions also kept the draft through a panel restart under a synthetic lock.

**L22 · [Sandboxed links](research/2026-12-22-portal-links.md).** A Flatpak sender followed Firefox → Google Chrome → Firefox for HTTP and HTTPS with a GTK chooser provider. Cancelling a forced choice returned focus to Chrome without opening the link. With AppChooser disabled the portal lacked OpenURI and all three native clients still worked. Both recipients were native Wayland applications.

**L21 · [Choosing a browser](research/2026-12-21-web-links.md).** Switching in Settings changed both schemes for the three L20 openers. Automatic restored the inherited choices. A named browser shortcut still opened its own app. The [installed trial](research/2026-12-22-settings-login.md) later retained Firefox and opened an HTTPS link after sign-in.

**L20 · [Web links](research/2026-12-21-browser-defaults.md).** One running GIO client, xdg-open and kde-open each followed Firefox → Chrome → Firefox over HTTP and HTTPS. The test uses a private account configuration and verifies the receiving browser. It leaves the [cross-workspace attention limit](research/2026-12-20-workspace-attention.md) open.

**L34 · [App colors](research/2026-12-22-app-colors.md).** With system colors selected, Firefox and Chrome changed their tab strips and the color preference reported to an open page without restarting. The trial login also passed the hands-on toolbar and window button check. An app or site can choose its own theme.

## What “at home” means

- **One working window, one task.** A browser with many tabs gets one task per top-level window. Prefer a matching desktop entry and application icon when the browser supplies a reliable identity. Fall back to the browser icon if ambiguous. Website titles and favicons are untrusted display data. Never use them to authorize actions or infer a privileged identity.
- **Respect the chosen browser.** Open links through system associations. Preserve profile selection and private-window boundaries. Keep quick launch distinct from individual tasks. An application that reuses a window must not cause an extra phantom button.
- **Follow desktop conventions.** Support correct text scale, focus rings, cursor, color preference where supported, consistent placement and the normal keyboard shortcuts. Avoid a second title bar on client-decorated windows. Do not inject styles or require extensions to reproduce the desktop theme.
- **Keep work within reach.** A file chooser returns focus to its initiating window or a safe surviving target. Menus and tooltips stay on screen near their controls. Media full screen restores the original window and taskbar. Notification actions and incoming links must never raise a guessed target.

## Test sequence

| Stage | Scenario | Record |
|---|---|---|
| F01 | With a capable manager, open a link from a test client with two windows of the default browser on different workspaces. Compare to explicit window selection. If prerequisites are missing, record the case as blocked and carry it to M3. | Record manager and browser versions, link recipient, visibility, focus, attention and recovery. A source check alone cannot pass this case. |
| M2 | Launch from menu and quick launch with zero, one and two existing windows. Reorder, rename, minimize and restore. Close one with a task menu open. Restart the panel. | Record reuse or creation separately from focus. Select a task with [Super+T](INTERACTIONS.md), then repeat and cancel with Escape. Check for phantom buttons and stale actions. Repeat with duplicate titles. Never infer a target from a lone matching app ID. |
| M3 | Run the F01 link case on Evergreen with workspace switching and task selection. Snap beside an editor, move between scales, detach a tab, open a popup, restore full screen and unplug the second display. | Record silent background opens separately from successful recovery. Choose a window on another workspace, then repeat with the target closed before confirmation. Check for wrong-window focus, misplaced dialogs and tab-drag limitations. |
| M4 | With both browsers following the system, apply Light and then Dark under Customization → App colors. Restore the original setting. | Check the tabs, window controls and an open page using `prefers-color-scheme`. Allow the first portal reply before counting changes. |
| M4 | In a disposable home, change the HTTP and HTTPS handlers between Firefox and Chrome while both are open. Restore the earlier configuration. | Verify both destinations independently, preserve local HTML handling and compare with [L20](research/2026-12-21-browser-defaults.md). |
| M4 | In both browsers, use a controlled web form. Type a multiline draft. Paste synthetic Unicode text and an image. Open and cancel a file chooser, select a test file and download a test document. Switch tasks, restart the panel, lock and resume. | Input composition, clipboard fidelity, correct dialog parent, cancellation, download location and return to the draft. |
| M4 | Click a test notification while its originating window is on another workspace. Repeat with two windows and after the originating window closes. | Check delivery separately from visible activation. When the destination is uncertain, verify focus stays put. Using the task list must never resend the action. Cancel, select a live destination and test a vanished target in separate runs. |
| M4 | In each browser use a controlled test page for notifications, microphone permission and screen sharing. Cancel, allow, stop and retry a share using a synthetic surface. | Correct portal selection, source boundaries, grant and denial behavior, mediated sharing indicator, revocation and recovery. Distinguish site permissions from desktop enforcement. |
| M5 | Repeat the matrix on the reference installation with normal launch settings and after upgrading. Include a busy browser alongside a terminal while switching tasks. | Regressions, [latency measurements](QUALITY.md), workaround cost, affected versions and support status. |

## Evidence and release policy

Use disposable profiles and synthetic files. Never inspect a personal browser profile or include cookies, browsing history, private window titles or credentials in a report. Use controlled local pages for repeatable behavior. Run each case in both actual browsers.

For each run record the date, Evergreen revision, River and browser versions, package source, window backend, display setup, scenario, expected and observed outcomes, and recovery. Link the report from the [log](tracking/LOG.md). Use **pass**, **degraded**, **fail**, **blocked** or **unavailable**. An untested case stays untested. Distinguish a browser defect, a portal failure and a window management error.

Before release, review A1 and A2 individually. A wrong-window close, lost work, required dialog that the user cannot reach or unintended disclosure blocks release until resolved. Record other deviations with their impact and a tested fallback or a specific release exception. Publish enough detail that a user can tell which workflows were verified. Never infer a passing application result from API presence or launch alone.
