# Interaction guide

[Product direction](PRODUCT.md) · [Acceptance tests](QUALITY.md) · [Architecture](ARCHITECTURE.md)

**Fixed direction** — [Grove](design/README.md) uses one bottom bar with a two-column applications menu, separate launchers, a labeled task per working window, tray and clock. Preserve floating windows, edge snapping and [menu-only search](decisions/0004-grove.md).

**Working defaults** — The exact shortcuts, click rules, dimensions, overflow behavior and multi-monitor policy are proposals for implementation and testing. Record changes with the relevant test.

## Where a control belongs

Start with the task in the user’s words. Identify what they’re acting on and what should happen after the click. A control belongs where the person can see its target and understand the result. The component that implements it may live elsewhere. See [why Start opens Settings](decisions/0007-settings-and-start.md).

| User’s intent | First place to look | Where the task ends |
|---|---|---|
| “Open Terminal” or “Find Settings” | Start or an existing quick launcher | Launch the app and dismiss Start. Keep search limited to known entries. |
| “Go back to my draft” or “Close this window” | Labeled task, Alt+Tab or that window’s menu | Act on the chosen window. Leave unsaved changes to its application’s prompt. |
| “Switch workspace” or “Lock now” | The existing desktop or session command and its keyboard shortcut | Issue the action and dismiss the menu. Use the manager or locker’s actual result. |
| “Mute this call” or “Silence the speakers” | The call’s microphone button or the system volume control, respectively | Make the affected device and scope clear. Show the confirmed state. Keep policy and device setup in Settings. |
| “Change what Super+2 opens” | Evergreen Settings → Taskbar | Compare all three quick launch positions and apply them together. Keep the bar available for launching apps. |
| “Stop this from starting every time” | Evergreen Settings → Startup | List what starts, also programs without a place in a menu. Leave other desktops alone. |
| “Use this terminal by default” or “Change the wallpaper” | Evergreen Settings, grouped by purpose | Keep comparisons, validation, previews and recovery together. An extra shortcut should open the same editor. |
| “Use this picture as my background” | The selected image’s context menu | The target is already chosen. A direct action or a handoff to Customization can use that selection. |
| “Save this draft before signing out” | A prompt tied to its document | Identify the document and the consequence of each choice. Cancellation returns to the work. |
| “What just happened?” | A status indicator or notification | Explain the event briefly. Let the user open the responsible app for detail. Preserve focus during ordinary updates. |

These examples include future work. The sections below describe current behavior. For example, network and power indicators are read-only in the trial.

**When two places seem plausible**, try dismissing the first one. If the task is finished or a window has taken over, the shortcut makes sense. If a draft, a preview or an error still needs attention, leave it in a window the person can return to. Saving a value alone tells you little. A volume adjustment may persist, yet reaching for the speaker control during playback is natural.

Use familiar labels and consistent cues. Keep an action beside its target, distinguish the current value from a pending choice, and keep controls steady when nearby status changes. Prefer a useful default. Show uncommon detail when requested and keep one discoverable route that works without memorizing a shortcut.

## The bar

```text
[Evergreen] [Launchers] | [Draft A] [Draft B] [Browser]   | [Tray] [Clock] [Show desktop]
```

**[Mirrored layout preview](research/2026-12-19-mirrored-layout.md).** The bar normally starts on the left. In the right-to-left preview it starts on the right. The applications column, search icon and launcher button move to that side. The tray, clock and Show Desktop corner move to the left. Quick launch positions and task numbers still count from Start. Keyboard shortcuts keep their numbers.

**[Quick launch](research/2026-12-19-quick-launch.md).** The three positions after the [Start button](research/2026-12-23-start-button.md) open Dolphin, Firefox and the selected terminal by default. Hover for the name and shortcut. Click or press Super+1, Super+2 or Super+3. A muted number marks an unavailable entry. Its neighbours keep their positions. Choose the terminal in **Evergreen Settings → Applications**. Use **Evergreen Settings → Taskbar** to change the three positions. Below 840 logical pixels the Start button is narrower, so two labeled windows still fit at 640 pixels.

**Current private panel.** The [panel](research/2026-12-18-panel-state.md) adds each new window at the end of the task list. The active indication follows manager focus. Wider buttons can show an installed application icon. On a crowded bar the visible group stays in place when the launcher or tray takes keyboard focus. Click an inactive button to raise its window and any linked dialogs. Typing resumes in the window you last used in that group. [Click the active button](research/2026-12-19-minimize.md) to minimize it and return to the most recently focused visible window. When none remains, keyboard focus clears. A darker button with a short dash marks a minimized window. Click it to restore the window in place and give it focus. The table below includes planned behavior for dialogs, snapping and other task commands.

**[Task menu](research/2026-12-19-task-menu.md).** Right-click a task to open its menu above the button. Activate brings an inactive window forward. Minimize hides a visible window. Restore brings a minimized window back. Close requests normal application close and leaves the application free to ask about unsaved work. A minimized window is shown first. Up and Down select an action, Enter runs the selection and Escape or a click outside dismisses the menu. Nothing is selected at first. If the target disappears, the menu closes.

**[Keyboard selection](research/2026-12-19-keyboard-tasks.md).** Press Super+T to outline the active task in blue. When all windows are minimized, selection starts on the first task. Left and Right follow the visible direction along the bar. Up moves back and Down moves forward in task order. The arrows wrap. Home and End jump to the first and last task. The bar shows the group of buttons that includes the selection. Enter activates or restores the window. Choosing the active window leaves it visible. Menu or Shift+F10 shows commands for the selection in the same popup. Escape dismisses the popup and returns to the original window and button if they still exist.

