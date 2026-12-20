# 0003 · Shell, platform and application scope

**Accepted** · 2026-12-17 · Maintainer decision · [Register](README.md) · [Roadmap](../../ROADMAP.md)

## What we own

Build a complete, responsive desktop around [upstream River](0001-compositor.md). Evergreen owns the Rust window manager, shared UI controls, taskbar, applications menu, tray host, notifications, desktop surface, control center and session coordination. Integrate existing system providers for authentication, networking, sound, Bluetooth, storage and power. A user should be able to launch, arrange, switch, configure, lock and recover a session before we expand the application suite.

| Decision | What it means for implementation |
|---|---|
| Upstream [Iced](https://docs.rs/iced/latest/iced/) | Use Iced directly and share Evergreen styling, controls and keyboard behavior. Keep window policy independent of rendering. Avoid a toolkit fork, a second shell toolkit or a dependency on libcosmic. |
| Independent shell | Keep GTK, libadwaita and GNOME-specific desktop services out of the required Evergreen UI stack. Preserve compatibility with applications built on GTK, Qt and other toolkits. Applications can bring their own libraries. A GTK file picker may be an optional external provider. Maintain a working [portal configuration](../ARCHITECTURE.md) without it. |
| One repository | Organize project-owned software as one Rust [Cargo workspace](https://doc.rust-lang.org/cargo/reference/workspaces.html) with independently testable components. Follow the [stable update policy](0002-rust-and-updates.md). Create crates as real responsibilities emerge. |
| Arch Linux first | Use an up-to-date Arch installation as the first reference for development, integration and packaging. Record package versions and dates. Keep distro-specific setup out of the core window and shell logic. |
| Init independence | Provide systemd user-session integration and a documented direct session start path. Core behavior must work without a required systemd user manager. Identify any service-specific limitations. |
| TOML settings | A human-readable configuration and the graphical control center share a schema and validation path. Apply graphical changes live. Respect [XDG configuration paths](https://specifications.freedesktop.org/basedir/latest/). Reject invalid edits safely, preserve the last working values and show the error. |
| Application trust | Start with River’s native client trust model. Integrate sandboxing and portals. State the limits on direct access explicitly in [security guidance](../SECURITY.md). |
| Documentation | License original documentation under [CC BY 4.0](../../LICENSE.md). Review the mockup, artwork and third-party material separately. |
| Software license | Use [GPL-3.0-or-later](https://spdx.org/licenses/GPL-3.0-or-later.html) for Evergreen software. Include the license text and consistent package metadata with the first software sources. Track third-party terms and asset provenance independently. |

**D06 · 2026-12-19.** Keep [live reload](../DEVELOPMENT.md) for terminal and quick launch preferences. New settings can read manual edits at startup. Extend automatic reload when a workflow needs it. Graphical edits must preserve unrelated changes on disk.

## Why this combination

The maintainer chose upstream Iced for a custom Rust interface. GTK 4 could supply standard controls but would make GTK a shell dependency. Using libcosmic or maintaining a toolkit fork would add another dependency or release line to track. With upstream Iced we own more of the work on shell surfaces and input. This choice reflects product priorities. No comparative performance result is implied.

[F04](../ARCHITECTURE.md) selected `iced_exwlshell` 0.21.4 as the panel's Wayland adapter with Iced 0.14.0. [Integration checks](../research/2026-12-18-review.md) cover edge reservation, popups, keyboard focus and scaling. Test both crates together on upgrades. The [0.14.0 source review](../research/2026-12-17-integration.md) leaves screen-reader integration unproven. The maintainer deferred that work to [Q7](../QUALITY.md), after release readiness and all other committed work.

## Application priorities

1. **Now** — Integrate existing user-selected applications. Make [Firefox and Google Chrome](../COMPATIBILITY.md) priority workflows throughout development. Provide easy access to a configurable existing terminal, file manager and editor from the first usable session.
2. **First optional application** — Consider an Evergreen graphical terminal after core switching, launching and recovery work. Explore a maintained terminal engine with an Evergreen interface before considering engine development. Test interactive latency, selection, paste, fonts, resizing and shell integration.
3. **Later possibilities** — A file manager, resource and process viewer, basic text editor and other utilities. Promote one only after documenting the unmet user need and maintenance cost.

No new bundled application is a prerequisite for the core milestones. Respect user defaults, avoid duplicate launchers and keep external applications usable even if an Evergreen counterpart ships.

## Change control

These decisions guide future sessions. A failed integration test calls for evidence and a fix or explicit limitation. Only a subsequent maintainer decision changes the chosen stack or promotes a tentative application into required scope. Adapter selection, test fixtures, crate boundaries and implementation details remain engineering work.
