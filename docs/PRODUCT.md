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
4. **Make a coherent Linux desktop.** Run natively on Wayland. Work with existing GTK, Qt and legacy applications, established desktop standards and assistive technology. Reuse good services. Own the details people touch every day.
5. **Build for the long term.** Maintain one Rust desktop on upstream River. Resolve high-cost uncertainties before writing dependent production code. Keep investigations small and save useful tests, evidence and decisions.
6. **Earn performance claims.** Aim to match or beat GNOME and Plasma on comparable common tasks. Publish the hardware, versions, workload, raw measurements and regressions behind any comparison.

When goals compete, protect user data, secure session state and access to essential controls first. Preserve responsiveness and predictable behavior ahead of decoration. Declining an effect is a valid design choice. Removing keyboard access to save a redraw is a regression.

## Visual direction

Think of the clear light and open space of a forest. The taskbar can carry a restrained evergreen accent against a neutral surface. Give the active window a distinct edge, weight or inset treatment so the state survives grayscale. A little depth can explain which controls press and which surface owns a menu.

- Use original, recognizable icons, readable system fonts, consistent spacing and restrained corners. Test text at large sizes, small displays and fractional scales.
- Differentiate active, focused, pressed, minimized, disabled and attention states. A keyboard focus ring should remain visible on an already active item.
- Keep solid surfaces legible on any wallpaper. Motion can explain a change. Users should be able to interrupt it, reduce it or turn it off without losing information.
- Favor a small set of shared color, spacing and type choices. Validate high contrast, dark and light appearances before multiplying themes.
- Treat the palette and logo as open design work. Historical desktops supply interaction references. Use independently created or appropriately licensed assets.

## Scope boundaries

| Design for the first complete desktop | Consider later | Deliberately avoid |
|---|---|---|
| Labeled tasks, separate launchers, tray, clock and menu | A pinned, combined Windows 7-style mode | Automatic grouping that changes the default when space runs out |
| Floating windows, snap, restore, keyboard navigation and workspaces | Rich previews, jump lists or extra layouts | Requiring a full-screen overview for routine switching |
| Settings, notifications, basic desktop files, locking, display and service integration | Extension APIs, advanced gestures, HDR or specialist devices | A new application suite or an unbounded plugin system as prerequisites |
| Reliable recovery, compatibility, accessibility and measurements | Effects that pass the same budgets | A temporary compositor port or a permanent fork by accident |

A later taskbar mode should reuse the same underlying window identities and actions. Keep its implementation out of the initial design unless a tested requirement needs it.

## Everyday applications

[Firefox and Google Chrome](COMPATIBILITY.md) are priority applications. Each should launch from the menu, pick up external links, switch between windows, present dialogs on the right display and return from full screen cleanly. Respect browser preferences and the user’s default applications.

Use existing tools for the first complete desktop. Make a chosen terminal easy to launch from day one. A native terminal is the first optional app to consider. A file manager, resource and process viewer, and text editor remain [later possibilities](decisions/0003-shell-platform.md).

## What success looks like

A first-time user can launch, switch, tile, restore and close work without instructions. A keyboard user can reach those same actions, including the tray. A returning user finds familiar controls even after a monitor change or shell restart. On a modest machine, a busy program cannot make the menu hesitate. Every claim has a corresponding [test](QUALITY.md).

The [interaction guide](INTERACTIONS.md) gives working defaults for details that remain open to testing. The [decision register](decisions/README.md) separates these proposals from settled project direction.
