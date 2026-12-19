# Current status and handoff

**2026-12-19 · M2 · Make the bottom bar useful**

**S04-R2 · Title alignment fixed.** [Evergreen titles](docs/research/2026-12-19-title-resize.md) are vertically centered and keep a steady baseline during resizing and title changes. The private regression passed at 100% and 125% on Intel and in software. Five KWrite titles were checked on Intel at four scales from 100% to 200%. Physical display testing remains open.

**B02 · Task-button minimize and restore complete.** [Google Chrome, Firefox and KWrite](docs/research/2026-12-19-minimize.md) each kept two matching tasks separate through minimize, panel replacement, restore, close and reopen. Focus moved to the previous visible window and the restored window kept its placement. The checks passed on the Intel GPU and in software with a virtual display and input. [A1 and A2](docs/COMPATIBILITY.md) remain partial.

[M1](docs/research/2026-12-19-m1-exit.md) covered private development sessions. [Manager recovery](docs/research/2026-12-18-manager-recovery.md) remains opt-in and limited to one replacement after startup with a valid checkpoint. An empty desktop qualifies. The last layout can lag an in-flight change. River or private bus loss still ends the session.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| B03 | Next | Add a task menu with normal close and dismissal when its window disappears. Finish the stale action case in [Q1](docs/QUALITY.md). Keyboard task selection and Show Desktop remain for Q2. |
| S08 | Baseline recorded | Use the [GPU measurements](docs/research/2026-12-19-measurements.md) before effects. Verify the delay between focus and the active indication on a dedicated display. Check the two panel commits per press. |
| S04-F1 | Low severity · Monitor | [Startup](docs/research/2026-12-19-firefox-startup.md) and [early focus changes](docs/research/2026-12-19-m1-exit.md) can miss River’s deadline. Check on a dedicated display, investigate sustained delays and revisit initial sizing with M3 maximize support. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Repeat [manager and panel recovery](docs/LIMITS.md) with the full M2 taskbar. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Repeat on a dedicated seat when available. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

**Next · B03.** Start in the [private tests](crates/evergreen-session/tests/private.rs). Open the [task menu](crates/evergreen-panel/src/tasks.rs) for one of two matching windows, close that window independently and reopen it. The menu should disappear and any delayed close must affect neither window. Give close an explicit [request](crates/evergreen-state/src/lib.rs) checked by the [manager](crates/evergreen-wm/src/panel.rs). Verify that a live target gets its normal save prompt and can cancel.

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md) with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU render node. Use only disposable sessions.

- Run `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` as in [CI](.github/workflows/session.yml). Expect 40 unit tests, 23 live session cases (20 without GTK), 16 live panel cases and one permission case. Seven panel cases overlap. Add `--sandbox` to the permission check where supported.
- Run `./scripts/measure-session smoke` for two short sessions and four switches. Use [`./scripts/check-apps`](scripts/check-apps) for nine offline cases, including `documents` and `profiles`. Run `./scripts/check-apps chrome` separately with Google Chrome stable.
- Run [`./scripts/check-systemd`](scripts/check-systemd) separately with a [delegated cgroup](docs/research/2026-12-18-systemd.md). Expect one session after repeated starts, deliberate failures, recovery and clean shutdown.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
