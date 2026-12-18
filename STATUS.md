# Current status and handoff

**2026-12-17 · M0 · Verify the River, Rust and Iced integration**

**D05 complete. Next technical work — F04.** Start the reusable Evergreen window manager and verify one Iced panel on Arch. The [process split](docs/decisions/0005-window-manager-and-shell.md) is proposed. There is no Evergreen build, native performance measurement or browser compatibility result yet.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| F01 | Source checked, live cases pending | Test native, sandboxed and portal access in isolation. Run [browser activation](docs/COMPATIBILITY.md) when two workspaces and explicit focus are available. Repeat on Evergreen in M3. |
| F02 | Policy decided, limits unresolved | Never raise a guessed window. Test the [proposed recovery UI](docs/INTERACTIONS.md) and track permission limits separately. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Next | Test layer shell, reservation, input, focus return and scaling in an isolated Arch session. Test title bars in M1. |
| F05 | Software and documentation licenses selected | Include GPL-3.0-or-later text and metadata with the first desktop sources. Documentation is CC BY 4.0. Review artwork, mockup, third-party marks, resolutions and package names separately. |

## Resume here

Read [AGENTS.md](AGENTS.md) and the [F04 steps](docs/ARCHITECTURE.md). In a disposable Arch session record `pacman -Q river`, `rustc +stable -Vv` and `cargo +stable -V`. Start a single Cargo workspace with the first part of Evergreen’s Rust manager. Bind River layer shell. Verify that one Iced panel reserves space exactly once, accepts typing in a popup, returns focus on Escape and releases the reservation on exit.

Save versions, build and run commands, observed results and blockers in a dated report under `docs/research/`. Carry forward any [F01 cases](docs/decisions/0001-compositor.md) that need a later milestone. Update this page and the [evidence log](docs/tracking/LOG.md).

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
