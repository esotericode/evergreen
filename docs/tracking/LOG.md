# Progress and evidence log

[Current handoff](../../STATUS.md) · [Roadmap](../../ROADMAP.md) · [Agent instructions](../../AGENTS.md)

Append dated entries in chronological order. Keep the current handoff in STATUS. Use this file for the reason and evidence behind changes. Link longer findings. Preserve other entries when work overlaps. Correct mistakes with a dated note. If the log grows large, move completed milestones into linked archives and retain the most recent handoff here.

## Entry template

```markdown
### YYYY-MM-DD · Work ID · Short outcome

- State — In progress, blocked, partial or complete. State what changed and where.
- Evidence — Safe command or manual steps, environment, result and link to tests or report.
- Remaining — Failed or unrun checks, exact blocker and relevant assumption or decision.
- Resume — Next action, path and expected result. Identify uncommitted work or a separate branch if relevant.
```

Use a second entry for additional work on the same ID. Evidence should let another agent distinguish a completed task from a promising experiment.

## M0 · Verify the River, Rust and Iced integration

### 2026-12-17 · R00 · River baseline

- State — Complete as a preliminary evaluation. The [report](../research/river-0.5.2.md) and [registry comparison](../research/wayland-interfaces.csv) preserve the findings from an earlier isolated investigation.
- Evidence — Tested River 0.5.2 on two virtual outputs with an independent manager. Window identifiers survived manager replacement. The synthetic activation request left the target inactive. Direct capture worked. Compared five advertised interface lists covering 96 names.
- Remaining — No full desktop, physical hardware, application-pair or portal validation. No measurement of Evergreen performance. The prior test executables and private environment are outside the repository.
- Resume — Reuse these findings in [F01](../decisions/0001-compositor.md). Close the evidence gaps before deciding which tradeoffs to accept.

### 2026-12-17 · D01 · Establish project guidance

- State — Complete for the initial documentation. Added project direction, proposed interactions and architecture, roadmap, quality and trust guidance, decision register, agent instructions, pull request checklist and live handoff.
- Evidence — Checked relative links, Markdown structure, roadmap and case references, and registry totals. Confirmed the two River-specific questions remain open in [0001](../decisions/0001-compositor.md). This was a documentation change.
- Remaining — No software build or runtime tests apply. Toolchain, licensing, supported platforms and benchmark budgets remain unsettled.
- Resume — Start F01 from [STATUS](../../STATUS.md). Add the dated evidence report and update the live queue.

### 2026-12-17 · F03 · Confirm River, Rust and stable upgrades

- State — Foundation decision complete. The maintainer selected upstream River, Rust across Evergreen, the latest stable Rust toolchain and a preference for current dependencies. [0001](../decisions/0001-compositor.md) and [0002](../decisions/0002-rust-and-updates.md) supersede the earlier uncertainty. Updated the register, roadmap, architecture, product guide, agent instructions, README and handoff.
- Evidence — Documentation review against the maintainer decision, Markdown and link checks, and a check for stale candidate language in active guidance. The earlier River report is preserved at its original versions.
- Remaining — Application trust and licensing are open. F03 records a decision. It does not certify application support or a working build. No implementation or new runtime tests were undertaken.
- Resume — [STATUS](../../STATUS.md) lists the remaining questions. Record the answers as they arrive, then resume F01 compatibility work when directed.

### 2026-12-17 · D02 · Set the shell stack and first application priorities

- State — Planning decisions complete. [0003](../decisions/0003-shell-platform.md) records upstream Iced, independent widgets, TOML, one Cargo workspace, Arch first, optional systemd integration, the initial trust policy and GPL-3.0-or-later for software. Updated the agent guide, handoff, roadmap and design documents. Existing applications come first. The terminal is a possibility, not a release dependency.
- Evidence — Checked Markdown, relative links, decision consistency and [A1 and A2](../COMPATIBILITY.md) references across the roadmap and quality guide. Preserved the versioned River report and original registry comparison.
- Remaining — No runtime or browser tests were run in this documentation change. License text and metadata are due with the first software sources. Adapter and accessibility validation remain F04 work.
- Resume — [F01](../../STATUS.md) tests Firefox and Google Chrome independently and records focus, native access and mediation behavior.

### 2026-12-17 · D03 · Adopt Grove and Daybreak

- State — Complete for design guidance. [0004](../decisions/0004-grove.md) records the neutral dark Grove shell, Daybreak default and menu-only search. Added the [offline study, previews and five original wallpapers](../design/README.md). Reconciled the README, agent instructions, product, interaction, architecture, security and quality guides, roadmap, register and handoff.
- Evidence — Compared the original PNGs with the repository copies. Opened the mockup offline in Google Chrome 156.0.8078.79 at widths of 1280, 1024, 736 and 320 pixels. Checked menu and taskbar text fit, application, place and lock results, no matches for sample filenames or a URL, Escape and All applications. Observed no remote requests. Checked Markdown rendering, links, tables, image paths and Git whitespace.
- Remaining — This study simulates the desktop. Native Q3 and Q7, performance, accessibility and real browser workflows remain untested. Review release artwork terms and resolution under F05.
- Resume — Continue [F01](../../STATUS.md) with two real windows in each [priority browser](../COMPATIBILITY.md). Record external-link delivery, visibility and recovery on the tested River version.

### 2026-12-17 · D04 · Reconcile integration prerequisites and acceptance checks

- State — Documentation review complete. Updated the roadmap, handoff, quality, compatibility, architecture, security and interaction guides. Clarified [activation](../decisions/0001-compositor.md), [Iced integration](../decisions/0003-shell-platform.md) and [license scope](../../LICENSE.md). [0005](../decisions/0005-window-manager-and-shell.md) is a proposal.
- Evidence — [Source checks and retained observations](../research/2026-12-17-integration.md) compare River 0.5.2 and the inspected development commit, the 0.14.0 Iced crates and draft accessibility work. Compared the trace and display values to the original isolated logs. Checked Markdown rendering, links, milestone and case references and Git whitespace.
- Remaining — No native implementation or new live session tests. F01 needs a capable manager for cross-workspace links and isolated clients for permissions. Retest on Evergreen in M3 and M4. Screen-reader access remains required. Documentation and artwork licensing remain open under F05.
- Resume — Start [F04](../../STATUS.md) on disposable Arch. Record panel placement, focus and real accessibility results. Track any blocked case with its prerequisite and next test.

### 2026-12-17 · D05 · Set priorities and resolve the follow-up review

- State — Documentation complete. The maintainer deferred dedicated accessibility work until after M0–M5 and all other committed work. This supersedes the earlier F04 and release requirements. Updated agent guidance, roadmap, decisions, product, architecture, interactions, browser tests and [quality cases](../QUALITY.md). [Documentation is CC BY 4.0](../../LICENSE.md). The mockup and artwork remain outside the grant.
- Evidence — Checked the pinned River filter, key notification and window menu sources, [portal options](../ARCHITECTURE.md), [Orca command and widget checks](../research/2026-12-17-integration.md) and license references. Verified Markdown rendering, tables, links, case IDs, decision states, historical evidence and Git whitespace.
- Remaining — No desktop build or live session tests. [Choose window…](../INTERACTIONS.md), the [surface ownership proposal](../decisions/0005-window-manager-and-shell.md) and the LXQt file picker need testing. Review artwork and third-party terms separately under F05.
- Resume — Start [F04](../../STATUS.md) in a disposable Arch session with the lasting Evergreen manager and an Iced panel. Check reservation, input, scaling and focus return. Verify desktop-drawn title bars in M1.

### 2026-12-18 · F04 · Prepare the Arch development environment

