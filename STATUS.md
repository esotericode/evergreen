# Current status and handoff

**2026-12-18 · M1 · Run a real session and recover it**

**S05 · Panel recovery and activation passed on one output.** [Labeled task buttons](docs/research/2026-12-18-panel-state.md) follow manager focus. After panel replacement, only surviving windows appear. A blocked reader did not stall Alt+F4. Obsolete requests were rejected. Firefox and KWrite both received focus at 1× and 1.25× and after a panel restart at 1×. The laptop GPU rendered the tests. Display and input were virtual. M1 remains open.

The [launcher](docs/research/2026-12-18-session.md) restarts a failed panel twice. Losing a core service ends the private session. [Guarded exit](docs/research/2026-12-18-shortcuts.md), [floating windows](docs/research/2026-12-18-floating.md), [window frames](docs/research/2026-12-18-frames.md), [review fixes](docs/research/2026-12-18-review.md) and [focus recovery](docs/research/2026-12-18-recovery.md) remain covered. Track [Firefox frame timeouts](docs/research/2026-12-18-frames.md) before M1 exit. Cause and visible impact remain unknown.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| S06 | Ready | Test replacement of the window manager while two disposable clients remain connected to River. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Check [recovery](docs/LIMITS.md) after manager replacement and with live task state in M1. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md). Install the prerequisites in [Build and test](docs/DEVELOPMENT.md). From the checkout, run `./scripts/check-session`, `./scripts/check-f04` and `./scripts/check-f01`. Expect 31 unit tests, ten live session tests, 14 live panel tests and one permission test. The session script repeats five panel cases, including the [blocked reader](crates/evergreen-panel/tests/support/state.rs). Add `--gtk` to cover an unsaved document and client-requested drags for 12 session cases. [Prefer real hardware](docs/QUALITY.md) by setting `EVERGREEN_TEST_RENDER_NODE` to the intended GPU render node. Add `--sandbox` to the permission script on a suitable Bubblewrap host. The development guide also gives the commands for a clean Arch VM.

**Next · S06.** Start with `core_service_loss_stops_session` in the [private tests](crates/evergreen-session/tests/private.rs). Keep the current shutdown fallback. In a separate private test, leave River and two clients running across manager loss. Establish which identities, geometry and focus the replacement can actually recover. Require fresh panel state and reject old actions even if handle numbers repeat. Record any limits in [recovery guidance](docs/LIMITS.md). Run the session and panel checks.

M1 also needs optional systemd integration and first latency, idle and memory measurements. Keep [physical seat checks](docs/QUALITY.md) separate from private GPU runs.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
