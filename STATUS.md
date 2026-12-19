# Current status and handoff

**2026-12-18 · M1 · Run a real session and recover it**

**S04 · Window frames passed on one output.** Evergreen draws the title, resize edges and close button for windows that request a desktop frame or declare no preference. Other windows keep their own frames. [S04 results](docs/research/2026-12-18-frames.md) include live preference changes, 1× and 1.25×, KWrite and Firefox side by side and a panel restart. The Intel GPU rendered private sessions. Displays and input were virtual. M1 remains open.

**S01–S03 and R01 are on main.** The [launcher](docs/research/2026-12-18-session.md) restarts a failed panel twice. Losing a core service ends the private session. [Close and guarded exit](docs/research/2026-12-18-shortcuts.md), [floating windows](docs/research/2026-12-18-floating.md), [review fixes](docs/research/2026-12-18-review.md) and [focus recovery](docs/research/2026-12-18-recovery.md) remain covered. Watch for River frame timeouts with Firefox.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| S05 | Ready | Connect the manager and panel with a private state channel and test recovery and stale action rejection. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Check [recovery](docs/LIMITS.md) after manager replacement and with live task state in M1. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md). Install the prerequisites in [Build and test](docs/DEVELOPMENT.md). From the checkout, run `./scripts/check-session`, `./scripts/check-f04` and `./scripts/check-f01`. Expect 27 unit tests, nine live session tests, 13 live panel tests and one permission test. The session script repeats four panel cases, including the [frame comparison](crates/evergreen-panel/tests/support/frames.rs). Add `--gtk` to cover an unsaved document and client-requested drags for 11 session cases. [Prefer real hardware](docs/QUALITY.md) by setting `EVERGREEN_TEST_RENDER_NODE` to the intended GPU render node. Add `--sandbox` to the permission script on a suitable Bubblewrap host. The development guide also gives the commands for a clean Arch VM.

**Next · S05.** Follow [proposal 0005](docs/decisions/0005-window-manager-and-shell.md). Start with a versioned, session-owned channel in the [launcher](crates/evergreen-session/src/main.rs). Have the manager provide an initial window snapshot followed by ordered updates. Extend the [private tests](crates/evergreen-session/tests/private.rs) with two same-title windows, a panel restart and a close while disconnected. The new panel must receive current state. A stale action must leave the surviving window untouched. Check that applications inherit no channel endpoints and a blocked reader cannot stall River. Run the session and panel scripts.

M1 also needs optional systemd integration, manager recovery and baseline measurements. Keep [physical seat checks](docs/QUALITY.md) separate from private GPU runs.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