- State — Partial on local `main`. Updated [STATUS](../../STATUS.md), this log and the [environment report](../research/2026-12-18-arch-environment.md). The Arch root, scripts and build probe live outside the checkout.
- Evidence — `../evergreen-dev/check` passed offline. The Iced probe built and completed Wayland round trips at 100% and 125%. Verified session cleanup for successful and failing commands. The report records versions, isolation and limits.
- Remaining — No native manager or panel exists. The container shares a host kernel. Reference integration, popup input, focus, reservations and browser and permission cases remain open. [0005](../decisions/0005-window-manager-and-shell.md) is still proposed.
- Resume — Follow the [F04 steps](../ARCHITECTURE.md). Start the production workspace, bind River layer shell in the manager and measure the work area with and without one Iced panel.

### 2026-12-18 · F04 · Verify native Intel rendering on the development laptop

- State — Partial on local `main`. Updated [STATUS](../../STATUS.md), [quality guidance](../QUALITY.md), this log and the [native GPU report](../research/2026-12-18-native-gpu.md). The host runner and Rust probes live beside the checkout.
- Evidence — `../evergreen-dev/check-gpu` passed three consecutive runs with Intel GLES2 in River and Vulkan in Iced. Verified scale changes, disabling and re-enabling a virtual output, GPU counters, clean exit and failure handling. The Arch comparison passed.
- Remaining — No physical scanout, real input, live panel, power or latency results. The Iced widget was rendered offscreen. No stack decision changed.
- Resume — Run the native check first on this laptop. Build the [F04 manager](../ARCHITECTURE.md) and map an Iced panel. Test the physical session after safe exit and recovery are available.

### 2026-12-18 · F04 · Start the manager and panel, prefer real hardware

- State — Partial on local `main`, uncommitted. Recorded the maintainer's hardware preference in [quality](../QUALITY.md) and [agent guidance](../../AGENTS.md). Added the workspace, lockfile, software license, River protocol descriptions, manager, Iced panel and [integration test](../../crates/evergreen-panel/tests/river.rs). Updated the README, licensing, architecture, [development guide](../DEVELOPMENT.md) and status.
- Evidence — [Panel report](../research/2026-12-18-panel.md) records the native GPU and container runs. The [F04 script](../../scripts/check-f04) passed formatting, Clippy, build, six unit tests and the isolated session test on both paths. Native preview also confirmed normal panel exit. Checked documentation links and whitespace.
- Remaining — Real input methods, physical devices, a disposable Arch reference run and F01 permission and browser tests remain open. The [process split](../decisions/0005-window-manager-and-shell.md) still needs M1 recovery and state channel evidence.
- Resume — Run the checks from [STATUS](../../STATUS.md). Exercise composing, committing and cancelling text in the menu and verify focus returns to the original client.

### 2026-12-18 · F04 · Keep search focused and verify composition in an Arch VM

- State — Private integration passed on `main` with a known diagnostic. Pushed the initial manager and panel in `547afbf`. Fixed the [panel](../../crates/evergreen-panel/src/main.rs) losing search focus on Escape. Extended the [River tests](../../crates/evergreen-panel/tests/river.rs) and [check script](../../scripts/check-f04) with a private Fcitx profile, cancellation, repeat queries, reopening and client key counts. Updated status, architecture, interaction rules and the [development guide](../DEVELOPMENT.md).
- Evidence — [Composition report](../research/2026-12-18-composition.md) records the regression before the fix, native GPU preview, Arch VM and container runs. Formatting, Clippy, the locked build, six unit tests and both live cases passed on all three paths. Checked relative links and whitespace.
- Remaining — River logged an inactive text input update when the menu closed. An earlier VM run missed a filter clear. The final test passed repeated runs. Retest on adapter or River changes and before M1 integration. Physical input and scanout await safe exit and recovery. No change to the [proposed process split](../decisions/0005-window-manager-and-shell.md).
- Resume — Run `../evergreen-dev/test-f04` on the prepared laptop. Continue F01 with the isolated client comparison in [STATUS](../../STATUS.md). Record observed access separately from interface visibility.

### 2026-12-18 · F01 · Compare direct, restricted and portal access

- State — Partial on `main`. Added a [permission test](../../crates/evergreen-panel/tests/permissions.rs), [shared session fixture](../../crates/evergreen-panel/tests/support/mod.rs), test-only protocol dependency and [runner](../../scripts/check-f01). Updated the [development guide](../DEVELOPMENT.md), [trust guidance](../SECURITY.md) and status.
- Evidence — The [report](../research/2026-12-18-permissions.md) and [registry comparison](../research/2026-12-18-river-context.csv) cover the native GPU, restricted Bubblewrap clients, Arch container and fresh VM. The F04 suite passed on all three render environments. The separate local portal probe verified scripted cancellation, selected output, close and disconnect in three native runs. Checked links and whitespace.
- Remaining — One initial portal setup crashed without GPU access. A static output produced no frame before timeout. The successful runs needed GPU access and synthetic redraws. Interactive consent, mediated input and an application sandbox remain open for M4. Browser activation needs two workspaces and explicit selection in M3. [Decision 0001](../decisions/0001-compositor.md) stands.
- Resume — Run the checks in [STATUS](../../STATUS.md). Start F02 by classifying the compatibility limits and retest conditions. Keep requested and observed behavior separate.

### 2026-12-18 · F02 · Recover focus and keep the bar after display removal

- State — M0 compatibility review complete on `main`. Recorded [limits and retests](../LIMITS.md). Changed the [manager](../../crates/evergreen-wm/src/main.rs) and [focus policy](../../crates/evergreen-wm/src/policy.rs) to restore surviving targets. The [panel](../../crates/evergreen-panel/src/main.rs) now follows output changes. Extended the [session fixture](../../crates/evergreen-panel/tests/support/mod.rs) and [River tests](../../crates/evergreen-panel/tests/river.rs). Updated the README, interactions, decision register, development guide and status.
- Evidence — The [recovery report](../research/2026-12-18-recovery.md) covers both reproduced failures, native GTK and Qt probes and the earlier VM pointer timeout. After synchronizing on client pointer delivery, the [development checks](../DEVELOPMENT.md) passed on the Intel GPU, Arch container and clean Arch VM. All ten unit tests, six live tests and the F01 permission comparison passed. Checked documentation links, tables, fences and whitespace.
- Remaining — The Fcitx diagnostic persists. Physical input and dock testing await a safe dedicated session. Browser activation needs workspaces and explicit selection in M3. Full portal checks need an interactive provider and packaged sandbox in M4. F05 remains due before distribution. [Upstream River](../decisions/0001-compositor.md) stands and the [process split](../decisions/0005-window-manager-and-shell.md) still needs M1 evidence.
- Resume — Start S01 in [STATUS](../../STATUS.md). Launch the existing components directly in a private session and verify cleanup on shutdown and startup failure.

### 2026-12-18 · R01 · Check the review against the current panel and manager

- State — Fixed outside clicks and search focus in the [panel](../../crates/evergreen-panel/src/main.rs), added an event-driven [clock](../../crates/evergreen-panel/src/clock.rs) and updated Cargo dependencies on `fix/review-recovery` from `dbe97aa`. Updated the [River cases](../../crates/evergreen-panel/tests/river.rs), [manager build](../../crates/evergreen-panel/tests/support/mod.rs), [sandbox window lifetime](../../crates/evergreen-panel/tests/permissions.rs), check scripts, architecture, development guide and status. The previous focus-history fix already covered window closure.
- Evidence — The [review report](../research/2026-12-18-review.md) covers the native GPU, Arch container and VM, including the initial failures and the isolated clock and stale-binary experiments. The [repository commands](../DEVELOPMENT.md) cover the live tests without local wrappers. Checked links, tables, fences and whitespace.
- Remaining — The [adapter](../decisions/0003-shell-platform.md) still sends an update after text input leave. Retest on adapter or River changes. Physical suspend, real input and scanout await a dedicated session. The local portal experiment remains separate. Continuous checks remain scheduled for M1.
- Resume — Continue S01 from [STATUS](../../STATUS.md) with private startup and shutdown, including cleanup after a forced startup failure.

### 2026-12-18 · S01 · Start and recover a private session

