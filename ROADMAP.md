# Evergreen roadmap

[Home](README.md) · [Live status and next task](STATUS.md) · [Evidence log](docs/tracking/LOG.md)

This is the sequence of outcomes. [STATUS.md](STATUS.md) is the only live work queue. Milestone numbers are durable references, not dates. Close a milestone with evidence for its exit conditions. List exceptions explicitly with an owner, consequence and revisit trigger. A milestone can be split when the work becomes clearer.

## M0 · Verify the River, Rust and Iced integration

**Foundation decided** — Evergreen uses [upstream River](docs/decisions/0001-compositor.md), [the latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced on an Arch reference system](docs/decisions/0003-shell-platform.md). The remaining work defines supported behavior, integration and verification.

| ID | Work | Required result |
|---|---|---|
| F01 | Recheck the River baseline and assess the two highest-impact gaps | Record [source evidence](docs/research/2026-12-17-integration.md) separately from activation, capture and input tests. Run available cases in isolation. Record missing prerequisites and the milestone for each retest. |
| F02 | Verify the native trust model and document compatibility limits | For each gap, record required behavior, acceptable fallback or reason to stop. Include accessibility, dialogs, touchpads and shortcuts. Identify product choices that need the maintainer. |
| F03 | Establish the permanent foundation | Settled by the maintainer. Maintain the River integration and Rust update policy in decisions 0001 and 0002. |
| F04 | Define the first supported development environment | Document the Arch setup, stable dependencies and private session path. Test [Iced integration](docs/ARCHITECTURE.md), including screen-reader exposure, panel placement and the separate manager decoration path. |
| F05 | Establish distribution and project identity basics | Apply GPL-3.0-or-later to the software when sources land. Document dependency and asset provenance, package names and desktop identifiers. Flag naming conflicts before publishing packages. |

F04 can start immediately. If a check needs a manager capability that no available fixture supplies, build the relevant part of the lasting M1 manager or schedule the test at its first real consumer. Never require a throwaway manager to unlock M1.

**Exit** — Document a safe setup, F01 findings, F02 limitations and F04 results. Every blocked case needs a prerequisite, retest step and milestone. A carryover never counts as a pass. Verify cross-workspace links on Evergreen in M3 and full portal flows in M4. Resolve F05 before external distribution of software.

## M1 · Run a real session and recover it

**Depends on M0 technical choices.** Build the smallest production path that can grow into the desktop.

- Start one Cargo workspace. Provide a documented build, isolated run and clean shutdown path. Verify direct launch and optional systemd user integration. Add continuous tests for formatting, build, unit behavior and a headless smoke session.
- Connect Evergreen’s Rust window manager to River. Enumerate outputs, seats and working windows. Show a real GTK client and a Qt client. Support focus, move, resize, normal close and a safe exit shortcut.
- Validate the [manager and shell boundary](docs/decisions/0005-window-manager-and-shell.md) with a real connection, initial snapshot, ordered updates, stale action rejection and bounded restart. Verify ownership of decoration surfaces before M3. Capture first latency, idle and memory measurements before adding visual effects.

**Exit** — A clean checkout can start a private session, operate two applications, recover a failed shell component and stop without leaving processes behind. Verify the expected fate of open clients on each type of failure. Record the actual commands in the repository.

## M2 · Make the bottom bar useful

**Depends on M1.** Deliver the everyday launch and switch loop as one working feature.

- Reserve the bottom work area with Iced. Follow [Grove](docs/design/README.md) for the neutral dark bar, two-column menu, separate quick launch, labeled window buttons and task actions. Include a way to launch an existing terminal.
- Filter the [menu entries](docs/decisions/0004-grove.md) in memory. Exercise keyboard navigation, empty results and the Q3 checks for alignment and independence from file and network services.
- Add tray item registration and removal, hidden items, a clock and Show Desktop. Test keyboard traversal, overflow and layout with long and right-to-left sample labels.
- Reconcile initial discovery, focus, minimize, restore, title changes and window closure. Handle late events during panel restart.

**Exit** — Pass [Q1–Q3](docs/QUALITY.md) on a narrow and a normal display. Verify [A1 and A2](docs/COMPATIBILITY.md) for task identity and panel recovery. Same-app documents in separate windows keep separate buttons. A hung tray item cannot hold up menu opening. Restart the panel without duplicating buttons.

## M3 · Make window management predictable

**Depends on M2.** Complete the [interaction walkthrough](docs/INTERACTIONS.md) with real applications.

- Implement decorations where appropriate, snapping, maximize and restore, fullscreen, stacking, Alt+Tab, workspaces and dialog focus. Preserve normal geometry.
- Handle output changes, mixed scales, rotation, work area changes and disconnections. Verify keyboard-only control, visible attention and focus restoration.
- Run the [F01 external-link comparison](docs/COMPATIBILITY.md) on Evergreen in Firefox and Google Chrome. Test workspace switching, moving a window with its dialog, Alt+Tab commit and cancellation, tab dragging and fullscreen restore. Check dialogs, legacy apps and shortcut conflicts.

**Exit** — Pass Q4–Q6. No disappearing documents, unreachable dialogs or lost restore sizes in the recorded scenarios. Document every degraded path and the exact application versions.

## M4 · Cover everyday system tasks

**Depends on M3 for integration.** Research standards and service reuse earlier where it reduces risk.

- Integrate notifications, desktop icons and files, an existing file manager, clipboard, default applications, input methods, shortcuts and appearance. Apply TOML and graphical settings changes live, with safe recovery from invalid edits.
- Default new profiles to [Daybreak](docs/design/README.md). Verify contrast and focus under Q7 and wallpaper selection and persistence under Q8.
- Connect network, Bluetooth, audio, brightness, battery, power, authentication, locking and session actions to existing providers. Handle service unavailability and changes.
- Verify file pickers, screenshots, consent and screen sharing, including revocation in both priority browsers. Provide clear user-facing failure states.
- Exercise installed translations, right-to-left navigation, screen readers, reduced motion, large text and high contrast across the shell. Repeat Q3 in real locales. Fix gaps in earlier milestones as soon as they appear.

**Exit** — Pass Q7–Q10, including lock, hotplug and suspend tests on real hardware. A user can complete a normal work session without another desktop shell running. Publish a support matrix and explicit limitations.

## M5 · Establish release readiness

**Depends on M4 and F05.** Use [the measurement plan](docs/QUALITY.md) on representative hardware.

- Compare cold and warm launch, input response, idle wakeups, memory, frame pacing and power under matched conditions. Investigate regressions and publish methodology.
- Run sustained sessions, crash and upgrade tests. Check configuration migration, data preservation, rollback, installation alongside existing desktops and removal.
- Prepare packages, license notices, security reporting instructions, user help, troubleshooting, recovery and release notes. Define supported versions and update policy.

**Exit** — Review [A1 and A2](docs/COMPATIBILITY.md) individually on the reference platform and publish remaining limits. A clean installation, an upgrade, recovery and removal all have evidence. No known unresolved loss of data, access to an unlocked session during lock, or inability to reach core controls within the support matrix. Publish performance results. Release publication is a separate action.

## Later candidates

Use existing applications first. A graphical terminal is the first optional Evergreen application to consider after core session and taskbar recovery work. A file manager, resource and process viewer, and basic editor remain later possibilities. See [application priorities](docs/decisions/0003-shell-platform.md).

Evaluate pinned and combined task buttons only after the classic behavior is dependable. Consider previews, jump lists, per-output taskbars, additional gestures, HDR and richer effects against measured costs and user demand. Promote an item by adding an outcome, acceptance case and dependency. A place on this list carries no delivery promise.