**[Recent windows](research/2026-12-20-alt-tab.md).** Hold Alt and tap Tab to highlight the last window you used. Tap again to move forward, or use Shift+Tab to go back. Release Alt to switch. Escape cancels while Alt is still down. The [switcher](research/2026-12-20-shell-polish.md) shows up to five rows at a time. The outline marks the pending choice. Read the window title first and the application name below when available. Matching titles keep their taskbar numbers. An owner and its visible dialogs share one entry. A selected dialog can show its owner’s title underneath. Minimized tasks follow visible ones in taskbar order and stay hidden until selected. If a window opens or closes during selection, start again. Use Super+T for individual task buttons.

In windowed Firefox, plain Escape can leave the browser's menu bar open when you release Alt. Press Escape again before typing if that happens. To avoid opening the menu, try [Shift+Escape](research/2026-12-20-browser-alt.md) while still holding Alt, then release both modifiers.

**[Reorder tasks](research/2026-12-19-task-order.md).** Drag a button over another visible button. A blue line marks where it will land. Release to move it into that slot. The buttons in between shift one place. Drag out of the row or back to the source to cancel. For keyboard control, use Super+T, select a window and press Shift+F10 or Menu. Choose Move left or Move right to shift one place, including across the edge of an overflow page. Only available directions appear. These commands also appear on right-click. Moving a button leaves its window where it was, including when minimized. The order lasts for the session and survives panel replacement.

**Window labels.** When the button shows the app icon, leave more room for the document name by dropping a trailing app name that matches the installed entry. Keep the suffix if dropping it would hide the difference between two titles in that app. Super+T retains the original title for inspection.

**Matching labels.** When two or more buttons have the same [display label](research/2026-12-19-buttons.md), a small number at the trailing edge of each button shows its place among the matches. The number and title share one click target. Numbers update when labels change, tasks move or windows close. A unique label needs no number. A reopened document gets a new button at the end. The manager handle identifies the window throughout.

The center belongs to running windows. It gets the remaining width. Align the outside targets to screen edges and keep essential controls reachable at narrow widths. Use the logical start and end edges in right-to-left locales.

| Interaction | Expected result |
|---|---|
| Open two documents in one application | Two individual buttons appear, each with an icon and title. The shortcut stays in the launcher area. |
| Click an inactive task | Raise and focus that window, or its blocking dialog. Preserve its size and placement. |
| Click the active task | Minimize it and focus the next eligible window. Clicking again restores its previous geometry, including snap state. |
| Click a minimized task | Restore that window on the current workspace. Bring the right window forward even if another window has the same title. |
| A window changes title or requests attention | Update in place. Indicate attention without moving the task, repeatedly flashing or taking focus. |
| Right-click a task or press the keyboard menu key | Offer only valid actions, including restore, move, resize, minimize, maximize, **Move to workspace** (M3, when another workspace exists) and close. Closing requests the application's normal close flow. |
| Reorder a task by dragging | Keep the new order as focus changes. Provide equivalent move commands in the menu. |
| A task closes while its menu is open | Dismiss the menu. Never retarget its action to another window with the same title or application ID. |

**Dialogs in the private session.** [Linked dialogs](research/2026-12-20-dialog-stacking.md) stay above their owner. They open [in the middle of it](research/2026-12-27-dragging-and-dialogs.md), also when you work in another window. Then the keyboard stays where it is. Selecting the owner from the taskbar or with Super+T resumes a visible dialog if you used it more recently than the owner. Dismiss it to return to the owner. In [KWrite Save As](research/2026-12-20-save-as.md), Escape dismisses the overwrite warning and returns to the filename field. Clicking exposed document content still selects the document so you can work alongside a nonblocking window. River does not tell us which dialogs block input. Each toplevel keeps its own button for now, including a dialog whose owner disappeared. Close and Minimize still affect the selected window.

**Target identity.** A task represents an eligible top-level window. Popups, tooltips, panels and child dialogs do not each consume a task slot. Associate dialogs with their owner when reliable information exists. Keep an orphan dialog reachable. Never match by title alone.

**[Crowded taskbar](research/2026-12-19-task-overflow.md).** Reduce gaps and button widths before hiding tasks. A button such as `+5` counts the windows off the bar. Click it to select the first hidden window in a list of all tasks. Super+T starts on the active window. A narrow button keeps its application icon and gives the whole label to the document name. Both paths keep the original order and show up to five rows at once. A dash marks a minimized window. When all rows fit on [one page](research/2026-12-20-taskbar-walkthrough.md), the header shows whether Enter will activate or restore the selection. For longer lists use Prev and Next or Page Up and Page Down to change pages. Click a row or press Enter to choose it. A page change during a click cancels that click.

Keep the active task visible when the list closes. Shorten long names in the middle to show both ends. The focused title has room to wrap. Full inspection of very long titles, hover previews and a hidden attention indicator remain targets.

**Scope.** Start with one bar on the primary output showing this workspace's windows across outputs. If the primary disappears, move the bar to a surviving output and preserve order. Test whether users need a bar per display later. A minimized window stays in the list. Fullscreen may cover the bar on its own output.

### Workspaces and desktop items

**[Two workspaces](research/2026-12-20-workspaces.md).** Press Super+Page Up or Super+Page Down to switch. Both directions wrap. The taskbar, Super+T, Alt+Tab and Show Desktop follow the active workspace. Returning restores its last eligible focus. Minimized tasks stay on that workspace’s bar. An empty workspace has no application focus.