- State — Fast-forwarded main from `dbe97aa` to the reviewed fixes in `50c1862`. Added [evergreen-session](../../crates/evergreen-session/src/main.rs), [process supervision](../../crates/evergreen-session/src/processes.rs), the [manager readiness pipe](../../crates/evergreen-wm/src/main.rs), [shared test builds](../../crates/evergreen-test-support/src/lib.rs), workspace dependencies, [session checks](../../scripts/check-session) and a [workflow](../../.github/workflows/session.yml). Updated README, status, architecture and [development instructions](../DEVELOPMENT.md).
- Evidence — [S01 results](../research/2026-12-18-session.md) cover the native GPU, Arch container and clean VM. Formatting, Clippy, build, 14 unit and 16 live tests passed on each. The VM repeated all eight panel tests three more times. Native GTK and Qt checks passed with synthetic input. Checked both documented smoke commands, workflow syntax, documentation links, tables, fences and whitespace.
- Remaining — Investigate River frame timeouts during the GTK checks and private bus activation diagnostics. Physical input and display testing await safe exit and a dedicated seat. Optional systemd units, manager recovery, the [proposed state channel and frames](../decisions/0005-window-manager-and-shell.md), move, resize and performance checks remain in M1.
- Resume — Start S02 from [STATUS](../../STATUS.md). Compare normal application close, prompt cancellation and explicit session exit with the menu open.

### 2026-12-18 · S01 · Give activated services the private display

- State — A GTK portal failed to open a display on `440a16d`. Updated [startup order](../../crates/evergreen-session/src/main.rs), [the environment case](../../crates/evergreen-session/tests/private.rs), [script prerequisites](../../scripts/check-session), architecture, development instructions and status. The bus starts once the private socket exists.
- Evidence — The activated helper failed its display check before the fix, then passed ten consecutive GPU runs. The GTK portal started and the GTK and Qt recovery check still passed. Typing `exit` and pressing Enter in the private menu stopped the client tree and removed the directory. Reran the full native, Arch container and VM suites including three extra VM panel passes. All passed. [Native comparisons](../research/2026-12-18-session.md) include the paired shader-cache results and a runnable control.
- Remaining — GTK's cold GPU path still produced two River frame warnings in each pair. Reuse removed them. No physical frame timing was measured. Optional services and [manager recovery](../decisions/0005-window-manager-and-shell.md) remain open.
- Resume — S02 in [STATUS](../../STATUS.md) remains next. Keep terminal interruption available while testing the separate session shortcut.

### 2026-12-18 · S02 · Close the focused window and exit a private session

- State — Verified the review branch and S01 were already merged at `e978780`. Added [River XKB bindings](../../crates/evergreen-wm/protocols/river-xkb-bindings-v1.xml), [per-seat handling](../../crates/evergreen-wm/src/shortcuts.rs), [focus and confirmation policy](../../crates/evergreen-wm/src/policy.rs), [launcher reporting](../../crates/evergreen-session/src/main.rs), shared test pointer support, [session tests](../../crates/evergreen-session/tests/private.rs), [panel checks](../../crates/evergreen-panel/tests/river.rs) and GTK coverage in the [workflow](../../.github/workflows/session.yml). Updated Cargo metadata, [commands](../DEVELOPMENT.md), interactions, architecture, trust boundaries and status.
- Evidence — [Results](../research/2026-12-18-shortcuts.md) include the native Intel GPU, Arch container, clean VM and three additional VM panel passes. Sixteen unit tests, ten native session cases, nine panel cases and the permission test passed. Repeated native KWrite and Firefox checks verified normal close. Fixed a GTK software rendering crash and a parallel test startup race, then repeated the affected checks. Verified protocol provenance, workflow syntax, links, tables, fences and whitespace.
- Remaining — The shortcut is private to the test launcher. No dedicated physical login was available. Google Chrome, alternate layouts, shortcut inhibitors, locked input and physical device coverage remain open. River frame warnings and the earlier Fcitx diagnostic remain documented. The [manager and shell split](../decisions/0005-window-manager-and-shell.md) remains proposed.
- Resume — Start S03 from [STATUS](../../STATUS.md). Preserve floating geometry through interactive move and resize and test cancellation, focus and close during an operation.

### 2026-12-18 · S03 · Move and resize floating windows

- State — Complete for one work area. Replaced repeated centering in the [manager](../../crates/evergreen-wm/src/main.rs) with [floating geometry](../../crates/evergreen-wm/src/geometry.rs), [per-seat pointer handling](../../crates/evergreen-wm/src/pointer.rs) and coordinated focus and shortcut handling. Extended the [test pointer](../../crates/evergreen-test-support/src/pointer.rs), [panel cases](../../crates/evergreen-panel/tests/river.rs), [GTK fixture](../../crates/evergreen-session/tests/fixtures/drag.py), [session tests](../../crates/evergreen-session/tests/private.rs) and [session script](../../scripts/check-session). Updated the development, interaction and architecture guides and status.
- Evidence — [Checks and results](../research/2026-12-18-floating.md) cover formatting, Clippy, locked builds, 22 unit tests, 11 native session cases, 12 panel cases, the permission test with Bubblewrap and Arch software comparisons. A fresh Arch VM passed all four panel runs after the test fix. KWrite and Firefox moved, resized and closed on the laptop GPU at 1× and 1.25×. Fixed an oversized Firefox window and a race in the close test. Checked relative links, tables, fences, shell syntax and whitespace.
- Remaining — F04 had an extra key report on Arch and a separate input timeout under forced CPU contention. Reruns passed. Keep both visible along with River's frame and text input diagnostics. No dedicated physical seat or Google Chrome was available. Cross-output dragging, snapping and decoration checks remain open.
- Resume — S04 in [STATUS](../../STATUS.md). Use [proposal 0005](../decisions/0005-window-manager-and-shell.md) to check manager and application frames for duplicate decorations, alignment and input at two scales.

### 2026-12-18 · S04 · Manager and client title bars

- State — Complete for one output. Added [River frame surfaces](../../crates/evergreen-wm/src/decorations.rs), [seat input](../../crates/evergreen-wm/src/decorations/input.rs) and [Iced title rendering](../../crates/evergreen-wm/src/decorations/paint.rs) to the manager. Integrated bounds and dragging, added the [frame comparison](../../crates/evergreen-panel/tests/support/frames.rs) to the panel tests, session checks and [workflow](../../.github/workflows/session.yml). Updated Cargo metadata, scripts, architecture, interactions, development instructions, status and the evidence for [proposal 0005](../decisions/0005-window-manager-and-shell.md).
- Evidence — [S04 findings](../research/2026-12-18-frames.md) include formatting, Clippy, locked builds, 27 unit tests, 11 native session cases, 13 panel cases and a Bubblewrap permission check. Arch container checks and four complete panel runs in a clean Arch VM passed. Verified KWrite and Firefox side by side on the Intel GPU at 1× and 1.25×. Confirmed that manager controls survived a private panel restart. Corrected a timeout when the test clients stopped servicing configure events during a scale change. Checked links, tables, code fences, shell syntax and whitespace.
- Remaining — The laptop had one active personal login. No physical seat, scanout, Google Chrome, XWayland, touch or multi-output frame tests ran. River frame timeouts in Firefox sessions and the earlier input issues remain open. The state channel is still proposed.
- Resume — S05 in [STATUS](../../STATUS.md). Verify ordered window state, fresh snapshots after panel restart and rejection of stale actions across the private channel.

### 2026-12-18 · S05 · Live task buttons and panel recovery

