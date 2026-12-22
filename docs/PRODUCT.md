# What Evergreen is for

[Home](../README.md) · [Interactions](INTERACTIONS.md) · [Roadmap](../ROADMAP.md)

## Why Evergreen

The familiar desktop has a useful property. You can see what is open, recognize the window you need by name and reach it with one click. People can build years of muscle memory around that simple arrangement. Evergreen should preserve it while taking advantage of a modern Wayland session.

Imagine a laptop connected to a monitor. A writer has two drafts, a browser and a call open. The writer can tell the drafts apart, snap a reference alongside one, mute the call from the tray, then undock without losing a window. Each step should feel ordinary. This is a better demonstration of the desktop than an effects showcase.

## Commitments

These are the product directions to preserve across engineering decisions.

1. **Keep work visible.** Start with a single bottom bar and individual, labeled buttons for working windows. Two documents from the same application remain distinct. Running windows and shortcuts serve different purposes.
2. **Respond first.** Input should have an immediate, visible consequence. Navigation must work while icons load, services reconnect or a window ignores a request. Measure the slow cases as well as the median.
3. **Use familiar controls.** Provide direct manipulation, discoverable menus, keyboard equivalents, clear focus, predictable snapping and an obvious way to undo a layout change.
4. **Make a coherent Linux desktop.** Run natively on Wayland. Follow established desktop standards and support existing GTK, Qt and legacy applications. Reuse good services. Own the details people touch every day.
5. **Build for the long term.** Maintain one Rust desktop on upstream River. Resolve high-cost uncertainties before writing dependent production code. Keep investigations small and save useful tests, evidence and decisions.
6. **Earn performance claims.** Aim to match or beat GNOME and Plasma on comparable common tasks. Publish the hardware, versions, workload, raw measurements and regressions behind any comparison.
7. **Put controls where people look for them.** Let Start launch apps and perform immediate desktop actions. Keep preferences in [Evergreen Settings](decisions/0007-settings-and-start.md). Use the [interaction guide](INTERACTIONS.md) to choose where a task begins and where it finishes.

When goals compete, protect user data, secure session state and access to essential controls first. Preserve responsiveness and predictable behavior ahead of decoration. Declining an effect is a valid design choice. Removing keyboard access to save a redraw is a regression.

## Visual direction

Follow [Grove](design/README.md) and [decision 0004](decisions/0004-grove.md). Evergreen is for people who want traditional controls with a contemporary finish. Borrow the familiar behaviors of earlier desktops while giving Evergreen a consistent identity of its own. Spend design effort on the default experience before adding customization.

- Use solid, neutral dark grays for the menu, taskbar and shell controls. Avoid green casts, wallpaper-derived tints, decorative pine motifs and gratuitous effects. Reserve color for recognizable icons, content, wallpaper and meaningful signals.
- Set **Daybreak** on first login. Preserve a chosen background. Keep the shell readable over both bright and dark images in the [wallpaper collection](design/README.md).
- Use readable system fonts, shared spacing and restrained corners. Align icon centers, label baselines, column edges and control heights. Test on small displays and at fractional scales.
- Differentiate active, focused, pressed, minimized, disabled and attention states. A keyboard focus ring should remain visible on an already active item.
- Keep solid surfaces legible on any wallpaper. Use motion sparingly and let input interrupt it.
- Refine exact shades, dimensions and the final mark within the accepted direction. Use independently created or appropriately licensed assets.

## Scope boundaries

| Design for the first complete desktop | Consider later | Deliberately avoid |
|---|---|---|
| Labeled tasks, separate launchers, tray, clock and menu | A pinned, combined Windows 7-style mode | Automatic grouping that changes the default when space runs out |
| Two-column Grove menu with immediate filtering of menu entries | Refinements to matching and keyboard navigation | Searching user files, recent documents, browsing history or the web from the menu |
| Floating windows, snap, restore, keyboard navigation and workspaces | Rich previews, jump lists or extra layouts | Requiring a full-screen overview for routine switching |
| Settings, notifications, desktop icons and file access, locking, display and service integration | Extension APIs, advanced gestures, HDR or specialist devices | A new application suite or an unbounded plugin system as prerequisites |
| Reliable recovery, compatibility and measurements | Effects that pass the same budgets | A temporary compositor port or a permanent fork by accident |

Dedicated accessibility work is [last on the roadmap](../ROADMAP.md), after release readiness and all other committed work. Ordinary keyboard shortcuts, visual clarity and responsive input are part of the first desktop.

A later taskbar mode should reuse the same underlying window identities and actions. Keep its implementation out of the initial design unless a tested requirement needs it.

## Everyday applications

[Firefox and Google Chrome](COMPATIBILITY.md) are priority applications. Each should launch from the menu, pick up external links, switch between windows, present dialogs on the right display and return from full screen cleanly. Respect browser preferences and the user’s default applications.

Use existing tools for the first complete desktop. Make a chosen terminal easy to launch from day one. A native terminal is the first optional app to consider. A file manager, resource and process viewer, and text editor remain [later possibilities](decisions/0003-shell-platform.md).

## What success looks like

A first-time user can launch, switch, tile, restore and close work without instructions. A keyboard user can reach those same actions, including the tray. A returning user finds familiar controls even after a monitor change or shell restart. On a modest machine, a busy program cannot make the menu hesitate. Every claim has a corresponding [test](QUALITY.md).

The [interaction guide](INTERACTIONS.md) gives working defaults for details that remain open to testing. The [decision register](decisions/README.md) separates these proposals from settled project direction.
