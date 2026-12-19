# Current status and handoff

**2026-12-19 · M2 · Make the bottom bar useful**

**B06 · [Application menu](docs/research/2026-12-19-applications.md) complete.** Press Alt+F1 or click Evergreen. Choose All applications or type a name. Use the arrows, Page Up and Page Down, then Enter. The menu watches for installs and removals. Matching names show desktop IDs. A vanished selection cannot launch another application. The [terminal shortcut](docs/DEVELOPMENT.md) still accepts `term`.

Firefox, Google Chrome and KWrite opened from the menu at 125%, took focus and closed with Alt+F4 on the laptop’s Intel GPU and in software. [A1 and A2](docs/COMPATIBILITY.md) and [Q3](docs/QUALITY.md) remain partial. Tests used virtual outputs and input. Long labels can clip. Activation with existing windows and physical display timing remain open.

[M1](docs/research/2026-12-19-m1-exit.md) covered private development sessions. [Manager recovery](docs/research/2026-12-18-manager-recovery.md) remains opt-in and limited to one replacement after startup with a valid checkpoint. An empty desktop qualifies. The last layout can lag an in-flight change. River or private bus loss still ends the session.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. [Native Q3 checks](docs/research/2026-12-19-applications.md) cover the menu and part of the taskbar.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| B07 | Ready | Add a separate [quick launch](docs/INTERACTIONS.md) area. Keep shortcuts distinct from running tasks on normal and narrow bars. |
| S08 | Baseline recorded | Use the [GPU measurements](docs/research/2026-12-19-measurements.md) before effects. Verify the delay between focus and the active indication on a dedicated display. Check the two panel commits per press. |
| S04-F1 | Low severity · Monitor | [Startup](docs/research/2026-12-19-firefox-startup.md) and [early focus changes](docs/research/2026-12-19-m1-exit.md) can miss River’s deadline. Check on a dedicated display, investigate sustained delays and revisit initial sizing with M3 maximize support. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Repeat [manager and panel recovery](docs/LIMITS.md) with the full M2 taskbar. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Repeat on a dedicated seat when available. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

**Next · B07.** Start in [private session tests](crates/evergreen-session/tests/private.rs) with a disposable shortcut. Reuse the [application catalog](crates/evergreen-panel/src/applications.rs) and [panel](crates/evergreen-panel/src/main.rs). Check that launching twice leaves one shortcut and a separate button per actual window. Exercise keyboard access, unavailable targets, narrow widths and panel replacement. Repeat with the [offline application checks](scripts/check-apps).

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md) with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU render node. Use only disposable sessions.

- Run `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` as in [CI](.github/workflows/session.yml). Expect 52 unit tests, 36 live session cases (32 without GTK), 16 live panel cases and one permission case. Seven panel cases overlap. Add `--sandbox` to the permission check where supported.
- Run `./scripts/measure-session smoke` for two short sessions and four switches. Use [`./scripts/check-apps`](scripts/check-apps) for nine offline cases, including `documents` and `profiles`. Run `./scripts/check-apps chrome` separately with Google Chrome stable. Add `./scripts/check-apps alacritty` and `./scripts/check-apps konsole` where installed. Test the menu separately with `launch-firefox`, `launch-chrome` and `launch-kwrite`.
- Run [`./scripts/check-systemd`](scripts/check-systemd) separately with a [delegated cgroup](docs/research/2026-12-18-systemd.md). Expect one session after repeated starts, deliberate failures, recovery and clean shutdown.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
