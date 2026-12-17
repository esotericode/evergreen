# Current status and handoff

**2026-12-17 · M0 · Integration planning**

**D03 complete. Next technical work — F01.** The [Grove mockup and five wallpapers](docs/design/README.md) are visual references. The desktop is in planning. There is no Evergreen build, native performance measurement or browser compatibility result yet.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. The software license is GPL-3.0-or-later.
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 and Q7 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| F01 | Next | Test external links and focus with two windows in each browser. Compare native, sandboxed and portal access in a disposable session. |
| F02 | Policy decided, tests pending | Record any unsupported behavior and tested fallbacks for the selected stack. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Setup pending | Document the Arch test environment and validate the Iced layer-shell path, input, scaling and accessibility. |
| F05 | Software license selected, reference provenance recorded | Include license text and package metadata with the first desktop sources. Check package names, artwork terms and release resolutions. |

## Resume here

Read [AGENTS.md](AGENTS.md), inspect `git status --short --branch` and `git log -5 --oneline`, then follow [F01](docs/decisions/0001-compositor.md) and [the browser matrix](docs/COMPATIBILITY.md). Check current stable River against the [historical baseline](docs/research/river-0.5.2.md). Use a private session and disposable browser profiles. Reuse matching evidence.

Write a dated report under `docs/research/`. Identify which window received the link, whether the user saw it and how to recover. Include precise versions, steps, permissions and any blocked tests. Do not treat Chromium as a Google Chrome pass. Update this page and the [evidence log](docs/tracking/LOG.md).

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
