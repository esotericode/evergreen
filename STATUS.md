# Current status and handoff

**2026-12-20 · M3 · Make window management predictable**

**H01-F · [New window focus](docs/research/2026-12-20-new-window-focus.md) on `fix/new-window-focus` above W03 at `31f87a8`.** New independent windows come forward and receive typing, including windows opened by a background app. [Decision 0006](docs/decisions/0006-new-window-focus.md) keeps explicit selection for existing windows. The scripted console check passed at 125% with KWrite, Firefox and Chrome.

**W03 · [Drag to snap](docs/research/2026-12-20-snap-preview.md) on `feat/w03-snap-preview`.** Built on W02 at `5711d72`. Drag a title or Super+left drag to the sides or top. Release to place, pull away to continue moving or press Escape to cancel. A delayed restore now keeps the saved position when River repeats the old size.

**W02 · [Keyboard snapping](docs/research/2026-12-20-snapping.md) on `feat/w02-snapping`.** Built on W01 at `4fca9aa`. Super+Left and Super+Right select a half. Super+Down returns to the original floating rectangle. Build the manager and session together for [checkpoint version 7](docs/ARCHITECTURE.md). The panel channel stays at version 9.

**W01 · [Maximize and restore](docs/research/2026-12-20-maximize.md) on `feat/w01-maximize`.** Built on B19 at `723ccb3`. Super+Up maximizes, Super+Down restores and a further press minimizes. Double-click an Evergreen title or pull it down. Escape cancels the pull.

**B19 · [M2 exit review](docs/research/2026-12-20-m2-review.md) passed on `test/b19-m2-exit`.** The taskbar and menu passed on normal and compact outputs. The maintainer tried rapid resizing, moving a minimized task and typing immediately after dismissal on the laptop at 125%. All three worked smoothly. The separate automated check delivered all 40 test keys, half under load. The [rapid resize case](scripts/tests/applications.py) caught the original title stretch and passed on both laptops.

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
| W04 | Next · Fullscreen on one display | Cover the taskbar only while fullscreen. Restore the previous state and focus on exit. |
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
| F04 | Intermittent input failures | Investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Repeat on a dedicated seat when available. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

**W04 · Fullscreen on one display.** Read [M3](ROADMAP.md), the [River fullscreen requests](crates/evergreen-wm/protocols/river-window-management-v1.xml), [window events](crates/evergreen-wm/src/main.rs) and [placement](crates/evergreen-wm/src/geometry.rs). Start with a client fullscreen request and exit in the [live frame tests](crates/evergreen-panel/tests/support/frames.rs). Cover the entire output, then restore the taskbar, correct frame, focus and prior floating, maximized or snapped state. Check F11 and exit in Firefox and Google Chrome. Preserve the floating restore point through both transitions. Keep shared monitor edges for multi-output work.

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md) with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU render node. Use a dedicated account and disposable session for disruptive tests. The primary laptop is also available for development and installing build tools.

- Run `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` as in [CI](.github/workflows/session.yml). Expect 100 unit tests, 61 live session cases (47 without GTK), 24 live panel cases and one permission case. Fourteen panel cases overlap. Add `--sandbox` to the permission check where supported.
- Run `./scripts/check-apps drag-preview` with KWrite. The [slow restore case](docs/research/2026-12-20-snap-preview.md) in the frame tests deliberately misses River’s redraw deadline.
- Repeat [snapping checks](docs/research/2026-12-20-snapping.md) with `./scripts/check-apps snap-firefox` and `./scripts/check-apps snap-chrome`.
- Repeat [placement checks](docs/research/2026-12-20-maximize.md) with `./scripts/check-apps maximize-kwrite`, `maximize-firefox` and `maximize-chrome`.
- Run [`./scripts/check-search`](scripts/check-search) with strace and `./scripts/check-apps search` for the offline timings.
- Run `./scripts/measure-session smoke` for two short sessions and four switches. Run `./scripts/check-apps resize-title` with KWrite to sample the title during rapid resizing. Use [`./scripts/check-apps`](scripts/check-apps) for nine offline cases, including `documents` and `profiles`. Run `./scripts/check-apps walkthrough-firefox` and `./scripts/check-apps walkthrough-chrome` with KWrite and PyGObject. Add `./scripts/check-apps reuse` with KDE System Monitor and KWrite, `./scripts/check-apps tray` with PyGObject and `./scripts/check-apps chrome` with Google Chrome stable. Add `./scripts/check-apps alacritty` and `./scripts/check-apps konsole` where installed. Test the menu separately with `launch-firefox`, `launch-chrome` and `launch-kwrite`. Check quick launch with `quick-dolphin`, `quick-firefox`, `quick-chrome` and `quick-kwrite`.
- Run [`./scripts/check-systemd`](scripts/check-systemd) separately with a [delegated cgroup](docs/research/2026-12-18-systemd.md). Expect one session after repeated starts, deliberate failures, recovery, separate app scopes and clean shutdown.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
