# Current status and handoff

**2026-12-18 · M1 · Run a real session and recover it**

**S06 · Manager replacement passed in private sessions.** With `--private --recover-manager` the [launcher](docs/research/2026-12-18-manager-recovery.md) makes one attempt using an in-memory layout and River identifiers. The default still shuts down on manager loss. Firefox and KWrite kept their positions and sizes at 1× and 1.25×. Cancelling a restored save prompt returned typing to the document. Stale actions were rejected. The laptop GPU rendered the tests. Display and input were virtual. M1 remains open.

[Panel recovery](docs/research/2026-12-18-panel-state.md), [guarded exit](docs/research/2026-12-18-shortcuts.md), [floating windows](docs/research/2026-12-18-floating.md) and [frames](docs/research/2026-12-18-frames.md) remain covered. The [original failure checks](docs/research/2026-12-18-session.md) still apply without the opt-in flag. Compositor or bus failure ends the session. The last layout can lag a change in progress. Track [Firefox frame timeouts](docs/research/2026-12-18-frames.md) before M1 exit.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| S07 | Ready | Verify optional systemd user integration without duplicate startup or restart loops. Preserve direct launch. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Repeat [manager and panel recovery](docs/LIMITS.md) with the full M2 taskbar. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md). Install the prerequisites in [Build and test](docs/DEVELOPMENT.md). From the checkout, run `./scripts/check-session`, `./scripts/check-f04` and `./scripts/check-f01`. Expect 35 unit tests, 12 live session tests, 15 live panel tests and one permission test. The session script repeats six panel cases, including the [reused handle test](crates/evergreen-panel/tests/support/state.rs). Add `--gtk` to cover save prompt recovery and client-requested drags for 15 session cases. [Prefer real hardware](docs/QUALITY.md) by setting `EVERGREEN_TEST_RENDER_NODE` to the intended GPU render node. Add `--sandbox` to the permission script on a suitable Bubblewrap host. The development guide also gives the commands for a clean Arch VM.

**Next · S07.** Use the [private launcher](crates/evergreen-session/src/main.rs) as the single supervisor. Start by running its documented `--private --smoke` command under a disposable systemd user manager. Verify one reservation, clean shutdown and no duplicate starts. Exercise a panel crash, manager loss and stop with a live client. Keep the personal user manager and login untouched. Recheck the direct path with `./scripts/check-session` and record the isolated setup in [Development](docs/DEVELOPMENT.md).

M1 also needs first latency, idle and memory measurements. Keep [physical seat checks](docs/QUALITY.md) separate from private GPU runs.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
