# Current status and handoff

**2026-12-18 · M0 · Verify the River, Rust and Iced integration**

**F01 · Direct access verified, portal coverage partial.** [Live results](docs/research/2026-12-18-permissions.md) cover the Intel GPU, Bubblewrap and Arch VM. River 0.5.2 filtered 27 interfaces on the restricted connection. Ordinary clients could still capture the window and send input. Scripted ScreenCast cancellation, selection, close and requester disconnect worked. Human consent and browser activation remain open. M0 continues.

**F04 · Private integration passed.** [Panel checks](docs/research/2026-12-18-composition.md) remain green. River still logs an inactive input update on Fcitx dismissal. An earlier missed filter clear has not recurred. All displays and input devices were virtual.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Policy decided, limits unresolved | Never raise a guessed window. Test the [proposed recovery UI](docs/INTERACTIONS.md) and track permission limits separately. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Private integration passed | Retest the dismissal diagnostic on adapter or River updates. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md). On the prepared laptop run `../evergreen-dev/test-f01 --sandbox` and `../evergreen-dev/test-f04`. Expect one permission test, six unit tests and both live panel tests to pass. Use `../evergreen-dev/test-vm` for the disposable Arch reference. Use `../evergreen-dev/test-portal` for the separate local experiment after building.

**Next ready work · F02.** Start with the [limitation questions](docs/decisions/0001-compositor.md) and [F01 evidence](docs/research/2026-12-18-permissions.md). Classify each gap, impact, fallback, evidence and retest trigger. Keep the maintainer's activation and client trust decisions separate from untested recovery proposals. Carry blocked browser and consent checks forward explicitly. Update this page and the [log](docs/tracking/LOG.md).

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