The taskbar shows [**1** and **2**](research/2026-12-23-workspace-switcher.md) before the tray icons. The outlined one is on screen, like the button of the active window. Click the other to switch. Clicking the current one does nothing, so a double click cannot switch back. Bars under 840 logical pixels leave the pair out and keep the room for window buttons. Typing `workspace` in Start works everywhere and names the other workspace.

Press Super+Shift+Page Up or Super+Shift+Page Down to send the focused window to the other workspace. Or right-click a task and choose **Move to workspace 1** or **Move to workspace 2**. The owner and its linked dialogs move together. You stay on the source workspace. A minimized task stays minimized. A task sent while hidden by Show Desktop arrives minimized so you can restore it separately.

One workspace is active across outputs. The initial pair is fixed. If removal becomes available, move work to a surviving workspace first. Confirming private session exit brings all documents to the active workspace so their save prompts are reachable. Cancelling a prompt leaves those windows there.

For M4, support icons on the desktop surface. Home and Trash in [Grove](design/README.md) illustrate shortcuts. The exact initial set is open. Distinguish desktop items such as a document in the desktop folder from application launchers discovered through `.desktop` entries. Provide keyboard selection and opening. Never turn a desktop item into a menu search result simply because it is visible.

## Grove menu

**[Current private session](research/2026-12-23-start-menu.md).** Click the three lines at the start of the taskbar, tap [Super](research/2026-12-24-keys.md) or press [Alt+F1](research/2026-12-19-terminal.md). The card at the left holds the favorites, with Settings and Power below them. A session with a supervised locker also shows [Lock](research/2026-12-21-menu-lock.md) beside Power. The standalone test panel shows Exit panel instead. Every installed application is listed from A to Z at the right. A short display shows fewer rows of the same menu.

**Favorites.** Point at an application and click its star, or select it and press Ctrl+D. It joins the end of the favorites. A click on the star of a favorite takes it off the card at once. Star it again in the list to undo that. It returns to its old place while the menu is open. After Ctrl+D on a favorite, the next one is selected. Until the list is changed for the first time, Start suggests one application for each everyday task that the taskbar does not cover. The list is kept in `start.toml` beside `settings.toml`.

**Search.** Type at any time. Matches replace the list, and the best one is selected. Favorites, quick launch entries and the configured terminal come before other names. Everyday words such as `file`, `photo` or `term` find the application for that task. Show desktop, Restore windows, the other workspace, Keyboard shortcuts and About Evergreen are found by name. So are the [folders](research/2026-12-23-folders.md) Home, Documents, Downloads, Music, Pictures and Videos, also under their translated names. They open in the file manager. Nothing inside a folder is searched. Duplicate names show their desktop IDs. In a supervised session, `lock` and `lock screen` select the built-in Lock screen command first.

**Keys.** With an empty field, Down starts at the first favorite and Up at Power. Left, Right and Tab move to the same height in the other column. While there is text, Left and Right belong to the search field and Tab and Shift+Tab move through the matches. Page Up and Page Down move by one page of the list. Home and End jump to its ends. No list wraps. Press Enter on the highlighted row or click it. If the selected app disappears or its launch command changes, select again before pressing Enter. A launch failure appears on the bar for five seconds. Escape closes the Power menu, clears the search and closes Start, in that order.

