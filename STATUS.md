# Current status and handoff

**2026-12-18 · M1 · Run a real session and recover it**

**S01 · Private launch and panel recovery passed.** The [launcher](crates/evergreen-session/src/main.rs) starts River, the manager and the panel directly. Two panel restarts are allowed. A third crash or loss of a core service stops the private session and its clients. [Session results](docs/research/2026-12-18-session.md) cover the native Intel GPU, Arch container and clean VM. Native GTK and Qt checks used virtual displays and input. D-Bus helpers now inherit the private display. River reported GTK frame timeouts with a cold Mesa shader cache. Three paired runs were clear on reuse.

**R01 · Merged to main in `50c1862`.** The [review fixes](docs/research/2026-12-18-review.md) cover outside clicks, clock updates, composition and test reliability. [Earlier recovery tests](docs/research/2026-12-18-recovery.md) cover focus history and display removal. M1 remains open.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| S02 | Ready | Request normal close from the keyboard and provide a safe exit shortcut in a private session. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Check [recovery](docs/LIMITS.md) after manager replacement and with live task state in M1. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Private integration passed | River still logs an inactive input update on Fcitx dismissal. An earlier missed filter clear has not recurred. Retest both in M1 and on adapter or River updates. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md). Install the prerequisites in [Build and test](docs/DEVELOPMENT.md). From the checkout, run `./scripts/check-session`, `./scripts/check-f04` and `./scripts/check-f01`. Expect fourteen unit tests, seven live session tests, eight live panel tests and one permission test to pass. [Prefer real hardware](docs/QUALITY.md) by setting `EVERGREEN_TEST_RENDER_NODE` to the intended GPU render node. Add `--sandbox` to the permission script on a suitable Bubblewrap host. The development guide also gives the commands for a clean Arch VM.

**Next · S02.** Add [Alt + F4](docs/INTERACTIONS.md) and a separate safe exit shortcut to the [manager](crates/evergreen-wm/src/main.rs) and [private launcher](crates/evergreen-session/src/main.rs). Extend the [live cases](crates/evergreen-session/tests/private.rs). Verify that normal close reaches only the focused application, cancelling an unsaved-document prompt preserves focus and deliberate session exit works with the menu open and leaves no children. Keep testing on disposable outputs until safe exit and recovery work.

M1 also needs move and resize, optional systemd integration, the manager and shell state channel, title bars and baseline measurements. See the [milestone exit criteria](ROADMAP.md).

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
