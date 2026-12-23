# Evergreen Desktop

**A Wayland desktop for people who like to see their open windows.**

Open three documents in the same editor and get three labeled buttons on the bottom taskbar. Click the document you want. Drag it to the edge to work side by side. Your launchers, tray and clock stay where you left them.

Evergreen takes its name from an idea that has aged well. A desktop should feel familiar, respond immediately and make it easy to return to your work.

> **M4 · Dedicated trial.** On Arch Linux, the [local trial package](docs/research/2026-12-21-trial-entry.md) adds **Evergreen (Trial)** to the login screen for a dedicated `evergreen-trial` account. Keep another desktop available and use copies of non-sensitive files. A failed lock or session crash can still cost unsaved work. For development, [run an isolated session](docs/DEVELOPMENT.md) without installing the desktop.

[Current status and next task](STATUS.md) · [Known limits](docs/LIMITS.md) · [Roadmap](ROADMAP.md)

Evergreen uses **upstream River** as its compositor. The independent window manager and desktop components use **Rust** on the latest stable toolchain. The panel uses **upstream Iced**, with Arch Linux as the first reference platform.

## The planned default desktop

![Grove concept with the two-column menu open above a dark taskbar, against the bright green hills and blue sky of Daybreak](docs/design/grove-daybreak.png)

**Grove** is the design reference. **Daybreak** is the default wallpaper. [Explore the mockup and all five wallpapers](docs/design/README.md).

- One bottom bar with an Evergreen menu, separate quick launch area, a labeled button for each working window, a system tray and a clock.
- A two-column menu with a separate [Settings app](docs/INTERACTIONS.md). Typing filters its entries immediately. Files, browsing history and the web stay out of search.
- Floating windows with clear controls, keyboard switching, edge snapping and predictable restore.
- Neutral dark surfaces, legible text, precise alignment and visible focus. Color comes from wallpaper and familiar application icons.
- A native Wayland session that works well with existing Linux applications and services.

The individual task buttons recall Windows XP, the snapping recalls Windows 7 and the direct controls will feel familiar to MATE users. Evergreen has its own visual identity and aims for one polished default experience.

## In the trial

Open **Start → Settings** for wallpaper, app colors, default applications, quick launch, touchpad tapping, Screen Lock and Power. The speaker beside the clock adjusts the current output. The brightness keys control the built-in display on supported laptops.

Press **Super+L** to lock. Wait for the lock screen, type your password and press Enter. To sign out, hold **Ctrl+Super** and tap **Escape** twice within three seconds. Respond to any save prompts.

## Explore the project

| To understand… | Start here |
|---|---|
| What is worth building and what can wait | [Product direction](docs/PRODUCT.md) |
| Which limitations and fallback behaviors to expect | [Compatibility limits and recovery](docs/LIMITS.md) |
| Where controls belong and why | [Desktop design research](docs/research/2026-12-21-desktop-design.md) and [Start and Settings](docs/decisions/0007-settings-and-start.md) |
| What a click, key press or drag should do | [Interaction guide](docs/INTERACTIONS.md) |
| How the pieces fit together | [Architecture](docs/ARCHITECTURE.md) and [decision records](docs/decisions/README.md) |
| Why River and Rust, and how upgrades work | [Compositor decision](docs/decisions/0001-compositor.md), [Rust and updates](docs/decisions/0002-rust-and-updates.md) and [River evaluation](docs/research/river-0.5.2.md) |
| Which applications come first | [Platform and application scope](docs/decisions/0003-shell-platform.md) and [Firefox and Google Chrome compatibility](docs/COMPATIBILITY.md) |
| What counts as fast, reliable and compatible | [Quality and measurement](docs/QUALITY.md) and [trust boundaries](docs/SECURITY.md) |
| How to pick up work | [Agent instructions](AGENTS.md), [live handoff](STATUS.md) and [progress log](docs/tracking/LOG.md) |

Evergreen is designed for development across successive AI coding sessions. The repository carries the decisions and evidence needed to continue without a private conversation.

Evergreen documentation is licensed under [CC BY 4.0](LICENSE.md). The selected software license is [GPL-3.0-or-later](LICENSE.md). The [mockup, screenshots and artwork](docs/design/README.md) are excluded from both and await separate review.