**Keyboard shortcuts** are listed in [Evergreen Settings](#evergreen-settings). Add new global shortcuts to that [page](../crates/evergreen-settings/src/shortcuts.rs).

**Power** opens a small menu above its button with [Sleep, Sign out, Restart and Shut down](research/2026-12-23-session-actions.md). Opening it selects nothing. A double click on Power opens and closes it, and a click that slips onto an action within 400 milliseconds does nothing. Without a login service only Sign out appears.

- Sleep keeps every window open and locks first. Choosing it closes the menu.
- Sign out, Restart and Shut down ask every window to close. Any window that stays open or shows a save prompt cancels the action. A short notice above the taskbar says so. Nothing is retried later.
- Before Restart or Shut down closes a window, check that the login service allows it and that no other application is blocking it. A refusal leaves every window alone.
- Search also accepts common names such as `suspend`, `log out`, `reboot` and `power off`. Part of a name lists these actions after every application and never selects one, even as the only result. Type a full name or use the arrows, then press Enter.

Programs for a terminal, such as btop++, open in your terminal. If a program stops with an error in the first 20 seconds, a [notification](research/2026-12-27-starting-programs.md) reports the error unless Evergreen saw a window from that program or one of its children. A window on either workspace counts. When the owner is unknown, the message says only that the program stopped with an error.

Files open in [the program made for them](research/2026-12-27-default-programs.md): pictures in a picture viewer, text in a text editor. Choose another one in the file manager, and Evergreen keeps to it.

A click outside dismisses Start and leaves the clicked window or button alone. Closing it restores focus to the previous window.

**Still to come.** Folders such as Documents and Downloads, found by name. The layout is mirrored for right-to-left text. A change of display size closes the menu to prevent an accidental selection.

Typing filters only entries available through this menu: applications, the pages of Settings above and commands. Names, roles, keywords and everyday words come from the cached desktop entries. Keep selection stable as icons arrive. Clearing the query restores the full list. A miss says so and Enter does nothing.

| Example | Expected result |
|---|---|
| Type `term` with Terminal installed | Offer Terminal. Arrow keys change the selection. Enter activates the selected entry. |
| Type `wallpaper` | If no application name matches, cached keywords can offer Evergreen Settings. Activating it closes Start and opens the app. No pictures are listed or read by search. |
| Type `Documents` | Later, offer the Documents folder and open it in the file manager only on activation. Today there is no match unless an application has that name. |
| Type a name unique to an open file or recent document | No match. Neither file contents nor task titles contribute results. |
| Paste an unmatched URL or query | No match. Never open a browser, submit a query, run a command or call a search provider. |
| Compose text with an input method | Show the unfinished text. Filter when it is committed. Cancelling composition leaves the query unchanged. |
| Press Escape while filtering, then type again | Clear the filter and keep focus in search. The new query works without a click. |
| Press Escape with the filter empty | Close the menu and restore focus to the previous window. |

## Evergreen Settings

Open **Settings** below the favorites in Start or by name. Start launches the app and closes. Keep preference controls inside the Settings window. The taskbar, Alt+Tab and Alt+F4 work as they do for other windows. Categories are listed down the side, or along the top of a narrow window. In the smallest windows, hover over a category icon to see its name. Click one or press Ctrl+Tab to advance and Ctrl+Shift+Tab to go back. Apply saves just the current page. **Undo** appears beside it while a page has unsaved changes and does the same as Escape.

[Every page](research/2026-12-23-ui-consistency.md) carries the name of its category. A page with two parts, Customization or Applications, has the switch beside that name. The line at the bottom says **Not applied** for a draft, names a problem in red, and stays empty when the page is saved. Choose a delay from a list on both Screen Lock and Power.

**Customization → [App colors](research/2026-12-22-app-colors.md)** asks apps and websites to use **Dark** (the default) or **Light**. [KDE, Qt and GTK programs](research/2026-12-26-dark-apps.md) follow too. An open GTK 3 program changes when it is opened again. Evergreen keeps its own dark palette. Click a sample or use the arrows, then Apply or Enter. Escape or Undo cancels the selection. Tab switches between App colors and Wallpaper. Each has its own draft and Apply action.

**Customization → Wallpaper** shows a large preview above a strip of pictures. A check mark follows the name of the current one. Click another picture or use the arrow keys to preview it. Use **Choose image…** or Ctrl+O for a local image. Click **Apply** or press Enter to change all displays. Escape cancels the preview. Close the window to leave an unapplied choice behind. See the [file formats and recovery steps](DEVELOPMENT.md).

Under **[Screen Lock](research/2026-12-22-screen-lock.md)**, choose how long the desktop can sit idle. **Never** stops just that timer. With **Lock automatically** checked, sleep and switching users still request a lock. Clear the checkbox for manual locking only. Review the warning and choose **Apply**. Pick **Lock after inactivity** from its list. Space toggles automatic locking, the arrows step through the same delays, Home selects one minute and End selects Never. Escape closes an open list first. Enter applies. Escape or Undo discards the draft. Each action keeps focus in Settings. Use Super+L or Start → Lock at any time.

Under **[Startup](research/2026-12-27-startup-programs.md)**, clear the checkbox of a program that should not start when you sign in. **Add an application** offers every installed one. Up and Down move, Space or Enter changes a row, and Ctrl+Enter or **Apply** saves. If the list changes while it is open, the selection stays on the same program. Changes count from the next login and only in Evergreen.

Use the laptop’s [brightness keys](research/2026-12-22-brightness-keys.md) for an immediate adjustment. Tap for one step or hold to repeat. The sun and percentage above the taskbar disappear on their own. If the screen dimmed while idle, the first step adjusts your normal level. A manual change leaves all timers intact.

Under **[Power](research/2026-12-22-automatic-sleep.md)**, set three delays for **On battery** and **Plugged in**. **Dim screen** lowers the built-in backlight. **Turn screen off** powers down the displays. **Automatic sleep** suspends the computer. All six choices start at **Never**. Each interval runs from the last activity. A sleep delay of Never still lets you suspend manually. Choose an earlier dimming time if you want to see it before the screen turns off. The active column follows the charger.

Click a delay to choose a time. Tab moves between available choices. Up and Down move between timers in one column. Left and Right change the time, Home selects the shortest delay (one minute for sleep, 30 seconds for display timers) and End selects Never. Escape closes an open list first. Enter or **Apply** saves the page. Escape or Undo discards unsaved choices. Move the pointer or press a key to wake the display. A [manual brightness adjustment](research/2026-12-22-idle-dimming.md) takes priority. Screen Lock still controls whether waking requires authentication.

Under **Mouse & Touchpad**, select **Tap to click** or press Space. Use **Apply** or Enter to save. One finger taps to click and two fingers tap to right-click on a supported pad. Try both in the test area. Escape or Undo discards an unapplied change. The [preference](research/2026-12-22-touchpad.md) applies to all supported touchpads in Evergreen. Scrolling, dragging and physical button settings stay as they were.

Under **Applications**, click **Terminal** or **Web links**. Tab and Shift+Tab switch between them. Each remembers its own draft. Apply saves only the choice in view. Closing the window discards pending choices.

**Applications → Terminal** and **Web links** each show the current app beside their name. **Terminal** controls Evergreen’s Terminal action and any quick launch button that follows it. Select an installed terminal with the pointer or arrows. **Apply** or Enter saves the choice for the next launch. Escape restores the saved selection. **Automatic** returns to the session default. If the chosen terminal is uninstalled, the [first one installed](research/2026-12-27-settings-pages.md) stands in and Settings says so. Your choice keeps its place in the settings file until you choose another or Automatic. Existing terminal windows and other desktops keep their settings.

**Applications → Web links** chooses which browser opens HTTP and HTTPS links for this account. Click a browser or use the arrows. **Apply** or Enter saves both choices and keeps Settings open. Escape cancels. **Automatic** removes the two preferences and lets applications use their inherited defaults. It is unavailable if removing a preference would erase a custom fallback list. Local HTML files, named shortcuts and existing browser windows keep their previous behavior.

If the two schemes have different preferences, compare both before choosing one browser for both. If an app disappears or another program changes the preferences, check the new state and choose again. See [limits and recovery](research/2026-12-21-web-links.md).

**Taskbar** shows the three quick launch positions beside Start, in Super+1 through Super+3 order. Click a row, or move with Up and Down and press Enter. Type an app name, then click a result or press Enter on the highlighted result. The check mark stays on the app that the row holds now. **No shortcut** leaves that position empty. **Default terminal** follows the choice under Applications. **Back** or Escape leaves the chooser without changing the row.

In the three-row view, Delete clears the selected position. Escape reverts all unsaved shortcut edits. Switching categories keeps the draft. Click **Apply** or press Ctrl+Enter to update all three shortcuts together. The editor stays open. The taskbar keeps its previous assignments until you apply the change. If a saved app disappears you can reinstall it, replace it or leave that position unavailable. [Technical details](DEVELOPMENT.md).

## Launchers, tray and dismissal

- A [new independent window](decisions/0006-new-window-focus.md) comes to the front and receives typing once it has a [first frame](research/2026-12-20-review-focus.md), even when a background application opened it. While it is still blank, typing stays with the current task and Alt+Tab skips the waiting window. An open menu or a drag keeps control. Closing the new window normally returns you to the last visible window you used.
- A dialog can come forward with its active parent. A dialog of another window [opens on that window](research/2026-12-27-dragging-and-dialogs.md) and stays behind the one you work in. After you choose Close on a task or confirm session exit, the first [prompt from a window asked to close](research/2026-12-19-close-focus.md) can come forward. Selecting another window takes priority.
- Quick launch invokes the application’s desktop entry. An application may [reuse a window](research/2026-12-19-application-reuse.md) in the background. If it stays minimized or behind another window, click its task or select it with Super+T and Enter. A launch request does not identify that window. Keep launchers separate from task buttons and follow the [activation and recovery rules](decisions/0001-compositor.md) for launches, links and notification clicks.
- Click a [status item](research/2026-12-19-tray.md) to activate it. If the menu is open the first click dismisses the menu. Releasing over a replacement item cancels the action.
- Right-click a status item for the [menu of its application](research/2026-12-24-tray-menus.md). With the keyboard, select the item and press the Menu key or Shift+F10. Up and Down move, Enter chooses. A submenu opens in place, with Enter or Right. Left or the first row goes back. Escape closes the menu. An application without a menu gets **Open**, and one that does not answer says so. Some applications have nothing but a menu, so a normal click opens it as well.
- **Hide icon** at the end of that menu moves the icon behind the chevron. Right-click it there and choose **Show on taskbar** to bring it back. The choice stays after the application or the computer starts again.
- [Hidden status items](research/2026-12-19-tray-expander.md) include the ones you hid, passive items and those beyond the first five visible slots (one below 840 logical pixels). A single extra icon stays visible, unless you hid it, since the chevron would take the same room. Click the chevron to open the grid. An amber outline on the chevron signals a hidden item that needs attention.
- Super+B selects the first tray control. Use Left and Right to cycle in the visible direction, Home and End to jump. On the chevron, Enter, Up or Down opens the grid. Up and Down move between rows. Enter activates the selected item. Selection follows the same item if it moves. If it disappears, dismiss the selection.
- Escape returns from a keyboard-opened grid to the bar, then to the application. One Escape closes a grid opened by pointer.
- The [battery symbol](research/2026-12-24-tray-menus.md) stands between the speaker and the clock on computers with a battery. It fills with the charge. Blue with a bolt means plugged in, amber means low and red critical. Click it, or press Super+B, End, Enter, for the percentage and the time left. A dim symbol means the charge is not available.
- [Battery warnings](research/2026-12-27-battery-warning.md) appear as notifications: once when the charge is low, and one that stays when it is almost empty and says that the computer will turn off or sleep by itself. They go away with a charger. A wireless device that is low is named once.
- The [network symbol](research/2026-12-23-wifi.md) beside the speaker shows the strength of the Wi-Fi network or a cable. An amber mark means there is no internet, a stroke means nothing is connected. Click it, or press Super+B and move to it with the arrows, for the networks nearby. The current one is at the top and saved ones follow. One click or Enter joins a saved or open network. Others ask for the password in their row. Tab moves through the field, the eye and the buttons. A wrong password stays in the field to be corrected.
- Rows of the network list keep their places once you use it, and a row that has just moved ignores presses for 0.4 seconds. **Disconnect** leaves the current network and keeps others from taking over. The switch at the top turns Wi-Fi off and on. Escape closes the password first, then the list. New networks belong to your account and disconnect when you sign out.
- The [Bluetooth symbol](research/2026-12-24-bluetooth.md) stands beside the network symbol on computers with an adapter. Two dots beside it mean that a device is connected, a stroke means it is off. The list shows your devices, connected ones first, and then new ones nearby. One click or Enter connects a device, or pairs a new one. When a device shows a number, compare it before you choose **Pair**. A keyboard shows a code to type on it. A connected device shows its battery if it reports one. **Disconnect** keeps the device for later. The bin, or Delete, forgets it after a question. **Look for new devices** searches for a minute, and starts by itself while you have no devices. Rows keep their places and ignore presses right after they moved, as in the network list. The switch stays as you left it after a restart.
- When a program needs an administrator, a [password prompt](research/2026-12-24-password-prompts.md) dims the desktop and takes the keyboard. It names the program and what it wants. Type the password and press Enter, or press Escape to refuse. Tab moves between the field and the buttons. After a wrong password the field is empty again. Typing that starts in the first 0.4 seconds was meant for the window below, so it is ignored up to the next pause. Further questions wait their turn.
- In the trial, click the [speaker beside the clock](research/2026-12-22-tray-volume.md) or press Super+B and move to it with the arrows. The popup shows the current output and confirmed level. Drag the slider or use the arrows for 1% steps, Page Up and Page Down for 10%, Home for 0% or End for 100%. Mute and Unmute also work with Space or Enter. Adjusting the level leaves mute unchanged.
- Volume changes take effect immediately. Escape, another click on the speaker or a click outside closes the popup. If the output changes during a drag, the popup closes and ignores the rest of that gesture. Reopen it to adjust the new output.
- The [volume keys](research/2026-12-23-volume-keys.md) change the current output from anywhere, including with a menu open. Tap for a 5% step or hold to repeat. A speaker, bar and percentage above the taskbar show the confirmed level. Raising stops at 100% and turns mute off. Lowering leaves mute alone. A held key stops when the output changes. The open speaker popup shows the change itself.
- The [microphone key](research/2026-12-24-keys.md) turns the default microphone off or on and says which. The play, pause, stop, next and previous keys go to the player that plays now, or else to the one that played last. Browsers and music players both take part. Without a player, a notice says **Nothing to play**.
- What you copied can still be pasted after its application [closed](decisions/0011-clipboard.md). Copying something else replaces it. The middle button pastes marked text in every application and in Evergreen’s own fields. Those also take Shift+Insert, Ctrl+Insert and Shift+Delete, and [never wait](research/2026-12-27-pasting.md) for a program that hangs.
- The Print key takes a [screenshot](research/2026-12-24-screenshots.md). Every display freezes and dims, with an open menu still in the picture. Drag over an area, or click for the whole display. Enter or Print again also takes the whole display and Escape cancels. The picture can be pasted right away and is saved in **Pictures/Screenshots**. Click the card that says so to open the folder. Start’s search offers **Take a screenshot** as well.
- [Notifications](research/2026-12-23-notifications.md) appear above the clock, newest at the bottom, and leave the keyboard alone. At most three show at once. Each stays 6 to 12 seconds, or until dismissed when urgent. Click a card to run the action its app offered. The cross dismisses it. One that times out moves to the list behind the bell. They wait behind the lock screen, a full screen window or an open tray popup. Urgent ones still show over full screen.
- The [bell](research/2026-12-23-missed-notifications.md) beside the speaker and clock opens the list of notifications nobody acted on, newest first. **Super+N** opens it with the newest one selected, and so does Super+B when the bell is selected. A blue dot means something arrived since the list was last open. Up and Down move between messages. Right reaches a message’s buttons and its cross. Enter acts on the selection and Delete dismisses the message. Opening the list takes the cards off the screen, and they do not come back. The newest 50 stay until you open, dismiss or clear them, or sign out.
- **Do Not Disturb** is the last row of that list. New messages then go straight to the list, and only urgent ones appear. A stroke through the bell shows that it is on. It ends when you turn it off or sign out.
- The tray hosts status items, volume, connectivity, power where available and a clock with calendar. Hidden items have an explicit expander. Handle missing icons, menus, disappearing owners and service restarts gracefully.
- Opening a transient surface remembers the previous focus. Escape dismisses one level at a time and restores a still-valid focus target. If that target closed, return to the most recently focused eligible survivor. A new window appearing beneath a menu must never inherit its pending input. When no previous target remains, leave focus unset until a new focus decision. Clicking elsewhere dismisses it without eating an unrelated action. A clock update must never move a neighboring click target.
- In the [trial login](research/2026-12-21-trial-entry.md) or [opt-in console test](research/2026-12-21-lock-supervision.md), Super+L and the menu’s Lock command request the same lock. Wait for the lock screen on all displays before stepping away. By default, the trial also locks after five minutes of inactivity and before sleep. If the locker crashes while locked, wait for it to reappear automatically. Unlock returns typing to the previous surviving window. If the sleep guard is unavailable after waking, [a second lock](research/2026-12-21-trial-recovery.md) can follow authentication. If the manager was replaced and the window set changed, select a task explicitly.
- The [packaged lock screen](research/2026-12-19-login-and-lock.md) says **Type your password and press Enter**. Start typing directly. The ring around the padlock responds to keys. Escape clears the entry. When the artwork is unavailable, the green screen uses the same keyboard controls.
- Before [switching local logins](research/2026-12-21-session-switch.md), press Super+L and wait for the lock screen. With automatic locking enabled, the trial also requests a lock when it becomes inactive. On return, a blank screen may briefly precede the green locker. Wait for the locker, type the password and press Enter. Returning to the login alone should never unlock it.
- With the [idle timer](research/2026-12-21-idle-lock.md) enabled, activity restarts the countdown. A visible app that asks River to keep the session awake can postpone automatic locking. Super+L still works during playback. Unlock starts a full new interval.
- In the [sleep test](research/2026-12-21-sleep-lock.md), suspend requests a lock even during playback. Waking the laptop should reveal only the locker. Unlock locally to resume the previous task.
- Press Super+D or click the outer edge beside the clock to show the desktop. A second toggle restores surviving windows in their previous order, leaving previously minimized windows alone. Restore the previous focus unless newer work has taken focus. Opening a window in between leaves it visible and usable. Selecting a hidden task brings it back individually and takes it out of the group, even if you minimize it again.

### Finding a window after a launch

If a launch, link or notification action has no clear destination, preserve focus. Never guess which window received it, claim delivery or repeat the action. Click the window’s task button or press Super+T to open the task list, which includes minimized windows.

- Select a row with the arrow keys and press Enter, or click it. Track the selected window by its live handle even if its label changes. Restore the chosen window and focus it or its blocking dialog. Escape cancels selection and returns focus. If the target closes, require a fresh choice.
- A link can open silently on the other workspace in [both browsers](COMPATIBILITY.md). Try Super+Page Down and choose from that workspace’s tasks. Revisit a separate **Choose window…** command only if people still cannot find the destination.

## Windows and snapping

**Floating windows in the private session.** Use a window's own drag controls or hold Super and drag anywhere on the window with the left button to move it. Super and the right button resize from the nearest corner. Release the button to finish. Escape restores the starting position and size, even if Super is still held. The [S03 checks](research/2026-12-18-floating.md) cover one work area.

**[Moving past an edge](research/2026-12-20-free-drag.md).** The point you grab stays under the pointer as the window crosses the screen edge. Release without a snap to leave the window partly outside the work area. If necessary, Evergreen shifts it just enough to keep the top within reach above the taskbar. Drag it back by the exposed title, or hold Super and drag the visible part with the left button. If the work area changes, Evergreen brings the window back inside as far as it fits.

**[Repeated windows](research/2026-12-22-window-cascade.md).** Open another same-size window of the same app slightly below and to the right of the previous one. Leave earlier titles exposed for clicking or dragging. Start another column near the top before reaching the taskbar. Each display and workspace starts its own stack. Leave existing windows, dialogs and restore positions alone. On a crowded screen, keep the new window reachable even if titles overlap.

**[Title-bar buttons](research/2026-12-22-title-buttons.md).** Use one frame. Applications that draw their own title bars keep their controls. An Evergreen title bar has **Minimize**, **Maximize** and **Close** on the right. Maximize becomes **Restore** when the window fills the work area. Minimize keeps the window on the taskbar. Select it there or with Alt+Tab to return to the same placement. Close asks the application to close normally, so it can prompt or decline.

Point at a button for a hand and a highlight. Only Close turns red. Press and release on the same button to act. Release elsewhere to cancel. With a maximized window, controls reach the top of the screen. A dialog stays with its parent and omits Minimize. A window that cannot fill the work area omits Maximize. Narrow titles keep room for dragging as buttons drop away. Use the taskbar, Alt+F4 or placement shortcuts when a button does not fit.

**Moving and resizing.** Drag the title to move. A free edge or corner shows the matching resize cursor. Keep that cursor during a resize, even at a size limit. [Restore the arrow](research/2026-12-20-cursors.md) over empty desktop when the pointer leaves the frame or the resize ends. Applications choose the cursor over their content. Keep the title 12 logical pixels from the left, with its line centered vertically beside the buttons. During a [resize](research/2026-12-19-title-resize.md), clip the title as space runs out and keep the buttons at their natural size.

**[Maximize and restore](research/2026-12-20-maximize.md) in the private session.** Press Super+Up to fill the area above the taskbar. Press Super+Down to return to the saved size and position. Press it again to minimize. Double-click an Evergreen title bar to toggle maximize. Application-drawn controls can request either state. If the window's size limits prevent it from filling the area, keep its current placement.

Drag a maximized title away to restore the window under the pointer. Release to keep its new position. Press Escape during the drag to return to maximized and keep the earlier restore point. The edges of a maximized frame do not resize it. If an application first opens maximized with no previous size, start its restored window centered at three quarters of each available dimension, subject to its limits. If it then [chooses another size](research/2026-12-27-window-sizes.md), center that one.

**[Keyboard snapping](research/2026-12-20-snapping.md) in the private session.** Press Super+Left or Super+Right to place the focused window on that side above the taskbar. On odd widths the right half gets the extra logical pixel. Repeating the same shortcut leaves the window in place. Change sides or maximize with Super+Up. Super+Down returns to the original floating rectangle from any of these positions. A taskbar minimize and restore keeps the chosen side.

Pull a snapped title to move the window freely. Press Escape before release to put it back on its side. Restore before resizing. If the application cannot fit a half, leave it where it is. If the display shrinks and the current half no longer fits, return the window to a reachable floating size.

**[Drag to an edge](research/2026-12-20-snap-preview.md).** Drag the title or use Super and the left button. When the pointer reaches an exposed left or right edge, a blue outline shows the matching half. At the top edge it shows the whole area above the taskbar. Release to apply the outlined placement. Super+Down brings back the floating rectangle from before the drag, even after changing sides.

Move four logical pixels away from the edge to clear the outline and continue moving freely. Press Escape before release to return to the starting placement. If the window cannot fit, the outline stays hidden and the window moves normally. Resizing and dragging over the taskbar never trigger a snap.

**[Fullscreen](research/2026-12-20-fullscreen.md).** Use the focused application's fullscreen command, such as F11 in Firefox and Chrome. Its content fills its own display, covering the taskbar if present there. Use the command again or press Super+Down to return to the previous floating, maximized or snapped placement. If the window started fullscreen, a first restore can use the same centered fallback as maximize.

Super+Up and Super+Left or Right leave fullscreen and request the new placement. Opening the launcher or task selector brings the bar back. A new focused window or dialog also ends fullscreen so you can see where typing goes. Background windows cannot take over the display by requesting fullscreen.

**[Two displays](research/2026-12-20-display-changes.md).** New independent windows open on the [display under the pointer](research/2026-12-21-tab-displays.md), including when launched from the keyboard. If the pointer is unavailable, use the display with the bar. Dialogs stay with their owner. Drag through a shared edge to cross displays. Only exposed edges offer a snap. You can leave a window spanning both displays. The display under the pointer on release becomes its home. Press Escape before release to return. Super+Shift+Left or Right transfers the focused window and its linked dialogs, keeping a snap or maximization where it fits. A transfer ends fullscreen. When a floating window and its [dialogs](research/2026-12-20-xwayland-displays.md) fit together, the shortcut preserves their relative positions. The same rule applies if their display disappears.

If a display disappears, its windows move to a surviving display. The bar moves if its display was removed. Reconnecting a display leaves the windows where they are. [Two physical displays](research/2026-12-20-m3-checks.md) passed removal checks at mixed refresh rates. A [live HDMI reconnect](research/2026-12-20-display-reconnect.md) kept the save prompt active on the laptop. The test session does not remember a manually selected monitor scale. Removing a dock with other devices attached remains unverified.

**[Manager replacement](research/2026-12-20-display-recovery.md).** With recovery enabled, a window stays on its live display and workspace. If the display disappears during replacement, the window returns to a surviving display. When the window set changes during recovery, explicitly select a task before typing.

## Proposed keyboard map

| Keys | Intent |
|---|---|
| Super alone, or Alt + F1 | Open or close Start. [Super](research/2026-12-24-keys.md) acts on release, and not after a combination, a drag or another key. Both also close any other open menu. |
| Super + 1 / 2 / 3 | Launch the application at the corresponding quick launch position. |
| Super + T | Focus the task list. Arrows, Home and End navigate. Enter activates, Menu or Shift+F10 shows commands and Escape returns. |
| Super + B | Focus the tray, including its hidden-items control, the bell, the network symbol and the speaker. |
| Super + N | Open the list of notifications with the newest one selected. |
| Alt + Tab / Alt + Shift + Tab | Traverse recent windows forward or backward. Release Alt to switch. Escape cancels. |
| Super + Shift + Left / Right | Move the window and linked dialogs to the neighboring display. For vertically aligned displays, Left goes up and Right goes down. |
| Super + Page Up / Page Down | Switch to the previous or next workspace. |
| Super + Shift + Page Up / Page Down | Move the focused window to the previous or next workspace. |
| Super + Left / Right | Snap to the indicated half. |
| Super + Up / Down | Maximize / restore, then minimize from normal state. From fullscreen, Down first returns to the previous placement. |
| Super + D | Toggle Show Desktop. |
| Brightness Down / Up | Adjust the built-in display while the trial session is active and unlocked. |
| Volume Down / Up / Mute | Adjust or mute the current audio output while the session is unlocked. |
| Microphone mute | Turn the default microphone off or on while the session is unlocked. |
| Play / Pause / Stop / Next / Previous | Control the player that plays, or the one that played last, while the session is unlocked. |
| Print | Freeze the displays to [take a screenshot](research/2026-12-24-screenshots.md) of an area or a whole display. |
| Alt + F4 | Request normal close of the focused application window. Leave windows behind an active menu alone. An application may ask to save or decline the request. |

In the [trial login](research/2026-12-21-trial-entry.md) and [private development session](DEVELOPMENT.md), hold Ctrl + Super and tap Escape twice within three seconds to request sign-out. A newly opened prompt cancels the request. When a focused prompt closes with no other focus history or selection, return to its still-visible parent. The first press alone closes nothing. **Evergreen Settings → Keyboard Shortcuts** lists the combination. The [S02 checks](research/2026-12-18-shortcuts.md) cover the development shortcut. Start → Power offers the same sign-out by pointer or keyboard. See [Power in the menu](#grove-menu).

In the Remote Viewer checks over [VNC](research/2026-12-20-viewer-shortcuts.md) and [SPICE](research/2026-12-20-m3-review.md), Alt+Tab switches host applications, Alt+F4 asks the viewer to close and Super+Page Down switches host workspaces. Super+Down exits fullscreen without changing focus. Use the viewer’s own send-key controls or mappings for guest shortcuts. If F11 leaves the viewer windowed after switching away and back, press it again.

The Super key itself belongs to the host. A guest never sees it, so its own Start menu cannot open by accident and its own Super combinations do not work. Remote Viewer can [map another key](research/2026-12-20-guest-desktop.md), such as F10, to the guest’s Super.

Test alternative layouts, remapping, non-Latin input and shortcut conflicts with remote viewers and virtual machines. Make keyboard focus visible. Provide menu equivalents for drag-only actions.

## Browser windows

Use one labeled button per working window in [Firefox and Google Chrome](COMPATIBILITY.md). Switching tabs can update the label but must preserve task identity and order. Detaching a tab into a separate top-level window adds a task. Reattaching it removes the task if that window closes. A download prompt or context menu should stay with its browser window.

**[Current browser behavior](research/2026-12-20-browser-tabs.md).** Drag a tab to the desired display and release to open its window there. Snap it with Super+Left or Super+Right. Drag it onto the original strip to reattach. If Chrome stops taking keys after reattaching, press **Super+T**, check that Chrome is outlined and press **Enter**. This [restores typing](research/2026-12-20-tab-focus.md) without hiding the window. Check your text and retype any [missed character](research/2026-12-21-tab-keyboard.md). The same steps can help a newly detached Firefox page. With a pointer, click the active Chrome task twice to minimize and restore it.

## Reference walkthrough

Use two same-application documents, a browser, a blocking dialog and one tray item. Open the menu, launch, reorder tasks, snap, resize, minimize, switch via keyboard, respond to a dialog, then disconnect a display. Repeat with duplicate titles, a narrow display and keyboard only. Finish by restarting the panel. Check that each task still controls exactly one intended window, no dialog is stranded and no launcher is mistaken for a running task.
