# Current status and handoff

**2026-12-17 · M0 · Verify the River, Rust and Iced integration**

**D04 complete. Next technical work — F04.** The [source review](docs/research/2026-12-17-integration.md) identifies activation and screen-reader risks. The [manager and panel split](docs/decisions/0005-window-manager-and-shell.md) is proposed. There is no Evergreen build, native performance measurement or browser compatibility result yet.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. The software license is GPL-3.0-or-later.
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 and Q7 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| F01 | Source checked, live cases pending | Test native, sandboxed and portal access in isolation. Run [browser activation](docs/COMPATIBILITY.md) when two workspaces and explicit focus are available. Repeat on Evergreen in M3. |
| F02 | Policy decided, limits unresolved | Track focus recovery, permissions and screen-reader gaps. Record blocked cases and test fallbacks before accepting them. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Next | Verify an isolated Arch session, manager support for layer shell, an Iced panel, accessible controls and decoration surfaces. |
| F05 | Software license selected | Include license text and package metadata with the first desktop sources. Resolve documentation and artwork terms, third-party marks, release resolutions and package names separately. |

## Resume here

Read [AGENTS.md](AGENTS.md) and the [F04 steps](docs/ARCHITECTURE.md). In a disposable Arch session record `pacman -Q river`, `rustc +stable -Vv` and `cargo +stable -V`. Confirm the manager supports River layer shell. Verify one Iced panel reserves space once, receives keyboard input and returns focus when dismissed. Test a named button and search field with Orca. Record any missing semantics before adding more controls.

Save versions, build and run commands, observed results and blockers in a dated report under `docs/research/`. Carry forward any [F01 cases](docs/decisions/0001-compositor.md) that need a later milestone. Update this page and the [evidence log](docs/tracking/LOG.md).

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