- State — Added the [window protocol](../../crates/evergreen-state/src/lib.rs), [launcher endpoints](../../crates/evergreen-session/src/main.rs), [manager state and activation](../../crates/evergreen-wm/src/panel.rs) and [task buttons](../../crates/evergreen-panel/src/tasks.rs). Updated Cargo metadata, session checks, private tests, interaction and development guides, architecture, security, limits and [proposal 0005](../decisions/0005-window-manager-and-shell.md). Recorded the [Firefox timeout follow-up](../research/2026-12-18-frames.md).
- Evidence — [S05 results](../research/2026-12-18-panel-state.md) cover descriptor checks, same-title selection, replacement after a close, stalled readers and stale actions. The test now waits for painted controls after an early click failed. Six targeted GPU runs passed. Formatting, Clippy, locked build, 31 unit tests, 12 native session cases, 14 panel cases and a Bubblewrap permission check passed. The Arch container and native software session checks passed. A clean Arch VM passed the session and permission checks and four full panel runs. Firefox and KWrite switched successfully at both scales and after restarting the panel. Checked links, tables, fences, shell syntax and whitespace.
- Remaining — Manager loss still ends the session. The full M2 task model, timing and memory measurements, input method issues and Firefox warnings remain open. No dedicated physical seat or Google Chrome was available.
- Resume — S06 in [STATUS](../../STATUS.md). Establish what survives manager replacement in a disposable session before changing launcher recovery.

### 2026-12-18 · S06 · Recover a manager in a live private session

- State — Added opt-in `--recover-manager` to the [launcher](../../crates/evergreen-session/src/main.rs), [layout exchange](../../crates/evergreen-state/src/layout.rs), [bounded recovery](../../crates/evergreen-session/src/recovery.rs) and [manager reconciliation](../../crates/evergreen-wm/src/recovery.rs). Updated focus policy, panel state, process cleanup, session and panel tests, build guide, architecture, security, limits and the evidence for [proposal 0005](../decisions/0005-window-manager-and-shell.md). Kept default shutdown on manager loss.
- Evidence — [S06 results](../research/2026-12-18-manager-recovery.md) include a baseline that lost placement and focus, rejection of a reused handle and recovery with a frozen panel. KWrite exposed missing focus history on prompt cancellation. Fixed it and added a GTK regression test. Both edits survived. Firefox and KWrite kept their measured bounds on the Intel GPU at both scales. Formatting, Clippy, locked build, 35 unit tests, 15 native session cases, 15 panel cases and a Bubblewrap permission check passed. The Arch container checks and native software session script passed. A clean Arch VM passed the session and permission checks and four full panel runs. Checked links, tables, fences, shell syntax and whitespace.
- Remaining — The last asynchronous update can lag a crash. Compositor loss still ends the session. No dedicated seat, lock transition, multiple outputs, XWayland or Google Chrome checks ran. Frame timeouts and input diagnostics remain open.
- Resume — S07 in [STATUS](../../STATUS.md). Verify optional systemd user startup and shutdown in isolation while preserving the direct launcher.

### 2026-12-18 · S07 · Optional systemd user startup and shutdown

- State — Completed the [private user unit](../../systemd/user/evergreen-private.service), [launcher notifications](../../crates/evergreen-session/src/notify.rs), [direct tests](../../crates/evergreen-session/tests/private.rs) and [isolated user manager check](../../scripts/check-systemd) under [decision 0003](../decisions/0003-shell-platform.md). Updated the launcher, process and recovery logs, panel tasks, shared state, session script, development guide, architecture, security and handoff. Kept the direct path and opt-in recovery policy.
- Evidence — [S07 results](../research/2026-12-18-systemd.md) cover repeated starts, failed readiness, client survival, process cleanup and manual installation. Two concurrent recovery checks exposed interleaved messages. After fixing the writes, four native GPU passes of 18 session cases and four Arch container passes of 15 cases succeeded. Formatting, Clippy, locked build, 35 unit tests, 15 panel tests, a Bubblewrap permission check, native software checks and a clean Arch VM run passed. Firefox and KWrite kept their layout and accepted focus after recovery at 1× and 1.25×. Checked links, tables, fences, shell syntax and whitespace.
- Remaining — Service checks require a delegated cgroup and run separately from CI. The laptop had no dedicated seat. Display and input were virtual. No login integration, lock transitions or Google Chrome checks ran. River frame timeouts and input diagnostics remain open.
- Resume — S08 in [STATUS](../../STATUS.md). Measure task switching, idle activity and proportional memory on a private GPU session using the [quality plan](../QUALITY.md).

### 2026-12-19 · S07-R1 · Recovery and CI review

- State — Fixed display updates and panel replacement in the [launcher](../../crates/evergreen-session/src/main.rs) and [manager](../../crates/evergreen-wm/src/main.rs). Distinguished pending compositor exits, valid empty layouts and invalidations. Adjusted activation checks and frame pixel writes. Extended private and panel tests, [CI](../../.github/workflows/session.yml), the [adapter record](../decisions/0003-shell-platform.md), architecture, development, security, limits and handoff.
- Evidence — [Review results](../research/2026-12-19-recovery-review.md) include the original ninth-change failure, failed panel recovery, a rejected title-change click and the empty desktop case. The native GPU passed 120 scale changes and two Firefox and KWrite panel recoveries. Formatting, Clippy, locked builds, 37 unit tests, 21 native session cases, 16 panel cases, a sandboxed permission check and isolated systemd checks passed. Native software, Arch container and clean Arch VM runs also passed. Checked links, tables, fences, shell syntax and whitespace.
- Remaining — The initial live River failure check already reported the compositor correctly. Recovery now checks for competing exits before reporting a replacement. The private launcher assumes one output. No dedicated seat, lock transition or Google Chrome was available. Frame timeouts and input diagnostics remain open.
- Resume — S08 in [STATUS](../../STATUS.md). Measure switching, idle activity and proportional memory using the [quality plan](../QUALITY.md).

### 2026-12-19 · S04-F1 · Firefox startup frame timeouts

- State — Added a [reviewer handoff and reproduction](../research/2026-12-19-frame-timeouts.md) to [STATUS](../../STATUS.md) and linked it from the [S04 observations](../research/2026-12-18-frames.md). Kept [upstream River](../decisions/0001-compositor.md) and Evergreen unchanged.
- Evidence — Six traced Firefox launches on the Intel GPU logged warnings only at startup. Twelve untraced launches reproduced two warnings per fresh profile and one per reused profile with either Mesa cache condition. The reduced example also ran successfully in isolation. Checked links, tables, fences, shell syntax and whitespace.
- Remaining — The private output and input were virtual. No dedicated physical seat was available to check visible impact. The client timings alone cannot identify why the first update was late. No code changed, so the full regression suites were skipped.
- Resume — The reviewer should match the second launch to River's pending updates and check presentation at a controlled window size before M1 exit. S08 remains the next implementation task in [STATUS](../../STATUS.md).

### 2026-12-19 · S08 · Initial task switching and idle measurements

- State — Recorded the private baseline with a [release runner](../../scripts/measure-session) and [two-window Wayland probe](../../crates/evergreen-test-support/examples/measure-switch/main.rs). Added a short functional check to [CI](../../.github/workflows/session.yml). Updated test dependencies, build instructions, quality plan, [proposal 0005](../decisions/0005-window-manager-and-shell.md) and [STATUS](../../STATUS.md). Desktop behavior and timing targets are unchanged.
- Evidence — [S08 results and data](../research/2026-12-19-measurements.md) cover 120 GPU switches per capture method, a separate panel trace and five minutes of idle sampling after a two-minute settle. All 240 switches succeeded. Repeated the idle run without other tests or builds after large PSS changes. Native formatting, Clippy, locked builds, 37 unit tests, 21 session tests with GTK, 16 panel tests and the sandboxed permission check passed. The smoke check passed on Intel graphics and in a rootless Arch software session. Checked sample counts, counter handling, summary arithmetic, links, tables, fences, shell syntax and whitespace.
- Remaining — The active task appeared in captures later than the preliminary 33 ms reference. Capture affected the measurements. No dedicated seat was available. Wakeup counters were unavailable and energy counters restricted. The wider panel tests still logged frame and input diagnostics. Firefox startup remains a separate reviewer task.
- Resume — S09 in [STATUS](../../STATUS.md). Verify the M1 exit cases from a clean checkout, including both applications and process cleanup.

### 2026-12-19 · S04-F1 · Separate Firefox's first update from fitting

