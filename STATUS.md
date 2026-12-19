# Current status and handoff

**2026-12-18 · M1 · Run a real session and recover it**

**S02 · Alt+F4 and guarded private exit passed.** Alt+F4 requests normal close of the focused application. The [private launcher](docs/DEVELOPMENT.md) accepts Ctrl+Super+Escape twice within three seconds. A new prompt cancels exit. [Tests](docs/research/2026-12-18-shortcuts.md) cover focus, cancellation, expiry, cleanup, a frozen panel and native GTK, KWrite and Firefox. GPU rendering ran on the laptop. Input and displays were virtual.

**S01 and R01 are on main.** The [launcher](docs/research/2026-12-18-session.md) restarts a failed panel twice. Losing a core service ends the private session. The [review fixes](docs/research/2026-12-18-review.md) and [focus recovery](docs/research/2026-12-18-recovery.md) remain covered. Watch for River frame timeouts on cold starts. M1 is open.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| S03 | Ready | Move and resize floating windows through River while preserving focus and reachable controls. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Check [recovery](docs/LIMITS.md) after manager replacement and with live task state in M1. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Private integration passed | River still logs an inactive input update on Fcitx dismissal. An earlier missed filter clear has not recurred. Retest both in M1 and on adapter or River updates. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md). Install the prerequisites in [Build and test](docs/DEVELOPMENT.md). From the checkout, run `./scripts/check-session`, `./scripts/check-f04` and `./scripts/check-f01`. Expect sixteen unit tests, nine live session tests, nine live panel tests and one permission test. The session script repeats the panel’s Alt+F4 case. Add `--gtk` to the session script for the tenth session test with an unsaved document. [Prefer real hardware](docs/QUALITY.md) by setting `EVERGREEN_TEST_RENDER_NODE` to the intended GPU render node. Add `--sandbox` to the permission script on a suitable Bubblewrap host. The development guide also gives the commands for a clean Arch VM.

**Next · S03.** The [manager](crates/evergreen-wm/src/main.rs) currently recenters every client during rendering. Keep a floating rectangle per window and handle client requests for interactive move and resize using [River](crates/evergreen-wm/protocols/river-window-management-v1.xml). Test two same-application windows, release, cancellation and closing during a drag on the [private pointer](crates/evergreen-test-support/src/pointer.rs). Only the intended window should change. Recheck focus, the reserved area and both shortcuts.

M1 still needs optional systemd integration, the manager and shell state channel, manager recovery, title bars and baseline measurements. Keep [physical seat checks](docs/QUALITY.md) separate from private GPU runs.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
