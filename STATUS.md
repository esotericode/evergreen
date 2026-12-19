# Current status and handoff

**2026-12-19 · M2 · Make the bottom bar useful**

**B09 · [Tray registration and recovery](docs/research/2026-12-19-tray.md) verified locally.** A stalled item leaves the launcher responsive. A Qt icon stayed active through a panel restart. Duplicate registrations create one slot. Removed owners leave no stale icon. [Q3](docs/QUALITY.md) remains partial.

**B08 · [Show Desktop](docs/research/2026-12-19-show-desktop.md) verified on one laptop.** Super+D and the far right corner hide and restore windows together. Earlier minimizations and new work survive. The work area matched pixel for pixel after restore and manager replacement. M2 remains open.

**H01 · [First physical runs](docs/research/2026-12-19-physical-console.md) verified on one laptop.** Firefox now opens from a local text login. Cancelling a save prompt after another task closes returns typing to the restored editor. Panel and manager replacement kept Firefox alive. Three sessions returned cleanly to the console. Keep the [manual input checks](docs/QUALITY.md) open.

**B07-R · [Launch and session review](docs/research/2026-12-19-session-review.md) verified locally.** The panel reloads [TOML](docs/DEVELOPMENT.md) and keeps the last valid choices on an invalid edit. New windows leave current typing alone. Select another task explicitly with a click or Super+T. Confirming exit restores minimized windows before close. The optional systemd service launches applications in separate scopes. [A1 and A2](docs/COMPATIBILITY.md) and [Q3](docs/QUALITY.md) remain partial.

[M1](docs/research/2026-12-19-m1-exit.md) covered private development sessions. [Manager recovery](docs/research/2026-12-18-manager-recovery.md) remains opt-in and limited to one replacement after startup with a valid checkpoint. An empty desktop qualifies. The last layout can lag an in-flight change. River or private bus loss still ends the session.

## Project direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. [Native Q3 checks](docs/research/2026-12-19-applications.md) cover the menu and part of the taskbar.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- [Login and locking](docs/research/2026-12-19-login-and-lock.md) are M4 work. Start with the existing display manager and evaluate a separate locker. Development sessions have no working lock.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| H01 | Physical baseline recorded | Repeat [touchpad gestures and rapid resizing](docs/research/2026-12-19-physical-console.md) by hand. Watch for busy DRM commits and visible stalls. |
| B10 | Ready | Reach [hidden tray items](docs/INTERACTIONS.md) by pointer and Super+B. Keep selection stable as owners come and go. |
| S08 | Baseline recorded | Use the [GPU measurements](docs/research/2026-12-19-measurements.md) before effects. Verify the delay between focus and the active indication on a dedicated display. Check the two panel commits per press. |
| S04-F1 | Low severity · Monitor | [Startup](docs/research/2026-12-19-firefox-startup.md) and [early focus changes](docs/research/2026-12-19-m1-exit.md) can miss River’s deadline. Check on a dedicated display, investigate sustained delays and revisit initial sizing with M3 maximize support. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | Repeat [manager and panel recovery](docs/LIMITS.md) with the full M2 taskbar. Test the proposed window chooser with real applications in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Repeat on a dedicated seat when available. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

**Next · B10.** Start from the tested `feat/b09-tray` work. Extend the [tray fixture](crates/evergreen-session/tests/fixtures/tray.py) beyond the inline capacity at 640 logical pixels and at normal width. Replace the [overflow count](crates/evergreen-panel/src/tray.rs) with a focusable expander. Verify pointer access, Super+B, arrows, Enter, Escape, attention changes, owner loss during selection and focus return. Include a stalled provider.

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md) with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU render node. Use a dedicated account and disposable session for disruptive tests. The primary laptop is also available for development and installing build tools.

- Run `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` as in [CI](.github/workflows/session.yml). Expect 67 unit tests, 47 live session cases (41 without GTK), 16 live panel cases and one permission case. Seven panel cases overlap. Add `--sandbox` to the permission check where supported.
- Run `./scripts/measure-session smoke` for two short sessions and four switches. Use [`./scripts/check-apps`](scripts/check-apps) for nine offline cases, including `documents` and `profiles`. Run `./scripts/check-apps chrome` separately with Google Chrome stable. Add `./scripts/check-apps alacritty` and `./scripts/check-apps konsole` where installed. Test the menu separately with `launch-firefox`, `launch-chrome` and `launch-kwrite`. Check quick launch with `quick-dolphin`, `quick-firefox`, `quick-chrome` and `quick-kwrite`.
- Run [`./scripts/check-systemd`](scripts/check-systemd) separately with a [delegated cgroup](docs/research/2026-12-18-systemd.md). Expect one session after repeated starts, deliberate failures, recovery, separate app scopes and clean shutdown.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