- State — Recorded the [review follow-up](../research/2026-12-19-firefox-startup.md) and [launch data](../research/2026-12-19-firefox-startup.csv), linked the [earlier report](../research/2026-12-19-frame-timeouts.md) and updated [STATUS](../../STATUS.md). Kept the fit policy, timing thresholds and [upstream River](../decisions/0001-compositor.md) unchanged.
- Evidence — On the Intel GPU, 24 private Firefox launches varied profile state, saved settings and Mesa data. Eight more tested height and launch mode. River logged one initial timeout per launch. Eight had another timeout on a distinct fit request. All 16 Firefox and KWrite task switches at two scales succeeded without further warnings. Checked serials, surface commits, timing ranges, CSV counts, documentation links, tables, fences, shell syntax and whitespace.
- Remaining — Low severity. One additional warning occurred while opening KWrite at 1.25×. A dedicated seat was unavailable to test visible impact. No software changed, so the full regression suites were skipped.
- Resume — Continue S09. Investigate earlier if ordinary interactions time out or a visible defect appears. Repeat startup sizing when M3 implements maximize and restore.

### 2026-12-19 · S09 · Complete M1 private session checks

- State — Completed [M1](../../ROADMAP.md) on main. Fixed a reproduced River exit race in [evergreen-session](../../crates/evergreen-session/src/recovery.rs). Added [a two-application check](../../scripts/check-apps), shared private pointer support in evergreen-test-support and [run instructions](../DEVELOPMENT.md). Updated [STATUS](../../STATUS.md) for M2. [Decision 0005](../decisions/0005-window-manager-and-shell.md) remains proposed.
- Evidence — The [clean checkout report](../research/2026-12-19-m1-exit.md) covers the failed regression before the fix, 24 additional compositor crashes after it, both frame types and all seven Firefox and KWrite cases. On the Intel GPU, formatting, Clippy, locked builds, 37 unit tests, 22 live session tests, 16 panel tests, sandbox permissions, measurement smoke and isolated systemd checks passed. Software rendering passed six focused session tests and all seven application cases. Checked shell syntax, documentation links, tables, fences and whitespace.
- Remaining — Input and display were virtual because no dedicated seat was available. A trace caught Firefox missing an early focus deadline and two waits during one recovery request. Check visible impact and sustained switching on a physical display. The input method diagnostic remains open. Google Chrome and multi-display behavior were outside this private session check.
- Resume — B01. Verify separate same-app buttons, order, focus and stale handle rejection through title changes, panel restart, close and reopen.

### 2026-12-19 · B01 · Distinguish matching task buttons

- State — Complete on main for matching labels. The [panel](../../crates/evergreen-panel/src/tasks.rs) numbers matching labels in window order. The manager still validates each handle. Updated the [interaction guide](../INTERACTIONS.md), [browser coverage](../COMPATIBILITY.md), [run instructions](../DEVELOPMENT.md) and [STATUS](../../STATUS.md). [Decision 0005](../decisions/0005-window-manager-and-shell.md) remains proposed.
- Evidence — The [B01 report](../research/2026-12-19-buttons.md) covers the failing visual check before implementation, tests in evergreen-session and evergreen-panel, real KWrite documents and Firefox profiles, and [240 measured switches](../research/2026-12-19-buttons.csv) using the updated evergreen-test-support example and scripts/measure-session. Formatting, Clippy, locked builds and 39 unit tests passed. On the Intel GPU we passed 22 live session tests with GTK, 16 panel tests, sandbox permissions, measurement smoke, isolated systemd and all nine scripts/check-apps cases. Software passed the targeted panel replacement, document and profile checks. Verified sample totals, distributions, links, Markdown structure, script syntax and whitespace.
- Remaining — The laptop had no dedicated physical seat or Google Chrome installation. The wider suites still logged frame warnings and the inactive input diagnostic. Q1 awaits a task menu, and long labels can share a clipped prefix. The two-window measurements do not cover a crowded bar.
- Resume — B02. Test active-task minimize, focus return and geometry restoration with the same two documents, including after a panel restart.

### 2026-12-19 · B02 · Minimize and restore individual tasks

- State — Complete on main for task buttons. The [manager](../../crates/evergreen-wm/src/panel.rs) owns visibility and focus. The [panel](../../crates/evergreen-panel/src/tasks.rs) marks minimized tasks. Updated [private state](../../crates/evergreen-state/src/lib.rs), recovery, tests, [architecture](../ARCHITECTURE.md), [security](../SECURITY.md), [interactions](../INTERACTIONS.md), [browser coverage](../COMPATIBILITY.md) and [run instructions](../DEVELOPMENT.md). The [process split](../decisions/0005-window-manager-and-shell.md) remains proposed.
- Evidence — The [B02 report](../research/2026-12-19-minimize.md) covers the failing test before implementation, focus with no visible windows, panel and manager replacement and the new `./scripts/check-apps chrome` case. All nine default application cases and Chrome passed on Intel. The matching window checks also passed in software. Formatting, Clippy, locked build, 40 unit tests, 23 live session cases, 16 live panel cases, sandboxed permissions, measurement smoke and isolated systemd passed.
- Remaining — No dedicated display or physical input was available. River’s frame and inactive input warnings remain under observation. A1 and A2 cover only part of the browser workflows. Q2 still needs keyboard task selection and Show Desktop.
- Resume — B03. In [private session tests](../../crates/evergreen-session/tests/private.rs), verify that a menu for a closed task disappears and a delayed close cannot affect a replacement with the same title.

### 2026-12-19 · S04-R1 · Keep lettering stable during resize

- State — Complete on main. The [manager](../../crates/evergreen-wm/src/decorations.rs) now crops title text and keeps the close control at the right edge. Updated painting, output-relative rounding, input, the [live test](../../crates/evergreen-panel/tests/support/frames.rs), [architecture](../ARCHITECTURE.md), [interactions](../INTERACTIONS.md) and [testing notes](../DEVELOPMENT.md). The [process split](../decisions/0005-window-manager-and-shell.md) remains proposed.
- Evidence — The [resize report](../research/2026-12-19-title-resize.md) covers the initial failure, a second rounding defect at 125% and the rapid KWrite comparison. The live regression passed with Intel graphics and in software. Formatting, Clippy, locked build, 40 unit tests, 23 live session cases, 16 live panel cases, sandboxed permissions, measurement smoke, isolated systemd and all nine default application cases plus Google Chrome passed.
- Remaining — The display and pointer were virtual. No dedicated physical seat was available. Browser frame warnings and the input method diagnostic remain separate observations.
- Resume — B03. Test task menu dismissal and obsolete close requests in [private sessions](../../crates/evergreen-session/tests/private.rs) before adding the task menu.

### 2026-12-19 · S04-R2 · Center the title line on its control

- State — Complete on main. The [title painter](../../crates/evergreen-wm/src/decorations/paint.rs) centers the measured line height. The [frame test](../../crates/evergreen-panel/tests/support/frames.rs) checks resting alignment as well as stability. Updated [interaction guidance](../INTERACTIONS.md) and [test instructions](../DEVELOPMENT.md).
- Evidence — The [alignment follow-up](../research/2026-12-19-title-resize.md) records the nine-pixel regression, the failing test, the corrected GPU and software runs and five KWrite documents at four scales. Formatting, Clippy, locked build, 40 unit tests, 23 live session cases, 16 live panel cases, sandboxed permissions and measurement smoke passed.
- Remaining — The display and input were virtual. A dedicated seat and mixed-scale outputs remain unverified. The existing frame and input diagnostics remain under observation.
- Resume — B03. In [private tests](../../crates/evergreen-session/tests/private.rs), verify that the task menu disappears when its window closes and a reopened window cannot inherit a pending close.

### 2026-12-19 · B03 · Task menu and normal close

