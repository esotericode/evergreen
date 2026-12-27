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

- State — H01 is first in the queue. [Console preflight](../../crates/evergreen-session/src/console.rs) and [test wrapper](../../scripts/test-console) are ready. The [roadmap](../../ROADMAP.md) clarifies the private M1 exit. B07-R on `fix/session-and-launcher-review` adds [live TOML](../../crates/evergreen-settings/src/lib.rs), cached menu metadata, [focus protection](../../crates/evergreen-wm/src/policy.rs), visible exit prompts and [per-launch scopes](../../systemd/user/evergreen-private.service). See [decisions 0001](../decisions/0001-compositor.md) and [0003](../decisions/0003-shell-platform.md).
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

### 2026-12-19 · B12 · Menu search with a changing catalog

- State — Merged [PR #7](https://github.com/esotericode/evergreen/pull/7) at `3369815`. B12 verified locally on `feat/b12-menu-search`. Added [panel coverage](../../crates/evergreen-panel/src/launcher.rs), a [trace](../../scripts/check-search), a [GTK fixture](../../crates/evergreen-session/tests/fixtures/search.py), a [live case](../../crates/evergreen-session/tests/private.rs) and an [offline timing case](../../scripts/tests/applications.py). Updated [commands](../DEVELOPMENT.md) and [Q3](../QUALITY.md). No change to the [filtering rules](../decisions/0004-grove.md).
- Evidence — PR and [post-merge workflow](https://github.com/esotericode/evergreen/actions/runs/50566598650) passed. [Search checks](../research/2026-12-19-search-under-load.md) passed on the built-in display with injected input and across 480 offline edits. No traced I/O during synchronous filtering. Verified formatting, Clippy, locked build, 81 unit tests, 54 live session cases, 16 live panel cases, permissions and measurement smoke with Intel and software rendering. Intel also passed sandbox permissions and 19 offline application cases including Firefox and Google Chrome. Checked links, diffs and physical binaries.
- Remaining — Five River deadline warnings during initial window setup and a layout channel diagnostic after confirmed exit. Physical typing and presentation latency remain unmeasured. The [recent list fixture](../../crates/evergreen-session/tests/fixtures/search.py) now validates the saved entry after a malformed first run. M2 remains open.
- Resume — B13. Mirror the launcher and bar with mixed labels at normal and narrow widths and fractional scale. Check focus, anchoring and hit targets against [Grove](../design/README.md).

### 2026-12-19 · B13 · Mirrored launcher and taskbar

- State — Verified locally on `feat/b13-mirrored-layout` above B12 at `a8a3686`. The [session](../../crates/evergreen-session/src/main.rs) enables an opt-in layout for the [panel](../../crates/evergreen-panel/src/main.rs), launcher, quick launch, task buttons and tray. [Direction](../../crates/evergreen-panel/src/direction.rs) controls physical placement and arrow navigation. Kept [Grove](../decisions/0004-grove.md) and the default left-to-right layout. Updated interactions, development and quality guidance.
- Evidence — [Built-in display](../research/2026-12-19-mirrored-layout.md) at three scales with virtual input, eight test documents, ten status items and panel replacement. Reproduced a clipped Arabic title in the [live regression](../../crates/evergreen-session/tests/private.rs) before the fix. Verified formatting, Clippy, locked build, 82 unit tests, 56 live session cases, 16 live panel cases, permissions and measurement smoke with Intel and software rendering. Intel also passed sandbox permissions, 19 offline application cases including Chrome and Firefox, the search trace and the release search case. Checked physical binaries, links and diffs.
- Remaining — Two River frame deadlines during setup and exit on the final physical run. Manual input remains open. The scrollbar stays on the right. Translation and locale selection remain M4 work. B12 and B13 are unpushed.
- Resume — B14. Check [M2 exit criteria](../../ROADMAP.md) against Q1–Q3 and the [application matrix](../COMPATIBILITY.md). Exercise late duplicate-title changes and recovery with an active tray at normal and narrow widths.

### 2026-12-19 · D06 · Prioritize everyday workflows

- State — Updated the [roadmap](../../ROADMAP.md), [handoff](../../STATUS.md), [interactions](../INTERACTIONS.md), [browser checks](../COMPATIBILITY.md), [limits](../LIMITS.md), [architecture](../ARCHITECTURE.md) and [quality plan](../QUALITY.md). The [decision register](../decisions/README.md) reflects [task selection](../decisions/0001-compositor.md) and [settings](../decisions/0003-shell-platform.md). Retain existing checks and panel reload. Defer new translations, wider keyboard testing, display rotation, automatic reload of additional settings and a separate window chooser until needed. Reserve full desktop comparisons for release milestones.
- Evidence — Reviewed the active requirements against the Super+T, quick launch and composition checks. Verified relative links, tables, code fences, milestone and task references, the README handoff and Git diff whitespace. Only Markdown changed. No build or hardware run was needed.
- Remaining — M2 stays open. This branch starts from `3369815`. B12 and B13 remain separate local work. The cross-workspace recovery check still needs M3.
- Resume — B14. Run the [browser and document checks](../../STATUS.md) with duplicate titles and panel replacement. Expect no stale actions and one button per surviving window.

### 2026-12-19 · B14 · Duplicate tasks and panel recovery

- State — Verified locally on `test/b14-task-recovery` above B12, B13 and D06. Extended the [live tests](../../crates/evergreen-session/tests/private.rs), [document fixture](../../crates/evergreen-session/tests/fixtures/tasks.py), [offline runner](../../scripts/check-apps) and [application cases](../../scripts/tests/applications.py). Updated [development](../DEVELOPMENT.md), [compatibility](../COMPATIBILITY.md) and [handoff](../../STATUS.md). No change to [activation policy](../decisions/0001-compositor.md) or runtime code.
- Evidence — [B14 results](../research/2026-12-19-task-recovery.md). The built-in display passed with virtual input at 100%, 125% and 300%, including two panel replacements. Intel and software passed formatting, Clippy, locked build, 82 unit tests, 57 live session cases, 16 live panel cases and permissions. Intel also passed sandbox permissions, the search trace, measurement smoke and 21 offline cases including the release search test. Repeated the changed browser, tray and duplicate checks in software. Checked helper syntax, links and staged diffs.
- Remaining — One River frame warning during physical setup. Manual input, sustained use and single-window reuse remain unverified. M2 stays open. B12 through B14 are local. D06 is on `docs/desktop-priorities`.
- Resume — B15. Add keyboard and drag [task reordering](../INTERACTIONS.md). Preserve focus and individual targets through a reorder, cancellation and panel replacement at both widths.

### 2026-12-19 · B15 · Task order by drag and keyboard

- State — Pushed B12, B13 and B14 to their branches. Verified B15 on `feat/b15-task-order` above `9f290c0`. Updated the [task strip](../../crates/evergreen-panel/src/tasks.rs), [pointer handling](../../crates/evergreen-panel/src/pointer.rs), [manager](../../crates/evergreen-wm/src/panel.rs), [private protocol](../../crates/evergreen-state/src/lib.rs), [recovery](../../crates/evergreen-wm/src/recovery.rs), session and panel tests and [offline applications](../../scripts/tests/applications.py). Updated [interactions](../INTERACTIONS.md), [architecture](../ARCHITECTURE.md), [security](../SECURITY.md), [development](../DEVELOPMENT.md), [quality](../QUALITY.md), [compatibility](../COMPATIBILITY.md) and [handoff](../../STATUS.md). No change to the [shell decision](../decisions/0003-shell-platform.md).
- Evidence — [B15 results](../research/2026-12-19-task-order.md). Both physical layouts passed at three scales with injected input and two panel replacements each. Intel and software passed formatting, Clippy, locked build, 85 unit tests, 58 live session cases, 16 live panel cases, permissions and the four changed offline cases. Intel also passed sandbox permissions, measurement smoke, search tracing and all 21 offline cases. Checked documentation, helper syntax and diffs.
- Remaining — One early frame warning per physical run. No increase during the measured moves. Manual touchpad input and sustained use remain open. Drag covers visible buttons. The menu reaches hidden neighbours. No M2 sign-off or merge to main.
- Resume — B16. Verify single-window reuse and explicit activation against the [application matrix](../COMPATIBILITY.md). Keep the [physical input checks](../QUALITY.md) open.

### 2026-12-19 · B16 · Single-window application reuse

- State — Merged B12–B15 and D06 via [PR #8](https://github.com/esotericode/evergreen/pull/8) at `481a7d1`. Added the [reuse case](../../scripts/tests/applications.py) to [check-apps](../../scripts/check-apps) on `test/b16-application-reuse`. Updated [development](../DEVELOPMENT.md), [interactions](../INTERACTIONS.md), [quality](../QUALITY.md), [compatibility](../COMPATIBILITY.md) and [handoff](../../STATUS.md). The [activation policy](../decisions/0001-compositor.md) and runtime binaries are unchanged.
- Evidence — [B16 results](../research/2026-12-19-application-reuse.md). The [PR checks](https://github.com/esotericode/evergreen/actions/runs/50582497955) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50582849911) passed. The original System Monitor owner replied eight times per session. KWrite saved every edit. Minimized tasks stayed hidden until selection. Two physical sessions passed with injected input, two panel replacements each and no frame warnings. Intel passed all 22 offline cases including three consecutive repeats of the final reuse check. Software passed reuse and all three menu launches. A control with a skipped relaunch failed at the expected missing reply. Checked script syntax, links, tables and diffs.
- Remaining — Reuse can look silent until the user selects the task. The tested browser entries created new windows. Keep external links and workspace activation in M3. The physical checks used a real display with virtual input, leaving the manual keyboard and touchpad pass open.
- Resume — B17. Repeat the complete taskbar walkthrough from [STATUS](../../STATUS.md) on normal and narrow displays. Check the [M2 exit criteria](../../ROADMAP.md) before M3.

### 2026-12-20 · B17 · Combined taskbar walkthrough

- State — Confirmed B16 on GitHub at `1d0a02d`. Added two [offline cases](../../scripts/check-apps) to the [application runner](../../scripts/tests/applications.py) on `test/b17-taskbar-walkthrough`. Updated the [task list](../../crates/evergreen-panel/src/tasks.rs), [interaction guide](../INTERACTIONS.md), [development](../DEVELOPMENT.md), [quality](../QUALITY.md), [compatibility](../COMPATIBILITY.md) and [handoff](../../STATUS.md). Kept the [shell platform](../decisions/0003-shell-platform.md) and activation rules unchanged.
- Evidence — [B17 results](../research/2026-12-20-taskbar-walkthrough.md). Firefox and Chrome each passed on the built-in panel with injected input and on virtual outputs with Intel and software rendering. Both renderers passed formatting, Clippy, locked build, 85 unit tests, 58 live session cases, 16 live panel cases and permissions. Intel also passed the sandbox permission case, measurement smoke, search tracing and all 24 offline cases. Checked script syntax, links and diffs.
- Remaining — Each physical browser run logged one early frame warning. Separate captures and two release traces showed a soft first menu frame at higher scales. Manual touchpad use and typing immediately after dismissal remain unverified. Keep M2 open.
- Resume — B18. Repeat the [menu scale check](../research/2026-12-20-menu-scale.md) and inspect the first visible frame without compromising input or introducing a delay.

### 2026-12-20 · B17 and B18 · Routine laptop scales

- State — Updated the [quality plan](../QUALITY.md#physical-session-on-a-dedicated-test-machine), [test steps](../DEVELOPMENT.md), [reuse check](../research/2026-12-19-application-reuse.md) and [handoff](../../STATUS.md) on `test/b17-taskbar-walkthrough`. Use 200% in place of 300% for routine laptop checks. Kept earlier measurements and [platform choices](../decisions/0003-shell-platform.md) intact.
- Evidence — Repeated the [Firefox and Chrome walkthroughs](../research/2026-12-20-taskbar-walkthrough.md) on Intel at 125% and 200%. Both passed on the built-in display with injected input and on the virtual output, including compact overflow. Each run logged one River frame warning. Checked links, formatting and diffs.
- Remaining — The first physical menu probe read the session log before creation. After waiting for the file, the [first heading capture](../research/2026-12-20-menu-scale.md) differed on all four opens at 200%. Hands-on input remains open. No software changes, so the full suite was not repeated.
- Resume — B18. Check the first visible menu at 100%, 125% and 200% for stable text and immediate keyboard input.

### 2026-12-20 · B18 · Start the menu at the current display scale

- State — Verified on `fix/b18-first-menu-frame`. Imported the [Wayland event loop](../../vendor/README.md) separately at `1dfb8be`. The local change to [push_shell](../../vendor/exwlshellev/src/lib.rs) reuses a live layer scale on the same output. Updated [Cargo](../../Cargo.toml), [CI](../../.github/workflows/session.yml), [notices](../../LICENSE.md), [architecture](../ARCHITECTURE.md), [development](../DEVELOPMENT.md), [quality](../QUALITY.md) and [handoff](../../STATUS.md). [Iced and River](../decisions/0003-shell-platform.md) stay upstream.
- Evidence — [B18 results](../research/2026-12-20-menu-scale.md). The [regression](../../crates/evergreen-panel/tests/support/scale.rs) failed at 125% on the original adapter. It passed five repeats each on Intel and in software. All 20 physical samples and 30 release opens matched. Firefox and Chrome passed both walkthroughs. Formatting, Clippy, locked builds, 85 unit tests, 58 live session and 17 live panel tests and permissions passed on both renderers. Also checked sandbox permissions, measurement smoke, search tracing, offline search, links and diffs.
- Remaining — Review the override on adapter upgrades. The first layer on a newly connected display still has no prior scale. The physical checks used injected input. Attachment timing excludes display presentation. See the report for startup warnings.
- Resume — B19. Review [M2 exit criteria](../../ROADMAP.md) and complete the [physical input checks](../research/2026-12-20-taskbar-walkthrough.md).

### 2026-12-20 · B18 · Keep live checks in the active checkout

- State — Updated the [shared helper](../../crates/evergreen-test-support/src/lib.rs), [build notes](../DEVELOPMENT.md) and [handoff](../../STATUS.md) on `fix/b18-first-menu-frame`. The helper previously embedded its own build directory. After the comparison checkout was deleted, a repeat failed before launching River. The Intel suite passed again after rebuilding the helper in the current checkout.
- Evidence — With the fix, built each of the panel and session test executables separately in a temporary copy using the same Cargo target directory. Renamed the copy and reran the matching command from the real checkout. Cargo reused the compiled tests. A trace of directory changes confirmed both companion builds used the current checkout. The first-buffer and keyboard terminal cases passed. Repeated formatting, Clippy, locked builds, 85 unit tests, 58 live session cases, 17 live panel cases and permissions successfully on both renderers.
- Remaining — Directly invoking a test executable without Cargo's runtime variables still uses its original source location. Prefer [Cargo test commands](../DEVELOPMENT.md). The production binaries are unchanged.
- Resume — B19, the [M2 exit review](../../STATUS.md).

### 2026-12-20 · B19 · Merge and M2 automated review

- State — Merged [PR #9](https://github.com/esotericode/evergreen/pull/9) into main at `5022f28`. On `test/b19-m2-exit` added `resize-title` to the [offline runner](../../scripts/check-apps), [application cases](../../scripts/tests/applications.py) and [pointer example](../../crates/evergreen-test-support/examples/app-pointer.rs). Updated [quality](../QUALITY.md), [browser](../COMPATIBILITY.md), [development](../DEVELOPMENT.md) and [handoff](../../STATUS.md) notes. No production changes since the merge.
- Evidence — [M2 review](../research/2026-12-20-m2-review.md). PR and main CI passed, as did formatting, Clippy, the locked build, 85 unit tests, 58 live session cases, 17 panel cases, permissions, search tracing and 16 offline application cases. The new test caught the pre-fix title stretch. A baseline taken too soon after a scale change failed on software. Confirmed it changed before any motion, required two matching pre-drag captures and passed three software repeats. All 719 final physical title samples matched. All 40 injected keys arrived, including 20 under load. Reviewed diffs and links.
- Remaining — The physical probes used injected input. Their timings cannot establish touchpad feel or guarantee delivery during the focus transition. Keep physical input feedback separate and preserve the earlier [keyboard observation](../research/2026-12-19-close-focus.md).
- Resume — B19. Record the hands-on result and reconcile the [M2 exit criteria](../../ROADMAP.md) before M3.

### 2026-12-20 · B19 · Hands-on pass and M2 exit

- State — Completed the [M2 review](../research/2026-12-20-m2-review.md) on `test/b19-m2-exit`. Moved the [handoff](../../STATUS.md) to M3 and retained the [planned interaction rules](../INTERACTIONS.md).
- Evidence — The maintainer reported smooth rapid resizing, moving a minimized task and immediate typing after search dismissal using the test laptop at 125%. This complements the separate automated load check and narrow-output coverage. All nine standard offline cases also passed in software. Checked links and diffs.
- Remaining — Manual results cover one display under ordinary load. Keep monitoring [focus under load](../research/2026-12-19-close-focus.md), startup warnings and long title clipping. Full [A1 and A2](../COMPATIBILITY.md) acceptance continues beyond M2.
- Resume — W01. Preserve normal geometry on maximize and restore for [Q4](../QUALITY.md). Check repeated requests and the reserved area above the bar.

### 2026-12-20 · W01 · Maximize and restore on one display

- State — Implemented [placement](../../crates/evergreen-wm/src/geometry.rs), focused shortcuts, application requests, title double-click and pull with Escape cancellation on `feat/w01-maximize` above B19 at `723ccb3`. The [manager and launcher checkpoint](../../crates/evergreen-state/src/layout.rs) now saves normal geometry and a maximized flag in version 6. Updated the [interaction rules](../INTERACTIONS.md), [architecture](../ARCHITECTURE.md), [security](../SECURITY.md), [development guide](../DEVELOPMENT.md), quality, compatibility and [handoff](../../STATUS.md).
- Evidence — [W01 results](../research/2026-12-20-maximize.md). Formatting, Clippy, locked build, 90 unit tests, 59 live session cases, 19 panel cases and one permission case passed on software and GPU paths, including the sandbox on the dedicated host. Nine standard offline cases and three new [placement cases](../../scripts/tests/applications.py) passed on both. GPU smoke and rapid title resize passed. The physical display checks covered KWrite, Firefox and Google Chrome at 100%, 125% and 200% with scripted input. Corrected the client test to distinguish window renders from area reports and restored an initially maximized browser before taking the normal baseline.
- Remaining — One physical Firefox restore at 125% timed out. The next run and ten consecutive cycles passed. Retain the final geometry on recurrence. M3 hands-on feel, task menu placement commands, fullscreen, external displays and the rest of [Q4–Q6](../QUALITY.md) remain open.
- Resume — W02. Implement keyboard snapping from [geometry](../../crates/evergreen-wm/src/geometry.rs) and [shortcuts](../../crates/evergreen-wm/src/shortcuts.rs). Check adjacent outer bounds at odd widths and restore after a side change and maximize.

### 2026-12-20 · W02 · Snap left and right on one display

- State — Completed keyboard snapping on `feat/w02-snapping` above W01 at `4fca9aa`. Updated [placement](../../crates/evergreen-wm/src/geometry.rs), [shortcuts](../../crates/evergreen-wm/src/shortcuts.rs), pointer cancellation, [frame rendering](../../crates/evergreen-wm/src/decorations.rs) and [recovery](../../crates/evergreen-state/src/layout.rs). Version 7 keeps the side and the original rectangle. Updated [controls](../INTERACTIONS.md), architecture, security, test guidance, [browser coverage](../COMPATIBILITY.md) and [handoff](../../STATUS.md).
- Evidence — [W02 checks](../research/2026-12-20-snapping.md). Formatting, Clippy, locked build, 94 unit tests, 60 live session cases, 20 panel cases, permissions, two snapping and three maximize cases passed on software and GPU paths. The dedicated host also passed the sandboxed permission, smoke and rapid resize checks. Scripted console runs covered two editors through 200% and each browser alongside an editor through 175%. A green background exposed a translucent Chrome edge. After clipping shadows and backing the inner column, the sampled seam showed no green with either browser.
- Remaining — At 200% the browser minimum width exceeded the available half. Both returned to floating sizes. Clients may round their dimensions. Hands-on input and multiple outputs remain untested for W02.
- Resume — W03. Use the same placement rules for drag previews and release. Test leaving the edge, Escape, changes of focus and scale, and applications that cannot fit.

### 2026-12-20 · W03 · Preview and apply a drag to the screen edge

- State — Implemented [pointer placement](../../crates/evergreen-wm/src/pointer.rs) and a [noninteractive outline](../../crates/evergreen-wm/src/decorations/preview.rs) on `feat/w03-snap-preview` above W02 at `5711d72`. The [geometry](../../crates/evergreen-wm/src/geometry.rs) now preserves the restore position across repeated old dimensions. Updated [frame tests](../../crates/evergreen-panel/tests/support/frames.rs), the session test pointer setup, [application checks](../../scripts/tests/applications.py), [interaction rules](../INTERACTIONS.md), architecture, compatibility, quality, development and [handoff](../../STATUS.md). The manager owns the overlay as proposed in [0005](../decisions/0005-window-manager-and-shell.md).
- Evidence — [W03 results](../research/2026-12-20-snap-preview.md). Formatting, Clippy, locked builds, 98 unit tests, 60 live session cases, 23 panel cases, a permission test and seven application cases passed on software and GPU paths. GPU smoke and sandboxed permissions passed. The recovery click went from 17 failures in 20 runs to 20 passes after attaching the virtual mouse before replacement. A 250 ms client stall reproduced the Firefox restore bug. The new regression case and ten Firefox repeats passed after the fix. The physical console covered KWrite, Firefox and Google Chrome through 200% scale. Across 50 warm edge entries, p95 to manager submission was 3.09 ms.
- Remaining — Physical presentation latency, touchpad feel and shared edges need separate checks. Browser startup warnings continue. The earlier W01 physical timeout at 125% remains unattributed. M3 and [Q4–Q6](../QUALITY.md) stay open.
- Resume — W04. Test client-requested fullscreen and exit on one display. Preserve each previous placement, frame, focus and taskbar reservation. Repeat with both browsers.

### 2026-12-20 · H01-F · New windows open behind the current task

- State — The maintainer reported that newly opened programs appeared behind current work on the W03 console at 125%. The [manager](../../crates/evergreen-wm/src/main.rs) places newcomers at the bottom and [focus policy](../../crates/evergreen-wm/src/policy.rs) normally leaves typing with the active window. Recorded the observation in [STATUS](../../STATUS.md) on `fix/new-window-focus` above `31f87a8`.
- Evidence — In the console session, the first task retained focus as the count grew from one to three. On a private GPU output, `./scripts/check-apps` cases `quick-kwrite`, `launch-firefox` and `quick-chrome` all passed their existing checks for an inactive second window. The `reuse` case confirmed that relaunching an existing System Monitor window preserved the editor's focus. Software checks for KWrite, Firefox, two quick launches, terminal activation and panel replacement also passed.
- Remaining — River cannot reliably associate an ordinary activation request with a target. Applying a foreground rule to all newly created independent windows can interrupt typing when a background application opens one. [Decision 0001](../decisions/0001-compositor.md) rules out guessing which existing window a launch reused.
- Resume — Confirm the new-window policy with the maintainer before changing focus. Test overlapping windows and keyboard delivery, dismissal of focused layers, dialogs, manager replacement and same-window reuse separately.

### 2026-12-20 · H01-F · Raise and focus new independent windows

- State — Implemented [0006](../decisions/0006-new-window-focus.md) on `fix/new-window-focus` above W03. The [manager](../../crates/evergreen-wm/src/main.rs) and [focus policy](../../crates/evergreen-wm/src/policy.rs) choose one eligible window per batch. Updated [session](../../crates/evergreen-session/tests/private.rs), [panel](../../crates/evergreen-panel/tests/river.rs), [application](../../scripts/tests/applications.py) and [switch](../../scripts/measure-session) checks, interaction and development guidance, trust limits and [handoff](../../STATUS.md).
- Evidence — [H01-F results](../research/2026-12-20-new-window-focus.md). The old manager failed the overlap case. Software and GPU runs passed formatting, Clippy, locked builds, 100 unit tests, 61 live session cases, 24 panel cases, one permission test, switch smoke and 23 application cases. Scripted launches on the built-in display at 125% advanced focus through KWrite, Firefox, Chrome and a second KWrite. Alt+F4 returned through the previous tasks.
- Remaining — Background apps can interrupt typing by opening independent windows. [D05](../decisions/0001-compositor.md) still protects existing windows. Browser link reuse across workspaces awaits workspace support. Browser startup frame warnings remain. The physical check used scripted input.
- Resume — W04. Start with a single-output fullscreen request and exit in the [frame tests](../../crates/evergreen-panel/tests/support/frames.rs). Check restored placement, focus and taskbar space in both browsers.

### 2026-12-20 · B19, W01–W03 and H01-F · Merge the M2 review, placement and launch focus

- State — Merged [PR #10](https://github.com/esotericode/evergreen/pull/10) at `7d03531` after [new window focus](../decisions/0006-new-window-focus.md) and the preceding M3 placement work. Updated the [handoff](../../STATUS.md).
- Evidence — GitHub's [pull request job](https://github.com/esotericode/evergreen/actions/runs/50647958268) and [main job](https://github.com/esotericode/evergreen/actions/runs/50648584560) passed. The merge tree matched `84efac0`.
- Remaining — Existing activation targets still need explicit selection. Background applications can interrupt typing with a new independent window.
- Resume — W04 on the merged tree.

### 2026-12-20 · W04 · Fullscreen on one display

- State — Implemented client fullscreen and exit on `feat/w04-fullscreen` above `7d03531`. Updated the [manager](../../crates/evergreen-wm/src/main.rs), [geometry](../../crates/evergreen-wm/src/geometry.rs), panel state, pointer and shortcuts. Added [frame tests](../../crates/evergreen-panel/tests/support/frames.rs), [GTK recovery](../../crates/evergreen-session/tests/private.rs) and [browser checks](../../scripts/tests/applications.py). Reconciled interaction, architecture, quality, compatibility, development and [handoff](../../STATUS.md) guidance. The [River decision](../decisions/0001-compositor.md) and wire formats stand.
- Evidence — [W04 results](../research/2026-12-20-fullscreen.md). The baseline ignored fullscreen. A 250 ms client delay then exposed a lost restore position. Both regression cases passed after the changes. Firefox and Chrome each completed seven private fullscreen cycles on software rendering and the test GPU. Both also completed three F11 cycles on the physical console at 125% with keyboard input after every return. Formatting, Clippy, locked builds, 101 unit tests, 62 session cases, 27 panel cases, one permission case, switch smoke and nine application cases passed on both paths. The GPU permission case ran in the sandbox.
- Remaining — Multi-output placement, manual feel and presentation latency remain untested. Browser frame warnings continue. Track the tray and menu dismissal timeouts under load separately. The local panel suite passed with three test threads. The test now waits for fresh focus and visible controls. M3 and [Q4–Q6](../QUALITY.md) remain open.
- Resume — W05. Select a parent with a live dialog and verify stacking, typing and focus return before starting Alt+Tab.

### 2026-12-20 · W04 · Merge fullscreen and return

- State — Merged [PR #11](https://github.com/esotericode/evergreen/pull/11) at `5c48a44` and updated the [handoff](../../STATUS.md). Both development checkouts started W05 from that merge.
- Evidence — GitHub's [pull request job](https://github.com/esotericode/evergreen/actions/runs/50650281714) and [main job](https://github.com/esotericode/evergreen/actions/runs/50650778891) passed. The tree matched `60c7104`.
- Remaining — [W04](../research/2026-12-20-fullscreen.md) covers one display. Keep mixed outputs, presentation timing and hands-on checks open.
- Resume — W05 on the merged tree.

### 2026-12-20 · W05 · Keep dialogs above their owners and resume them on selection

- State — Implemented [stacking](../../crates/evergreen-wm/src/stacking.rs) and [focus return](../../crates/evergreen-wm/src/policy.rs) on `feat/w05-dialog-stacking` above `5c48a44`. Updated manager task handling, [frame tests](../../crates/evergreen-panel/tests/support/frames.rs), [GTK tests](../../crates/evergreen-session/tests/private.rs), [application checks](../../scripts/tests/applications.py) and [test input](../../crates/evergreen-test-support/examples/app-escape.rs). Reconciled interaction, architecture, trust, limits, compatibility, quality, [test instructions](../DEVELOPMENT.md) and [handoff](../../STATUS.md). [Decision 0006](../decisions/0006-new-window-focus.md) stands.
- Evidence — Both regressions failed before the change. [W05 checks](../research/2026-12-20-dialog-stacking.md) passed on software rendering and the test GPU. Formatting, Clippy, locked builds, 104 unit tests, 63 session cases, 28 panel cases, one permission case, switch smoke and 14 application cases passed. Both final browser checks passed three times per renderer. On the physical console at 125%, Escape and Alt+F4 each closed the chooser and restored page input in both browsers. Cancelling the KWrite prompt preserved both edits each time.
- Remaining — Automated input on a physical display. Check the built-in keyboard and touchpad by hand. River lacks a reliable blocking hint, so each toplevel keeps its button. Three frame deadline warnings occurred in the final console run. Workspaces, mixed outputs, XWayland and broader [Q5–Q6](../QUALITY.md) coverage remain open.
- Resume — W06. Exercise forward and reverse Alt+Tab, release, cancellation, vanished candidates and live dialogs with three windows before workspace work.

### 2026-12-20 · W05 · Merge dialog focus and stacking

- State — Merged [PR #12](https://github.com/esotericode/evergreen/pull/12) at `363e77d`. Updated the [handoff](../../STATUS.md) and based W06 on the same merge on both laptops.
- Evidence — GitHub's [pull request job](https://github.com/esotericode/evergreen/actions/runs/50652553989) and [main job](https://github.com/esotericode/evergreen/actions/runs/50653070562) passed. The tree matched `e1422a1`.
- Remaining — [W05](../research/2026-12-20-dialog-stacking.md) retains separate buttons while blocking hints remain unavailable.
- Resume — W06 on the merged tree.

### 2026-12-20 · W06 · Switch windows on Alt release

- State — Implemented [manager traversal](../../crates/evergreen-wm/src/switcher.rs), a [non-interactive panel overlay](../../crates/evergreen-panel/src/tasks/switcher.rs) and shortcut help on `feat/w06-alt-tab` above `363e77d`. Updated [private state](../../crates/evergreen-state/src/lib.rs) to version 10. Keep manager and panel together. Recovery stays at version 7. Added [live session tests](../../crates/evergreen-session/tests/private.rs), [browser checks](../../scripts/tests/applications.py) and a [shared test keyboard](../../crates/evergreen-test-support/src/keyboard.rs). Reconciled [proposal 0005](../decisions/0005-window-manager-and-shell.md), interactions, architecture, trust, compatibility, limits, quality, development and [handoff](../../STATUS.md).
- Evidence — [W06 results](../research/2026-12-20-alt-tab.md). The W05 baseline kept typing in the wrong window. Both software and GPU paths passed formatting, Clippy, locked builds, 106 unit tests, 67 session cases, 28 panel cases, one permission case, switch smoke and 16 application checks with the Firefox exception below. A duplicate-title click timed out once. Five repetitions and the full suite passed after waiting for hover. Physical console tests covered six windows at 100%, 125% and 200%, both browsers and KWrite at 125%. The manager committed with a suspended panel and cancelled across panel loss in private sessions.
- Remaining — Windowed Firefox can expose its menu bar on Alt release after Escape. A second Escape restores page input. Confirm with physical keys and revisit [Q5](../QUALITY.md) before milestone exit. Multi-output behavior, XWayland, guest conflicts and presentation latency remain open.
- Resume — W07. Switch between two workspaces with a minimized window, check the task list and focus on each, then move a document with its dialog.

### 2026-12-20 · W06 · Merge Alt+Tab

- State — [PR #13](https://github.com/esotericode/evergreen/pull/13) merged `84dcd30` as `a9d203d` on main.
- Evidence — The private session workflow passed on the [pull request](https://github.com/esotericode/evergreen/actions/runs/50655854208) and [main](https://github.com/esotericode/evergreen/actions/runs/50656444695).
- Remaining — Confirm [windowed Firefox cancellation](../research/2026-12-20-alt-tab.md) with a physical keyboard.
- Resume — W07 on the merged tree.

### 2026-12-20 · W07, F01, F02 · Switch workspaces and send window families

- State — Implemented two workspaces on `feat/w07-workspaces` above `a9d203d`. Updated the [manager](../../crates/evergreen-wm/src/workspaces.rs), [panel](../../crates/evergreen-panel/src/launcher.rs), [state channel](../../crates/evergreen-state/src/lib.rs) and [session checkpoint](../../crates/evergreen-state/src/layout.rs). Ship the three binaries together for versions 11 and 8 respectively. Added [live cases](../../crates/evergreen-session/tests/private.rs) and [browser link checks](../../scripts/tests/applications.py). Updated [proposal 0005](../decisions/0005-window-manager-and-shell.md), interactions, compatibility, development, architecture, trust, quality, limits and [handoff](../../STATUS.md).
- Evidence — [W07 results](../research/2026-12-20-workspaces.md). Both software and GPU paths passed formatting, Clippy, locked builds, 109 unit tests, 73 live session cases, 28 panel cases, a permission case, smoke and 13 application scenarios. The GPU permission case used Bubblewrap. The first overflow run exposed a displaced reorder command. Both full suites passed after restoring its keyboard position. A physical release build kept edits separate at 100%, 125% and 200%. At 125% a save prompt moved with its owner. Firefox and Chrome each opened a link on workspace 2 while KWrite retained typing. Task click, Super+T and target loss passed. The direct console driver needed the same ambient capability clearing as the launcher for Firefox.
- Remaining — Links can open silently. Preserve [explicit selection](../decisions/0001-compositor.md). Cancelling a confirmed exit leaves surviving documents on the active workspace. The console used scripted input. Physical keys, touchpad feel, mixed displays, XWayland and guest conflicts remain open. No second display was used.
- Resume — W08. Detach and reattach a local browser tab and check placement, task identity and typing across workspaces. Try popups separately.

### 2026-12-20 · W07 · Merge workspaces

- State — [PR #14](https://github.com/esotericode/evergreen/pull/14) merged `954d3c7` as `bb1a34e` on main.
- Evidence — The private session workflow passed on the [pull request](https://github.com/esotericode/evergreen/actions/runs/50658126690) and [main](https://github.com/esotericode/evergreen/actions/runs/50658689742). The merged tree matched the reviewed branch.
- Remaining — [Silent link opens](../research/2026-12-20-workspaces.md) can still require checking the other workspace.
- Resume — W08 on the merged tree.

### 2026-12-20 · W08 · Detach and reattach browser tabs

- State — Verified with limits on `feat/w08-browser-tabs` above `bb1a34e`. Added [two application checks](../../scripts/check-apps) and [local test pages and gestures](../../scripts/tests/applications.py). Kept [focus policy](../decisions/0006-new-window-focus.md) unchanged.
- Evidence — [W08 results](../research/2026-12-20-browser-tabs.md). Firefox and Google Chrome each completed the console checks at 100% and 125% with scale changes up to 200%. Software and GPU paths each passed formatting, Clippy, locked builds, 109 unit tests, 73 live session cases, 28 live panel cases, a permission test, measurement smoke and ten application cases covering tabs, switching, dialogs, workspace links and the walkthrough. The Chrome tab case passed through its explicit recovery path. Relative links and diff checks passed.
- Remaining — Windows appeared on release. Chrome lost keyboard focus on reattachment. Minimize and restore to resume typing. Retest both behaviors after updates. Scripted input leaves touchpad feel and immediate typing for a hands-on pass. No external display tested.
- Resume — W09. Start with the [launcher](../../crates/evergreen-session/src/main.rs) and two private outputs. Check the bar, focus and a live dialog when one output disappears.

### 2026-12-20 · W08 follow-up · Defer live tab dragging

- State — The maintainer deferred [a window following the pointer](../research/2026-12-20-browser-tabs.md) until browser and protocol support changes. Preserve detachment on release.
- Evidence — Both browser tab cases passed on software and GPU. Chrome reported the known keyboard recovery path after reattachment.
- Remaining — Check for seamless detachment and keyboard delivery on future updates. Keep [upstream River](../decisions/0001-compositor.md) intact.
- Resume — W09 on top of `c4e8c59`.

### 2026-12-20 · W09 · Window placement on two displays

- State — Implemented [output tracking](../../crates/evergreen-wm/src/outputs.rs), mixed-scale movement, exposed-edge snapping, keyboard transfer of linked windows and [two private outputs](../../crates/evergreen-session/src/main.rs) on `feat/w09-display-changes` above W08. Fixed a panel restart timeout after moving the bar's output to the right.
- Evidence — [W09 results and repeat steps](../research/2026-12-20-display-changes.md). Software and GPU each passed formatting, Clippy, locked builds, 110 unit tests, 77 live session cases, 28 panel cases, one permission check, measurement smoke and 12 application checks. The four new display cases passed three more consecutive runs on each renderer. The release build on the built-in display with a virtual neighbor passed KWrite drag, prompt and save checks plus Firefox and Google Chrome fullscreen removal, restore and typing. Relative links, tables, fences and diff checks passed.
- Remaining — The laptop had no physical external monitor attached. Repeat [Q4–Q6](../QUALITY.md) with physical input, a dock and mixed refresh rates. Manager replacement still requires a valid single-output checkpoint.
- Resume — W10. Start with [recovery](../../crates/evergreen-wm/src/recovery.rs) and test unchanged and reduced output sets with two private displays.

### 2026-12-20 · W09-F · Free dragging and reachable drops

- State — On `feat/w09-free-drag` above W09, changed [floating geometry](../../crates/evergreen-wm/src/geometry.rs), [pointer handling](../../crates/evergreen-wm/src/pointer.rs), rendering and output removal. Updated the River, GTK and KWrite checks and the interaction, architecture, quality and development guides.
- Evidence — [Repeat steps and results](../research/2026-12-20-free-drag.md). Both renderers passed formatting, Clippy, locked builds, 114 unit, 78 session, 30 panel and one permission test, measurement smoke and 15 application workflows. Ten focused cases passed eight additional rounds on each renderer. Used the built-in display for KWrite at three scales, Firefox and Chrome at 125% and removal of a virtual neighbor.
- Remaining — Synthetic input leaves touchpad feel open. No external monitor was connected. The [Chrome tab reattachment issue](../research/2026-12-20-browser-tabs.md) persists. A replacement manager safely fits a partial drop back onto the display.
- Resume — W10. Exercise [manager replacement](../../crates/evergreen-wm/src/recovery.rs) with a document and prompt on a second display, including a changed output set.

### 2026-12-20 · W08, W09 and W09-F · Merge

- State — [PR #15](https://github.com/esotericode/evergreen/pull/15) merged at `36f259c`, including browser tab checks, display transfers and free dragging.
- Evidence — [PR checks](https://github.com/esotericode/evergreen/actions/runs/50668243120) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50668720666) passed. Confirmed the merged tree matched the tested branch.
- Remaining — Keep the [Chrome tab reattachment limit](../research/2026-12-20-browser-tabs.md) visible. Physical dock removal still needs an external display.
- Resume — W10 on the merged tree.

### 2026-12-20 · W10 · Manager recovery on two displays

- State — On `feat/w10-display-recovery`, updated the [layout packet](../../crates/evergreen-state/src/layout.rs), [output tracking](../../crates/evergreen-wm/src/outputs.rs), manager checkpoint and restore, launcher, panel and session tests. Updated guidance and [proposal 0005](../decisions/0005-window-manager-and-shell.md). Rebuild the launcher and manager together for checkpoint 9.
- Evidence — [W10 methods and results](../research/2026-12-20-display-recovery.md). Both renderers passed formatting, Clippy, locked builds, 115 unit tests, 81 live session cases, 30 live panel cases, the permission check, measurement smoke and 14 application workflows. Ten further rounds of five focused tests passed per renderer. Six release sessions on the laptop exercised KWrite, Firefox and Chrome with a virtual neighbor.
- Remaining — No physical external monitor was attached. Mixed refresh, docking and lock transitions remain open. The software workspace-menu test needed waits for visible selection. Its earlier intermittent failure remains unexplained.
- Resume — W11. Trace attention for links opened on another workspace with both browsers. Verify that the sending application keeps typing and ordinary title changes do not trigger an indication.

### 2026-12-20 · W10 · Merge

- State — [PR #16](https://github.com/esotericode/evergreen/pull/16) merged at `9a30f27`. The merged tree matched the tested branch.
- Evidence — [PR checks](https://github.com/esotericode/evergreen/actions/runs/50670387176) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50670874822) passed.
- Remaining — [Physical docking](../research/2026-12-20-display-recovery.md) still needs a second physical display.
- Resume — W11 on the merged tree.

### 2026-12-20 · W11 · Attention on another workspace

- State — On `feat/w11-workspace-attention`, extended the [browser tests](../../scripts/tests/applications.py) and updated the test, compatibility and limitations guides. Compared a routine title change with one link dispatch. Retained [explicit selection](../decisions/0001-compositor.md) for existing windows.
- Evidence — [W11 method and results](../research/2026-12-20-workspace-attention.md). Software and GPU runs each passed formatting, Clippy, locked builds, 115 unit tests, 81 live session tests, 30 live panel tests, one permission check, measurement smoke and eight browser workflows including recovery paths. Four additional rounds of each browser’s workspace test passed per renderer. Both browsers completed the release check on the built-in display at 100%, 125% and 200%.
- Remaining — River gave the manager the same title event in both cases. The link opened silently. Input was synthetic. Notification actions need a separate M4 check. The [Chrome reattachment](../research/2026-12-20-browser-tabs.md) and [Firefox Alt-menu](../research/2026-12-20-alt-tab.md) limits recurred on both renderers.
- Resume — W12. Test a legacy X11 window alongside a native editor using a private XWayland display. Check focus, placement, dialogs and teardown.

### 2026-12-20 · W11 · Merge

- State — [PR #17](https://github.com/esotericode/evergreen/pull/17) merged at `6a3356b`. The merged tree matched the tested branch.
- Evidence — [PR checks](https://github.com/esotericode/evergreen/actions/runs/50673852047) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50674355721) passed.
- Remaining — A [cross-workspace link](../research/2026-12-20-workspace-attention.md) can still open silently. Preserve the [explicit selection policy](../decisions/0001-compositor.md).
- Resume — W12 on the merged tree.

### 2026-12-20 · W12 · X11 applications in a private session

- State — On `feat/w12-xwayland-apps`, extended [check-apps](../../scripts/check-apps), the [application fixture](../../scripts/tests/applications.py) and the [standard keyboard driver](../../crates/evergreen-test-support/examples/app-switch.rs). Reconciled development, quality, trust and limitation guides. The ordinary launcher remains Wayland-only.
- Evidence — [W12 results](../research/2026-12-20-xwayland.md). Software and GPU runs each passed formatting, Clippy, locked builds, 115 unit tests, 81 live session tests, 30 live panel tests, the permission check, measurement smoke and 11 application workflows. Eight more X11 runs per renderer passed. A missing xterm produced the expected prerequisite error. The built-in display passed at 100%, 125% and 200%, with two further runs for visual inspection.
- Remaining — Synthetic input, one physical output and an isolated X server. The initial temporary keymap missed terminal input. The standard keymap passed with all three lines intact. [Firefox’s Alt menu](../research/2026-12-20-alt-tab.md) still needed the second Escape after cancellation. Dock removal needs an external monitor.
- Resume — W13. Compare host and guest shortcuts with a real viewer in windowed and fullscreen modes. Check host recovery on focus loss and disconnect.

### 2026-12-20 · W13 · Host and guest shortcuts

- State — On `feat/w13-viewer-shortcuts` above W12 at `29b69af`, added a [viewer case](../../scripts/check-apps) to the [application fixture](../../scripts/tests/applications.py) and layout changes to the [test keyboard](../../crates/evergreen-test-support/src/keyboard.rs). Updated interaction, quality, development, trust and limitations guides. Kept host bindings unchanged.
- Evidence — [Viewer results](../research/2026-12-20-viewer-shortcuts.md). Software and GPU runs each passed formatting, Clippy, locked builds, 115 unit tests, 81 live session tests, 30 live panel tests, the permission check, measurement smoke and 11 application workflows. Four more viewer runs passed per renderer. A missing viewer produced a clear prerequisite error. The built-in display passed at 100%, 125% and 200%. Host typing returned after each fullscreen disconnect.
- Remaining — After host restore, Remote Viewer needed two F11 presses to re-enter fullscreen. A guest can see a bare Alt or Super. The input was synthetic and the loopback desktop had no guest window manager. Try a booted VM and physical keys. The [windowed Firefox menu](../research/2026-12-20-alt-tab.md) again needed the second Escape on both renderers.
- Resume — W14. Review snapping, focus, prompts and workspace feedback in one [M3 polish check-in](../QUALITY.md). Physical docking still needs an external display.

### 2026-12-20 · W14 · Menu and window switching polish

- State — On `feat/w14-shell-polish` above W13 at `9ed4e75`, refined [Back and page navigation](../../crates/evergreen-panel/src/launcher.rs), [Alt+Tab](../../crates/evergreen-panel/src/tasks/switcher.rs) and [task labels](../../crates/evergreen-panel/src/tasks.rs) following [Grove](../decisions/0004-grove.md). Added coverage for Back, title handling and prompts. Updated the [live cases](../../crates/evergreen-session/tests/private.rs), [browser fixture](../../scripts/tests/applications.py), interaction guide, development guide and quality checks.
- Evidence — [W14 walkthrough and results](../research/2026-12-20-shell-polish.md). Release sessions on the built-in display at 100%, 125% and 200% returned to identical menu captures and confirmed typing after prompt dismissal. Software and GPU passed formatting, Clippy, locked builds, 117 unit tests, 82 session cases, 30 panel cases, the permission check, search trace, measurement smoke and 15 application workflows. The GPU also passed XWayland and viewer recovery.
- Remaining — Input was scripted on a single display. Each release pass logged six River frame deadline warnings. The known Firefox second Escape and viewer fullscreen limits recurred. At 200% the browser minimum width exceeded a half-screen. Long labels can still clip.
- Resume — W15. Review Q4–Q6 against the M3 exit criteria, repeat the walkthrough by hand and check dock removal with a live prompt on a second display.

### 2026-12-20 · W12–W14 · Merge

- State — [PR #18](https://github.com/esotericode/evergreen/pull/18) merged at `fdb6027`. The tree matched `31a3939` on both laptops.
- Evidence — [PR checks](https://github.com/esotericode/evergreen/actions/runs/50680205494) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50680745479) passed.
- Remaining — W12–W14 limitations apply. Keep the release checks for physical input, dock removal and a booted guest open.
- Resume — W15 on the merged tree.

### 2026-12-20 · W15 · M3 review and booted guest

- State — On `test/w15-m3-review` from `fdb6027`, added a [diskless Linux console](../../scripts/tests/vm.py) to the [offline runner](../../scripts/check-apps). Shared the [viewer workflow](../../scripts/tests/applications.py) between VNC and SPICE. Updated the handoff, development, quality, interaction, security and limits guides. Kept the [River baseline](../decisions/0001-compositor.md) unchanged.
- Evidence — [Q4–Q6 review and repeat steps](../research/2026-12-20-m3-review.md). Both renderers passed formatting, Clippy, locked builds, 117 unit tests, 82 live session cases, 30 panel cases, permissions, measurement smoke and 19 application workflows including documented recovery. An early VM run missed a shortcut. After requiring the guest name and a plain-key acknowledgement, five Intel and four software runs passed. Release sessions on the built-in display at 100%, 125% and 200% saved the host edit after disconnect. Each logged two River frame deadline warnings.
- Remaining — M3 stays open. The VM uses a console with synthetic input. Guest menu behavior, physical input and a real mixed-refresh dock remain unverified. Only the built-in display was connected. Chrome reattachment, Firefox cancellation, silent links and the second F11 in Remote Viewer still need their documented workarounds.
- Resume — W16. Test KWrite Save As after switching away from the chooser. Verify cancellation, the original file and new edits in the copy. Repeat the hands-on walkthrough and physical hotplug when available.

### 2026-12-20 · W16 · KWrite Save As and display removal

- State — On `test/w16-save-as` above W15 at `ab91164`, added `save-as` and `save-as-unplug` to the [offline runner](../../scripts/check-apps), [application checks](../../scripts/tests/applications.py) and [keyboard helper](../../crates/evergreen-test-support/examples/app-switch.rs). Updated the handoff, development, interactions, quality and limits guides. Kept the [focus policy](../decisions/0006-new-window-focus.md) unchanged.
- Evidence — [Workflow, files and hardware](../research/2026-12-20-save-as.md). Both cases passed five consecutive times per renderer and on the physical display at 100%, 125% and 200%. A deliberately omitted key failed the file check. Both renderers passed formatting, Clippy, locked builds, 117 unit tests, 82 session tests, 30 panel tests, permissions, measurement smoke, matching documents, Firefox and Chrome chooser and switching checks and XWayland. Intel also passed the VNC and SPICE recovery cases. The known Firefox second Escape and Remote Viewer second F11 recurred.
- Remaining — The secondary was virtual and the input scripted. Only the built-in display was connected. Physical hotplug, mixed-refresh presentation, hands-on input and other dialog implementations still need checking.
- Resume — W17. Extend the [isolated XWayland workflow](../research/2026-12-20-xwayland.md) to remove a second output with a save prompt open. Verify placement, decorations and typing in both editors.

### 2026-12-20 · W15–W16 · Merge

- State — Merged [PR #19](https://github.com/esotericode/evergreen/pull/19) at `58b019c`. Both laptops advanced to that base and the merged tree matched `4585e2a`.
- Evidence — [PR checks](https://github.com/esotericode/evergreen/actions/runs/50684974862) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50685439316) passed. The [VM](../research/2026-12-20-m3-review.md) and [Save As](../research/2026-12-20-save-as.md) cases remain separate from CI.
- Remaining — Hands-on input, a physical second display and guest desktop behavior are still open.
- Resume — W17 on the merged base.

### 2026-12-20 · W17 · Floating dialog placement across displays

- State — On `test/w17-xwayland-displays` above `58b019c`, added a [private XWayland removal check](../../scripts/tests/applications.py) to the [runner](../../scripts/check-apps). Corrected [floating placement](../../crates/evergreen-wm/src/outputs.rs) for keyboard transfers and removed outputs. The [shortcut](../../crates/evergreen-wm/src/shortcuts.rs) and [drag](../../crates/evergreen-wm/src/pointer.rs) paths distinguish a group transfer from a pointer drop. Updated the handoff, architecture, development, interaction, security, quality and limits guides. Kept the [compositor choice](../decisions/0001-compositor.md) and normal XWayland setting unchanged.
- Evidence — [Before and after, repeat steps and hardware](../research/2026-12-20-xwayland-displays.md). A save prompt shifted 22 logical pixels on transfer and 44 on unplug with a simultaneous scale change. Both offsets now hold. Both renderers passed formatting, Clippy with warnings denied, locked builds, 120 unit tests, 82 live session tests, 30 panel tests, the permission case and measurement smoke. The built-in panel at 100%, 125% and 200% passed with a virtual neighbor and no River frame deadline warnings.
- Remaining — Input was scripted. Only the built-in panel was connected. Scaled X11 content appeared softer than the title bar. KWrite still reported a queued notification at shutdown. Firefox could require a second Escape after Alt+Tab cancellation.
- Resume — W18. Test switching away from and cancelling a browser authentication prompt in a disposable offline session. Keep the fields empty and check typing after dismissal.

### 2026-12-20 · W17 · Merge

- State — Merged [PR #20](https://github.com/esotericode/evergreen/pull/20) at `2a196c6`. The merged tree matched `ffb3319`. Both laptops advanced to the same base.
- Evidence — [PR checks](https://github.com/esotericode/evergreen/actions/runs/50688112957) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50688546616) passed. The [XWayland display test](../research/2026-12-20-xwayland-displays.md) runs separately.
- Remaining — Physical docking and hands-on input are open.
- Resume — W18 on the merged base.

### 2026-12-20 · W18 · Browser sign-in prompts

- State — On `test/w18-browser-prompts` above `2a196c6`, extended the [offline runner](../../scripts/check-apps) and [application checks](../../scripts/tests/applications.py). Updated the handoff, development, compatibility, quality and limits guides. No change to desktop behavior or the [compositor decision](../decisions/0001-compositor.md).
- Evidence — [Method, versions and repeat steps](../research/2026-12-20-browser-prompts.md). Each browser kept the challenge in its existing task and accepted the first key after Escape. Four private runs per renderer per browser and all six built-in display runs passed. Two negative controls failed as expected. Both laptops passed formatting, Clippy, locked builds, 120 unit tests, 82 session tests, 30 panel tests, the permission case and measurement smoke. All twelve application checks completed with the existing Firefox menu and Chrome tab recovery steps.
- Remaining — Input was scripted. Only the built-in display was connected. The cancellation test used no credentials. System authentication remains in M4. The graphical guest check is still open.
- Resume — W19. Compare [guest console shortcuts](../research/2026-12-20-m3-review.md) with guest menu activation and typing under a window manager.

### 2026-12-20 · W18 · Merge

- State — Merged [PR #21](https://github.com/esotericode/evergreen/pull/21) at `d5a742c`. Both laptops advanced to the merged base. Its tree matched `3d99f02`.
- Evidence — [PR checks](https://github.com/esotericode/evergreen/actions/runs/50691827207) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50692501733) passed. The [browser challenge tests](../research/2026-12-20-browser-prompts.md) run separately.
- Remaining — Physical input and system authentication are separate checks.
- Resume — W19 on the merged base.

### 2026-12-20 · W19 · Guest Start menu during host shortcuts

- State — On `test/w19-guest-desktop` above `d5a742c`, extended [check-apps](../../scripts/check-apps), the [viewer workflow](../../scripts/tests/applications.py) and the [VM image builder](../../scripts/tests/vm.py) with a [graphical guest](../../scripts/tests/guest.py). Updated the handoff, development, interaction, quality, limits and security guides. Kept the existing [host shortcut policy](../INTERACTIONS.md) and [compositor](../decisions/0001-compositor.md).
- Evidence — [Method, versions and results](../research/2026-12-20-guest-desktop.md). The guest Start menu opened on all nine host workspace returns and restores without filtering and on none with left Super filtered. F10 deliberately opened it in both cases. All six release runs used the built-in display at 100%, 125% or 200%. A negative control failed as expected. Private Intel and software runs on the test laptop passed VNC, console and both graphical cases. Both laptops passed formatting, Clippy, locked builds, 120 unit tests, 82 session cases, 30 panel cases, the permission case, measurement smoke, browser switching and sign-in prompt checks.
- Remaining — Filtering left Super also removes ordinary guest combinations with that key. The existing extra F11 after restore and Firefox menu after Alt+Tab cancellation were still observed. Input was scripted. Only IceWM and the built-in display were available for the graphical guest comparison.
- Resume — W20. Review Q4–Q6 after W16–W19. Verify physical input with the maintainer when available. Keep physical dock removal separate from virtual output changes.

### 2026-12-20 · W19 · Merge

- State — Merged [PR #22](https://github.com/esotericode/evergreen/pull/22) into main at `f1a8812`. The tree matches `8133dd7`. Updated the [handoff](../../STATUS.md). No decision changed.
- Evidence — Both the [PR check](https://github.com/esotericode/evergreen/actions/runs/50694011941) and [main check](https://github.com/esotericode/evergreen/actions/runs/50694614638) passed. Repeated all eight two-output session cases on both laptops after merge.
- Remaining — The [guest shortcut findings](../research/2026-12-20-guest-desktop.md) apply to IceWM with scripted input. Filtering left Super remains optional.
- Resume — W20. Recheck Q4–Q6, distinguishing direct results from recovery steps and real displays from virtual ones.

### 2026-12-20 · W20 · M3 review and two physical displays

- State — On `test/w20-m3-review` above `f1a8812`, added the [application review runner](../../scripts/check-m3) and classified recovery and other limits in the [workflow checks](../../scripts/tests/applications.py). Updated the handoff, development, interactions, limits and quality guides. Desktop code and the [compositor decision](../decisions/0001-compositor.md) are unchanged.
- Evidence — [Results, versions and repeat steps](../research/2026-12-20-m3-checks.md). Both laptops passed formatting, Clippy, locked builds, 120 unit tests, 82 session cases, 30 panel cases, one permission case and measurement smoke. The primary software run completed 20 workflows with two recoveries. Intel and software on the test laptop each completed 26 with six recoveries. Negative controls rejected missing, mismatched and unsuccessful results. Hands-on dragging, snapping and Alt+Tab worked. A real HDMI unplug returned a focused save prompt once the test login received hardware events. Eight scripted two-screen runs passed across Save As, XWayland and manager replacement, including saved text after dismissal and re-enabling the output.
- Remaining — Q5 and Q6 are partial. Firefox cancellation, Chrome reattachment, remote shortcuts and silent workspace links retain limits. The first test login missed the unplug with private networking. Manual typing after prompt dismissal, live cable reconnection and dock removal remain unverified. A software re-enable probe initially expected checkpoints after the sole replacement. It passed twice using the output and render events.
- Resume — W21. Compare Firefox and Chrome cancellation with the physical keyboard. Check the first letter and standalone Alt. Use [STATUS](../../STATUS.md) for commands and the remaining display checks.

### 2026-12-20 · W20-C · Restore the desktop cursor

- State — On `fix/w20-context-cursors` above `9835abb`, fixed [frame hover changes](../../crates/evergreen-wm/src/decorations/input.rs) and [resize cursor lifetime](../../crates/evergreen-wm/src/pointer.rs). Added a [live regression](../../crates/evergreen-panel/tests/support/frames.rs) and updated the handoff, interaction, quality and development guides. No change to [upstream River](../decisions/0001-compositor.md).
- Evidence — [Procedure and results](../research/2026-12-20-cursors.md). The old manager left a stuck cursor on both renderers and on the physical display. The fix passed ten extra repetitions per renderer, plus KWrite at 100%, 125% and 200% and both browsers at 100% and 125% on the built-in display. Both laptops passed formatting, Clippy, locked builds, 120 unit tests, 82 live session cases, 31 live panel cases, one permission case and measurement smoke. Twenty-one panel cases overlap. The test laptop used the sandbox check.
- Remaining — Scripted pointer movement. Test touchpad feel by hand. The two browsers need more than half the display at 200%. This covers returning to the desktop. Applications control their own cursor while the pointer remains inside.
- Resume — W21. Compare Alt+Tab cancellation and standalone Alt with real keys in Firefox and Chrome. See [STATUS](../../STATUS.md).

### 2026-12-20 · W20 and W20-C · Merge

- State — Merged the M3 review runner and desktop cursor fix via [PR #23](https://github.com/esotericode/evergreen/pull/23) into main at `7439e57`. The tree matches `12e8921`. Updated [STATUS](../../STATUS.md). No decision changed.
- Evidence — [PR check](https://github.com/esotericode/evergreen/actions/runs/50700343356) and [main check](https://github.com/esotericode/evergreen/actions/runs/50700843157) passed. Repeated the cursor case on both renderers after merge.
- Remaining — [Q5 and Q6](../research/2026-12-20-m3-checks.md) remain partial. The [cursor check](../research/2026-12-20-cursors.md) still needs a hands-on pass.
- Resume — W21. Compare browser input with the physical keyboard and the existing scripted checks.

### 2026-12-20 · W21 · Browser keyboard focus after cancellation

- State — On `test/w21-browser-alt` above `7439e57`, extended the [switching checks](../../scripts/tests/applications.py), [virtual keyboard](../../crates/evergreen-test-support/src/keyboard.rs) and [test commands](../../crates/evergreen-test-support/examples/app-switch.rs). Added a [local counter page](../../scripts/tests/alt.html) and updated the handoff, development, interaction, compatibility, quality and limits guides. Desktop behavior and the [compositor decision](../decisions/0001-compositor.md) are unchanged.
- Evidence — [Method, versions and results](../research/2026-12-20-browser-alt.md). Physical keys confirmed the windowed Firefox menu and the first letter reaching Chrome and fullscreen Firefox. Four runs per browser on each renderer agreed. Two negative controls failed as expected. Shift+Escape delivered the first letter in all 18 scripted trials on the built-in display across 100%, 125% and 200%. Both laptops passed formatting, Clippy, locked builds, 120 unit tests, 82 live session cases, 31 panel cases, the permission case and measurement smoke. The test laptop used sandboxed permissions.
- Remaining — Plain Escape in windowed Firefox still requires a second Escape after releasing Alt. The browser receives the first key while the menu is active. Shift+Escape needs a hands-on check on the target layout. Q5 and Q6 remain partial.
- Resume — W22. Compare the first key after returning a detached tab in Chrome and Firefox. Test explicit keyboard recovery alongside the existing minimize and restore control. Keep live tab following deferred.

### 2026-12-20 · W22 · Restore typing after a tab move

- State — On `test/w22-tab-focus` above W21 at `50e6069`, extended [the tab checks](../../scripts/tests/applications.py) and added [a separate mouse control](../../scripts/check-apps). Updated the handoff, development, quality, compatibility, limits and interaction guides. Preserved the [focus policy](../decisions/0006-new-window-focus.md) and [upstream compositor](../decisions/0001-compositor.md).
- Evidence — [Trace, controls and results](../research/2026-12-20-tab-focus.md). Nine scripted console runs and 18 private runs completed. Selecting the active task with Super+T and Enter restored typing. Both negative controls failed as intended. Both laptops passed formatting, Clippy, locked builds, 120 unit tests, 82 live session cases, 31 panel cases, the permission case, measurement smoke and virtual removal during Save As. The test laptop used sandboxed permissions.
- Remaining — Chrome’s first key on return was lost. A Firefox page could lack focus on detachment with software rendering. No physical keyboard or touchpad check this round. Q5 and Q6 remain open.
- Resume — W23. Reconnect a physical monitor with a prompt open, then verify focus, the taskbar and a saved edit. Check dock removal separately.

### 2026-12-20 · W22-R · Keep typing and switching on displayed windows

- State — On `fix/w22-review-focus` above [PR #24](https://github.com/esotericode/evergreen/pull/24) at `8f538b7`. The [launcher](../../crates/evergreen-panel/src/main.rs) distinguishes a focus loss from a deliberate toggle. The [manager](../../crates/evergreen-wm/src/main.rs) waits for placement before applying the [focus rule](../decisions/0006-new-window-focus.md). The [switcher](../../crates/evergreen-wm/src/switcher.rs) skips stalled launches. Updated the [panel](../../crates/evergreen-panel/tests/river.rs) and [session](../../crates/evergreen-session/tests/private.rs) tests, guidance and W21 and W22 merge status.
- Evidence — [Reproduction, commands and results](../research/2026-12-20-review-focus.md). Both laptops passed formatting, Clippy, locked builds, 120 unit tests, 82 live session and 32 live panel tests, permissions and measurement smoke. The Intel run used sandboxed permissions. Six private Firefox and Chrome workflows completed with the known recovery steps. All 18 scripted launcher cycles passed on the built-in display. Each reported case passed ten times under load. The last full run under load passed 82/82 sessions and 32/32 panel cases at default parallelism.
- Remaining — Intermittent failures in other session tests under heavy load included a wrong selection after Page Up. Watch for recurrence. No hands-on keyboard check or cable change in this review. The scripted checks used disposable profiles. Q5 and Q6 remain partial.
- Resume — W23. Run `./scripts/check-apps save-as-unplug` and check the document and prompt on the surviving output. Then verify a physical reconnect, keyboard focus, taskbar access and a saved edit.

### 2026-12-20 · W23 · Save prompts through a live HDMI reconnect

- State — Merged W22-R via [PR #25](https://github.com/esotericode/evergreen/pull/25) at `658047a`. The PR and main checks passed. On `test/w23-display-reconnect`, extended [the existing KWrite test](../../scripts/tests/applications.py) to reconnect a virtual output with an overwrite warning open. Updated status, architecture, interactions, test instructions, quality, compatibility and limits. The [display policy](../INTERACTIONS.md) and [upstream compositor](../decisions/0001-compositor.md) are unchanged.
- Evidence — [Physical setup, test commands and results](../research/2026-12-20-display-reconnect.md). Two HDMI cable cycles with KWrite on Intel graphics passed. The first included the laptop keyboard. The second verified all three files after a nested overwrite warning. Two software-controlled mode changes also passed. Both console sessions ended normally. The enhanced `save-as-unplug` passed three times per renderer. Both laptops passed ordinary Save As and eight live two-display tests. Intel also passed X11 removal. A forced displacement failed the new check as expected.
- Remaining — No multi-device dock available. The external monitor returned at 100% after setting 200% manually. Verify saved layouts in M4. The console runs logged inactive text input updates without a missed edit. Q5 and Q6 remain partial.
- Resume — W24. Repeat [the full application suite](../../scripts/check-m3) on the KVM host and reconcile Q4–Q6 with the [M3 exit criteria](../../ROADMAP.md). Preserve unresolved cases and exact recovery steps.

### 2026-12-20 · W24 · Review window management and first personal trial prerequisites

- State — W23 merged via [PR #26](https://github.com/esotericode/evergreen/pull/26) at `fbb98cc`. The PR and main checks passed. Completed the [M3 exit review](../research/2026-12-20-m3-exit.md) on `review/w24-m3-exit`. Updated [status](../../STATUS.md), [quality](../QUALITY.md), [compatibility](../COMPATIBILITY.md), [limits](../LIMITS.md) and the [login and locking proposal](../research/2026-12-19-login-and-lock.md). No change to desktop code, [River](../decisions/0001-compositor.md) or the [focus policy](../decisions/0006-new-window-focus.md).
- Evidence — Both laptops passed the baseline including 120 unit, 82 session and 32 panel cases. The primary laptop completed 20 application workflows. The [full suite](../../scripts/check-m3) completed all 26 on Intel and software. The first Intel run needed seven recoveries. Software and the post-reboot Intel run each needed six. On physical displays Firefox and Chrome accepted typing after HDMI was disabled and re-enabled at 4K. A reboot interrupted a separate comparison. All five Firefox pairs were repeated after reboot. Both builds showed the detached page issue across the recorded runs.
- Remaining — Q4 passed. M3 stays open for Q5 and Q6. Browser input can miss the first key. Viewer shortcuts, silent background links and scale reset still have limits. No multi-device dock was available. The console uses temporary application data and has no lock. Notify the maintainer once the first trial checks pass.
- Resume — W25. Compare the [tab controls](../research/2026-12-20-tab-focus.md) with dragging a tab across displays in Firefox and Chrome. Verify the first key before recovery and check that both tabs keep their edits.

### 2026-12-21 · W25 · Drop browser tabs onto the intended display

- State — Merged W24 via [PR #27](https://github.com/esotericode/evergreen/pull/27) at `9f721c2`. The PR and main checks passed. On `test/w25-tabs-across-displays`, the [manager](../../crates/evergreen-wm/src/outputs.rs) places new independent windows on the pointer’s display. Keyboard launches follow the same rule. Added a [GTK regression](../../crates/evergreen-session/tests/private.rs) and two browser cases to [check-apps](../../scripts/check-apps), its [driver](../../scripts/tests/applications.py) and [check-m3](../../scripts/check-m3). Updated status, architecture, interactions, development, compatibility, limits and quality. [River](../decisions/0001-compositor.md) and [focus policy](../decisions/0006-new-window-focus.md) are unchanged.
- Evidence — [Commands, versions and results](../research/2026-12-21-tab-displays.md). On two physical screens, all four original tab drops opened back on the laptop. All eight repeats opened on HDMI with scripted input. Both browsers kept both page markers. The new GTK case failed before the fix and passed after it. Both laptops passed 120 unit tests, 83 live session cases and 32 panel cases. The software run completed 22 workflows with four recoveries. The full Intel run completed 28 with seven recoveries.
- Remaining — Q5 remains partial. Chrome missed the first key after reattachment in all four physical repeats. Firefox missed a key in one detached page. Super+T then Enter recovered typing. No physical input or multi-device dock check in W25.
- Resume — W26. Compare the per-key driver with one [continuously attached keyboard](../../crates/evergreen-test-support/examples/app-switch.rs) throughout each tab drag. Check the target surface separately from the letter received by the page.

### 2026-12-21 · W26 · Physical keys after browser tab moves

- State — On `test/w26-tab-keyboard` based on W25 at `c7c87e8`, added persistent keyboard cases to [check-apps](../../scripts/check-apps), the [browser tests](../../scripts/tests/applications.py) and [keyboard driver](../../crates/evergreen-test-support/examples/app-switch.rs). Added [offline counters](../../scripts/tests/tab-keys.html). Updated status, development, compatibility, interactions, limits and quality. Kept [River](../decisions/0001-compositor.md) and [focus policy](../decisions/0006-new-window-focus.md) unchanged.
- Evidence — [Commands and results](../research/2026-12-21-tab-keyboard.md). Each laptop passed 120 unit tests, 83 live session cases and 32 panel cases. Of 20 scripted tab runs, 18 needed keyboard recovery. All retained both markers. After verified reattachment, the physical X counted in Firefox and missed in Chrome. Super+T and Enter restored typing in Chrome. The laptop returned to KDE.
- Remaining — Q5 stays partial. The first hand drag was ambiguous, so the controlled physical key check covered reattachment only. Scripted Firefox detachment can still miss a key. Cancelling Alt+Tab in windowed Firefox can still require a second Escape. No multi-device dock was available for Q6.
- Resume — W27. Review M3 requirements and run the [full application checks](../../scripts/check-m3) on the prepared host. Record any outstanding evidence and separate direct passes from recoveries.

### 2026-12-21 · W27 · Review M3 compatibility and test display and keyboard removal

- State — Complete on `test/w27-m3-compatibility` based on W26 at `04bd5cd`. Added `save-as-devices` to [check-apps](../../scripts/check-apps), the [application tests](../../scripts/tests/applications.py) and [test keyboard](../../crates/evergreen-test-support/examples/app-switch.rs). Updated status, development, compatibility, quality and limits. No change to [River](../decisions/0001-compositor.md), [window focus](../decisions/0006-new-window-focus.md) or the roadmap.
- Evidence — [Commands and results](../research/2026-12-21-m3-compatibility.md). Intel completed 28 application cases with nine recoveries. Software completed 22 with four recoveries. The extra keyboard and output check passed three times per laptop. Omitting the edit or Escape failed the corresponding check. Both machines passed 120 unit tests, 83 live session cases, 32 live panel cases, the permission case and measurement smoke.
- Remaining — Q4 passed. M3 stays open for Q5 missed input and Q6 physical dock removal. A dock was unavailable. Virtual removal complements the earlier HDMI cable tests. Revisit browser input on changes or a failed recovery.
- Resume — L01. Evaluate the [locker proposal](../research/2026-12-19-login-and-lock.md) in a disposable session. Record confirmation, output coverage and what happens if the locker exits unexpectedly. Keep the first personal trial pending.

### 2026-12-21 · L01 · Evaluate swaylock in private sessions and on two physical displays

- State — Research complete on `research/l01-session-lock`, based on W27 at `23b3b98`. The maintainer accepted the M3 keyboard and dock exceptions for now. Both remain visible in [W27](../research/2026-12-21-m3-compatibility.md). Added `lock` and `lock-manager` to [check-apps](../../scripts/check-apps) and the [application driver](../../scripts/tests/applications.py) with a [new fixture](../../scripts/tests/lock.py). Updated status, architecture, development, limits, quality, security and the [login proposal](../research/2026-12-19-login-and-lock.md). Kept [upstream River](../decisions/0001-compositor.md), login configuration and desktop code unchanged.
- Evidence — [Method and results](../research/2026-12-21-session-lock.md). Each laptop ran five lock checks, five manager-loss checks and the manager, recovery, River, bus and panel-limit controls. Three incorrect readiness signals were rejected in separate software checks. On the test laptop, installed swaylock 1.8.6 and verified sampled coverage of the built-in panel and 4K HDMI through output changes and locker replacement. The temporary console ended normally and Plasma resumed.
- Remaining — Q9 and Q10 are partial. The manager-loss check reproduced a session shutdown on every run. No authentication, actual unlock, cable pull, idle or suspend test in L01. The locker is a candidate. The first trial is still pending.
- Resume — L02. Investigate manager replacement under lock with a disposable editor. Keep every display covered, tasks hidden and no application input until confirmed unlock. Recheck changed outputs before restoring placement or focus.

### 2026-12-21 · L02 · Preserve the editor during manager loss under lock

- State — Implemented on `fix/l02-locked-recovery` based on L01 at `d3f946a`. Updated the [recovery packet](../../crates/evergreen-state/src/layout.rs), [launcher diagnostics](../../crates/evergreen-session/src/recovery.rs), [manager](../../crates/evergreen-wm/src/main.rs) and [panel publication](../../crates/evergreen-wm/src/panel.rs). Added the test-only lock cycle in evergreen-test-support and extended check-apps and its fixtures. Updated status, architecture, development, security, quality, limits and the two earlier studies.
- Evidence — [L02 methods and limits](../research/2026-12-21-locked-recovery.md). Confirmed the old shutdown on Intel. Six cases each completed five times per laptop. All ten forced gaps required a second cycle. Two release runs verified physical display coverage and editor survival. Both machines passed formatting, Clippy, build, 120 unit tests, 83 live session tests, 32 live panel tests, the sandboxed permission test and five application failure controls.
- Remaining — Q9 and Q10 are partial. The lock flag travels asynchronously and River 0.5.2 did not replay transitions reliably at manager handoff. The test client owns a synthetic lock. No credentials, real unlock, suspend or cable removal were involved. Keep the [first trial](../research/2026-12-19-login-and-lock.md) pending.
- Resume — L03. Supervise foreground swaylock on the dedicated seat. Verify authentication without tracing input. Test both transition gaps and a fresh confirmed lock when state is uncertain. Keep independent recovery available.

### 2026-12-21 · L03 · Supervise manual locking and restore keyboard focus

- State — Merged W25–W27 and L01–L02 via [PR #28](https://github.com/esotericode/evergreen/pull/28) at `8624ec5`. The PR and main workflows passed. L03 is on `feat/l03-lock-supervisor`. Updated the [launcher](../../crates/evergreen-session/src/main.rs), child handling, [locker](../../crates/evergreen-session/src/locker.rs), manager, shortcuts and focus policy. Extended [test-console](../../scripts/test-console), [check-apps](../../scripts/check-apps) and the application and locker fixtures. Updated status, architecture, interactions, security, development, quality, limits and the login proposal.
- Evidence — [Procedure and observations](../research/2026-12-21-lock-supervision.md). An ordinary unlock originally left the editor without keyboard focus on both laptops. Both now pass formatting, Clippy, build, 124 unit tests, 83 session tests, 32 panel tests and the sandboxed permission test. All five new cases passed five times per laptop, plus the six older lock cases and five failure controls. The operator verified rejection, then two successful unlocks on a new temporary login. Both saved files matched after physical keyboard input, including unsaved work across manager loss.
- Remaining — The first temporary account reached the system failure limit. The reason for the unexpected refusal was not established. No authentication policy changed. The missed-unlock gap used a test client. Hardware suspend, a cable pull during auth, user switching and persistent login remain pending. Q9, Q10 and the first trial stay open.
- Resume — L04. Test idle notification, cancellation by input, inhibitors and rearming after unlock against the supervised lock in an isolated session. Preserve the independent return path.

### 2026-12-21 · L04 · Lock after inactivity in the disposable session

- State — Merged L03 via [PR #29](https://github.com/esotericode/evergreen/pull/29) at `90b62a0`. The PR and main workflows passed. L04 is on `feat/l04-idle-lock`. Added a [Wayland idle monitor](../../crates/evergreen-session/src/idle.rs) to the launcher and locker, updated session dependencies and Cargo.lock, extended [test-console](../../scripts/test-console), [check-apps](../../scripts/check-apps) and the application and lock fixtures. Updated status, architecture, development, interactions, security, quality, limits and the login proposal.
- Evidence — [Tests and results](../research/2026-12-21-idle-lock.md). Fixed an initial startup spin. Verified video inhibition, pause, activity and manual override on the built-in and 4K displays. The operator unlocked between two idle locks with the physical keyboard. KWrite saved both edits. Removed the temporary login. Each laptop passed six new cases five times, eleven earlier lock cases, five failure controls, eleven invalid launcher combinations, formatting, Clippy, build, 125 unit tests, 83 live session cases, 32 live panel cases and one sandboxed permission check.
- Remaining — The forced gap still needed a second lock cycle. Manager replacement during an idle lock used a synthetic locker. One physical seat was available. No change to login or power policy. Cable changes during authentication, switching users, suspend, resume and persistent login remain open. Keep Q9, Q10 and the [first trial](../research/2026-12-19-login-and-lock.md) pending.
- Resume — L05. Check logind sleep coordination and the locker confirmation deadline. Exercise failed readiness in isolation before any physical suspend. Keep independent recovery available.

### 2026-12-21 · L05 · Confirm a lock before sleep on the test laptop

- State — Merged L04 via [PR #30](https://github.com/esotericode/evergreen/pull/30) at `7ba6daf`. The first PR workflow timed out waiting for the launcher to take focus from a fullscreen GTK client with locking disabled. The unchanged case passed 20 Intel repeats, the PR rerun and the main workflow. Cause unresolved. L05 is on `feat/l05-sleep-lock`. Added the [sleep guard](../../crates/evergreen-session/src/sleep.rs), updated the launcher, locker, child handling, dependencies, Cargo.lock and [test-console](../../scripts/test-console). Extended [check-apps](../../scripts/check-apps) and its application driver with a [private login1 fixture](../../scripts/tests/sleep.py). Updated status, architecture, development, interactions, quality, security, limits and the login proposal.
- Evidence — [Methods and results](../research/2026-12-21-sleep-lock.md). The kernel recorded one successful physical suspend. The operator saw only the locker on wake and saved both keyboard edits. Verified delay renewal, return to Plasma, alarm clearance and removal of the temporary account. On each laptop, eight private sleep cases passed five times, including two virtual displays and separate checks for each missing confirmation. Passed 17 earlier idle and lock cases, five failure controls, six invalid option combinations, three invalid fixture configurations, formatting, Clippy, build, 125 unit tests, 83 session cases, 32 panel cases and one sandboxed permission check. The development laptop rejected the other laptop’s optimized swaylock binary with SIGILL. Used the signed Arch x86-64 package in a temporary test prefix instead.
- Remaining — The sleep guard can end a disposable session on failure. A logind delay has a hard limit. Only the built-in physical panel was available. Repeat with HDMI on wake and cable removal. No physical failure injection, hibernation or user switching. The earlier forced manager gap still needed a second lock cycle. Q9, Q10 and the [trial](../research/2026-12-19-login-and-lock.md) stay open.
- Resume — L06. Separate persistent trial files from disposable state. Verify normal exit and startup failure in a dedicated account and review the sleep failure policy before exposing a login menu entry.

### 2026-12-21 · L06 · Persistent trial home and emergency sleep lock

- State — Implemented on `feat/l06-l07-trial-login` from L05 at `a778da6`. The [launcher](../../crates/evergreen-session/src/main.rs) retains the dedicated account’s home separately from disposable runtime state. [Emergency lock surfaces](../../crates/evergreen-session/src/cover.rs) give River a way to confirm coverage before replacing a stalled locker.
- Evidence — The [physical trial](../research/2026-12-21-trial-home.md) preserved KWrite edits and offline Firefox and Chrome bookmarks across logout and a failed startup. The original fallback missed the deadline on a second empty output. Painting both outputs fixed that case. [Sleep checks](../../scripts/tests/sleep.py) cover compositor failure, bad readiness, replacement, unsaved work and two outputs. Repeated runs exposed a test marker race, a short video startup allowance and stale locker diagnostics. See the report for fixes and retests.
- Remaining — A missed deadline can still end the session and discard unsaved work. No real power operation, authentication, HDMI or physical keyboard check in this round. A transient virtual keyboard unexpectedly closed the editor during setup. The fixed layout passed. The known missed unlock during manager replacement can still require a second cycle.
- Resume — For emergency coverage repeat `./scripts/check-apps sleep-failure` and `./scripts/check-apps sleep-save`. Expect two covered outputs and preserved editing after a synthetic unlock.

### 2026-12-21 · L07 · Reversible trial session package

- State — Partial. Added a [local Arch package](../../packaging/arch/PKGBUILD) with one Wayland entry. The [login check](../../crates/evergreen-session/src/console.rs) requires an active local Wayland session on the current VT. Disposable sessions keep their earlier restrictions.
- Evidence — [Installed and removed](../research/2026-12-21-trial-entry.md) on the dedicated Intel laptop. Plasma Login Manager’s session script launched the packaged release on the physical display. Cancelled logout, saved, persisted new browser bookmarks, rejected the wrong login type and a duplicate launch, and recovered after a missing manager. Checked the previous entries and running KDE session, then removed the temporary account. Rebuilt the package after the locker diagnostic fix. On both software and Intel, `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01 --sandbox` passed with Rust 1.100.1, 129 unit tests, 83 live session cases, 32 panel cases and one permission case. Each machine also passed five rounds of the ten sleep cases, 17 manual and idle lock cases and five expected session failures. Both refused 24 invalid invocations. Relative links, tables and diff checks passed.
- Remaining — A transient PAM session exercised the entry without selecting it at the greeter. The operator was unavailable. Reboot, unlock, a fresh Plasma login, daily services and physical HDMI resume remain open. The package leaves the existing display manager and login policy in place.
- Resume — Follow the [hands-on checklist](../research/2026-12-21-trial-entry.md) with an operator or test the clipboard and file picker in isolation. Keep the [personal trial](../research/2026-12-19-login-and-lock.md) pending.

### 2026-12-21 · L07–L08 · Greeter logout, clipboard and file selection

- State — Merged L05–L07 in [PR #31](https://github.com/esotericode/evergreen/pull/31) at `e2a4ce3` after the PR checks. The main workflow passed too. On `test/l08-clipboard-files`, the [launcher](../../crates/evergreen-session/src/trial.rs) now completes KDE’s optional wallet handoff on graphical trial login. Added four [offline browser cases](../../scripts/check-apps) and a [local form](../../scripts/tests/form.html).
- Evidence — [Real greeter](../research/2026-12-21-trial-entry.md) logins on the dedicated laptop covered Super+L, local password unlock, editing without a click, cancelling logout, saving and reopening the file after another login. Each of two logouts left a wallet process. Rebuilt the Arch package with the fix and verified a new login, private bus registration and clean logout. Removed the temporary accounts, trial package and extra LXQt packages. The original Plasma session and both session entries remained intact.
- Evidence — Both browsers passed the [clipboard and picker workflow](../research/2026-12-21-browser-form.md) on the physical display with scripted input. The final headless series passed all 12 Intel cases across GTK and LXQt and all 10 software cases with GTK. On each machine `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01 --sandbox` passed, including formatting, Clippy, locked build, 130 unit tests, 83 session cases, 32 panel cases and one permission case. Both passed `dialog-firefox`, `dialog-chrome`, `sleep-save` and `sleep-failure` via `./scripts/check-apps`. The last required adding swaylock to the temporary software test tools. Links, tables, code fences and diff checks passed.
- Remaining — The first greeter selection unexpectedly started Plasma. Check again on a new account. The updated wallet path has one real logout. The Firefox form test now clicks to establish initial focus and dismisses download UI before closing. Immediate startup typing remains a separate observation. Portal SaveFile and sandbox grants remain open. No reboot, fresh Plasma login after removal or external display resume this round. Keep the [personal trial](../research/2026-12-19-login-and-lock.md) pending.
- Resume — L09. Check read-only network and battery status in a dedicated login and exercise service loss in isolation. Repeat `./scripts/check-apps form-firefox` and `./scripts/check-apps form-chrome` for the draft regression.

### 2026-12-21 · L09 · Trial services and reboot

- State — On `feat/l09-trial-status`, based on L08 at `0856eca`. The [launcher](../../crates/evergreen-session/src/main.rs) opts the trial account into [read-only panel indicators](../../crates/evergreen-panel/src/status.rs). Separate watchers read NetworkManager and UPower. Disposable sessions keep their existing layout. No network configuration, connectivity probes or power commands were added.
- Evidence — [Two real Evergreen logins](../research/2026-12-21-trial-status.md) on the dedicated Intel laptop. The earlier first-selection problem did not recur. Unplugged and reconnected the charger. Confirmed the panel against both services and the kernel. A real suspend returned to the locker. After local unlock, editing resumed without a click. Verified the saved document and Firefox bookmark database before and after a reboot. Clipboard paste, opening a local attachment and reaching a public page worked from Firefox. Both logouts cleared the trial processes. Removed the temporary account and package, checked the original session entries and confirmed a fresh Plasma login.
- Evidence — On software and Intel, `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01 --sandbox` passed, including formatting, Clippy, locked build, 132 unit tests, a [private provider test](../../crates/evergreen-panel/src/status/tests.rs), 83 live session cases, 32 panel cases and one permission case. Initial service loss and replacement passed 20 local repeats. The extended test with a stalled network read passed another ten. Both machines passed `./scripts/check-apps form-firefox` and `./scripts/check-apps form-chrome` with frame warnings. Documentation links, tables, fences and diff checks passed.
- Remaining — Only the built-in screen was available. Leave the [personal trial](../research/2026-12-19-login-and-lock.md) pending for external display resume. The existing failed-start exercise used a scripted login. Service failure was isolated to preserve remote administration. Real network configuration, physical disconnection and power controls remain open.
- Resume — L10. Route a launcher lock action through the existing supervised path. Check pointer and keyboard use, then repeat `./scripts/check-apps lock-supervised`. When HDMI is available, follow the [physical suspend procedure](../research/2026-12-21-sleep-lock.md) with both displays and an operator.

### 2026-12-21 · L10 · Lock from the menu

- State — On `feat/l10-menu-lock` from L09 at `a4b2b4b`. Added a [Lock control](../../crates/evergreen-panel/src/launcher.rs) to the Desktop heading and a searchable Lock screen command. Exact names prefer the supervised action. EVGW 12 carries locker availability and a short-lived handle-zero request. The [manager](../../crates/evergreen-wm/src/panel.rs) checks the connection and current unlocked interval before using the Super+L path. EVGL remains at 10.
- Evidence — In the [installed trial](../research/2026-12-21-menu-lock.md), clicking Lock and searching for it both returned to the edited document after local unlock. Verified the saved bytes without an intervening click. The physical run preceded exact-match priority, full-queue handling and the generation-zero guard. Rebuilt the final Arch package. The four new `./scripts/check-apps` cases passed three times each on both software and Intel, with a River frame warning per run. They cover pointer cancellation, both layout directions, keyboard navigation, search, lock, unlock and typing.
- Evidence — On both machines `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01 --sandbox` passed with formatting, Clippy, locked build, 136 unit tests, one private provider test, 83 live session cases, 32 panel cases and one permission case. The five existing supervised lock cases, `idle-manual`, `sleep-save` and `search` passed too. Relative links, tables, code fences and diff checks passed.
- Remaining — Switching to Plasma left the trial inactive with no locker observed. We checked the saved file, ended only the trial supervisor and removed the temporary account and package. Plasma stayed active and the prior entry checksums matched. We did not switch back to the inactive session or repeat normal logout. HDMI was unavailable. Keep the [personal trial](../research/2026-12-19-login-and-lock.md) pending.
- Resume — L11. Test a controlled switch away and return, including a rapid return and a session that was already locked. Start with the [L10 observation](../research/2026-12-21-menu-lock.md) and test the supervisor in isolation before using the physical seat.

### 2026-12-21 · L10-R · Recover the trial session from repeated failures

- State — On `fix/trial-recovery` from L10 at `ee8714e`. The [launcher](../../crates/evergreen-session/src/main.rs) backs off after repeated locker loss, retries wake renewal, limits crash bursts and rejects a text trial below the login shell. Replacement managers maintain [checkpoints](../../crates/evergreen-wm/src/panel.rs). The [workflow](../../.github/workflows/session.yml) adds a separate offline lock and recovery job.
- Evidence — Reproduced a black output with a surviving client after two locker deaths and a fatal renewal refusal on Intel. The [regressions](../research/2026-12-21-trial-recovery.md) passed with software and Intel. Ran `./scripts/check-apps --locks` with all 33 cases, plus `recovery-window`, `recover` and `panel-limit`. The first suite failed on an old assumption about the successor’s frozen layout. Both reruns verified that a pending request is distinct from actual lock confirmation. Tested child and exec paths in pseudoterminals. Built and inspected the Arch package without installing it.
- Evidence — Both machines passed `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01 --sandbox` with Rust 1.100.1, formatting, Clippy, a locked build, 140 unit tests, one provider case, 83 live session tests, 32 panel tests and one permission case. Checked the workflow with actionlint and reviewed Markdown links, tables, fences and diffs.
- Remaining — No physical sleep, credential entry or live seat change during fault injection. The trial can still lose unsaved work on an unconfirmed lock, loss of logind, repeated quick crashes or compositor failure. Keep test data disposable.
- Resume — Inspect both jobs for the stacked pull request. Then L11, starting with isolated activation changes and the [local switch procedure](../research/2026-12-21-menu-lock.md). Verify return coverage before relying on login switching. HDMI wake still needs an operator.

### 2026-12-21 · L10-R · Check the editor’s actual input across menu lock

- State — [PR #32](https://github.com/esotericode/evergreen/pull/32) at `490e570` passed the Arch job. The first locks job timed out on the final saved document in `lock-menu-keys`. The [test](../../scripts/tests/applications.py) now separates focus before and after lock, checks the initial edit and waits for delivery of the second key before Save.
- Evidence — [Diagnostic results](../research/2026-12-21-trial-recovery.md) did not reproduce the original failure on either renderer. After the change both the keyboard and search checks passed three times apiece on software and Intel, and the eight other editor lock cases passed on both. A separate temporary probe on each kept one client covered across two manager replacements 61 seconds apart followed by two locker losses. Three more runs each of `lock-supervised`, `lock-early`, `sleep-renew` and `sleep-reauth` passed on Intel. Firefox and Chrome passed both GTK and LXQt form tests on Intel after installing the initially missing LXQt provider. Removed the temporary provider and both added dependencies afterward.
- Remaining — The old failure log did not record which edit was wrong. No physical keyboard or seat change in this run.
- Resume — Check the latest two CI jobs. On another failure inspect the first unmet input condition and the synthetic draft. Continue with L11 after review.

### 2026-12-21 · L10-R · Isolate KWrite’s Alt+F1 behavior across Qt styles

- State — The [second run](https://github.com/esotericode/evergreen/actions/runs/50859188503) reproduced a missing second edit despite keyboard delivery. Added Breeze to the [lock job](../../.github/workflows/session.yml). Kept direct Super+L and pointer lock checks on minimal Qt through isolated mounts in [check-apps](../../scripts/check-apps).
- Evidence — [Style comparisons](../research/2026-12-21-trial-recovery.md) reproduced the loss on software and Intel without Breeze. The final five direct and menu cases passed on both renderers with the same file assertion. Workflow lint and documentation checks passed.
- Remaining — No physical test of the minimal style. Use Super+L or click Lock in that configuration. This change does not alter user applications.
- Resume — Check both jobs in [PR #32](https://github.com/esotericode/evergreen/pull/32) and continue with the L11 return test.

### 2026-12-21 · L11 · Lock on switching local sessions

- State — [PR #32](https://github.com/esotericode/evergreen/pull/32) merged at `5635995`. On `feat/l11-session-switch`, the [session watcher](../../crates/evergreen-session/src/seat.rs) shares the sleep guard’s bus and requests cover on loss of the login. The [supervisor](../../crates/evergreen-session/src/locker.rs) keeps the request through a retiring locker’s exit. Kept swaylock and [recorded its unclear typing prompt](../research/2026-12-19-login-and-lock.md).
- Evidence — [Physical return, two locker replacements and a rapid return](../research/2026-12-21-session-switch.md) preserved the exact KWrite edits. The trial logged out normally. Removed the package and test account. Added six [private login1 cases](../../scripts/tests/sleep.py) to [check-apps](../../scripts/check-apps). The late child exit failed before the fix. Both software and Intel passed all 39 cases, formatting, Clippy, locked builds, 140 unit tests, the provider, 83 session, 32 panel and sandbox permission checks. The existing missed unlock test still used its second cycle.
- Remaining — The rapid return preceded cover confirmation. No proof of first-frame or first-key protection. Keep explicit locking before switching. The final child exit fix ran in isolation only. Physical HDMI and suspend were outside this single-display switch check.
- Resume — L12. Run `./scripts/check-apps seat-sleep` and `./scripts/check-apps sleep-lock` before [HDMI resume](../research/2026-12-21-sleep-lock.md) with an operator. Require coverage of both displays and a saved edit after unlock.

### 2026-12-21 · L12 · Resume on HDMI and reconnect while locked

- State — [PR #33](https://github.com/esotericode/evergreen/pull/33) merged at `ee6fbfb`. Both PR and [main jobs](https://github.com/esotericode/evergreen/actions/runs/50891678620) passed. On `test/l12-hdmi-resume`, added `sleep-replug` and `sleep-draft` to [check-apps](../../scripts/check-apps), the [application runner](../../scripts/tests/applications.py) and the [private login1 fixture](../../scripts/tests/sleep.py). No runtime changes.
- Evidence — [Physical HDMI check and first trial guide](../research/2026-12-21-hdmi-resume.md). The operator observed coverage on both displays through a 37-second suspend and HDMI reconnect. The snapped document followed the surviving display and saved the exact two edits without a click. After an initial switch to Plasma the inactive trial locked. A repeat logged a confirmed exit. Removed the trial login and package. All 41 cases passed on Intel and software, plus five repeats of each new case per renderer. The first test waited on a frozen checkpoint. Switched to a live output query. Local recovery-window, formatting, Clippy, build, 140 unit tests, provider, 83 session, 32 panel, permission and documentation checks passed.
- Remaining — One observed wake with the cable change after resume. No continuous frame capture, unplug during sleep or dock check. The [L11 rapid switch](../research/2026-12-21-session-switch.md) and existing missed unlock caveat remain. Use Super+L before switching. Failure to confirm a lock can still end a session.
- Resume — L13. Offer a short personal trial on the dedicated laptop with non-sensitive copies and a fresh browser profile. Check edits, browsing, locking, logout and return to Plasma. Continue M4 with Plasma available.

### 2026-12-21 · L13 · Open the first personal trial

- State — Merged [PR #34](https://github.com/esotericode/evergreen/pull/34) at `59eb508`. Installed the [Arch session package](../research/2026-12-21-trial-entry.md) on the dedicated laptop with a fresh, unprivileged trial login. The account, its home and the package stay in place. [STATUS](../../STATUS.md) and the [development guide](../DEVELOPMENT.md) distinguish it from disposable tests.
- Evidence — Both jobs passed on the [PR](https://github.com/esotericode/evergreen/actions/runs/50893699136) and on [main](https://github.com/esotericode/evergreen/actions/runs/50895016025). The release tree matched main. Verified the three installed binaries, package integrity, desktop entry, original session entries and display manager. The operator signed in through the greeter and opened Dolphin with Super+1. Verified the running launcher, manager, panel and sleep delay. Kept Plasma logged in and locked. Documentation checks passed.
- Remaining — [Ordinary use](../research/2026-12-21-hdmi-resume.md) is in progress. Did not automate the user’s trial or interrupt it with a logout, suspend or reboot. Use Super+L before switching, keep important work elsewhere and preserve the account during future tests.
- Resume — Collect feedback on editing, browsing, locking and re-entry. Reproduce individual issues with disposable data. For lock and display changes start with `./scripts/check-apps sleep-replug` and `./scripts/check-apps sleep-draft` in the isolated runner. Expect coverage and a saved draft. M4 remains open.

### 2026-12-21 · L13–L15 · First trial feedback, lock guidance and menu polish

- State — Completed the first personal trial and checked L14 and L15 on `feat/l14-l15-shell-polish`. The [trial package](../research/2026-12-21-trial-entry.md) adds a static typing prompt to swaylock. Updated the [panel](../../crates/evergreen-panel/src/launcher.rs), menu sizing, app captions, live checks, lock CI dependencies and [interaction guide](../INTERACTIONS.md). Kept [Grove](../decisions/0004-grove.md) and the existing authentication path.
- Evidence — [Physical captures and regression results](../research/2026-12-21-trial-polish.md). Used a separate disposable console on the Intel laptop to check Home, All applications and search at 100%, 125% and 200% and lock via menu search and Super+L. On both renderers formatting, lint, build, 142 unit tests, provider, 83 live session, 32 live panel, permission and 43 isolated lock cases passed on the final runs. Both browser walkthroughs and launch checks passed. Fixed a selection probe and synchronized one dismissal test with actual focus after a timeout. Documentation checks passed.
- Remaining — The known unlock gap between managers repeated. The first disposable session logged a display disable error when stopped after switching away. It did not recur when stopped before returning. No password entry or physical suspend on this build. The original trial remained locked on release 1 and its home was preserved. Keep automated checks in disposable sessions.
- Resume — After a clean Evergreen logout, try release 2 with a local operator and keep Plasma available. For L16, check the [default wallpaper](../design/README.md) and menu contrast in a fresh profile under [Q8](../QUALITY.md). M4 remains open.

### 2026-12-21 · L14–L15 · Upgrade the installed demo

- State — Upgraded the dedicated laptop’s [trial package](../research/2026-12-21-trial-entry.md) from 0.1.0-1 to 0.1.0-2 at `8ecf63b` after sign-out. Preserved the trial home and kept the existing display manager running. Updated [STATUS](../../STATUS.md).
- Evidence — Verified a rollback package against all four previous payload files. The new installed binaries, prompt image and session entry matched the tested archive. `pacman -Qkk evergreen-trial`, desktop file validation and session entry checks passed. A private Intel startup before and after installation reported the 44-pixel reservation and exited cleanly.
- Remaining — The [physical checks](../research/2026-12-21-trial-polish.md) covered the packaged visuals. Local password entry on release 2 remains unverified. The package change required no password or authentication policy changes.
- Resume — On the next trial, verify the new menu and local unlock. Continue L16 with a separate disposable profile for [Q8](../QUALITY.md).

### 2026-12-21 · L14–L15 · Supply the prompt artwork to CI

- State — Added the [prompt SVG](../../packaging/arch/lock-prompt.svg) to the lock job’s [Docker build](../../.github/workflows/session.yml) in [PR #35](https://github.com/esotericode/evergreen/pull/35).
- Evidence — The earlier copy list omitted the file read by `sleep-prompt`. Verified the required source path and destination against [check-apps](../../scripts/check-apps). The application package is unchanged.
- Remaining — Check both jobs on the updated revision.
- Resume — Merge the checked revision and start the L16 desktop background work.

### 2026-12-21 · L14–L16 · Merge the trial polish and add Daybreak

- State — [PR #35](https://github.com/esotericode/evergreen/pull/35) merged at `e75e32e`. On `feat/l16-daybreak`, the [panel](../../crates/evergreen-panel/src/wallpaper.rs) now displays Daybreak on a fresh profile and reads any of five built-in pictures through the [live settings](../../crates/evergreen-settings/defaults.toml). Moved the original images into the crate and updated the [design links](../design/README.md), Arch package, session and resize checks, architecture, quality, development and [handoff](../../STATUS.md).
- Evidence — Both [PR](https://github.com/esotericode/evergreen/actions/runs/50932362055) and [main](https://github.com/esotericode/evergreen/actions/runs/50933580794) workflows passed. [L16 results](../research/2026-12-21-daybreak.md) include a fix for Start obscuring the wallpaper in software, 143 unit tests, 85 session cases, 32 panel cases, provider and permission checks on both renderers, 43 isolated cases on Intel and both browsers. The two new wallpaper tests passed three further Intel runs. Checked the extracted 0.1.0-3 programs on the physical 1080p display and on a virtual 1080p and 4K pair.
- Remaining — The personal trial stays on 0.1.0-2. No physical HDMI, password entry or suspend for L16. Per maintainer preference, [collect second-display checks](SECOND-DISPLAY.md) in one place and run them together later. The [Q8](../QUALITY.md) graphical edit and login round trip remain open.
- Resume — L17 can use the same validated setting for graphical selection. Preserve comments and unrelated keys, handle concurrent edits, then repeat the two `wallpaper_` cases and verify a new login.

### 2026-12-21 · L16-W · Switch workspaces directly in Start

- State — On `feat/inline-workspaces` above `b462371`, replaced the [launcher](../../crates/evergreen-panel/src/launcher.rs) workspace page with previous and next arrows around the current number. The unused direction is dimmed. The active arrow dismisses Start and uses the existing manager-validated switch. Enter and the selected row’s direction key work. Search keeps normal text editing. Moved shortcut hints to Keyboard shortcuts and updated the [interaction guide](../INTERACTIONS.md).
- Evidence — A fast click on the disabled side followed by movement over the live button switched workspaces on both renderers. The [shared pointer handler](../../crates/evergreen-panel/src/pointer.rs) alone still lost the initial position on entering the surface. The [vendored adapter](../../vendor/README.md) now forwards those coordinates before button events. The [rapid case](../../crates/evergreen-session/tests/private.rs) passed six extra runs on each renderer, including 100%, 125% and mirrored 200%. Inspected the two indicator states and shortcuts on the laptop GPU.
- Checks — Formatting, Clippy, locked builds, 143 unit tests, one provider case, 87 private session cases, 32 live panel cases and the sandbox permission check passed on Intel and software. Intel also passed all four `lock-menu` cases and both browser workspace cases. The existing [silent background link](../research/2026-12-20-workspaces.md) limitation remains.
- Remaining — Input was scripted in private River on virtual outputs. The installed demo and personal session were left alone. Keep the vendor regression for upgrades. [Batch the physical monitor check](SECOND-DISPLAY.md) with the other items.
- Resume — After a workspace build, run the eight [workspace cases](../DEVELOPMENT.md). L17 remains the graphical wallpaper selector.

### 2026-12-21 · L17 · Evergreen Settings and Customization

- State — On `feat/l17-wallpaper-picker` above `7d7bf80`, added a [separate Iced application](../../crates/evergreen-settings/src/main.rs) and [shared validation](../../crates/evergreen-settings/src/lib.rs). The [panel](../../crates/evergreen-panel/src/applications.rs) offers it in the app list. The launcher layout and workspace controls are unchanged. [Arch trial](../../packaging/arch/PKGBUILD) release 4 includes the app.
- Evidence — [Settings checks](../research/2026-12-21-settings.md) passed. Formatting, Clippy, locked builds, 148 unit tests, one provider, 89 session cases, 32 panel cases and sandbox permissions on software and Intel. Also checked the 43 isolated locking cases, Firefox, Chrome, search and systemd on Intel. The first systemd attempt lacked cgroup delegation. A transient delegated user scope passed. The narrow preview fix passed a software session rerun and targeted Intel and package checks.
- Remaining — Personal trial unchanged. Verify a real login, a file drop and [physical HDMI](SECOND-DISPLAY.md) when available. External editors can race the final rename. Keep old imports with the profile.
- Resume — Use the [build guide](../DEVELOPMENT.md) for L17. L18 can reuse this app and the existing terminal preference. Keep configuration controls in Settings.

### 2026-12-21 · D07 · Check where a control belongs before building it

- State — On `docs/d07-desktop-design` above L17 at `3b933f8`, compared [five desktops and design guidance](../research/2026-12-21-desktop-design.md). Recorded the maintainer’s Start and Settings boundary in [0007](../decisions/0007-settings-and-start.md). Linked the [interaction examples](../INTERACTIONS.md) and [review](../QUALITY.md) from [agent instructions](../../AGENTS.md) and the [PR template](../../.github/pull_request_template.md). No runtime or roadmap change.
- Evidence — The [new launcher test](../../crates/evergreen-panel/src/launcher.rs) checks a miss, a catalog addition and a handoff to the app. Formatting, Clippy with denied warnings, locked workspace build and 149 unit tests passed. The two Settings and two workspace cases passed in private River on software and the test laptop’s Intel GPU. Intel used the unchanged L17 executables. A separate Intel run searched for `wallpaper`, opened Settings, cancelled the preview and closed without creating a settings file. Reviewed primary sources, internal links, rendered Markdown tables and handoff.
- Remaining — Automated cases verify behavior. Observe an unaided first attempt at the next hands-on session. Consider the overlapping About information during a polish pass. The trial login and [HDMI follow-up](SECOND-DISPLAY.md) are unchanged.
- Resume — Apply the placement review to L18 in [STATUS](../../STATUS.md). Launching the terminal and changing the default have different destinations.

### 2026-12-21 · L18 · Choose the default terminal in Settings

- State — Checked on `feat/l18-default-terminal` above D07 at `4d8a810`. Made the pre-implementation design check explicit in [AGENTS](../../AGENTS.md), [quality guidance](../QUALITY.md) and the [review template](../../.github/pull_request_template.md). Following [0007](../decisions/0007-settings-and-start.md), [Applications](../../crates/evergreen-settings/src/terminal.rs) edits the existing preference. The panel shares [eligibility checks](../../crates/evergreen-settings/src/desktop.rs) and still launches directly.
- Evidence — [Results and reproduction](../research/2026-12-21-default-terminal.md) cover formatting, Clippy, the locked build, 152 units, one provider, 91 session cases, 32 panel cases and sandbox permissions on software and Intel. Both new live cases passed five consecutive repeats on each. The Intel laptop also passed the lock suite, both browser walkthroughs, loaded search, Alacritty, Konsole and the unpacked Arch release 5 checks. Corrected a pointer test that could select the wrong page. Reviewed the 100%, 125% and 200% layouts.
- Remaining — Virtual outputs on Intel. The installed personal trial is unchanged. Check discovery and persistence across login after a clean upgrade and batch [HDMI](SECOND-DISPLAY.md). See the report for private shell and River diagnostics.
- Resume — Run the [focused checks](../DEVELOPMENT.md) and review where to edit the existing quick launch slots for L19 in [STATUS](../../STATUS.md).

### 2026-12-21 · L19 · Edit the three taskbar shortcuts in Settings

- State — Checked on `feat/l19-quick-launch` above L18 at `01f2a99`. Following [0007](../decisions/0007-settings-and-start.md), [Taskbar settings](../../crates/evergreen-settings/src/quick.rs) edits three fixed positions together. Shared app discovery and [icon loading](../../crates/evergreen-settings/src/icons.rs) with the panel. The [writer](../../crates/evergreen-settings/src/lib.rs) preserves array comments and unrelated preferences.
- Evidence — [Checks and results](../research/2026-12-21-taskbar-settings.md) include formatting, Clippy, locked build, 157 unit tests, one provider, 93 session cases, 32 panel cases and sandbox permissions on software and Intel. Repeated both new cases five times per renderer. The laptop passed 43 isolated locking cases, app launches in both browsers, KWrite and Dolphin, Start search under load, the input trace and the unpacked Arch release 6 checks at three scales. Inspected the normal and snapped layouts.
- Remaining — Virtual outputs. Observe first use and login persistence after a clean upgrade. The installed personal trial is unchanged. [HDMI](SECOND-DISPLAY.md) remains queued. The deliberate missed unlock still requires recovery as documented in [L02](../research/2026-12-21-locked-recovery.md).
- Resume — Follow [the shortcut guide](../DEVELOPMENT.md) to reproduce L19. Explore default browser behavior in disposable sessions for L20 per [STATUS](../../STATUS.md).

### 2026-12-21 · L17–L19 · Settings with DejaVu Sans

- State — [PR #36](https://github.com/esotericode/evergreen/pull/36) combines L16–L19. The [first run](https://github.com/esotericode/evergreen/actions/runs/50968305787) passed the locking job and failed six Settings cases in the Arch job.
- Evidence — Reproduced the wallpaper failure in Arch and on a native host limited to DejaVu. In a 1280×720 capture the long Settings title reached columns 411–414 inside the test's duplicate-number region. [Opening Settings](../../crates/evergreen-session/tests/private.rs) now checks a single focused task and the Customization tab in one frame. The duplicate tests with short labels still check the number. Both environments passed all seven cases matching `settings_` after the change. Formatting and Clippy passed.
- Remaining — No runtime change. Wait for both jobs on the corrected head before merging.
- Resume — Run [check-session](../../scripts/check-session) with `--gtk` or repeat the private suite with the `settings_` filter. See [STATUS](../../STATUS.md) for the trial and L20.

### 2026-12-21 · L16–L19 and D07 · Settings and workspace controls on main

- State — [PR #36](https://github.com/esotericode/evergreen/pull/36) merged at `e881674`. Includes Daybreak, direct workspace switching, Evergreen Settings, [0007](../decisions/0007-settings-and-start.md), the terminal and quick launch preferences and the DejaVu test correction.
- Evidence — Both jobs passed on the [corrected head](https://github.com/esotericode/evergreen/actions/runs/50969437254) and on [main](https://github.com/esotericode/evergreen/actions/runs/50970702500). Verified that the merge has the same tree as `b79f529`. Repeated `check-session --gtk`, `check-f04`, `check-f01 --sandbox` and `check-apps --locks` on Intel. Formatting, Clippy, locked build, 157 unit tests, one provider, 93 session cases, 32 panel cases, sandbox permissions and 43 isolated lock cases passed. The recovery window, Firefox form and Google Chrome form cases passed too.
- Remaining — The forced [missed unlock](../research/2026-12-21-locked-recovery.md) still needs a second cycle. The installed trial stayed at 0.1.0-2. Keep the [HDMI batch](SECOND-DISPLAY.md) and trial upgrade separate.
- Resume — After upgrading at a clean sign-out, check first use and persistence of wallpaper, terminal and quick launch across a real login per [STATUS](../../STATUS.md).

### 2026-12-21 · L20 · Browser choice in a disposable home

- State — Investigation complete on `test/l20-browser-defaults`. [The offline runner](../../scripts/check-apps) now includes [browser-defaults](../../scripts/tests/browser-defaults.py). Updated [compatibility](../COMPATIBILITY.md), [quality](../QUALITY.md) and [reproduction steps](../DEVELOPMENT.md). No production preference changes.
- Evidence — [Results and design check](../research/2026-12-21-browser-defaults.md) cover Firefox and Google Chrome with GIO, xdg-open and kde-open. Five runs each on Iris Xe and software, one on Meteor Lake and one with unpacked release 6 on Iris Xe. All restored the original choices. Both deliberate misroutes failed their respective checks. Repeated quick launch, cross-workspace links, split assignments and an external GTK link on both hosts.
- Remaining — KDE used the HTTPS handler for both schemes when the two differed. Explicitly choosing a browser for links can leave another HTML handler. Cross-workspace attention remains limited. Virtual outputs and offline addresses only. Real account persistence and sandboxed portal dispatch remain open.
- Resume — L21 starts with an isolated test of a single update to the two per-account scheme entries. Use [the recommendations](../research/2026-12-21-browser-defaults.md) before adding Applications controls.

### 2026-12-21 · L21 · Web links in Applications

- State — Implemented on `feat/l21-web-links` above L20. [Applications](../../crates/evergreen-settings/src/applications.rs) has separate Terminal and Web links drafts following [0007](../decisions/0007-settings-and-start.md). The [editor](../../crates/evergreen-settings/src/web.rs) updates both schemes together and preserves unrelated preferences. Updated [tests](../../crates/evergreen-session/tests/private.rs), [the browser runner](../../scripts/tests/browser-defaults.py), [packaging](../../packaging/arch/PKGBUILD) and [instructions](../DEVELOPMENT.md).
- Evidence — [Design check and results](../research/2026-12-21-web-links.md). Formatting, Clippy, locked build, 165 unit tests, one provider, 95 session cases, 32 panel cases and sandbox permissions passed on Iris Xe and software. An initial quick launch timeout prompted a stricter hover check. Five focused rounds passed on each host. All nine Settings cases passed on Arch with DejaVu and on Intel Meteor Lake. Both GPUs, software and unpacked trial 0.1.0-7 passed the offline browser test. All 43 isolated lock cases passed on Iris Xe, including the known [second cycle](../research/2026-12-21-locked-recovery.md).
- Remaining — Native apps and virtual displays only. The installed trial stays at 0.1.0-2. Verify persistence after a clean upgrade. Keep [HDMI](SECOND-DISPLAY.md) queued. A link opened on another workspace can still arrive without a visible task signal.
- Resume — L22 compares sandboxed OpenURI with the native `./scripts/check-apps browser-defaults` baseline, including cancellation and missing services. See [STATUS](../../STATUS.md).

### 2026-12-22 · L23 · Settings polish and a Settings row in Start

- State — Implemented on `feat/l23-settings-polish` above `031c80d` after the maintainer asked for better visual design in Settings. New [page frame](../../crates/evergreen-settings/src/chrome.rs) and [shared tones](../../crates/evergreen-settings/src/theme.rs). [Start](../../crates/evergreen-panel/src/launcher.rs) shows Settings in place of About Evergreen when it is installed. [Icon lookup](../../crates/evergreen-settings/src/icons.rs) also tries Breeze and Adwaita. Updated [interactions](../INTERACTIONS.md), the [private cases](../../crates/evergreen-session/tests/private.rs) and the [browser runner](../../scripts/tests/browser-defaults.py). Preferences, page names and Apply rules follow [0007](../decisions/0007-settings-and-start.md) unchanged.
- Evidence — [Design check and results](../research/2026-12-22-settings-polish.md). On the Iris Xe laptop: formatting, Clippy, locked build, 166 unit tests, 95 session cases, 32 panel cases and sandbox permissions passed with software rendering. The nine Settings cases and `check-apps browser-defaults` passed on software and Iris Xe. Installed `wl-clipboard` there, which that case needs.
- Remaining — Virtual outputs only. Full session and panel suites were not repeated on Iris Xe, and the complete `--locks` set was not run. A lost taskbar click under load fails the manager recovery case now and then, on `031c80d` too.
- Resume — The maintainer approved the captures. Merge after CI, look at Settings on the physical display and return to L22 per [STATUS](../../STATUS.md).

### 2026-12-22 · L24 · Start and taskbar details

- State — Implemented on `feat/l24-shell-details` above L23 at `06f1b3b`. Visual corrections in the [task strip](../../crates/evergreen-panel/src/tasks.rs), [quick launch hint](../../crates/evergreen-panel/src/quick.rs), [Start](../../crates/evergreen-panel/src/launcher.rs) and its [search field](../../crates/evergreen-panel/src/launcher/search.rs). No command, shortcut or size of the bar or menu changed, so [interactions](../INTERACTIONS.md) stay as written.
- Evidence — [Design check and results](../research/2026-12-22-shell-details.md). On the Iris Xe laptop: formatting, Clippy, 166 unit tests, 95 session cases, 32 panel cases, sandbox permissions and ten `check-apps` cases passed with software rendering. 49 taskbar and menu session cases passed on Iris Xe.
- Remaining — Virtual outputs only. The full suites were not repeated on Iris Xe, and the complete `--locks` set was not run.
- Resume — Merge L23 first, then this. Return to L22 per [STATUS](../../STATUS.md).

### 2026-12-22 · L24-R · Review the Settings and shell redesigns

- State — Merged [L23](https://github.com/esotericode/evergreen/pull/38) and [L24](https://github.com/esotericode/evergreen/pull/39) in order. On `fix/l24-compact-settings`, removed clipped helper text from [empty shortcut rows](../../crates/evergreen-settings/src/quick.rs), added [Undo coverage](../../crates/evergreen-session/tests/private.rs) and recorded [future page checks](../QUALITY.md) following [0007](../decisions/0007-settings-and-start.md).
- Evidence — Both PR workflows passed. [Review results](../research/2026-12-22-settings-review.md) include visual and interaction checks, 95 session cases on software, 94 on Intel, 32 panel cases on both and independent runs at 14 scales. The 110% task menu failure also reproduced on the previous main.
- Remaining — [Panel restart at 110% and 112.5%](../LIMITS.md) on Meteor Lake. The second laptop went offline during the build. The installed trial was left alone. Keep [physical checks](SECOND-DISPLAY.md) queued.
- Resume — Recheck the keyboard task menu on another GPU with the command in the review. Continue L22 from [STATUS](../../STATUS.md).

### 2026-12-22 · L22 · Sandboxed links and the Settings login check

- State — On `test/l22-portal-links` after [#40](https://github.com/esotericode/evergreen/pull/40) at `82697f4`. Added an [offline Flatpak](../../scripts/tests/portal-links.py) and [client](../../crates/evergreen-session/examples/portal-link.rs) to the [browser cases](../../scripts/tests/browser-defaults.py). Updated [development](../DEVELOPMENT.md), [compatibility](../COMPATIBILITY.md) and [Q8](../QUALITY.md). No additional shell dependency or preference.
- Evidence — [L22 results](../research/2026-12-22-portal-links.md) cover six successful provider runs, four unavailable-provider runs with the expected errors, two baselines and four file-dialog checks on Iris Xe and software. Both new cases passed again on Iris Xe after the picker message edit. Native browser checks also passed on Meteor Lake and software. Formatting, Clippy, the locked build, 166 unit tests and nine Settings cases passed. The Settings cases ran on both Intel GPUs and software.
- Trial — [Two physical logins](../research/2026-12-22-settings-login.md) verified a local unlock, custom wallpaper, quick launch, terminal and Firefox persistence with 0.1.0-7. Restored the original preferences and retained the previous package. Confirmed the [file-drop failure](../LIMITS.md) independently and corrected [picker guidance](../../crates/evergreen-settings/src/main.rs) under [0007](../decisions/0007-settings-and-start.md). Tested missing, failed and cancelled picker states in a private build.
- Remaining — [Physical HDMI](SECOND-DISPLAY.md) deferred for the combined check. Dolphin drops remain unsupported on the current Wayland backend. The installed trial predates the error text correction. The full session, panel and lock suites were outside this targeted run.
- Resume — [L24-R follow-up](../research/2026-12-22-settings-review.md) measured the rejected buffer and isolated a compression-dependent failure. Three default runs passed on Iris Xe. Three diagnostic runs passed on Meteor Lake. Continue with L25 in [STATUS](../../STATUS.md) before considering any runtime change.

### 2026-12-22 · L25 · Prioritize common display scales

- State — Deferred the [Meteor Lake restart at 110% and 112.5%](../LIMITS.md) at the maintainer’s request. The [keyboard task menu case](../../crates/evergreen-session/tests/private.rs) exercises both keyboard paths at each routine scale. [Software and opt-in GPU diagnostics](../DEVELOPMENT.md) keep all 14 levels. No desktop, driver or user settings changed.
- Evidence — On `test/l22-portal-links`, formatting and workspace Clippy passed. Both Intel Meteor Lake and Iris Xe passed the five-scale test in private River sessions. Iris Xe and software rendering passed the full sweep. Each case required one panel process throughout.
- Remaining — The [known failure](../research/2026-12-22-settings-review.md) remains unresolved. Skipped the extended Meteor Lake run and unrelated suites for this test-only change.
- Resume — Continue with the M4 audio provider check in [STATUS](../../STATUS.md).

### 2026-12-22 · L26 · Trial audio and output recovery

- State — Complete on `feat/l26-audio-output` above `test/l22-portal-links`. The [trial launcher](../../crates/evergreen-session/src/trial.rs) at `f9c6a98` points clients at the dedicated user’s audio services. Added the [isolated test](../../scripts/tests/audio.py) to the [offline CI job](../../.github/workflows/session.yml). Installed [trial release 8](../research/2026-12-21-trial-entry.md) after sign-out and kept release 7 for rollback. The physical trial remains available.
- Evidence — The operator heard both [playback paths](../research/2026-12-22-trial-audio.md). Five final isolated runs per laptop verified default selection, volume, mute, output removal, service failure and new playback. The former environment failed as expected. Formatting, Clippy, build, 166 unit tests and the private environment check passed on both machines. The primary laptop passed `check-session --gtk` (95 live session cases), `check-f04` (32 panel cases) and `check-f01 --sandbox`. Its lock runner lacked the sandbox tools directory. On the test laptop’s Intel GPU all 43 isolated lock cases passed with up to two frame warnings per case. The separate `recovery-window` case passed with no frame warnings.
- Remaining — Workflow YAML and shell steps parsed. The audio step passed locally with new privileges disabled. The hosted container has yet to run. Real device changes, existing stream recovery and [HDMI playback](SECOND-DISPLAY.md) are unverified. No volume UI in this step.
- Resume — [L27](../../STATUS.md) should track the confirmed output and handle missing providers in `crates/evergreen-panel`. Extend the [isolated check](../DEVELOPMENT.md) before adding tray controls under the [interaction guide](../INTERACTIONS.md).

### 2026-12-22 · L26-P · Everyday laptop priorities

- State — Recorded touchpad, automatic lock and idle power preferences as M4 essentials in [STATUS](../../STATUS.md). The existing [roadmap](../../ROADMAP.md) and [Settings placement decision](../decisions/0007-settings-and-start.md) still apply.
- Evidence — Reviewed the [trial launcher](../../crates/evergreen-session/src/main.rs), [current lock behavior](../INTERACTIONS.md) and [touchpad coverage](../LIMITS.md). The trial sets a five-minute idle lock. Its sleep guard requests a lock before suspend. Neither is a user-configurable sleep timer.
- Remaining — Planning only. No installed settings, code or defaults changed. Verify tap support and button mapping on the physical device. Test combinations such as a dimmed but unlocked screen and a locked laptop that stays awake. Keep deliberate manual locking and unlocking independent of the timers.
- Resume — Continue L27 audio monitoring. For the next Settings work, check the test laptop’s tap capabilities, run the [design check](../QUALITY.md) and verify primary and secondary taps by hand before and after signing back in.

### 2026-12-22 · L27 · Follow the active sound output

- State — Complete for isolated monitoring on `feat/l27-audio-monitor`, stacked on L26. [Panel code](../../crates/evergreen-panel/src/audio.rs) at `e50c5fe` subscribes to the local Pulse service. Added `libpulse-binding` 2.30.1 under [0002](../decisions/0002-rust-and-updates.md), the [trial package](../../packaging/arch/PKGBUILD) dependency and a [probe](../../crates/evergreen-panel/examples/audio-monitor.rs) for the [isolated fixture](../../scripts/tests/audio.py). No visible UI change.
- Evidence — [Five final audio runs per laptop](../research/2026-12-22-output-monitor.md) passed including an unresponsive server, device changes, a volume burst and provider restarts. Formatting, Clippy, build and 170 unit tests passed on both laptops. On Meteor Lake, `check-session --gtk` passed the provider test and 95 live cases, `check-f04` passed all 32 panel tests and `check-f01 --sandbox` passed. Parsed the workflow and ran its audio commands locally with new privileges disabled. The test laptop’s release 9 package matched the four binaries.
- Remaining — One early missing update did not reproduce during 120 extra device cycles. Keep the [new default and restart checks](../research/2026-12-22-output-monitor.md). No hosted CI, installed trial upgrade, physical sound changes or [HDMI check](SECOND-DISPLAY.md) this time. The trial stays on release 8. The full lock suite last ran for L26.
- Resume — [L28](../../STATUS.md) begins with tray interaction design and isolated testing of volume and mute. Keep persistent preferences in [Settings](../decisions/0007-settings-and-start.md).

### 2026-12-22 · L28 · Control volume and mute from the taskbar

- State — Implemented on `feat/l28-tray-volume` above L27. [Panel controls](../../crates/evergreen-panel/src/volume.rs), [audio worker](../../crates/evergreen-panel/src/audio.rs), [isolated test](../../scripts/tests/volume.py) and Arch release 10 at `7f2ea4d`. The [design check](../research/2026-12-22-tray-volume.md) places the immediate adjustment beside the clock. The trial upgrade preserved the account and its home. Kept release 8 for rollback.
- Evidence — Both laptops passed formatting, strict Clippy, locked builds, 173 unit tests and isolated audio checks. The worker recovered across 120 rapid device cycles after reproducing L27’s missed update. The expanded `./scripts/check-apps volume` passed three consecutive runs each on Meteor Lake, Iris Xe and software. The installed trial’s touchpad adjustment matched both audio clients at 25% muted.
- Regression checks — Meteor Lake passed the private provider check, 95 live session cases, 32 live panel cases, sandbox permissions, tray and search. Parsed the workflow and ran its isolated audio and volume commands locally with new privileges disabled. The primary laptop lacks swaylock. The test laptop passed all 43 `--locks` cases and `recovery-window` with software rendering. Some lock cases logged frame warnings. The volume runs had none.
- Remaining — No hosted CI or physical [HDMI audio](SECOND-DISPLAY.md) check in this pass. Hardware keys and output selection remain open. No automatic changes or test playback on the live account.
- Resume — [L29](../../STATUS.md) starts [Mouse & Touchpad in Settings](../../crates/evergreen-settings/src/main.rs). The test laptop’s libinput 1.33.1 device listing shows tap-to-click disabled by default, left/right/middle tap mapping and two-finger scrolling. River 0.5.2 ships `river-libinput-config-v1.xml` with tap support, state and button mapping. Confirm the current values in a disposable physical session before implementing and testing persistence under [0007](../decisions/0007-settings-and-start.md).

### 2026-12-22 · L28 · Physical keyboard and focus return

- State — Completed the [installed trial keyboard check](../research/2026-12-22-tray-volume.md) on release 10. Updated the [handoff](../../STATUS.md).
- Evidence — On the built-in display, the tester confirmed that KWrite received the first letter after Escape from both the touchpad and keyboard paths. Super+B, End, Enter reopened the popup. Right raised the volume one point and Left restored it. KWrite showed `ab` and then `abc` without a click.
- Remaining — Dedicated volume keys and [HDMI audio](SECOND-DISPLAY.md) remain separate checks. This follow-up changes only documentation.
- Resume — Continue L29 in [Settings](../../crates/evergreen-settings/src/main.rs) with the touchpad design and capability check.

### 2026-12-22 · L29 · Tap to click in Mouse & Touchpad

- State — Complete on `feat/l29-touchpad` above L28. [Settings](../../crates/evergreen-settings/src/tapping.rs), [River support](../../crates/evergreen-settings/src/touchpad.rs), [panel watcher](../../crates/evergreen-panel/src/applications/watch.rs), [probe](../../crates/evergreen-settings/examples/check-tapping.rs) and [trial release 11](../../packaging/arch/PKGBUILD) at `ca57eac`. Follows [0007](../decisions/0007-settings-and-start.md).
- Evidence — [Physical checks](../research/2026-12-22-touchpad.md) confirmed one- and two-finger taps before and after a new login. The tester also verified scrolling, dragging and physical clicks. The installed account retains tapping. Disposable tests covered undo, external edits, invalid TOML, removal of the override and panel replacement.
- Regression checks — Formatting, Clippy, locked builds, 177 unit tests, the private provider case, 96 live sessions and 32 panel cases passed on both laptops with Intel rendering on Meteor Lake and software on the test laptop. Sandbox permissions passed on Meteor Lake. The [placement checks](../QUALITY.md) passed one unit and nine live cases. Updated the wallpaper sample point after widening navigation and waited for visible selection in the new no-device case.
- Remaining — No hosted CI, external touchpad, multiple physical pads or rejected writes in this pass. Release 10 is retained. Its older parser does not recognize `tap_to_click`, so back up the settings and remove that key before a downgrade.
- Resume — [L30](../../STATUS.md) starts the Screen Lock design and isolated checks in [evergreen-session](../../crates/evergreen-session/src/idle.rs). Preserve explicit locking and the current automatic defaults.

### 2026-12-22 · W28 · Minimize, Maximize or Restore and Close

- State — [Trial release 12](../research/2026-12-22-title-buttons.md) installed on the test laptop. `feat/w28-title-buttons` follows L29. [Manager](../../crates/evergreen-wm/src/decorations/buttons.rs), [input](../../crates/evergreen-wm/src/decorations/input.rs), [package](../../packaging/arch/PKGBUILD) and [frame checks](../../crates/evergreen-panel/tests/support/frames.rs) at `bcbb263`. [Browser popup checks](../../scripts/tests/applications.py) at `3101602`. Release 11 retained for rollback.
- Evidence — The locked build, formatting, Clippy, 178 unit tests, one provider case, 96 session tests, 35 panel tests and the sandbox permission check passed. All 19 frame cases passed on software and two Intel GPUs. Actual Google Chrome with both frames, Firefox and KWrite passed the five button cases on Intel and software. Scripted physical Settings checks and hands-on Dolphin passed. Chrome looked correct in the trial. A pre-existing Breeze palette made Firefox controls black on black. Matching only the six affected entries to the existing header colors restored the symbols. The tester confirmed visibility and operation after reopening Firefox.
- Remaining — Recheck Firefox if theme changes regenerate the palette. No hosted CI in this branch check. [HDMI](SECOND-DISPLAY.md) waits for the combined second-display session.
- Resume — Follow the [title-bar checks](../DEVELOPMENT.md) on browser updates. Continue L30 in [Screen Lock](../../STATUS.md) with automatic protection enabled by default.

### 2026-12-22 · W29 · Cascading repeated windows

- State — [Trial release 13](../research/2026-12-22-window-cascade.md) installed and verified. `feat/w29-window-cascade` follows W28. [Manager](../../crates/evergreen-wm/src/main.rs), [geometry](../../crates/evergreen-wm/src/geometry.rs), [River tests](../../crates/evergreen-panel/tests/support/frames.rs), [terminal checks](../../scripts/tests/applications.py) and [package](../../packaging/arch/PKGBUILD) at `8e495c9`. Release 12 retained.
- Evidence — All ten Konsole titles remained visible on the built-in screen in two scripted runs. [Konsole and Alacritty](../DEVELOPMENT.md) passed title selection on Iris Xe and software. Formatting, Clippy, locked builds, 181 unit tests, one provider test, 96 live session tests, 37 panel tests and sandbox permissions passed. The full panel suite also passed on software. After synchronizing pointer delivery across virtual outputs, all 21 frame cases passed six times on each Intel GPU.
- Remaining — Space can run out on small displays. River logged frame and inactive text input warnings. No hosted CI in this branch check. [HDMI](SECOND-DISPLAY.md) waits for the combined session.
- Resume — Use `./scripts/check-apps cascade-konsole` to verify ten distinct positions and title selection. Continue [L30](../../STATUS.md) with Screen Lock and preserve the existing automatic defaults.

### 2026-12-22 · W29 merge and L30 · Screen Lock in Settings

- State — [#41](https://github.com/esotericode/evergreen/pull/41) merged the trial stack through W29 at `c938d0a`. Both [PR](https://github.com/esotericode/evergreen/actions/runs/51137298837) and [main](https://github.com/esotericode/evergreen/actions/runs/51139218650) checks passed. L30 follows separately on `feat/l30-screen-lock` at `7150b1c`. [Settings](../../crates/evergreen-settings/src/screen_lock.rs), [session observer](../../crates/evergreen-session/src/preferences.rs), [policy tests](../../scripts/tests/sleep.py) and [trial release 14](../../packaging/arch/PKGBUILD) follow [0003](../decisions/0003-shell-platform.md) and [0007](../decisions/0007-settings-and-start.md).
- Evidence — [Screen Lock report](../research/2026-12-22-screen-lock.md). A one-minute idle lock, an edit during the lock, Super+L and two login switches passed in three disposable physical sessions. The installed package matches the release binaries and the account preferences were unchanged. Formatting, Clippy, locked builds, 184 unit tests, one provider case, 97 live sessions, 37 panel cases, sandbox permissions and 44 isolated locker cases passed. Repeated the panel tests and the new settings and lock checks on software. The [placement checks](../QUALITY.md) passed one unit and ten live cases.
- Remaining — No hosted L30 run yet. No password entry, physical suspend or [HDMI](SECOND-DISPLAY.md) in this scripted pass. A real switch still cannot prove privacy of every frame. Release 13 retained. Remove both new keys before a [downgrade](../research/2026-12-21-trial-entry.md).
- Resume — Check local unlock with a disposable document when available. Start [L31](../../STATUS.md) with the Power page design and a reversible brightness test independent of locking.

### 2026-12-22 · L30 merge and L31 · Idle dimming

- State — [#42](https://github.com/esotericode/evergreen/pull/42) merged L30 at `783e83c`. Both [PR](https://github.com/esotericode/evergreen/actions/runs/51154503131) and [main](https://github.com/esotericode/evergreen/actions/runs/51156284472) checks passed. [Power](../../crates/evergreen-settings/src/power.rs) and the [idle worker](../../crates/evergreen-session/src/dimming.rs) are on `feat/l31-idle-dimming`. Installed release 15 from `479bdb8` and kept release 14 available.
- Evidence — [L31 report](../research/2026-12-22-idle-dimming.md). Unplugging selected the battery interval. After 30 seconds the physical backlight fell from 45,200 to 22,600. Touchpad input restored the original level before reconnect. The [checks](../DEVELOPMENT.md) passed with 188 unit, 98 live session, 37 panel and 45 isolated lock, idle, sleep and switch cases plus provider and permission tests.
- Remaining — No hosted L31 run yet. The physical pass used a disposable local login. Check [HDMI](SECOND-DISPLAY.md) later. The single-provider check excludes ambiguous hardware. Screen off and automatic suspend remain separate work.
- Resume — Repeat `./scripts/check-apps sleep-dimming` to verify video inhibition and a successful brightness retry. Start [L32](../../STATUS.md) with a reversible screen-off and wake probe on the dedicated laptop, preserving the lock and brightness.

### 2026-12-22 · L32 · Turn displays off independently of sleep

- State — [Settings](../../crates/evergreen-settings/src/power.rs) and the [session](../../crates/evergreen-session/src/screen_off.rs) now handle separate screen-off delays under [0007](../decisions/0007-settings-and-start.md). `feat/l32-screen-off` builds on L31. Installed trial release 16 at `d2d729d` and retained release 15.
- Evidence — [Screen-off report](../research/2026-12-22-screen-off.md). The physical panel went off after 30 seconds and locked at one minute. A touchpad movement returned to the green locker at the original brightness. [Checks](../DEVELOPMENT.md) passed with 191 unit tests, 98 live session and 37 live panel cases, provider and permission tests and 46 isolated lock, idle, power and sleep cases.
- Remaining — River logged a lock-surface timeout while the panel was off. One touch jump was discarded on wake. No visible desktop reported. Repeat with [HDMI](SECOND-DISPLAY.md). No hosted CI on this branch. No machine-wide suspend during L32.
- Resume — Run `./scripts/check-apps sleep-screen-off` for a two-display idle cycle and covered return. Start [L33](../../STATUS.md) with the active login’s suspend capability and private tests for denial, inhibitors and Never.

### 2026-12-22 · L34 · App colors in Customization

- State — [App colors](../research/2026-12-22-app-colors.md) on `feat/l34-app-appearance` follows L32. Installed release 17 from `105ed37` on the dedicated laptop. Kept release 16 for rollback.
- Evidence — The physical console ran Firefox and Chrome side by side. Both tab strips and offline pages followed Dark → Light → Dark. The maintainer confirmed dark toolbars and visible window controls after signing in to the upgraded trial. Both browsers followed both changes there too. The separate browser checks passed on Iris Xe and software. Verified portal reactivation and operation without GTK. Formatting, Clippy, locked build, 193 unit tests, one provider test, 99 live session tests, 37 panel tests on GPU and software, the sandbox permission test and 46 lock, idle, sleep and login-switch cases passed.
- Remaining — Check [separate screens](SECOND-DISPLAY.md) later. Chrome can show the page before its first portal reply. The shell keeps Grove’s dark palette. No hosted checks on this branch yet.
- Resume — Run `./scripts/check-apps appearance-firefox` and `./scripts/check-apps appearance-chrome` separately. Continue [L33](../../STATUS.md) with suspend capability and inhibition checks.

### 2026-12-22 · L33 · Automatic sleep

- State — [Settings → Power](../../crates/evergreen-settings/src/power.rs) and the [session controller](../../crates/evergreen-session/src/automatic_sleep.rs) at `fc9d810` on `feat/l33-automatic-sleep` follow L34 and [decision 0007](../decisions/0007-settings-and-start.md). Both intervals default to Never. Built the release 18 candidate locally. The persistent trial remains on release 17.
- Evidence — [Automatic sleep report](../research/2026-12-22-automatic-sleep.md). A physical blocker delayed the first timeout. The second triggered a confirmed lock, 32 seconds in s2idle and a timed wake. After losing contact a minute later, reproduced the repeat request in private sessions with and without a locker. Both cases passed after the fix, including software rendering and the extracted release binaries on the GPU. Formatting, Clippy, the locked build, 195 unit tests, one provider test, 100 live session cases, 37 panel cases on GPU and software, the sandbox permission check and all 48 private lock, idle, sleep and seat cases passed locally.
- Remaining — The dedicated laptop is offline. The journal, disposable console cleanup, corrected physical run, local password unlock and installation are pending. No hosted CI on this branch. Batch [HDMI](SECOND-DISPLAY.md) with the other display checks.
- Resume — Check the kernel log on return. Rebuild the package from the corrected branch before testing. Repeat the [physical run](../research/2026-12-22-automatic-sleep.md) with independent protection against a second suspend. Expect one request through wake and no restart while locked. Use `./scripts/check-apps sleep-auto` and `./scripts/check-apps sleep-auto-policy` to repeat privately.

### 2026-12-22 · L33 · Confirmed second suspend and verified return

- State — Installed release 18 from `fc9d810` on the dedicated laptop. Kept release 17 for rollback. Updated the [physical check](../QUALITY.md) to catch repeat requests even with a backup blocker active.
- Evidence — The [journal and retest](../research/2026-12-22-automatic-sleep.md) confirm a second suspend on the original build exactly 60 seconds after wake. Rebuilt with dependency checks. The corrected `sleep-auto`, `sleep-auto-policy` and `sleep-settings` passed on Iris Xe. On AC, the physical session postponed once, locked, slept for 33 seconds and stayed awake under the same lock for 70 seconds. No retry or new timer appeared. Package verification found no missing or altered files. Removed disposable test files, checked the alarm and blocker were clear and returned to the greeter.
- Remaining — The run was unattended. Verify a local password unlock and a fresh idle period with [HDMI](SECOND-DISPLAY.md) later. The persistent trial has not had a hands-on sign-in check on this build. No hosted CI run on this branch.
- Resume — Repeat the two automatic sleep checks with [the private fixture](../../scripts/tests/sleep.py). Start [L35](../../STATUS.md) with a baseline for brightness keys and firmware handling.

### 2026-12-22 · L35 · Laptop brightness keys

- State — [Manager bindings](../../crates/evergreen-wm/src/shortcuts.rs), [session adjustments](../../crates/evergreen-session/src/backlight.rs) and an [input-transparent meter](../../crates/evergreen-panel/src/feedback.rs) landed on `feat/l35-brightness-keys` at `5c2adcb`. Installed release 19 and kept 18 available. The model follows [0003](../decisions/0003-shell-platform.md).
- Evidence — [Brightness report](../research/2026-12-22-brightness-keys.md). Scripted steps, hold, focus, a press after dimming, panel restart and lock passed on the built-in display. The level returned to 45,200. Formatting, Clippy, locked build, 197 unit tests, provider and permission tests, 100 live session cases, 37 panel cases, all 50 isolated lock and power cases and the volume baseline passed. The two new brightness cases passed on two GPUs and software.
- Remaining — The maintainer requested unattended tests. Check the physical Fn row for firmware double steps and try [HDMI](SECOND-DISPLAY.md) later. No hosted CI on this branch yet.
- Resume — Run `./scripts/check-apps sleep-brightness` and `./scripts/check-apps sleep-brightness-dim` to repeat privately. For [L36](../../STATUS.md), verify the existing volume control on isolated outputs before adding dedicated volume and mute keys.

### 2026-12-23 · L31–L35 · Trial integration and handoff

- State — The combined work on `feat/l35-brightness-keys` includes [dimming](../research/2026-12-22-idle-dimming.md), [screen off](../research/2026-12-22-screen-off.md), [automatic sleep](../research/2026-12-22-automatic-sleep.md), [app colors](../research/2026-12-22-app-colors.md) and [brightness keys](../research/2026-12-22-brightness-keys.md). Updated the [README](../../README.md), [handoff](../../STATUS.md), [guides](../DEVELOPMENT.md), [limits](../LIMITS.md) and [rollback instructions](../research/2026-12-21-trial-entry.md). The [Settings decision](../decisions/0007-settings-and-start.md) and M4 exit criteria are unchanged.
- Evidence — On the dedicated laptop at `5406846`, Rust 1.100.1 and Iris Xe, nine isolated `./scripts/check-apps` cases passed. These were `volume`, `sleep-brightness`, `sleep-brightness-dim`, `sleep-dimming`, `sleep-screen-off`, `sleep-auto`, `sleep-auto-policy`, `appearance-firefox` and `appearance-chrome`. River reported one frame warning each for screen off and Firefox and two for Chrome. Verified package discovery, releases 19 and 18, the installed desktop entry and all 23 installed files. Checked relative links, rendered Markdown tables and fences, and diff whitespace. See the [workflow](../../.github/workflows/session.yml) for the separate hosted checks.
- Remaining — The isolated run used virtual outputs and simulated sleep. No physical suspend, package change or personal login was needed. Verify release 19 with the physical Fn keys and repeat local unlock after automatic sleep during the [second-display session](SECOND-DISPLAY.md).
- Resume — L36 starts with `./scripts/check-apps volume` and the [existing output controls](../../crates/evergreen-panel/src/volume.rs). Expect `PASS volume` before adding the dedicated speaker keys.

### 2026-12-23 · L31, L33 and L34 · Settings integration tests

- State — [PR #43](https://github.com/esotericode/evergreen/pull/43) includes updates to the [live tests](../../crates/evergreen-session/tests/private.rs) and [repeat instructions](../DEVELOPMENT.md). The installed trial binaries are unchanged.
- Evidence — The [first Arch job](https://github.com/esotericode/evergreen/actions/runs/51374490397/job/158727728265) failed three of 100 session cases. Software rendering on two CPU cores reproduced both Power failures. The charger fixture could change before the disabled-control keystrokes landed. The sleep menu probe matched the closed card, and a disabled Apply could precede the file write. With DejaVu a captured Wallpaper tab extended to the App colors probe. The tests now wait for distinct rendered states and saved values. All three passed on the GPU and in four consecutive two-core software runs with DejaVu. The full GPU `./scripts/check-session --gtk` passed, including formatting, Clippy, 197 unit tests, the provider case, 100 session cases and 27 panel cases.
- Remaining — No physical retest was needed for the test-only changes. The [hardware checks](SECOND-DISPLAY.md) remain open. Use the PR checks for the hosted result on the final revision.
- Resume — Use [L36](../../STATUS.md) and `./scripts/check-apps volume` for the next implementation task.

### 2026-12-23 · L02 follow-up · Keyboard boundary in the locked display test

- State — [PR #43](https://github.com/esotericode/evergreen/pull/43) merged L31–L35 at `d946852` after [both PR jobs passed](https://github.com/esotericode/evergreen/actions/runs/51377233392). The follow-up changes the [private editor fixture](../../scripts/tests/applications.py) and [test instructions](../DEVELOPMENT.md). The desktop binaries and [lock policy](../SECURITY.md) are unchanged.
- Evidence — The [post-merge lock job](https://github.com/esotericode/evergreen/actions/runs/51380037649/job/158747099552) failed on `lock-unplug`. [Isolated reproduction](../research/2026-12-21-locked-recovery.md) showed a delayed Super release before focus left the editor. After synchronization all ten editor lock cases passed on Iris Xe. The expected `lock-gap` result required a second lock cycle. Ten consecutive two-core software repeats of `lock-unplug` passed on the test laptop. Software `lock-unplug`, `lock-resume` and `lock-changed` passed on the development laptop. A temporary extra synthetic key just after the marker failed the unchanged input assertion as intended.
- Remaining — This exercises virtual output removal in private River sessions. It makes no new physical login or display coverage claim. The [HDMI checklist](SECOND-DISPLAY.md) stays open.
- Resume — Start [L36](../../STATUS.md) with `./scripts/check-apps volume` and expect the isolated speaker and headphone checks to pass.

### 2026-12-23 · D08 · Shorter home page with a current screenshot

- State — Rewrote the [README](../../README.md) around what works, what is missing and how to try the desktop. Replaced the design mockup there with a [capture of the native desktop](../design/desktop.webp). The mockup stays in the [design reference](../design/README.md).
- Evidence — Built `b56853a` on the dedicated laptop. Captured KWrite, the Start menu and Daybreak on Iris Xe in a private session with sample documents. Checked shortcuts and missing features against the [manager bindings](../../crates/evergreen-wm/src/shortcuts.rs), [launcher](../../crates/evergreen-panel/src/launcher.rs) and [session](../../crates/evergreen-session/src/main.rs). Ordinary sessions start River with `-no-xwayland`, so X11 applications are listed as missing. Relative links and diff whitespace passed. No code changed.
- Remaining — Screenshot terms stay open under [F05](../../ROADMAP.md).
- Resume — Update the two feature lists in the README when a listed item changes. L36 remains the next feature task in [STATUS](../../STATUS.md).

### 2026-12-23 · L37 · Consistent look and controls

- State — On `ui/consistency` above `d946852`. The [panel](../../crates/evergreen-panel/src/main.rs) and [Settings](../../crates/evergreen-settings/src/chrome.rs) take their colors, corners and popup style from one [theme](../../crates/evergreen-settings/src/theme.rs). Start lists the window, lock and sign-out shortcuts. Crowded tasks keep their icon. Settings pages share their names, tabs, delay lists and footer. Updated the [interactions](../INTERACTIONS.md) and [Grove rules](../design/README.md). Commands, shortcuts, saved values and [0007](../decisions/0007-settings-and-start.md) are unchanged.
- Evidence — [Audit and results](../research/2026-12-23-ui-consistency.md). On the Iris Xe laptop: formatting, Clippy, locked build, 197 unit tests, 100 session cases and 37 panel cases passed on the GPU. Software rendering with DejaVu passed 98 and 99 of 100 session cases in two runs, with intermittent failures listed in the report. Eighty isolated `./scripts/check-apps` cases passed, including all 50 for lock and power. A capture with DejaVu exposed a wrapped key cap, now fixed.
- Remaining — The maintainer has not judged the look yet. No hosted CI on this branch yet. Six open choices are listed in the report. Trial release 20 from `462edac` is installed on the test laptop with release 19 kept. Nobody has signed in to it yet.
- Resume — Review the branch, then take L36 or the session entry from [STATUS](../../STATUS.md).

### 2026-12-23 · L37 follow-up · Pull request and hosted checks

- State — [PR #46](https://github.com/esotericode/evergreen/pull/46) carries `ui/consistency` with `main` merged in at `c0bc48c`. The merge is left to the maintainer.
- Evidence — [Both jobs passed](https://github.com/esotericode/evergreen/actions/runs/51400691434) on the first attempt.
- Remaining — The maintainer has not judged the look of trial release 20.
- Resume — Merge PR #46, then continue with L38 below.

### 2026-12-23 · L38 · Sleep, sign out, restart and shut down in Start

- State — Complete in private sessions on `feat/l38-session-actions`, above `ui/consistency` at `c0bc48c`. Start’s **Power** page replaces Close menu. The [supervisor](../../crates/evergreen-session/src/power.rs) checks login1 before any window closes, and the [manager](../../crates/evergreen-wm/src/leave.rs) closes them cooperatively. Private channel version 13. The [search field](../../crates/evergreen-panel/src/launcher/search.rs) now delivers arrows and Return in the order typed. An abandoned close expires on time even when a window stays silent. Updated the interaction, architecture, security, limits and development guides and the README.
- Evidence — [Design check and results](../research/2026-12-23-session-actions.md). On the Iris Xe laptop: formatting, Clippy, locked build, 206 unit tests, 103 session cases and 37 panel cases passed on the GPU, in software and with DejaVu. All 54 `--locks` cases passed, including four new `power-*` cases on a private login1. Of 33 other `./scripts/check-apps` cases, 32 passed. `dialog-chrome` is intermittent under load with and without this change, at 3 and 5 of 24 repeats.
- Remaining — No real sleep, restart or shutdown was performed. Trial release 20 does not include this. Hosted CI has not run on this branch. The notice does not name a blocking application, and a second signed-in user prevents restart and shutdown.
- Resume — Merge [PR #46](https://github.com/esotericode/evergreen/pull/46) first. Then follow the three hands-on steps in [STATUS](../../STATUS.md), and start L36.

### 2026-12-23 · L37 and L38 follow-up · Merged

- State — [PR #46](https://github.com/esotericode/evergreen/pull/46) and [PR #47](https://github.com/esotericode/evergreen/pull/47) merged at the maintainer’s request. `main` is at `7346840`.
- Evidence — Both jobs passed on [PR #47](https://github.com/esotericode/evergreen/actions/runs/51407776663) and on [`main`](https://github.com/esotericode/evergreen/actions/runs/51411108619).
- Remaining — Trial release 21 with the Power page was built and never installed. Release 22 replaces it.
- Resume — Follow the hands-on steps in [STATUS](../../STATUS.md).

### 2026-12-23 · L36 · Volume and mute keys

- State — Complete on virtual devices on `feat/l36-volume-keys`, above `7346840`. The [manager](../../crates/evergreen-wm/src/shortcuts.rs) binds the three keys, the [panel](../../crates/evergreen-panel/src/volume.rs) repeats them and the [audio worker](../../crates/evergreen-panel/src/audio.rs) resolves each one against the current state. Volume, brightness and session notices share one [surface](../../crates/evergreen-panel/src/feedback.rs). Private channel version 14. Added `./scripts/check-apps volume-keys` and ran it in the hosted job. Updated the README and the interaction, architecture, security, limits, development and second-display guides.
- Evidence — [Design check and results](../research/2026-12-23-volume-keys.md). On the Iris Xe laptop: formatting, Clippy, locked build, 208 unit tests, 103 session cases and 37 panel cases passed on the GPU, in software and with DejaVu. Both volume cases passed three times on each renderer. All 54 `--locks` cases and 33 of 34 other `./scripts/check-apps` cases passed. The last one, `buttons-breeze-firefox`, noted its starting size too early under load. It also failed on `main`. With the [test](../../scripts/tests/applications.py) corrected it passed 24 of 24 repeats.
- Remaining — No one has pressed the physical keys. Microphone mute and media keys do nothing. The volume cannot be changed at the lock screen.
- Resume — Install trial release 22 while signed out and follow [STATUS](../../STATUS.md). Then start L39.

### 2026-12-23 · L36 follow-up · Merged, trial release 22 installed

- State — [PR #48](https://github.com/esotericode/evergreen/pull/48) merged. `main` is at `d97fa00`. The laptop has release 22 from `23888f5`, installed while the trial account was signed out.
- Evidence — Both jobs passed on [PR #48](https://github.com/esotericode/evergreen/actions/runs/51416536871) and on [`main`](https://github.com/esotericode/evergreen/actions/runs/51419150896). Pacman verified all 23 files, the session entry validates and the Plasma and River entries kept their checksums.
- Remaining — Nobody has signed in to release 22 yet. The Power page and the volume keys still need their hands-on check.
- Resume — Follow the steps in [STATUS](../../STATUS.md).

### 2026-12-23 · L39 · Notifications

- State — Complete on virtual outputs on `feat/l39-notifications`, above `d97fa00`. The panel owns `org.freedesktop.Notifications` and shows up to three [cards](../../crates/evergreen-panel/src/notifications.rs) above the clock. The manager reports full screen windows. Private channel version 15. Added `./scripts/check-apps notifications`, `notifications-firefox` and `notifications-chrome`, and ran the first in the hosted job. Updated the README and the interaction, architecture, security, limits and development guides.
- Evidence — [Design check and results](../research/2026-12-23-notifications.md). Before this change `notify-send` was still waiting after 60 seconds. On the Iris Xe laptop: 218 unit tests, 103 session cases and 37 panel cases passed on the GPU, in software and with DejaVu. All 54 `--locks` cases and 36 of 37 other `./scripts/check-apps` cases passed. The last one, `notifications-firefox`, sent a key before the page was ready. With the [test](../../scripts/tests/notifications.py) corrected, 72 browser runs passed.
- Remaining — A card that times out is gone. Dismissing an urgent one needs a pointer. Everyday apps and Flatpak apps are untried.
- Resume — Merge after the hosted checks. Install trial release 23 while signed out. Then start L40.

### 2026-12-23 · L39 follow-up · Release 23, hosted checks and the first search

- State — [PR #49](https://github.com/esotericode/evergreen/pull/49) merged as `06772ff`. Trial release 23 from `2f713bb` is installed, with 23 files unaltered and other session entries unchanged. Later commits in that request only changed a test. On `fix/start-first-search`: a search typed in [Start](../../crates/evergreen-panel/src/launcher.rs) before the first app list arrived showed its match without selecting it, so Enter did nothing. Start now searches again when that first list arrives. A later change to the list still selects nothing.
- Evidence — The hosted `notifications` case failed every time because the host’s AppArmor profile confined [`notify-send`](../research/2026-12-23-notifications.md). A copy at another path passed. One touchpad and one web settings failure on GitHub stopped at the first search with no result selected, which fits this bug but was not captured there. With 30,000 extra desktop files on the laptop, `d97fa00` never selected the match in 24 seconds and the fix selected it 1.2 seconds after typing, twice each. 219 unit tests, 103 session cases and 37 panel cases passed on the GPU and in software. The other web settings failure read the file before Settings had written it, and the test now waits.
- Remaining — `gtk_fullscreen_yields_to_launcher_and_recovery_restores_the_snapped_window` sometimes misses a focus report on GitHub. It failed in 2 of 36 suite runs on `d97fa00` and 1 of 66 with notifications. Cause unknown. Release 23 does not have the search fix.
- Resume — Merge after the hosted checks, then start L40 from [STATUS](../../STATUS.md).

### 2026-12-23 · L40 · Missed notifications and Do Not Disturb

- State — Complete on virtual outputs on `feat/l40-missed-notifications`, above `01f99ae`. A bell beside the speaker opens the [list](../../crates/evergreen-panel/src/notifications/list.rs) of messages nobody acted on. **Super+N** opens it from the keyboard. Do Not Disturb is its last row. A message that times out can still be answered from the list. Bars below 840 logical pixels show one status icon beside the chevron. Private channel version 16. Added `./scripts/check-apps notification-list` and ran it in the hosted job. Updated the README and the interaction, architecture, security, limits and development guides.
- Evidence — [Design check and results](../research/2026-12-23-missed-notifications.md). On the Iris Xe laptop: formatting, Clippy, locked build, 228 unit tests, 103 session cases and 37 panel cases passed on the GPU, in software and with DejaVu. The four notification cases passed on both renderers. All 54 `--locks` cases and all 34 other `./scripts/check-apps` cases passed. An earlier round failed five of those 34. Three used positions that the narrower window buttons had moved, `dialog-chrome` passed when repeated and `panel125` lost a click, which it did in 7 of 16 runs on `main` and 4 of 16 here. On GitHub, `notification-list` failed once because the test did not wait for a key. It now does, and passed 18 of 18 on two busy cores. A Settings case failed once at the first search in Start. It could not be reproduced in 267 tries.
- Remaining — The list and Do Not Disturb end with the login or a panel restart. Everyday apps and Flatpak apps are untried. The first taskbar click after a panel crash can be lost under load, on `main` too. The hosted search failure is unexplained, although that run had the fix from PR #50.
- Resume — Merge after the hosted checks. Install trial release 24 while signed out. Then start L41 from [STATUS](../../STATUS.md).

### 2026-12-23 · L40 follow-up · Merged, release 24 installed, session actions disarmed by any edit

- State — [PR #51](https://github.com/esotericode/evergreen/pull/51) merged as `8f73b63`. Trial release 24 from `7677f98` is installed, with 23 files unaltered and other session entries unchanged. On `fix/start-backspace`: typing `restart` in [Start](../../crates/evergreen-panel/src/launcher.rs) and pressing Backspace left Restart selected, so Enter would still have run it. Shut down, Sign out and Sleep did the same. Any edit now drops the selection unless the text is the full name.
- Evidence — A probe reproduced it for all four actions. The unit test covers going back from each full name. 228 unit tests, 37 panel cases and the 35 session cases about menus, search, power and exit passed in software. The full session suite was not repeated.
- Remaining — Release 24 has this fault. An open app that asks to save still cancels the action.
- Resume — Merge after the hosted checks. Start is being redesigned next, before L41.

### 2026-12-23 · L42 · Start with favorites beside every application

- State — Complete on virtual outputs on `feat/l42-start-menu`, above `853a1c1`. The maintainer chose the design. [Start](../../crates/evergreen-panel/src/launcher.rs) has one page: a card with favorites, Settings and Power beside the full list, and one search field. A star on a row adds or removes a favorite, saved in [`start.toml`](../../crates/evergreen-settings/src/lists.rs). Until the first change it suggests up to five applications by category. Sleep, Sign out, Restart and Shut down are in a menu above Power. The keyboard shortcuts are now a [page in Settings](../../crates/evergreen-settings/src/shortcuts.rs). The workspace arrows left the menu. Search ranks by whole words and everyday names. Added [decision 0008](../decisions/0008-start-favorites.md) and updated the README and the interaction and development guides.
- Evidence — [Rules, review and results](../research/2026-12-23-start-menu.md). On the Iris Xe laptop: 243 unit tests, 101 session cases and 37 panel cases passed on the GPU and in software. DejaVu found a sidebar label that wrapped, now fixed. 52 of 54 `--locks` cases and 33 of 34 other `./scripts/check-apps` cases passed. `power-restart` had a test fault, now fixed and passed 32 of 32. `sleep-prompt` fails as often on `main`. `profiles` passed 5 of 5 when repeated.
- Remaining — Touch cannot add a favorite. No visible control shows or switches the workspace until L43. Folders are not found by search until L44. Nobody has used the menu in the trial yet.
- Resume — Merge after the hosted checks. Then finish L43 and L44 from [STATUS](../../STATUS.md) and build trial release 25.

### 2026-12-23 · L43 · Workspace switcher on the taskbar

- State — [PR #53](https://github.com/esotericode/evergreen/pull/53) merged as `281d154`. On `feat/l43-workspace-switcher`: the taskbar shows [**1** and **2**](../../crates/evergreen-panel/src/tasks/workspaces.rs) before the tray icons, and one click switches. The current one looks like the button of the active window. Bars under 840 logical pixels leave the pair out. The bar now chooses its contents from the width it is laid out with. Updated the interaction and quality guides.
- Evidence — [Design check and results](../research/2026-12-23-workspace-switcher.md). 243 unit tests, 102 session cases and 37 panel cases passed in software. The `volume` case exposed a one-frame layout fault after a change of scale. With the fix it passed 40 of 40 under load.
- Remaining — Super+T and Super+B skip the pair. Nobody has used it in the trial yet.
- Resume — Merge after the hosted checks. L44, folders in search, is next.

### 2026-12-23 · L44 · Folders in search, trial release 25 numbered

- State — Complete on virtual outputs on `feat/l44-folders`, above the L43 request ([PR #54](https://github.com/esotericode/evergreen/pull/54)). Search in Start finds Home, Documents, Downloads, Music, Pictures and Videos by [name](../../crates/evergreen-settings/src/folders.rs) and opens them in the [file manager](../../crates/evergreen-panel/src/applications/folders.rs) through the checked launch. Updated the README and the interaction and security guides. The package is numbered 0.1.0-25.
- Evidence — [Rules and results](../research/2026-12-23-folders.md). On the Iris Xe laptop with L43: 246 unit tests, 103 session cases and 37 panel cases passed on the GPU, in software and with DejaVu. All 54 `--locks` cases and all 34 other `./scripts/check-apps` cases passed. Dolphin opened two folders in windows of their own.
- Remaining — Only Dolphin was tried. Nobody has used it in the trial yet.
- Resume — Merge after the hosted checks. Install trial release 25 while signed out, then follow the steps in [STATUS](../../STATUS.md). L41 is next.

### 2026-12-23 · L42–L44 follow-up · Merged, trial release 25 installed

- State — [PR #53](https://github.com/esotericode/evergreen/pull/53), [PR #54](https://github.com/esotericode/evergreen/pull/54) and [PR #55](https://github.com/esotericode/evergreen/pull/55) merged. `main` is at `7961a53` and has the same files as the packaged commit `9344424`. The laptop has release 25, installed while the trial account was signed out.
- Evidence — Both hosted jobs passed on each request. The packaged programs opened Start, the Power menu, folders and the Keyboard Shortcuts page in a private session. Pacman verified all 23 files, the session entry validates and the other entries kept their checksums.
- Remaining — Nobody has signed in to release 25 yet.
- Resume — Follow the steps in [STATUS](../../STATUS.md), then start L41 with its design check.

### 2026-12-23 · L45 · Start button without words

- State — Complete on virtual outputs on `feat/l45-start-button`. A [tree in three slices](../../crates/evergreen-settings/src/theme.rs) replaces the stripes and the word on the taskbar and on the About page. The button is 60 pixels wide instead of 124. The package is numbered 0.1.0-26.
- Evidence — [Design check and results](../research/2026-12-23-start-button.md). 246 unit tests, 37 panel cases, 54 `--locks` cases and 34 other `./scripts/check-apps` cases passed. All 103 session cases passed in software and on the GPU.
- Remaining — With DejaVu two session cases failed once each. They lose the first click after a panel pause or restart, about one run in ten, on `main` as well.
- Resume — Merge after the hosted checks. Install trial release 26 while signed out. L41 is next.

### 2026-12-23 · L45 follow-up · Merged, trial release 26 installed

- State — [PR #56](https://github.com/esotericode/evergreen/pull/56) merged. `main` is at `671514d` and has the same files as the packaged commit `49279d5`. The laptop has release 26, installed while the trial account was signed out.
- Evidence — Both hosted jobs passed. The packaged programs showed the tree on the taskbar and the About page in a private session. Pacman verified all 23 files, the session entry validates and the other entries kept their checksums.
- Remaining — No feedback from the trial on release 26 yet.
- Resume — L41 starts with its design check.

### 2026-12-23 · L46 · A removed favorite leaves Start at once

- State — Complete on virtual outputs. After trying release 26, the maintainer reported that a click on the star of a favorite gave no feedback. The row had stayed until Start closed, so that a second click could undo it. Now it [leaves at once](../../crates/evergreen-panel/src/launcher.rs) and the rows below move up. Its star in the list brings it back to its old place while Start is open.
- Evidence — A second click within 0.4 seconds does nothing, or a double click would take two favorites. The new [session case](../../crates/evergreen-session/tests/private.rs) double-clicks a star without moving the pointer and passed 16 of 16 times on both renderers. 248 unit tests passed. All 104 session cases and 37 panel cases passed in software and on the GPU.
- Remaining — Not in a trial release yet.
- Resume — Continue with L41. The maintainer approved its design.

### 2026-12-23 · L46 follow-up · Merged

- State — [PR #57](https://github.com/esotericode/evergreen/pull/57) merged as `c3906ff`.
- Evidence — Both hosted jobs passed.
- Remaining — Not in a trial release yet.
- Resume — Release 27 will carry it together with L41.

### 2026-12-23 · L41 · Join a Wi-Fi network from the taskbar

- State — Complete on virtual outputs on `feat/l41-wifi`. A [symbol](../../crates/evergreen-panel/src/network/view.rs) beside the speaker replaces the word **Online** and opens the [networks nearby](../../crates/evergreen-panel/src/network.rs). A saved or open one joins with a click, a new one asks for its password in the row. NetworkManager stores the password. New networks belong to the account, see a made-up hardware address and do not get the computer’s name. The package is numbered 0.1.0-27. Updated the README and the interaction, security, limits, quality, architecture and development guides.
- Evidence — [Design check, privacy choices and results](../research/2026-12-23-wifi.md). 256 unit tests passed. All 104 session cases and 37 panel cases passed in software, on the GPU and with DejaVu. All 54 `--locks` cases and all 35 other `./scripts/check-apps` cases passed, with `wifi` new among them. The worker also joined simulated WPA2, WPA3 and open networks through the real NetworkManager in a virtual machine.
- Remaining — Nobody has joined a real network with it yet. Hidden networks, networks that ask for a user name and forgetting a network are open.
- Resume — Merge after the hosted checks. Follow the steps in [STATUS](../../STATUS.md). Password prompts for admin tasks are next.

### 2026-12-23 · L41 follow-up · Trial release 27 installed

- State — [PR #58](https://github.com/esotericode/evergreen/pull/58) merged as `9e88914`. The laptop has release 27 from `e820f41`, installed while the trial account was signed out.
- Evidence — `wifi`, `volume`, `notification-list` and `tray` passed with the packaged programs in software and on the GPU. Pacman verified all 23 files, the session entry validates and the other entries kept their checksums. The first hosted `locks` job failed because the `wifi` test looked for the symbol at a fixed place. It now goes by the shape and passed with Noto Sans and DejaVu.
- Remaining — No feedback from the trial on release 27 yet.
- Resume — Password prompts for admin tasks are next.

### 2026-12-23 · L47 · Evergreen in an everyday account

- State — [PR #59](https://github.com/esotericode/evergreen/pull/59) merged as `7083574`. The maintainer asked to sign in with their usual account on a second laptop. The [launcher](../../crates/evergreen-session/src/trial.rs) accepts an account that was [prepared](../OWN-ACCOUNT.md) with one file, and refuses while that account has another desktop open. See [decision 0009](../decisions/0009-own-account.md). The package is numbered 0.1.0-28.
- Evidence — [Checks](../research/2026-12-23-own-account.md). An ordinary account signed in through logind, used Start, locked and signed out, with its files unchanged. Google Chrome deleted cookies saved under Plasma after one start under Evergreen. `--password-store=kwallet6` prevents that. 258 unit tests passed. The first package crashed on the second laptop because it was tuned to the test laptop’s processor. It now builds for any x86-64 processor.
- Remaining — The login screen does not say why it refused.
- Resume — Release 28 is installed on the second laptop. Act on what the maintainer finds there.

### 2026-12-24 · L48 · KDE colors in an everyday account

- State — [PR #60](https://github.com/esotericode/evergreen/pull/60) merged as `2407162`. The maintainer signed in with their usual account and found Chrome with a blue title bar and Konsole with a light toolbar. The [launcher](../../crates/evergreen-session/src/trial.rs) now asks Qt for KDE’s color plugin. The package is numbered 0.1.0-29.
- Evidence — [Report](../research/2026-12-24-kde-colors.md). Chrome with its Qt theme and Konsole were light before and dark after, in a private session on that laptop. 259 unit tests passed.
- Remaining — KDE programs follow Plasma’s color scheme, not App colors in Evergreen Settings.
- Resume — Release 29 is installed on the second laptop and takes effect at the next login.

### 2026-12-24 · L49 · Three lines on the Start button

- State — [PR #61](https://github.com/esotericode/evergreen/pull/61) merged as `8517c9b`. The maintainer no longer liked the tree and chose three lines that get shorter. The same [drawing](../../crates/evergreen-settings/src/theme.rs) is on the About page. The package is numbered 0.1.0-30.
- Evidence — [Design check and results](../research/2026-12-24-start-lines.md). 259 unit tests and 17 session cases around the button passed. The full session and lock suites run in the hosted checks.
- Remaining — The drawing does not turn around in the mirrored layout.
- Resume — Release 30 is installed on the second laptop and in use since the login of 2026-12-24.

### 2026-12-24 · L51 · Start opens in half the time

- State — [PR #62](https://github.com/esotericode/evergreen/pull/62) merged as `c88b364`. The maintainer noticed a delay when opening Start on the second laptop. CachyOS runs ananicy-cpp there, which gives the login manager a very low priority, and Evergreen inherited it. The package now brings [rules](https://github.com/esotericode/evergreen/blob/c88b364/packaging/arch/evergreen.rules) for Evergreen’s own programs. Start also [opens before](../../crates/evergreen-panel/src/main.rs) the invisible surface that catches outside clicks. The package is numbered 0.1.0-31.
- Evidence — [Trace and results](../research/2026-12-24-start-speed.md). With all processors busy, Start took 39 ms at normal priority and 181 ms or more at the inherited one. On an idle test laptop the time from press to menu fell from 32 to 15 ms. Releases 19 to 30 all took about 30 ms, so no release had made it slower. 259 unit tests, 37 panel cases, 77 session cases on both renderers and ten app cases passed.
- Remaining — The first opening after a login still takes about 40 ms. ananicy-cpp accepts the rules, but has not applied them to an installed release yet.
- Resume — After installing the package, reload ananicy-cpp, sign in again and check the priorities.

### 2026-12-24 · L50 · Password prompts for administrator tasks

- State — [PR #63](https://github.com/esotericode/evergreen/pull/63) merged as `f12541a`. An [agent](../../crates/evergreen-session/src/bin/evergreen-agent.rs) registers with polkit at login and starts a [prompt](../../crates/evergreen-panel/src/prompt.rs) for each question. The password goes to polkit’s root helper only. See [decision 0010](../decisions/0010-password-prompts.md). Both are in trial release 31, together with L51. Updated the README and the architecture, security, limits, interaction, development and account guides.
- Evidence — [Design check and results](../research/2026-12-24-password-prompts.md). 275 unit tests, 37 panel cases, 77 session cases and the new `password` case of `./scripts/check-apps` passed. In a virtual machine the real polkit accepted, refused and withdrew questions, and no password reached the system log.
- Remaining — Nobody has used it on a real login yet. It cannot switch to another administrator.
- Resume — Install a release with it on the second laptop and sign in again. Try it with `pkexec id` in a terminal.

### 2026-12-24 · L52 · Less work for each menu

- State — [PR #64](https://github.com/esotericode/evergreen/pull/64) merged as `4d49bd0`. The maintainer wanted performance problems fixed in the code and no process priorities changed. The rules of L51 are gone from the package. The [wallpaper](../../crates/evergreen-panel/src/wallpaper.rs) takes the clicks beside an open menu, so no invisible surface covers each output any more. A [local copy of iced_exwlshell](../../vendor/README.md) sets up a new window once instead of twice. The [network list](../../crates/evergreen-panel/src/network/service.rs) ignores traffic counters.
- Evidence — [Measurements and checks](../research/2026-12-24-panel-work.md). Start opens in 13.3 ms at the median instead of 15.9, and the slowest tenth starts at 16.6 ms instead of 28.1. Panel and River together need 22% less processor time for an opening and closing. Unit tests, 37 panel cases, 77 session cases on both renderers and six app cases passed.
- Remaining — The change to iced_exwlshell should go upstream.
- Resume — Release 31 still has the priority rules. Do not install it. Build the next release from `main`.

### 2026-12-24 · L53 · Super, media and microphone keys

- State — [PR #65](https://github.com/esotericode/evergreen/pull/65) merged as `22b26ad`. A tap on Super opens or closes Start, and so does Alt+F1. The microphone key mutes the default microphone and says so. Play, pause, stop, next and previous go to [one player](../../crates/evergreen-panel/src/media.rs) over MPRIS. Updated the README and the architecture, security, limits, interaction and development guides.
- Evidence — [Design check and results](../research/2026-12-24-keys.md). 278 unit tests, 37 panel cases and 79 session cases on both renderers passed. So did 72 of the 74 optional app cases, after correcting three outdated checks. The other two need a package that the test laptop does not have.
- Remaining — Nobody has pressed the physical keys yet. A guest in a virtual machine no longer sees Super.
- Resume — Press the physical keys on both laptops.

### 2026-12-24 · L54 · Screenshots with the Print key

- State — [PR #66](https://github.com/esotericode/evergreen/pull/66) merged as `f2eebba`. Print freezes the displays. A drag takes an area, a click the whole display. The picture is saved and ready to paste, and a card opens the folder. Start’s search offers it as well. Updated the README and the architecture, security, limits, interaction and development guides.
- Evidence — [Design check and results](../research/2026-12-24-screenshots.md). 283 unit tests, 37 panel cases and 108 session cases on the GPU passed. With software rendering one other case failed in the full run and passed 9 of 9 alone. Corrected the power settings case, which waited for the wrong message.
- Remaining — Nobody has pressed the physical key yet. An area cannot span two displays.
- Resume — Merge after the hosted checks. Then build release 32 from `main`.

### 2026-12-24 · L55 · Bluetooth from the taskbar

- State — [PR #67](https://github.com/esotericode/evergreen/pull/67) merged as `b7466ab`. A [list](../../crates/evergreen-panel/src/bluetooth.rs) connects, pairs and forgets devices and switches the radio. Changes to the panel’s windows now [go out one at a time](../../crates/evergreen-panel/src/order.rs), because an older height could arrive last. Rows that turn from a form into a button no longer stop the panel. Updated the README and the architecture, security, limits, interaction, quality and development guides.
- Evidence — [Design check and results](../research/2026-12-24-bluetooth.md).
- Remaining — Nobody has used it with a real device yet. Devices with a fixed PIN, or with one to type on the computer, cannot be paired.
- Resume — Install the next release, then try headphones, a mouse, a keyboard and a phone.

### 2026-12-24 · L56 · Held keys and `--help`

- State — [PR #68](https://github.com/esotericode/evergreen/pull/68) merged as `3ab24f4`. Two faults in the [vendored adapter](../../vendor/README.md) are fixed. The timer of a held key ran before the Wayland events that were read with it, so a short press counted twice when the panel was busy at its release. Repeats also looked like new presses, so the panel’s checks for them did nothing. A held Escape cleared the search and closed Start. The same checks guard Enter, Space and Delete, which were not tried separately.
- State — A check of the package ran every program with `--help` on a computer where Evergreen was in use. Only the launcher knew that option. The others started: the [App colors service](../../crates/evergreen-session/src/bin/evergreen-appearance.rs) took the bus name of the running one and dropped it at its end, so applications would have missed the next change. All six now [answer first](../../crates/evergreen-state/src/lib.rs) and end, and the running service keeps its name.
- Evidence — `gtk_task_overflow_with_tray_and_mixed_titles` failed in 7 of 64 runs under load on the code before L55, and in 3 of 48 with a log of the adapter. All 3 had a repeat right before the release, the other 45 had none. With the fix, 48 of 48 pass. A new [panel test](../../crates/evergreen-panel/tests/river.rs) stops the panel while a key goes up. It fails without either half of the fix. Two new [session tests](../../crates/evergreen-session/tests/private.rs) cover `--help` and the second service. Panel suite 38 of 38, session suite 109 of 109.
- Remaining — `panel_state_recovers_current_windows_and_clicks_by_handle` loses its first click in 5 of 48 runs under load, also before L55. The test clicks right after it plugs in a mouse. Releases up to 32 still start on `--help`. Run their programs only in a private session.
- Resume — Release 33 (`b71b9b3`) is installed on both laptops. Try it there.

### 2026-12-24 · L57 · Newer libraries, one copy less

- State — [PR #69](https://github.com/esotericode/evergreen/pull/69) merged as `b0b57af`. 17 libraries moved to their versions of 2026-12-24, among them zbus 6.8.0, tokio 1.55.0 and rustix 1.1.7. The local copy of iced_exwlshell is gone at the maintainer’s wish. [exwlshellev](../../vendor/README.md) stays, because its changes fix faults.
- Evidence — 295 unit tests, 38 panel cases and 109 session cases passed, also with four cores and only DejaVu. So did nine application checks. Start opens in about 15 ms instead of 12, see the [measurements](../research/2026-12-24-panel-work.md).
- Evidence — `check-apps bluetooth` failed at first, with the old libraries too. Bluetooth was off on the test laptop, and the check could see that real switch. It is [hidden](../../scripts/check-apps) now, and 8 of 8 runs passed with the switch still off. The check has a `/dev` of its own and could never change it.
- Evidence — The OSV database lists 4 of the 449 libraries. chrono, paste and ttf-parser are no longer maintained. lru 0.16.4 can use freed memory after a panic at one place ([RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html)). It comes with Iced. L58 found that Evergreen cannot get there.
- Remaining — chrono is a direct dependency and needs a replacement. L58 did that.
- Resume — Take the first release of exwlshellev and iced_exwlshell after 0.21.4.

### 2026-12-24 · L58 · Dates with jiff

- State — [PR #70](https://github.com/esotericode/evergreen/pull/70) merged as `2b355c7`. chrono is [no longer maintained](https://rustsec.org/advisories/RUSTSEC-2026-0543.html), and the advisory names jiff and time instead. jiff 1.1.1 finds the zone of the system and its daylight saving rules by itself. time only knows the offset of this moment, and refuses to read it in some programs with several threads. jiff keeps the zone of the system for five minutes, so the [clock](../../crates/evergreen-panel/src/clock.rs) makes it forget the zone when `/etc/localtime` changes.
- Evidence — Both libraries gave the same text and the same number of days in 59 million comparisons: 312 zones, 1990 to 2037, every format that Evergreen uses. In a sandbox with its own `/etc`, the clock followed a new zone in about 2 ms. Without the reset it still showed the old time after 8 seconds. chrono needed a second. 295 unit tests, 38 panel cases, 109 session cases and four application checks passed.
- Evidence — The fault in lru 0.16.4 ([RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html)) needs `LruCache::pop()`. Only cryoglyph 0.1.0, the text renderer of Iced, uses lru, and it never calls that function.
- Remaining — The other two unmaintained libraries, paste and ttf-parser, come with others.
- Resume — The number of the next release is 35.

### 2026-12-24 · L59–L61 · A tray to work with

- State — [PR #71](https://github.com/esotericode/evergreen/pull/71) merged as `6056051`. The battery is a [symbol](../../crates/evergreen-panel/src/battery.rs) with its charge in a popup, instead of a percentage in words. A right click on a tray icon opens the [menu of its application](../../crates/evergreen-panel/src/tray/app_menu.rs). **Hide icon** at its end moves the icon behind the arrow, also after a restart. Evergreen keeps the choice in `tray.toml`, with the [file handling](../../crates/evergreen-settings/src/lists.rs) of the favorites. Updated the README and the architecture, security, limits, interaction, quality and development guides.
- State — Icons of Chrome and Electron applications had no name, because they only fill in the tool tip. That text is now used. One such icon on the second laptop showed this, and that Electron joins its command line into one word. Applications that refuse a click get their menu opened instead, checked with a stand-in.
- Evidence — 310 unit tests and 38 panel cases passed with four cores and only DejaVu, and so did ten application checks. The 109 session cases passed before the last change to how a program is named. The new `tray-menu` check also passed on the GPU and from right to left. [Design check and results](../research/2026-12-24-tray-menus.md).
- Evidence — `panel_recovery_on_display_removal` failed once while the session suite ran beside it. Alone it passed 8 of 8. With ten copies at once on four cores it failed in 6 of 12 runs here and in 6 of 10 on `main`, so it is not new. It types a word and presses Enter 0.18 seconds later.
- Remaining — Pictures and key hints in application menus are left out. Flatpak applications with the same icon name are hidden together.
- Resume — Release 35 (`6056051`) is installed on the test laptop. The second laptop stays on 33.

### 2026-12-26 · L62 · Copy and paste that works in general

- State — Complete on `fix/l62-clipboard`. The maintainer copied in the ChatGPT application and Konsole kept pasting its own old text. River refuses a late copy without telling the application, and Qt then prefers its own text for good. The [session](../../crates/evergreen-session/src/main.rs) switches Qt to a protocol without such refusals. The [panel](../../crates/evergreen-panel/src/clipboard.rs) keeps the last copy after its application closed, see [0011](../decisions/0011-clipboard.md). The middle button pastes in GTK applications and Chrome again.
- Evidence — Reproduced with the real ChatGPT application and fixed there. 40 pairs of applications, marked text, files, a picture and 5.4 MB of text pass, also after closing the source. 318 unit tests, 109 session cases and 38 panel cases pass. [Cause and results](../research/2026-12-26-clipboard.md).
- Remaining — Flatpak applications, LibreOffice and GIMP are not tried. GitHub does not run the grids, because they need Chrome.
- Resume — Merge after the hosted checks and build release 36. Then compare Plasma’s background helpers with Evergreen and let the maintainer choose.

### 2026-12-26 · L63 · Every application follows App colors

- State — Complete on `fix/l63-app-colors`, on top of L62. Dolphin and Konsole were light on the test laptop, because its account never ran Plasma. L48 had left that open. The [session](../../crates/evergreen-session/src/colors.rs) now hands KDE, Qt and GTK 3 programs the colors that App colors asks for, without writing to the user’s files.
- Evidence — Before, five of five KDE programs, a GTK 3 program and the file dialog stayed light. Now `check-apps colors-kde` and `colors-others` pass, also for switching while open. 109 session cases pass. [Cause and results](../research/2026-12-26-dark-apps.md).
- Remaining — An open GTK 3 program changes when it is opened again. Qt 5, LibreOffice and Flatpak applications are not tried.
- Resume — Merge L62, then L63, and build release 36 with both.

### 2026-12-27 · L64 · A warning before the battery is empty

- State — Complete on `feat/l64-battery-warning`. L62 and L63 are merged, and release 36 with both is installed on both laptops. UPower turns the computer off at 2%, and nothing said so. The [panel](../../crates/evergreen-panel/src/battery/warning.rs) now warns at UPower’s levels and names wireless devices that are low.
- Evidence — `check-apps battery` with every level, a weak charger and a mouse that comes and goes. 109 session cases, 38 panel cases and the unit tests pass. [Report](../research/2026-12-27-battery-warning.md).
- Remaining — Not tried with a battery that really runs empty or a real wireless device.
- Resume — Merge after the hosted checks. Next are startup programs, then pointer speed and scroll direction, USB drives and display settings.

### 2026-12-27 · L65 · Tray icons of Qt programs

- State — Complete on `fix/tray-icons`. L64 is merged. The panel refused every tray icon from KDE’s library, and signed-in sessions use that library for all Qt programs. The [tray](../../crates/evergreen-panel/src/tray/watcher.rs) accepts them now. Icons that a program installs while the desktop runs, or brings along in its own folder, are found too.
- Evidence — `check-apps tray-menu` with a Qt widgets program, with and without KDE’s theme. 109 session cases, 38 panel cases and the unit tests pass. [Report](../research/2026-12-27-tray-icons.md).
- Remaining — Not tried with KDE Connect or arch-update.
- Resume — Merge after the hosted checks. Then finish L66, programs that start at login, on `feat/l66-startup-programs`. Run `tray-menu` after every change to the session environment.

### 2026-12-27 · L66 · Programs that start when you sign in

- State — Complete on `feat/l66-startup-programs`. The [panel](../../crates/evergreen-panel/src/startup.rs) starts the entries of packages and applications once for each login, when the tray is ready. Settings → Startup switches them off or adds applications.
- Evidence — `check-apps startup`, also with a panel that crashes. 109 session cases, 38 panel cases and the unit tests pass. [Report](../research/2026-12-27-startup-programs.md).
- Remaining — Not tried with the real programs in a signed-in session.
- Resume — Merge after L65 and the hosted checks. Next is L67, pointer speed and scroll direction, then release 37 with L64 to L67.

### 2026-12-27 · L68 · Every program opens, or says why not

- State — Complete on `fix/l68-starting-programs`. Release 37 with L64 to L66 is installed on both laptops. A quality pass opened every installed program from Start in a session like a real login. Start left out programs that need a terminal, the taskbar missed icons of windows with another name, and a program that failed did so silently. All three are fixed for every program.
- Evidence — `check-apps programs`, which release 37 does not pass. 31 programs looked at on the GPU. 109 session cases, 38 panel cases and the unit tests pass. [Report](../research/2026-12-27-starting-programs.md).
- Remaining — X11 programs do not run. L67, pointer speed, waits for the maintainer.
- Resume — Merge after the hosted checks. Go on with the pass: opening and saving files, links, notifications and the tray with these programs.

### 2026-12-27 · L69 · Files open in the program made for them

- State — Complete on `feat/l69-default-programs`, on top of L68. Evergreen named no default programs, so pictures opened in Chrome and text in a terminal editor. The package brings a [list](../../packaging/arch/evergreen-mimeapps.list) now.
- Evidence — `check-apps programs`. Files opened with `xdg-open` and Dolphin, with and without the list. No Rust code changed. [Report](../research/2026-12-27-default-programs.md).
- Remaining — Terminal programs through `xdg-open`. The installed package has not been tried.
- Resume — Merge after L68 and the hosted checks. Go on with links, notifications and the tray, then build release 38. Press keys with `app-switch` in such tests. `wtype` sends a made-up layout, so GTK windows ignore its Enter and Escape and Chrome takes some letters for other keys.

### 2026-12-27 · L70 · Notifications without formatting codes

- State — Complete on `fix/l70-notification-text`, on top of L69. Cards showed tags and entities of programs that send them without asking. The [panel](../../crates/evergreen-panel/src/notifications/content.rs) takes them out and offers `body-markup`.
- Evidence — The four notification checks, 109 session cases, 38 panel cases and the unit tests pass. Compared with release 37 in five programs. Links opened by `xdg-open`, `kde-open`, GLib and the portal reach the browser. [Report](../research/2026-12-27-notification-text.md).
- Remaining — Nothing known. The tray icons of KDE Connect, Cachy-Update and Fcitx and the menus of the last two work in the same session.
- Resume — Merge L68, L69 and L70 after the hosted checks. Then build release 38.

### 2026-12-27 · L71 · Pasting never holds up the desktop

- State — Complete on `fix/l71-paste`. A [shared text field](../../crates/evergreen-settings/src/field.rs) replaces the one of the library in Start, Settings and both password prompts. The kept copy no longer offers a format that Dolphin takes for a file. Release 38 is on both laptops.
- Evidence — 348 unit tests, 38 panel cases, 109 session cases, the three copy grids, `wifi`, `password` and `search` pass. `copy-grid-files` and `copy-grid-editors` fail with the code of release 38, at the new steps. Tried before and after in a session like a real login. [Report](../research/2026-12-27-pasting.md).
- Remaining — LibreOffice, GIMP and Flatpak applications are not installed on the test laptop. No undo in Evergreen’s fields.
- Resume — Merge after the hosted checks. Then go through every page of Settings in a session like a real login.

### 2026-12-27 · Reviews by a second agent

- State — Merged after reading each change. [#81](https://github.com/esotericode/evergreen/pull/81), tags with quoted attributes in notifications. [#82](https://github.com/esotericode/evergreen/pull/82), the notice about a failed start goes by the window of that very program. [#83](https://github.com/esotericode/evergreen/pull/83) and [#84](https://github.com/esotericode/evergreen/pull/84), an unreadable Startup list stays reported, and both lists are saved in one step. [#85](https://github.com/esotericode/evergreen/pull/85), the window in use before Start opened gets the keyboard back if the window manager is replaced meanwhile. [#87](https://github.com/esotericode/evergreen/pull/87), the check of default programs names the expected ones itself.
- Evidence — The hosted checks of each pull request and the tests in it, which fail without the change.
- Remaining — See the second entry below.
- Resume — Read and merge them one at a time.

### 2026-12-27 · L72 · Every page of Settings tried

- State — Complete on `fix/l72-settings`, on top of L71. A chosen terminal that was uninstalled is replaced by the first installed one, so programs that need a terminal stay in Start. Settings leaves out what cannot open. The selection in Startup stays on its program. About shows the release.
- Evidence — 352 unit tests, 38 panel cases, 109 session cases, `programs`, `search`, `password`, `copy-grid-files` and `copy-grid-editors` pass. Tried in a session like a real login. [Report](../research/2026-12-27-settings-pages.md).
- Remaining — XTerm and UXTerm are offered and cannot run. The power page needs a real login.
- Resume — Merge after L71 and the hosted checks. Then build release 39 and ask the maintainer before installing it.

### 2026-12-27 · L73 · Dialogs open on their window

- State — Complete on `fix/l73-dialogs`, on top of L72. Dragging text into Dolphin showed that every dialog of a window that is not in use opened behind that window. It opens on it now, in its middle, and leaves the keyboard alone.
- Evidence — A new session case, which fails with the old stacking. 111 session cases and the unit tests pass. Tried before and after with Dolphin, Chrome and Firefox. [Report](../research/2026-12-27-dragging-and-dialogs.md).
- Remaining — Files dropped on Konsole and KWrite need a try in a real login.
- Resume — Merge after L72 and the hosted checks.

### 2026-12-27 · Reviews by a second agent, continued

- State — Merged after reading each change, some after a correction. [#88](https://github.com/esotericode/evergreen/pull/88), the screenshot card offers the folder only with a file manager and stays if that does not start. [#89](https://github.com/esotericode/evergreen/pull/89), a notice if a tray program refuses a click, and none for a slow one. [#90](https://github.com/esotericode/evergreen/pull/90), a refused Wi-Fi cancel no longer shows as done. [#91](https://github.com/esotericode/evergreen/pull/91), a damaged entry in the user’s folder still hides the system’s copy. [#93](https://github.com/esotericode/evergreen/pull/93), an empty or huge icon theme index no longer hides icons. [#94](https://github.com/esotericode/evergreen/pull/94), short and long color codes in KDE’s settings are read as KDE reads them. [#95](https://github.com/esotericode/evergreen/pull/95), five checks wait for the selected tray button. They could mistake a battery warning for the open list, which failed two hosted runs.
- Evidence — The hosted checks and the tests in each pull request.
- Remaining — Long use, displays, the package, lock and power, and the dialogs of L73 are being reviewed.
- Resume — Read `partner/` pull requests as they come.

### 2026-12-27 · Release 39

- State — Built from everything above: L71 to L73 and the reviews.
- Evidence — 368 unit tests, 111 session cases, the checks of each step and a private session with the packaged programs. Installed on both computers from `1b363df`, on the test laptop after its login session had ended. All 26 files verified on each.
- Remaining — Nobody has signed in to it yet.
- Resume — Release 38 (`93d077f`) is the way back.

### 2026-12-27 · L74 · Windows keep their size

- State — Complete on `fix/l74-windows`. Handling windows was measured with 15 programs. Small GTK 3 windows no longer grow after a snap or maximize, and Firefox is centered on its first restore.
- Evidence — Four unit tests, 111 session cases, 38 panel cases, and Meld, CachyOS Hello and Firefox before and after. The second agent found two mistakes in the second after a restore: a window moved to another display landed at its edge, and a size chosen with the pointer was undone. Both are corrected and have a test. [Report](../research/2026-12-27-window-sizes.md).
- Remaining — A program too wide for half of the display cannot be snapped, and nothing says so.
- Resume — Merge after the hosted checks. Not in release 39.

### 2026-12-27 · Reviews by a second agent, third part

- State — [#97](https://github.com/esotericode/evergreen/pull/97), notification cards and their list follow the width of a narrow display. [#98](https://github.com/esotericode/evergreen/pull/98), if both attempts to lock fail and the window manager is replaced, the lock is tried again instead of leaving a covered desktop. [#99](https://github.com/esotericode/evergreen/pull/99), a dialog that opens while Start is shown or on the other workspace is above its owner when you return.
- Evidence — Long use of release 38, private sessions: 300 windows, 900 notifications and 200 rounds each of Start, lists and Alt+Tab left memory, files, threads and idle processor use where they were. Twelve combinations of size and scale and five ways to lose a display. Fresh installation, upgrade and removal of the package in a disposable root.
- Remaining — Below 640 logical pixels Start and the taskbar run out of room. No usual display is that narrow. None of these three is in release 39.
- Resume — Instructions for a new user are being rewritten.

### 2026-12-27 · Newer libraries

- State — Sixteen libraries updated within their compatible versions on `chore/library-updates`. zbus 6.8.0 stopped reading from D-Bus after a message with an unknown header field ([RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724)). Any program that may send to Evergreen could cut it off from notifications, tray icons, Wi-Fi and Bluetooth. 6.9.0 ignores such fields. The test laptop builds with Rust 1.101 now, like the hosted checks.
- Evidence — Unit tests, Clippy, all session and panel cases and sixteen application checks over D-Bus and PipeWire.
- Remaining — `cargo audit` still names three indirect libraries. `paste` and `ttf-parser` have no maintainer, and `lru` has a fault that needs a panic while an entry is removed. They come with iced and its text and graphics libraries. River 0.5.2, wlroots 0.20.3 and iced 0.14 are the newest versions.
- Resume — Run `cargo audit` before each release.

### 2026-12-27 · L75 · No lost shortcuts

- State — Complete on `fix/l75-lost-keys`, together with the newer libraries. Super, Alt+F1, Super+1 to 3, T, B and N could be lost if a window changed at the same moment. The window manager numbers every change, and the connection to the panel dropped a shortcut whose number was not exactly the last one sent. Which of the two went first was left to chance. The change goes first now, and a shortcut counts for a second within the same unlocked session.
- Evidence — A hosted run and a local one had failed at the same place. Eight copies of that session case at once on four cores failed in 4 of 115 runs before and in 0 of 117 after. No key was lost in 160 presses with release 39 while a title changed up to 250 times a second, so this needs a busy computer. A unit test covers a changed title, a lock and a restarted panel.
- Remaining — Nothing known.
- Resume — Merge after the hosted checks.

### 2026-12-27 · L76 · Slow programs get their tray icon

- State — Complete on `fix/l76-slow-tray`, on top of L75. A program that needed more than 0.9 seconds for its first answer, as can happen when many start at sign-in, kept an amber "!" until it announced a change. The panel asks again now, after 1, 2, 4, 8 and 16 seconds and then every 30. An icon that is already there stays while its program is busy.
- Evidence — One tray case failed twice in some 110 runs on a busy computer, with healthy icons marked as unavailable, and passed 93 times in a row afterwards. A new session case with a program that starts to answer without saying so passed 12 times. A unit test covers the waiting times.
- Remaining — Nothing known. The second agent found that a program calling for attention without sending its picture again was not heard. It keeps its last picture now, and everything else it says counts.
- Resume — Merge after L75 and the hosted checks.

### 2026-12-27 · Reviews by a second agent, fourth part

- State — [#101](https://github.com/esotericode/evergreen/pull/101), programs installed with Flatpak appear in Start with their icons. [#102](https://github.com/esotericode/evergreen/pull/102), Super with T, B, N, D, L and 1 to 3 works on keyboards without these letters or with other signs on the number row, such as Greek, Russian, Serbian, French and Czech. The places come from the layout in use. [#104](https://github.com/esotericode/evergreen/pull/104), a README and an [installation page](../INSTALL.md) for people who have never seen Evergreen. [#106](https://github.com/esotericode/evergreen/pull/106), names that are too long for Start end in an ellipsis.
- Evidence — Each one read by the other agent, with new unit and session cases. In a release build 40 ordinary names take 0.15 ms to fit and 40 very long ones 5 ms. Screenshots and screen sharing were tried on two displays without a finding.
- Remaining — Browser calls with a shared screen were not tried.
- Resume — Read and merge what is open on branches named `partner/`.

### 2026-12-27 · Release 40

- State — Everything up to L76 and the reviews above, built from `e504513` with Rust 1.101. Installed on both computers. The test laptop has kernel 7.4.0 and systemd 263 since the same day.
- Evidence — 381 unit tests, 116 session cases, 38 panel cases and the hosted checks. The packaged programs were tried with windows, Settings, copying and shortcuts. `cargo audit` finds no vulnerability. All 26 files verified on each computer. The second agent tried Evergreen's use of systemd 263 in a virtual machine.
- Remaining — Nobody has signed in to it yet. Sleep has not been tried with the new kernel.
- Resume — Release 39 (`1b363df`) is the way back. Sign out of Evergreen before changing releases.

### 2026-12-27 · Reviews by a second agent, fifth part

- State — [#110](https://github.com/esotericode/evergreen/pull/110), when the disk is full or read-only, Settings, Start and screenshots say so instead of claiming that a file cannot be read. [#111](https://github.com/esotericode/evergreen/pull/111), a screenshot appears under its name only when it is complete, and a failed one never removes a file of another program. [#108](https://github.com/esotericode/evergreen/pull/108), checks read the state of the taskbar in both forms the window manager sends.
- Evidence — Tried with a full and a read-only file system. Nothing saved before was lost. On an idle desktop only the panel wakes, about seven times a minute and all at the change of the minute. The other parts did not wake at all.
- Remaining — A media key that a player refuses says nothing ([#113](https://github.com/esotericode/evergreen/pull/113), waits for release 42). Leads from reading the code, none seen in use: a second panel shortcut or a fifth taskbar action at the same instant, media keys while the bus reconnects, a paste that times out after two seconds, a wallpaper preview that failed once, a third power request during a stalled check, and an opposite brightness step during a fast repeat.
- Resume — Go through these leads one by one.

### 2026-12-27 · Release 41

- State — Release 40 with the fixes above, built from `374de2f`. Merged in [PR #114](https://github.com/esotericode/evergreen/pull/114) and installed on both laptops, all 26 files verified. Later commits change only tests and documents.
- Evidence — 384 unit tests, 116 session cases and 38 panel cases on kernel 7.4 and systemd 263. `cargo audit` finds no vulnerability.
- Tests — Three session cases had each failed once on GitHub. Two were mistakes in the case, found by reading and not reproduced. The web links case read the file while Settings was still writing it, because Apply is disabled then too. It now waits for the file, and so does the wallpaper case. The Power menu case took "no menu" for "closed again" before its clicks were handled, so its third click could land on the open menu and only close it. It now waits until Power is selected.
- Speed — With 14 sessions at once, the unoptimized Settings needed up to six seconds for one picture, which the web links case can still run into. The packaged one answered 80 key presses with its last picture after 2.4 ms in the middle, 11 ms for 95 of 100 and 51 ms at most.
- Remaining — The maintainer will try it. In the third case, a letter typed right after a change to scale 1.25 never reached the window. That happened once on GitHub and once in 168 runs here, then not in 591 more. The cause is not known. The case now keeps a keyboard attached, as on a real computer, and prints what the window last received.
- Resume — Release 40 (`e504513`) is the way back.
