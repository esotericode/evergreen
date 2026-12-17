# Evergreen roadmap

[Home](README.md) · [Live status and next task](STATUS.md) · [Evidence log](docs/tracking/LOG.md)

This is the sequence of outcomes. [STATUS.md](STATUS.md) is the only live work queue. Milestone numbers are durable references, not dates. Close a milestone with evidence for its exit conditions. List exceptions explicitly with an owner, consequence and revisit trigger. A milestone can be split when the work becomes clearer.

## M0 · Define the River and Rust integration

**Foundation decided** — Evergreen uses [upstream River](docs/decisions/0001-compositor.md) and [the latest stable Rust](docs/decisions/0002-rust-and-updates.md). The remaining work defines supported behavior, integration and verification.

| ID | Work | Required result |
|---|---|---|
| F01 | Recheck the River baseline and assess the two highest-impact gaps | A dated comparison of activation and capture/input policy on the current stable River release, with realistic scenarios, links, evidence and unknowns. See the [evaluation plan](docs/decisions/0001-compositor.md). |
| F02 | Set the compatibility and trust boundary | For each gap, record required behavior, acceptable fallback or reason to stop. Include accessibility, dialogs, touchpads and shortcuts. Identify product choices that need the maintainer. |
| F03 | Establish the permanent foundation | Settled by the maintainer. Maintain the River integration and Rust update policy in decisions 0001 and 0002. |
| F04 | Define the first supported development environment | Evaluate UI toolkits with Rust bindings. Document build and test tools, dependency versions, reference distribution, nested test path and hardware assumptions. |
| F05 | Establish distribution and project identity basics | Document license choice when supplied by the maintainer, dependency and asset provenance, package names and desktop identifiers. Flag naming conflicts before publishing packages. |

**Exit** — A contributor can explain what Evergreen owns, which upstream versions it relies on, what limitations remain and how to test safely. Record F01 findings, F02 policy and F04 setup. Track unresolved test coverage with concrete follow-ups. F05 can progress alongside the technical work and must be resolved before external distribution of software.

## M1 · Run a real session and recover it

**Depends on M0 technical choices.** Build the smallest production path that can grow into the desktop.

- Provide one documented build, one isolated run and one clean shutdown path. Add continuous tests for formatting, build, unit behavior and a headless smoke session.
- Connect Evergreen’s Rust window manager to River. Enumerate outputs, seats and working windows. Show a real GTK client and a Qt client. Support focus, move, resize, normal close and a safe exit shortcut.
- Establish authoritative state, an initial snapshot, ordered updates and a bounded restart policy. Capture first latency, idle and memory measurements before adding visual effects.

**Exit** — A clean checkout can start a private session, operate two applications, recover a failed shell component and stop without leaving processes behind. Verify the expected fate of open clients on each type of failure. Record the actual commands in the repository.

## M2 · Make the bottom bar useful

**Depends on M1.** Deliver the everyday launch and switch loop as one working feature.

- Reserve the bottom work area. Implement the menu, desktop entry launching, separate quick launch, labeled window buttons and task actions.
- Add tray item registration and removal, hidden items, a clock and Show Desktop. Support accessible keyboard traversal and overflow.
- Reconcile initial discovery, focus, minimize, restore, title changes and window closure. Handle late events during panel restart.

**Exit** — Pass [Q1–Q3](docs/QUALITY.md) on a narrow and a normal display. Two same-app documents never collapse into one default button. A hung tray item cannot hold up menu opening. Restart the panel without duplicating buttons.

## M3 · Make window management predictable

**Depends on M2.** Complete the [interaction walkthrough](docs/INTERACTIONS.md) with real applications.

- Implement decorations where appropriate, snapping, maximize and restore, fullscreen, stacking, Alt+Tab, workspaces and dialog focus. Preserve normal geometry.
- Handle output changes, mixed scales, rotation, work area changes and disconnections. Verify keyboard-only control, visible attention and focus restoration.
- Check cross-application links, browser behavior, dialogs, legacy apps and shortcut conflicts against the accepted compositor limits.

**Exit** — Pass Q4–Q6. No disappearing documents, unreachable dialogs or lost restore sizes in the recorded scenarios. Document every degraded path and the exact application versions.

## M4 · Cover everyday system tasks

**Depends on M3 for integration.** Research standards and service reuse earlier where it reduces risk.

- Integrate notifications, desktop files and file manager, clipboard, default applications, input methods, shortcuts, settings and appearance.
- Connect network, Bluetooth, audio, brightness, battery, power, authentication, locking and session actions to existing providers. Handle service unavailability and changes.
- Verify file pickers, screenshots, consent and screen sharing, including revocation. Provide clear user-facing failure states.
- Exercise localization, screen readers, reduced motion, large text and high contrast across the shell. Fix gaps in earlier milestones as soon as they appear.

**Exit** — Pass Q7–Q10, including lock, hotplug and suspend tests on real hardware. A user can complete a normal work session without another desktop shell running. Publish a support matrix and explicit limitations.

## M5 · Establish release readiness

**Depends on M4 and F05.** Use [the measurement plan](docs/QUALITY.md) on representative hardware.

- Compare cold and warm launch, input response, idle wakeups, memory, frame pacing and power under matched conditions. Investigate regressions and publish methodology.
- Run sustained sessions, crash and upgrade tests. Check configuration migration, data preservation, rollback, installation alongside existing desktops and removal.
- Prepare packages, license notices, security reporting instructions, user help, troubleshooting, recovery and release notes. Define supported versions and update policy.

**Exit** — A clean installation, an upgrade, recovery and removal all have evidence. No known unresolved loss of data, access to an unlocked session during lock, or inability to reach core controls within the support matrix. Publish remaining compatibility and performance limitations. Release publication is a separate action.

## Later candidates

Evaluate pinned and combined task buttons only after the classic behavior is dependable. Consider previews, jump lists, per-output taskbars, additional gestures, HDR and richer effects against measured costs and user demand. Promote an item by adding an outcome, acceptance case and dependency. A place on this list carries no delivery promise.