- State — Complete on main. The [panel](../../crates/evergreen-panel/src/tasks.rs) anchors task menus to visible buttons with Iced’s selector feature. The [manager](../../crates/evergreen-wm/src/panel.rs) checks explicit minimize and close requests on the [version 3 channel](../../crates/evergreen-state/src/lib.rs). Both panel menus wait for the desktop click surface to open. Updated [interactions](../INTERACTIONS.md), [architecture](../ARCHITECTURE.md), [security](../SECURITY.md), [compatibility](../COMPATIBILITY.md) and [test instructions](../DEVELOPMENT.md).
- Evidence — The [B03 report](../research/2026-12-19-task-menu.md) covers duplicate windows, stale requests, the immediate outside-click regression, GTK save cancellation, KWrite, Firefox and Google Chrome. Formatting, Clippy, locked build, 42 unit tests, 25 live session tests, 16 live panel tests, permissions and measurement smoke passed on Intel and in software. The GPU run included sandbox permissions, isolated systemd and all ten offline application cases.
- Remaining — The display and input were virtual. Keep the existing frame and input diagnostics under observation. The shell still needs keyboard entry to the task list and the rest of M2. The broader A1 and A2 checks remain partial.
- Resume — B04. Start with [private tests](../../crates/evergreen-session/tests/private.rs) for Super+T, visible selection, keyboard menu access and Escape. Verify the original surviving window receives typing after cancellation.

### 2026-12-19 · B04 · Keyboard task selection

- State — Complete on main. The [manager](../../crates/evergreen-wm/src/shortcuts.rs) sends Super+T over the [version 4 private channel](../../crates/evergreen-state/src/lib.rs). The [panel](../../crates/evergreen-panel/src/tasks.rs) outlines the selection, scrolls, opens commands and restores the original task on cancellation. Updated [interactions](../INTERACTIONS.md), [architecture](../ARCHITECTURE.md), [security](../SECURITY.md), [compatibility](../COMPATIBILITY.md) and [test instructions](../DEVELOPMENT.md).
- Evidence — The [B04 report](../research/2026-12-19-keyboard-tasks.md) covers 14 scales, duplicate windows, focus return, stale shortcuts, target loss, panel replacement and offline KWrite, Firefox and Chrome checks. Formatting, Clippy, locked build, 44 unit tests, 29 live session tests, 16 live panel tests, permissions and measurement smoke passed on Intel and in software. GPU checks also included sandbox permissions, isolated systemd and the full offline application suite.
- Remaining — The original wider popup failed on Intel. The current size passed. Other GPUs, physical display and keyboard timing remain unverified. Keep the existing frame and input investigations open. A1 and A2 remain partial.
- Resume — B05. Exercise the [Terminal menu entry](../INTERACTIONS.md) in a [disposable session](../../crates/evergreen-session/tests/private.rs) before testing an installed terminal. Keep search text out of launch arguments.

### 2026-12-19 · B05 · Launch a terminal from the menu

- State — Complete on main. [Alt+F1](../../crates/evergreen-wm/src/shortcuts.rs) opens the [launcher](../../crates/evergreen-panel/src/launcher.rs) through the [version 5 channel](../../crates/evergreen-state/src/lib.rs). [Terminal discovery and launch](../../crates/evergreen-panel/src/applications.rs) use the installed desktop entry. The [session](../../crates/evergreen-session/src/main.rs) passes an optional desktop ID. Updated [interaction rules](../INTERACTIONS.md), [architecture](../ARCHITECTURE.md), [security](../SECURITY.md) and [test instructions](../DEVELOPMENT.md).
- Evidence — The [B05 report](../research/2026-12-19-terminal.md) covers focus timing, stale actions, launch failures and repeat runs with Alacritty and Konsole. Formatting, Clippy, locked build, 48 unit tests, 32 live session tests, 16 live panel tests, permissions and measurement smoke passed on Intel and in software. Also checked sandbox permissions, isolated systemd and the offline suite including Firefox, KWrite and Google Chrome on Intel.
- Remaining — Virtual input and displays. No physical suspend or latency test. Discovery runs at panel startup. The wider application list, live refresh and D-Bus activation remain open. Keep monitoring input and frame warnings.
- Resume — B06. Start with duplicate application names and hidden overrides in [private tests](../../crates/evergreen-session/tests/private.rs). Build All applications with stable selection and scrolling in the [Grove menu](../decisions/0004-grove.md).

### 2026-12-19 · B06 · Browse and launch installed applications

- State — Complete on main. The [catalog](../../crates/evergreen-panel/src/applications.rs) and [directory watches](../../crates/evergreen-panel/src/applications/watch.rs) supply the [Grove menu](../../crates/evergreen-panel/src/launcher.rs). The [panel](../../crates/evergreen-panel/src/main.rs) preserves the intended launch through dismissal. Updated [interactions](../INTERACTIONS.md), [architecture](../ARCHITECTURE.md), [security](../SECURITY.md), [browser checks](../COMPATIBILITY.md) and [test instructions](../DEVELOPMENT.md).
- Evidence — [B06 report](../research/2026-12-19-applications.md). Formatting, Clippy, locked builds, 52 unit tests, 36 [live session cases](../../crates/evergreen-session/tests/private.rs), 16 panel cases, permissions and measurement smoke passed on Intel and in software. Intel also passed the sandbox permission check, isolated systemd and 15 [offline application cases](../../scripts/check-apps). Repeated menu launches of Firefox, Google Chrome and KWrite and both terminal checks in software. Reviewed 100%, 125% and 200% captures and traced a search hit and misses.
- Remaining — Virtual displays and input. Long labels can clip. [Q3](../QUALITY.md) and the browser matrix remain partial. No physical timing, mirrored layout, D-Bus activation or existing-window reuse tests in this slice. Continue monitoring input and frame warnings.
- Resume — B07. Test a separate [quick launch](../INTERACTIONS.md) shortcut with two launched windows, a narrow bar and panel replacement. Reuse the catalog and keep task identity under manager control.

### 2026-12-19 · B07 · Separate quick launch from running windows

- State — Complete on main. The [panel](../../crates/evergreen-panel/src/quick.rs) shares installed entries with the menu. The [icon worker](../../crates/evergreen-panel/src/quick/icons.rs) uses freedesktop-icons, image and resvg. Added [number shortcuts](../../crates/evergreen-wm/src/shortcuts.rs), [channel version 6](../ARCHITECTURE.md) and [startup preferences](../DEVELOPMENT.md). Fixed rapid [menu paging](../../crates/evergreen-panel/src/launcher.rs) after reproducing a stale scroll report.
- Evidence — [B07 report](../research/2026-12-19-quick-launch.md). Formatting, Clippy, locked builds, 57 unit tests, 40 [live session cases](../../crates/evergreen-session/tests/private.rs), 16 panel cases, permissions and measurement smoke passed on Intel and in software. Intel also passed sandbox permissions, isolated systemd and 19 [offline application checks](../../scripts/check-apps). Repeated four quick launch and two terminal cases in software. All 11 launcher and quick launch cases passed 12 consecutive software runs. Reviewed 100%, 125% and 200% captures.
- Remaining — Virtual inputs and displays. [Q3](../QUALITY.md) and [browser coverage](../COMPATIBILITY.md) remain partial. No single-window reuse in the tested profiles. Physical timing, long and right-to-left labels, tray and live shortcut editing remain open. Monitor frame and input warnings.
- Resume — B08. Test [Show Desktop](../INTERACTIONS.md) with Super+D and the right edge button. Check surviving windows, stacking, focus, previously minimized windows and new work.

### 2026-12-19 · B07-F1 · Keep typing immediately after clearing search

