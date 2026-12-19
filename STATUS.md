# Current status and handoff

**2026-12-18 · M1 · Run a real session and recover it**

**R01 · Review fixes on `fix/review-recovery`.** The panel dismisses on outside clicks and tracks wall time and timezone changes. Live tests now build the manager directly. [Review results](docs/research/2026-12-18-review.md) include the composition race, test changes and remaining warning. Use this branch until the fixes reach `main`.

**S01 ready · Direct private launch and clean shutdown.** M0 has the [development setup](docs/DEVELOPMENT.md), [permission findings](docs/research/2026-12-18-permissions.md), [compatibility limits](docs/LIMITS.md) and [panel results](docs/research/2026-12-18-composition.md) required for the [M0 handoff](ROADMAP.md). Blocked application and hardware checks remain open.

**F02 · Recovery verified in private sessions.** The manager restores a surviving focus target when a window closes under the menu. The panel moves to a remaining output when its display disappears. [Recovery tests](docs/research/2026-12-18-recovery.md) passed on the native Intel GPU, in an Arch container and in a clean Arch VM. Displays and input were virtual.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| S01 | Ready | Start and stop a direct private session. Verify cleanup after success and startup failure. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Repeat the [recovery cases](docs/LIMITS.md) on component failure in M1. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Private integration passed | River still logs an inactive input update on Fcitx dismissal. An earlier missed filter clear has not recurred. Retest both in M1 and on adapter or River updates. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md). Install the prerequisites in [Build and test](docs/DEVELOPMENT.md). From the checkout, run `./scripts/check-f04` and `./scripts/check-f01`. Expect twelve unit tests, eight live panel tests and one permission test to pass. [Prefer real hardware](docs/QUALITY.md) by setting `EVERGREEN_TEST_RENDER_NODE` to the intended GPU render node. Add `--sandbox` to the permission script on a suitable Bubblewrap host. The development guide also gives the commands for a clean Arch VM.

**Next · S01.** Use the [test fixture](crates/evergreen-panel/tests/support/mod.rs) as a reference for isolation and startup order. Add a documented direct launcher and a smoke test for River, the existing manager and the panel in the workspace. A clean checkout should start a private session without systemd, reserve space once, exit on request and leave no child processes or sockets behind. Force a startup failure and check cleanup again. Keep the personal session untouched. Record the commands and results in the [development guide](docs/DEVELOPMENT.md) and [log](docs/tracking/LOG.md).

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
