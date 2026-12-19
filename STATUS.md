# Current status and handoff

**2026-12-19 · M1 · Run a real session and recover it**

**S07-R1 · Recovery review complete.** [Regression checks](docs/research/2026-12-19-recovery-review.md) cover panel replacement after rescaling or resizing, repeated display changes, task clicks during title updates, empty desktops and compositor failure. The [manual service](docs/research/2026-12-18-systemd.md) and direct launcher share the fixes. Rebuild the launcher and manager together. The private messages changed. M1 remains open.

[Manager recovery](docs/research/2026-12-18-manager-recovery.md) remains opt-in and limited to one replacement after startup with a valid checkpoint. An empty desktop qualifies. The last layout can lag an in-flight change. River or private bus loss still ends the session. Firefox and KWrite survived panel replacement after repeated scale changes on the laptop GPU. Display and input were virtual.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| S08 | Ready | Measure initial input latency, idle activity and proportional memory on the private desktop before adding effects. |
| S04-F1 | Open for reviewer | [Investigate the Firefox startup warnings](docs/research/2026-12-19-frame-timeouts.md) before M1 exit. They persisted on a second launch. Check whether Evergreen adds delay and whether any frames look wrong on a dedicated display. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Repeat [manager and panel recovery](docs/LIMITS.md) with the full M2 taskbar. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md). Install the prerequisites in [Build and test](docs/DEVELOPMENT.md). From the checkout, run `./scripts/check-session`, `./scripts/check-f04` and `./scripts/check-f01`. Expect 37 unit tests, 18 live session tests, 16 live panel tests and one permission test. The session script repeats seven panel cases, including the [reused handle test](crates/evergreen-panel/tests/support/state.rs). Add `--gtk` to cover save prompt recovery and client-requested drags for 21 session cases. [CI](.github/workflows/session.yml) now includes all three scripts. [Prefer real hardware](docs/QUALITY.md) by setting `EVERGREEN_TEST_RENDER_NODE` to the intended GPU render node. Add `--sandbox` to the permission script on a suitable Bubblewrap host. The development guide also gives the commands for a clean Arch VM.

Run [`./scripts/check-systemd`](scripts/check-systemd) separately on a host with a delegated cgroup v2 subtree. Expect one active session after repeated starts, two deliberate failures, successful recovery and clean shutdown. See [S07](docs/research/2026-12-18-systemd.md) for the isolation requirements.

**Next · S08.** Follow the [measurement plan](docs/QUALITY.md). Start with a reproducible private GPU workload that alternates two task buttons. Measure input to focus and visible feedback separately with monotonic timestamps. Label any proxy. Collect at least 100 warm switches across multiple runs and report failures, median, p95 and worst. For idle, settle for two minutes, then sample CPU, wakeups where available and proportional memory for five minutes. Save the command, configuration, scope and results in the repository. Keep physical input and display checks separate.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
