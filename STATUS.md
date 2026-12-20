# Current status and handoff

**2026-12-20 · M2 · Make the bottom bar useful**

**B18 · [First menu frame](docs/research/2026-12-20-menu-scale.md) verified on `fix/b18-first-menu-frame`.** The first menu buffer matched the target size on all 30 release opens. All 20 sampled headings on the laptop matched the settled text. A [temporary event loop patch](vendor/README.md) uses the live layer scale on the same output. Recheck upstream on adapter updates. Both physical browser walkthroughs passed with injected input. The [live test helper](crates/evergreen-test-support/src/lib.rs) now follows the checkout running Cargo when target directories are shared. M2 stays open for hands-on checks.

**B17 · [Taskbar walkthrough](docs/research/2026-12-20-taskbar-walkthrough.md) passed with injected input on `test/b17-taskbar-walkthrough`.** Both browsers and two identically named KWrite documents kept the correct keyboard targets across task moves, a stalled tray, Show Desktop and two panel replacements. Single-page lists now show the Enter action and mark minimized tasks. Both walkthroughs passed on the laptop at 125% and 200%. The initial soft frame led to B18.

**B16 · [Application reuse](docs/research/2026-12-19-application-reuse.md) pushed on `test/b16-application-reuse` at `1d0a02d`.** System Monitor answered all eight relaunches and stayed in the background. KWrite kept typing focus. The original task still worked after minimization and two panel replacements. Both physical runs used injected input. The offline case passed with Intel and software rendering. M2 remains open.

