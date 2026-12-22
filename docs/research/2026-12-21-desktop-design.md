# D07 · Where desktop controls belong

**2026-12-21 · [Product](../PRODUCT.md) · [Decision 0007](../decisions/0007-settings-and-start.md) · [Interaction guide](../INTERACTIONS.md)**

## Why a wallpaper gallery feels wrong in Start

Imagine opening Start to change the background, finding a photo and switching to the file manager to compare it with another. What should Start do? If it closes on focus loss, the preview can disappear. If it stays on top and captures typing, it gets in the way of the comparison. Either choice breaks a familiar part of using the desktop.

The first L17 prototype put the picker in the launcher. The panel already draws the background, but that implementation detail says little about where people will look to change it. The person choosing a photo needs room to compare, a way to come back and a clear boundary between looking and applying. Everyone else opening Start to launch an app would have to scan past an unrelated control. Repeating that choice for every new preference would turn the right column into a second control center.

Start can still help. A search for `wallpaper` can find Evergreen Settings. Activating the result closes Start. Settings owns the preview, the file chooser, any error and Apply. The panel displays the saved choice. The same distinction explains why switching workspace fits in one click and editing a workspace layout would need more room.

## What other desktops teach us

These are documented conventions and design guidance. They establish useful precedents. They do not measure what Evergreen users will find first.

| Reference | Observed distinction | Lesson for Evergreen |
|---|---|---|
| [Ubuntu MATE Guide](https://guide.ubuntu-mate.org/) · Control Center and desktop background | MATE offers both a desktop shortcut and a route through Control Center to appearance preferences. | Several ways in can lead to one editor. A desktop context command would be a natural shortcut if we add it. |
| [Windows Start](https://support.microsoft.com/en-us/windows/experience/personalization/customize-the-windows-start-menu) and [backgrounds](https://support.microsoft.com/en-us/windows/experience/personalization/change-the-desktop-background-in-windows) | Start supports arranging its own pins. Personalization handles choosing and fitting a picture. An image file also offers a direct command to use that image. | Scope matters more than whether a choice persists. Rearranging a pin acts directly on a visible item. Selecting a picture from a collection is a different task. |
| [Plasma panel](https://docs.kde.org/stable_kf6/en/plasma-desktop/plasma-desktop/panel.html) and [desktop](https://docs.kde.org/stable_kf6/en/plasma-desktop/plasma-desktop/desktop.html) | Plasma distinguishes the launcher, running tasks and status items. The desktop itself offers wallpaper configuration. | Put the action where its target is apparent. A window menu acts on that window, even when another window has focus. |
| [GNOME Appearance](https://help.gnome.org/gnome-help/look-background.html) and [Quick Settings](https://help.gnome.org/gnome-help/quick-settings.html) | Search opens Appearance for choosing images. Quick Settings connects to a network and links to more network settings. | Support discovery without duplicating editors. Let a person get online quickly and go deeper to manage saved networks. |
| [macOS Control Center](https://support.apple.com/guide/mac-help/quickly-change-settings-with-control-center-mchlc9d0e1f2/mac) | Frequent adjustments include volume, display brightness and connectivity. | A slider can belong beside a status indicator even if the system remembers its last value. An interruption should leave the result obvious. |

The [KDE design guidance](https://develop.kde.org/hig/simple_by_default/) connects familiar placement with learning and recommends keeping the main task visible. Its [customization guidance](https://develop.kde.org/hig/powerful_when_needed/) favors useful defaults and disclosing extra detail when needed. [Microsoft’s flyout guidance](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/dialogs-and-flyouts/flyouts) explains dismissal and keyboard focus. [GNOME’s menu guidance](https://developer.gnome.org/hig/patterns/controls/menus.html) describes grouping related commands and avoiding nested submenus. Those are application guidelines. Evergreen applies the reasoning while keeping [Grove’s own search and layout](../decisions/0004-grove.md).

## Audit at L17

| Area inspected | Finding and next design check |
|---|---|
| [Start and its pages](../../crates/evergreen-panel/src/launcher.rs) | All applications serves discovery. Show desktop, Lock and the workspace arrows finish their command on activation. Preserve the workspace indicator and keyboard equivalents. Exit panel belongs only to the standalone fixture. |
| [Help in Start](../../crates/evergreen-panel/src/launcher.rs) and [Settings](../../crates/evergreen-settings/src/main.rs) | Keyboard shortcuts is a read-only reference. Shortcut editing would belong in Settings. About Evergreen and the Settings About tab both show version information. At the next polish review, consider one source for this information and check whether both routes earn their space. Keep the current routes for now. |
| [Catalog](../../crates/evergreen-panel/src/applications.rs) and [activation](../../crates/evergreen-panel/src/main.rs) | Settings is an ordinary app entry. Wallpaper and background are fallback keywords. An installed app name can take precedence. Search stays in memory and never inspects a picture. |
| [Status](../../crates/evergreen-panel/src/status.rs) and [taskbar](../../crates/evergreen-panel/src/tasks.rs) | Network and power are read-only today. As controls arrive, keep a common adjustment close to its indicator and put policy in Settings. Preserve the distinction between opening a program and returning to a particular window. |
| [Terminal selection](../../crates/evergreen-panel/src/applications.rs) | Test the next proposed change with two tasks. “Open a terminal” should launch immediately. “Always use this terminal” should be discoverable in Settings, show the default and offer a return to automatic selection. |

## What the checks establish

The [launcher regression](../../crates/evergreen-panel/src/launcher.rs) uses a controlled catalog. The [live tests](../../crates/evergreen-session/tests/private.rs) exercise the actual application and workspace controls. I also used a fresh private River session on the test laptop’s Intel GPU with its normal installed application list. Alt+F1, `wallpaper` and Enter dismissed Start and opened Settings with Customization selected. After Down, Escape and Alt+F4 the fresh profile still had no settings file.

That last check used synthetic input on a virtual output. These tests cannot establish that new users will find the controls unaided. Use the [placement review](../QUALITY.md) for that question.
