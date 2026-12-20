# Current status and handoff

**2026-12-20 · M3 · Make window management predictable**

**W05 · [Dialog focus and stacking](docs/research/2026-12-20-dialog-stacking.md) on `feat/w05-dialog-stacking`.** Select a document or browser to resume its last-used visible dialog. On the built-in display at 125%, KWrite kept both edits across save cancellation and Firefox and Chrome received typing after closing their choosers. Dialogs retain separate buttons because River lacks a reliable blocking hint.

**W04 · Merged via [PR #11](https://github.com/esotericode/evergreen/pull/11) at `5c48a44`.** Both GitHub checks passed. [Fullscreen](docs/research/2026-12-20-fullscreen.md) covers one display. F11 and Super+Down restore the previous placement.

**B19, W01–W03 and H01-F · Merged via [PR #10](https://github.com/esotericode/evergreen/pull/10) at `7d03531`.** Both GitHub checks passed. Main includes the [M2 review](docs/research/2026-12-20-m2-review.md), [maximize](docs/research/2026-12-20-maximize.md), [keyboard snapping](docs/research/2026-12-20-snapping.md), [edge previews](docs/research/2026-12-20-snap-preview.md) and [new window focus](docs/research/2026-12-20-new-window-focus.md). Background apps can interrupt typing by opening a new independent window. [Decision 0006](docs/decisions/0006-new-window-focus.md) keeps explicit selection for existing windows. Keep the manager and session together for checkpoint version 7. The panel channel stays at version 9.

**B16–B18 · Merged via [PR #9](https://github.com/esotericode/evergreen/pull/9) at `5022f28`.** [Application reuse](docs/research/2026-12-19-application-reuse.md), [minimized tasks and recovery](docs/research/2026-12-20-taskbar-walkthrough.md) and [sharp first menu frames](docs/research/2026-12-20-menu-scale.md) are on main. Both GitHub checks passed. Retest without the [temporary Wayland override](vendor/README.md) on adapter upgrades. The [live test helper](crates/evergreen-test-support/src/lib.rs) follows the active Cargo checkout.

[Task order](docs/research/2026-12-19-task-order.md) survives panel and manager replacement. Use Super+T for [crowded taskbars](docs/research/2026-12-19-task-overflow.md), Super+B for [hidden tray items](docs/research/2026-12-19-tray-expander.md) and Super+D for [Show Desktop](docs/research/2026-12-19-show-desktop.md). Left-to-right remains the default. Set `EVERGREEN_TEST_RTL=1` for the [mirrored preview](docs/research/2026-12-19-mirrored-layout.md). The [session review](docs/research/2026-12-19-session-review.md) covers live preferences and the earlier launch behavior. See the [log](docs/tracking/LOG.md) for earlier merges.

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
| H01-F | Verified · Single display | [Launch checks](crates/evergreen-session/tests/private.rs) cover stacking and typing without a click. Watch for interruptions from background apps. |
| W06 | Next · Alt+Tab | Cycle in either direction. Confirm on Alt release and cancel with Escape. Keep focus on the original window until commitment. |
| W05 | Verified · Single display | [Dialog checks](docs/research/2026-12-20-dialog-stacking.md) cover task selection, stacking, cancellation and a vanished parent. Automated Escape needs a standard keymap. Try the built-in keyboard during the next hands-on pass. |
| W04 | Verified · Single display | [Fullscreen checks](docs/research/2026-12-20-fullscreen.md) cover scale, delayed redraw, launcher access and manager replacement. Multi-output placement remains open. |
| W03 | Verified · Single display | [Preview and release](docs/research/2026-12-20-snap-preview.md) with KWrite and both browsers. Try the edge thresholds by hand. |
| W02 | Verified · Single display | [Mixed frames](docs/research/2026-12-20-snapping.md) meet on an odd width. At 200% on the test laptop each browser needs more than a half. |
| W01 | Verified · Single display | [Placement checks](docs/research/2026-12-20-maximize.md) passed with both kinds of frame. Monitor one unexplained Firefox restore timeout at 125%. |
| H01 | [Hands-on baseline passed](docs/research/2026-12-20-m2-review.md) | Try title double-click, pull and Escape by hand. Watch for busy DRM commits, visible jumps and clipped frames. |
| Q3 | Ongoing polish | Keep [search under load](docs/research/2026-12-19-search-under-load.md) and [mirrored layout](docs/research/2026-12-19-mirrored-layout.md) in the next hands-on pass. Very long titles can still clip. |
| B18 | Verified · First menu frame | Repeat the [first-buffer test](docs/research/2026-12-20-menu-scale.md) before removing the local event loop patch. |
| S08 | Baseline recorded | Use the [GPU measurements](docs/research/2026-12-19-measurements.md) before effects. Verify the delay between focus and the active indication on a dedicated display. Check the two panel commits per press. |
| S04-F1 | Low severity · Monitor | [Startup](docs/research/2026-12-19-firefox-startup.md) and [early focus changes](docs/research/2026-12-19-m1-exit.md) can miss River’s deadline. Check on a dedicated display, investigate sustained delays and keep [initial maximize](docs/research/2026-12-20-maximize.md) in startup comparisons. |
| F01 | Partial | Run [browser activation](docs/COMPATIBILITY.md) with two workspaces and explicit selection in M3. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | The [complete bar](docs/research/2026-12-19-task-recovery.md) recovered on one display. Keep [recovery limits](docs/LIMITS.md) visible. Test explicit task selection with both browsers across workspaces in M3. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Track [tray and dismissal timeouts](docs/research/2026-12-20-fullscreen.md) and investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Repeat on a dedicated seat when available. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

**W06 · Alt+Tab.** Start with [shortcut handling](crates/evergreen-wm/src/shortcuts.rs), [focus history](crates/evergreen-wm/src/policy.rs), [dialog order](crates/evergreen-wm/src/stacking.rs) and the [interaction rules](docs/INTERACTIONS.md). Add a three-window case to the [private session tests](crates/evergreen-session/tests/private.rs). Make recent use differ from task order. Check forward and reverse selection, Escape with no focus change, Alt release followed by typing, a selected window closing mid-cycle and a live dialog. Verify the River key release path first. Workspaces follow switching.

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md) with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU render node. Use a dedicated account and disposable session for disruptive tests. The primary laptop is also available for development and installing build tools.

- Run `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` as in [CI](.github/workflows/session.yml). Expect 104 unit tests, 63 live session cases (47 without GTK), 28 live panel cases and one permission case. Eighteen panel cases overlap. Add `--sandbox` to the permission check where supported.
- Run `./scripts/check-apps dialog-firefox` and `./scripts/check-apps dialog-chrome` with KWrite and the GTK portal backend. Expect the chooser and save prompt to return on owner selection. Verify typing after dismissal.
- Run `./scripts/check-apps fullscreen-firefox` and `./scripts/check-apps fullscreen-chrome`. Expect seven returns to the previous placement per browser, with a visible active task and typing in the page.
- Run `./scripts/check-apps drag-preview` with KWrite. The [slow restore case](docs/research/2026-12-20-snap-preview.md) in the frame tests deliberately misses River’s redraw deadline.
- Repeat [snapping checks](docs/research/2026-12-20-snapping.md) with `./scripts/check-apps snap-firefox` and `./scripts/check-apps snap-chrome`.
- Repeat [placement checks](docs/research/2026-12-20-maximize.md) with `./scripts/check-apps maximize-kwrite`, `maximize-firefox` and `maximize-chrome`.
- Run [`./scripts/check-search`](scripts/check-search) with strace and `./scripts/check-apps search` for the offline timings.
- Run `./scripts/measure-session smoke` for two short sessions and four switches. Run `./scripts/check-apps resize-title` with KWrite to sample the title during rapid resizing. Use [`./scripts/check-apps`](scripts/check-apps) for nine offline cases, including `documents` and `profiles`. Run `./scripts/check-apps walkthrough-firefox` and `./scripts/check-apps walkthrough-chrome` with KWrite and PyGObject. Add `./scripts/check-apps reuse` with KDE System Monitor and KWrite, `./scripts/check-apps tray` with PyGObject and `./scripts/check-apps chrome` with Google Chrome stable. Add `./scripts/check-apps alacritty` and `./scripts/check-apps konsole` where installed. Test the menu separately with `launch-firefox`, `launch-chrome` and `launch-kwrite`. Check quick launch with `quick-dolphin`, `quick-firefox`, `quick-chrome` and `quick-kwrite`.
- Run [`./scripts/check-systemd`](scripts/check-systemd) separately with a [delegated cgroup](docs/research/2026-12-18-systemd.md). Expect one session after repeated starts, deliberate failures, recovery, separate app scopes and clean shutdown.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