**B12–B15 and D06 · Merged via [PR #8](https://github.com/esotericode/evergreen/pull/8) at `481a7d1`.** [Search](docs/research/2026-12-19-search-under-load.md), [mirrored layout](docs/research/2026-12-19-mirrored-layout.md), [duplicate tasks](docs/research/2026-12-19-task-recovery.md) and [task order](docs/research/2026-12-19-task-order.md) are on main. Drag a task or use Super+T, Shift+F10 and Move left or Move right. Order survives panel and manager replacement. Left-to-right remains the default. Set `EVERGREEN_TEST_RTL=1` for the mirrored preview. See the [priorities](ROADMAP.md).

**Q3-R · [Close prompts and keyboard return](docs/research/2026-12-19-close-focus.md) merged via [PR #7](https://github.com/esotericode/evergreen/pull/7) at `3369815`.** Post-merge checks passed. The manager can focus a save prompt before another application finishes closing. Tested both exit and closing an inactive task on the physical display with injected input. The tests now wait for keyboard focus to return before sending a key. Typing during that transition under load remains a manual check.

**Q3 · [First polish check-in](docs/research/2026-12-19-first-polish.md) merged via [PR #6](https://github.com/esotericode/evergreen/pull/6) at `dc407e3`.** Alt+F1 opens the revised menu. Try the shortcuts guide and Show desktop or Restore windows. The launcher and tray now keep the same group of tasks in view. Tested on the physical display at 100%, 125% and 300% using virtual input. M2 and [Q3](docs/QUALITY.md) remain open.

**B11 · [Crowded taskbars](docs/research/2026-12-19-task-overflow.md) merged via [PR #5](https://github.com/esotericode/evergreen/pull/5) at `1d7fd86`.** Click the count or press Super+T to reach every task. PR and post-merge checks passed. Very long titles can still clip.

**B10 · [Hidden tray items](docs/research/2026-12-19-tray-expander.md) merged into main at `6a1ac58`.** Use the chevron or Super+B. The [watcher](docs/research/2026-12-19-tray.md) tolerates stalled items and owners can re-register after panel replacement. The post-merge keyboard check passed on retry. B11 checks both clients for a single sent key.

**B08 · [Show Desktop](docs/research/2026-12-19-show-desktop.md) verified on one laptop.** Super+D and the corner beside the clock hide and restore windows together. Earlier minimizations and new work survive. The work area matched pixel for pixel after restore and manager replacement. M2 remains open.

**H01 · [First physical runs](docs/research/2026-12-19-physical-console.md) verified on one laptop.** Firefox now opens from a local text login. Cancelling a save prompt after another task closes returns typing to the restored editor. Panel and manager replacement kept Firefox alive. Three sessions returned cleanly to the console. Keep the [manual input checks](docs/QUALITY.md) open.

**B07-R · [Launch and session review](docs/research/2026-12-19-session-review.md) verified locally.** The panel reloads [TOML](docs/DEVELOPMENT.md) and keeps the last valid choices on an invalid edit. New windows leave current typing alone. Select another task explicitly with a click or Super+T. Confirming exit restores minimized windows before close. The optional systemd service launches applications in separate scopes. [A1 and A2](docs/COMPATIBILITY.md) and [Q3](docs/QUALITY.md) remain partial.

[M1](docs/research/2026-12-19-m1-exit.md) covered private development sessions. [Manager recovery](docs/research/2026-12-18-manager-recovery.md) remains opt-in and limited to one replacement after startup with a valid checkpoint. An empty desktop qualifies. The last layout can lag an in-flight change. River or private bus loss still ends the session.

## Project direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live graphical settings backed by TOML, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. [Native Q3 checks](docs/research/2026-12-19-applications.md) cover the menu and part of the taskbar.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- [Login and locking](docs/research/2026-12-19-login-and-lock.md) are M4 work. Start with the existing display manager and evaluate a separate locker. Development sessions have no working lock.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| H01 | Physical baseline recorded | Repeat [touchpad gestures and rapid resizing](docs/research/2026-12-19-physical-console.md) by hand. Watch for busy DRM commits and visible stalls. |
| Q3 | [First polish pass](docs/research/2026-12-19-first-polish.md) merged · [focus fixes](docs/research/2026-12-19-close-focus.md) merged | Repeat [search under load](docs/research/2026-12-19-search-under-load.md) and [mirrored layout](docs/research/2026-12-19-mirrored-layout.md) with manual input on the physical display. |
| B17 | Automated checks passed | Repeat [the short manual checks](docs/research/2026-12-20-taskbar-walkthrough.md) with a touchpad and keyboard. |
| B18 | Confirmed · First menu frame | [Trace](docs/research/2026-12-20-menu-scale.md) shows a 1× buffer before the display scale arrives. Check a sharp first frame without delaying input. |
| S08 | Baseline recorded | Use the [GPU measurements](docs/research/2026-12-19-measurements.md) before effects. Verify the delay between focus and the active indication on a dedicated display. Check the two panel commits per press. |
| S04-F1 | Low severity · Monitor | [Startup](docs/research/2026-12-19-firefox-startup.md) and [early focus changes](docs/research/2026-12-19-m1-exit.md) can miss River’s deadline. Check on a dedicated display, investigate sustained delays and revisit initial sizing with M3 maximize support. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | The [complete bar](docs/research/2026-12-19-task-recovery.md) recovered on one display. Keep [recovery limits](docs/LIMITS.md) visible. Test explicit task selection with both browsers across workspaces in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Repeat on a dedicated seat when available. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

**B19 · M2 exit review.** Check [Q1–Q3](docs/QUALITY.md) and [browser identity and recovery](docs/COMPATIBILITY.md) against the [exit criteria](ROADMAP.md) at both widths. Repeat the [walkthrough](docs/research/2026-12-20-taskbar-walkthrough.md) with physical input on the [dedicated laptop](docs/DEVELOPMENT.md). Check rapid resizing, dragging a minimized task, and the first key after dismissing search under load. Expect sharp text, stable order and the intended typing target. Keep unobserved hands-on cases separate from automated passes.

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md) with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU render node. Use a dedicated account and disposable session for disruptive tests. The primary laptop is also available for development and installing build tools.

- Run `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` as in [CI](.github/workflows/session.yml). Expect 85 unit tests, 58 live session cases (44 without GTK), 17 live panel cases and one permission case. Seven panel cases overlap. Add `--sandbox` to the permission check where supported.
- Run [`./scripts/check-search`](scripts/check-search) with strace and `./scripts/check-apps search` for the offline timings.
- Run `./scripts/measure-session smoke` for two short sessions and four switches. Use [`./scripts/check-apps`](scripts/check-apps) for nine offline cases, including `documents` and `profiles`. Run `./scripts/check-apps walkthrough-firefox` and `./scripts/check-apps walkthrough-chrome` with KWrite and PyGObject. Add `./scripts/check-apps reuse` with KDE System Monitor and KWrite, `./scripts/check-apps tray` with PyGObject and `./scripts/check-apps chrome` with Google Chrome stable. Add `./scripts/check-apps alacritty` and `./scripts/check-apps konsole` where installed. Test the menu separately with `launch-firefox`, `launch-chrome` and `launch-kwrite`. Check quick launch with `quick-dolphin`, `quick-firefox`, `quick-chrome` and `quick-kwrite`.
- Run [`./scripts/check-systemd`](scripts/check-systemd) separately with a [delegated cgroup](docs/research/2026-12-18-systemd.md). Expect one session after repeated starts, deliberate failures, recovery, separate app scopes and clean shutdown.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