- State — Complete on main. The [search field](../../crates/evergreen-panel/src/launcher/search.rs) clears its local text on Escape before the next key. The [panel](../../crates/evergreen-panel/src/main.rs) handles each press once and ignores stale popup IDs. Updated [architecture](../ARCHITECTURE.md) and [test instructions](../DEVELOPMENT.md).
- Evidence — The [first hosted run](https://github.com/esotericode/evergreen/actions/runs/50521871282) missed an edit. A faster [live sequence](../../crates/evergreen-panel/tests/river.rs) failed locally on the old code. After the fix, plain and Hangul input passed together in three Intel and seven software runs. Repeated the B07 checks including all 19 Intel application cases and a [session regression](../../crates/evergreen-session/tests/private.rs) for replacing a miss with a terminal search. See the [follow-up](../research/2026-12-19-quick-launch.md).
- Remaining — The original hosted event order is unknown. The earlier F04 intermittents and inactive input diagnostic remain open. Display and input were virtual.
- Resume — B08. Exercise [Show Desktop](../INTERACTIONS.md) from the keyboard and the bar.

### 2026-12-19 · H01 and B07-R · Prepare the console check and protect current work

- State — H01 is first in the queue. [Console preflight](../../crates/evergreen-session/src/console.rs) and [test wrapper](../../scripts/test-console) are ready. The [roadmap](../../ROADMAP.md) clarifies the private M1 exit. B07-R on `fix/session-and-launcher-review` adds [live TOML](../../crates/evergreen-panel/src/applications/settings.rs), cached menu metadata, [focus protection](../../crates/evergreen-wm/src/policy.rs), visible exit prompts and [per-launch scopes](../../systemd/user/evergreen-private.service). See [decisions 0001](../decisions/0001-compositor.md) and [0003](../decisions/0003-shell-platform.md).
- Evidence — [Review and reproduction](../research/2026-12-19-session-review.md). Formatting, Clippy, locked builds, 61 unit tests, 41 live session tests, 16 panel tests, permissions, measurement smoke and isolated systemd passed on Intel and in software. Intel also passed the sandbox check and all 19 [offline application cases](../../scripts/check-apps). Repeated quick launch and both terminals in software. Tested malformed edits, replacement by rename, live target changes, explicit selection, keyboard delivery and cancelling exit from a minimized GTK document.
- Remaining — One busy physical seat and no separate console login. The launcher refused this caller. Virtual output and input only. The isolated manager used temporary output files. Real journal behavior, memory pressure, multiple seats and multi-output recovery remain unverified. No changes to branch protection. Use a branch and passing pull request checks before merge.
- Resume — H01. Follow the [dedicated account procedure](../research/2026-12-19-session-review.md) and record physical results before B08.

### 2026-12-19 · H01 · Run the built-in display and fix Firefox startup and focus after exit cancellation

- State — Physical baseline on `test/h01-physical-console` from `549fd1c`. The [launcher](../../crates/evergreen-session/src/main.rs) clears ambient capabilities, the [wrapper](../../scripts/test-console) preserves the kernel line and the [manager](../../crates/evergreen-wm/src/policy.rs) returns focus to a visible parent when history is empty. Updated [security](../SECURITY.md), [interactions](../INTERACTIONS.md), [browser coverage](../COMPATIBILITY.md) and [test guidance](../DEVELOPMENT.md).
- Evidence — [Three physical runs](../research/2026-12-19-physical-console.md) with direct DRM and libinput. Confirmed Firefox failure before and successful launch after the change. Reproduced the focus regression with KWrite and a [GTK case](../../crates/evergreen-session/tests/private.rs). Verified cancellation, typing, resize, recovery and clean exit. Formatting, Clippy, locked build, 62 unit tests, 42 live session cases, 16 panel tests, permissions and measurement smoke passed on Intel and in software. Intel also passed the sandbox permission check, isolated systemd and all 19 offline application cases.
- Remaining — Review the first run’s busy DRM commits. Repeat the [manual touchpad checks](../LIMITS.md) and watch for inactive input and frame warnings. The scripted console checks used virtual input. No latency, lock, suspend or multi-output result.
- Resume — B08 on the tested branch. Add the [Show Desktop](../INTERACTIONS.md) toggle and verify visible and previously minimized windows separately. Keep [decisions 0001](../decisions/0001-compositor.md) and [0003](../decisions/0003-shell-platform.md). Use the normal pull request checks before merging.

### 2026-12-19 · B08 · Show Desktop on the test laptop and record the M4 login plan

- State — Verified locally on `feat/b08-show-desktop` from H01 at `4004f90`. Added [Show Desktop](../../crates/evergreen-wm/src/desktop.rs) with Super+D, a [corner control](../../crates/evergreen-panel/src/tasks.rs) and [recovery state](../../crates/evergreen-state/src/layout.rs). Updated [interactions](../INTERACTIONS.md), [protocols](../ARCHITECTURE.md), [build instructions](../DEVELOPMENT.md) and [security](../SECURITY.md). Clarified package installation, development and live hardware testing in the [agent guide](../../AGENTS.md) and [quality plan](../QUALITY.md). Added the [M4 proposal](../research/2026-12-19-login-and-lock.md) to the [roadmap](../../ROADMAP.md).
- Evidence — [Physical console run](../research/2026-12-19-show-desktop.md) with virtual input, KWrite, Alacritty, Firefox, panel and manager replacement and a clean return. Matching work area captures. Formatting, Clippy, locked build, 63 unit tests, 46 [live session cases](../../crates/evergreen-session/tests/private.rs), 16 panel tests, permissions and measurement smoke passed on Intel and in software. Intel also passed sandbox permissions, isolated systemd and 19 offline application cases. Checked Markdown links and diffs.
- Remaining — One Firefox startup warning on the console. The private portal lacked PipeWire. Repeat manual touchpad checks and cover additional outputs later. The M4 direction is a proposal. No login manager changes, lock, unlock or suspend tests. Work remains on the local branch pending review and CI.
- Resume — B09. Start with a test session bus and a tray item that registers twice, stalls and disappears. Verify [Q3](../QUALITY.md) while the owner is unresponsive and after panel replacement. Keep [decision 0003](../decisions/0003-shell-platform.md) and the existing session boundaries.

### 2026-12-19 · B09 · Register, activate and remove status items

- State — Verified locally on `feat/b09-tray` from `fc6d777`. Added a Rust [watcher](../../crates/evergreen-panel/src/tray/watcher.rs), [asynchronous host](../../crates/evergreen-panel/src/tray/host.rs) and [panel controls](../../crates/evergreen-panel/src/tray.rs) on the private bus. Locked zbus 6.7.0. Updated [architecture](../ARCHITECTURE.md), [security](../SECURITY.md), [interaction rules](../INTERACTIONS.md) and [test guidance](../DEVELOPMENT.md).
- Evidence — [Two physical runs](../research/2026-12-19-tray.md) with virtual input, a [Gio provider](../../crates/evergreen-session/tests/fixtures/tray.py), a [Qt 6 probe](../../crates/evergreen-session/tests/fixtures/tray-qt.cpp) and KWrite. Tested duplicate and rejected registrations, a stalled read, a stopped process, panel replacement, recovery, dismissal and removal. Fixed a menu click reaching the tray. After one missed virtual press in software, the Show Desktop test waits for hover. Both focused cases passed five repeated runs. Formatting, Clippy, locked build, 67 unit tests, 47 live session cases, 16 live panel tests, permissions and measurement smoke passed on Intel and in software. Intel passed sandbox permissions, isolated systemd and 19 offline app cases. Checked documentation links and diffs.
- Remaining — [Q3](../QUALITY.md) remains partial. Extra items have a count only. Tray keyboard control, menus, passive items, manual input and latency checks remain open. The work branch awaits review and CI.
- Resume — B10. Exercise the expander and Super+B with more than five items, a stalled owner and a disappearing selection. Repeat at 640 logical pixels. Keep the [shell platform](../decisions/0003-shell-platform.md) and [Grove](../decisions/0004-grove.md) decisions.

### 2026-12-19 · B10 · Reach hidden tray items by pointer and keyboard

- State — B09 merged through [pull request 3](https://github.com/esotericode/evergreen/pull/3) at `850ac2d`. The pull request and main jobs passed. B10 is local on `feat/b10-tray-expander` from that merge. Added the [Super+B binding](../../crates/evergreen-wm/src/shortcuts.rs), [private protocol version 8](../../crates/evergreen-state/src/lib.rs), [tray grid and selection](../../crates/evergreen-panel/src/tray/menu.rs), bounded captions and [live cases](../../crates/evergreen-session/tests/private.rs). Updated [interaction rules](../INTERACTIONS.md), architecture, security and [test guidance](../DEVELOPMENT.md).
- Evidence — [Console run](../research/2026-12-19-tray-expander.md) with virtual input, KWrite, ten registrations and a Qt probe. Verified activation after reordering, movement between grid and bar, lost selection, focus return and panel restart. Corrected a test that read positions during a scale transition. Formatting, Clippy, locked build, 71 unit tests, 49 live session cases, 16 live panel tests, permissions and measurement smoke passed on Intel and in software. Intel also passed isolated systemd, sandbox permissions and 19 offline application cases. The first combined application run returned 143 after all pass lines. A repeat recorded clean exits from each command. Checked documentation links and diffs.
- Remaining — [Q3](../QUALITY.md) is partial. The narrow output was virtual. Long tray captions clip. Manual input, a full right-to-left locale, multiple outputs and provider menus remain open. B10 awaits review and CI.
- Resume — B11. Extend the keyboard overflow case at 640 logical pixels with long, similar and right-to-left task labels. Verify the count, focus, selection and tray access against [Grove](../decisions/0004-grove.md) and the [shell platform](../decisions/0003-shell-platform.md).

### 2026-12-19 · Q3 · Periodic polish check-ins

- State — Recorded the review cadence in the [quality plan](../QUALITY.md) and the first check-in in [STATUS](../../STATUS.md). B11 stays next.
- Evidence — Checked the handoff against [Grove](../decisions/0004-grove.md), the M2 roadmap and Q3. Relative links and Git diff checks passed.
- Remaining — Documentation only. The visual review waits until the crowded taskbar workflow is ready to exercise on the test laptop.
- Resume — B11 on top of the local B10 branch. Verify keyboard access to off-screen tasks in the [live tests](../../crates/evergreen-session/tests/private.rs).

### 2026-12-19 · B11 · Keep crowded tasks reachable

- State — B10 and the polish plan merged through [pull request 4](https://github.com/esotericode/evergreen/pull/4) at `6a1ac58`. B11 is local on `feat/b11-task-overflow` from that merge. The [panel](../../crates/evergreen-panel/src/tasks.rs) now fits whole buttons, keeps the active range visible and opens a paged list from the count or Super+T. The [layout](../../crates/evergreen-panel/src/tasks/layout.rs) uses two existing locked Unicode crates directly. Updated [interaction rules](../INTERACTIONS.md), architecture, quality and test guidance.
- Evidence — The PR job passed. The [post-merge run](https://github.com/esotericode/evergreen/actions/runs/50552391190) missed one key in a client log and passed unchanged on retry. B11 checks the intended and unintended receivers. [Physical run](../research/2026-12-19-task-overflow.md) with virtual input, 16 [GTK documents](../../crates/evergreen-session/tests/fixtures/tasks.py), ten tray items, panel replacement and three scales. Corrected reversed numeric filenames in Arabic titles. Intel and software passed formatting, Clippy, locked build, 73 unit tests, 50 live session cases, 16 live panel tests, permissions and measurement smoke. Three focused cases passed three further runs. Intel passed isolated systemd, sandbox permissions and 19 offline application cases. Checked links and diffs.
- Remaining — One frame warning at startup. The original missed key remains unexplained. Long titles can clip or shorten alike. Manual input, a mirrored desktop and hidden task attention remain open. B11 awaits review and CI.
- Resume — [Q3](../QUALITY.md). Compare the live launch and switch workflow with [Grove](../decisions/0004-grove.md) on the dedicated display. Check focus and alignment across the bar, launcher and tray, record issues and prioritize fixes.

### 2026-12-19 · Q3 · First polish check-in

- State — B11 merged through [pull request 5](https://github.com/esotericode/evergreen/pull/5) at `1d7fd86`. First polish pass local on `feat/q3-shell-polish`. Applied [0004](../decisions/0004-grove.md) to the [launcher](../../crates/evergreen-panel/src/launcher.rs), search field, quick launch, task buttons and tray. Added a shared icon cache and menu commands. Updated interaction, architecture, security, design, quality and development guidance.
- Evidence — PR and post-merge jobs passed. [Physical run](../research/2026-12-19-first-polish.md) with injected input, three scales, KWrite, 14 test documents, ten tray items and two panel replacements. Fixed a taskbar jump and a selection hidden under the pointer. Added [desktop action coverage](../../crates/evergreen-session/tests/private.rs). Intel and software passed formatting, Clippy, locked build, 77 unit tests, 51 live session cases, 16 live panel cases, permission and measurement smoke checks. Intel also passed sandbox permissions, delegated systemd recovery and 19 offline application cases including Firefox and Google Chrome. Checked links, diffs and test binaries.
- Remaining — One River deadline warning as test windows opened. Manual input and physical latency were outside this automated run. Mirrored layout, long labels, unavailable icons and search isolation need further checks. GitHub review and CI for this branch are pending.
- Resume — B12. Repeat the [search checks](../QUALITY.md) with synthetic recent items, pending icons and a stalled tray owner. Record results separately from application startup.

### 2026-12-19 · Q3-R · Focus save prompts and wait for keyboard return

- State — Q3 merged through [PR #6](https://github.com/esotericode/evergreen/pull/6) at `dc407e3`. Q3-R on `fix/close-prompt-focus` updates the [focus policy](../../crates/evergreen-wm/src/policy.rs), manager lock handling, task and exit close paths, [session tests](../../crates/evergreen-session/tests/private.rs), [slow-close fixture](../../crates/evergreen-session/tests/fixtures/slow-close.py) and [panel tests](../../crates/evergreen-panel/tests/river.rs). Reconciled interaction, development, architecture and security guidance. [Decision 0005](../decisions/0005-window-manager-and-shell.md) remains proposed.
- Evidence — [Before and after](../research/2026-12-19-close-focus.md) on the Intel test laptop. Reproduced the exit failure before the change. Checked both prompt paths on the built-in display with virtual input. Corrected a scale-dependent tray assertion and races during pointer setup and preedit. Under CPU load, the final panel tests passed 40 plain and 10 Hangul runs. Intel and software both passed formatting, Clippy, locked build, 80 unit tests, 53 live session cases, 16 live panel cases, permissions and measurement smoke. Verified links, staged changes and the physical build.
- Remaining — Two frame warnings during the console run. Physical typing during dismissal and multiple simultaneous prompts remain manual checks. The input method diagnostic persists. A single press is still required. Branch awaiting merge.
- Resume — B12. Repeat [menu search isolation](../QUALITY.md) under icon loading and tray stalls. Check rapid typing immediately after Escape separately from the test that waits for focus.

### 2026-12-19 · D06 · Prioritize everyday workflows

- State — Updated the [roadmap](../../ROADMAP.md), [handoff](../../STATUS.md), [interactions](../INTERACTIONS.md), [browser checks](../COMPATIBILITY.md), [limits](../LIMITS.md), [architecture](../ARCHITECTURE.md) and [quality plan](../QUALITY.md). The [decision register](../decisions/README.md) reflects [task selection](../decisions/0001-compositor.md) and [settings](../decisions/0003-shell-platform.md). Retain existing checks and panel reload. Defer new translations, wider keyboard testing, display rotation, automatic reload of additional settings and a separate window chooser until needed. Reserve full desktop comparisons for release milestones.
- Evidence — Reviewed the active requirements against the Super+T, quick launch and composition checks. Verified relative links, tables, code fences, milestone and task references, the README handoff and Git diff whitespace. Only Markdown changed. No build or hardware run was needed.
- Remaining — M2 stays open. This branch starts from `3369815`. B12 and B13 remain separate local work. The cross-workspace recovery check still needs M3.
- Resume — B14. Run the [browser and document checks](../../STATUS.md) with duplicate titles and panel replacement. Expect no stale actions and one button per surviving window.
