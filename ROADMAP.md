# Evergreen roadmap

[Home](README.md) · [Live status and next task](STATUS.md) · [Evidence log](docs/tracking/LOG.md)

This is the sequence of outcomes. [STATUS.md](STATUS.md) is the only live work queue. Milestone numbers are durable references, not dates. Close a milestone with evidence for its exit conditions. List exceptions explicitly with an owner, consequence and revisit trigger. A milestone can be split when the work becomes clearer.

## M0 · Verify the River, Rust and Iced integration

**Foundation decided** — Evergreen uses [upstream River](docs/decisions/0001-compositor.md), [the latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced on an Arch reference system](docs/decisions/0003-shell-platform.md). The remaining work defines supported behavior, integration and verification.

| ID | Work | Required result |
|---|---|---|
| F01 | Recheck the River baseline and assess the two highest-impact gaps | Record [source evidence](docs/research/2026-12-17-integration.md) separately from activation, capture and input tests. Run available cases in isolation. Record missing prerequisites and the milestone for each retest. |
| F02 | Verify the native trust model and document compatibility limits | For each gap, record required behavior, acceptable fallback or reason to stop. Include focus recovery, dialogs, touchpads and shortcuts. Identify product choices that need the maintainer. |
| F03 | Establish the permanent foundation | Settled by the maintainer. Maintain the River integration and Rust update policy in decisions 0001 and 0002. |
| F04 | Define the first supported development environment | Document the Arch setup, stable dependencies and private session path. Use Evergreen’s manager to test [Iced panel integration](docs/ARCHITECTURE.md), including space reservation, popups, keyboard input, focus return and scaling. |
| F05 | Establish distribution and project identity basics | Keep [CC BY 4.0 documentation and GPL-3.0-or-later software](LICENSE.md) separate. Review artwork and third-party terms before packaging. Document dependency and asset provenance, package names and desktop identifiers. Flag naming conflicts before publishing packages. |

In F04, start Evergreen’s Cargo workspace and implement only the manager capabilities needed for the panel test. Continue with that same Rust manager in M1.

**Exit** — Document a safe setup, F01 findings, F02 limitations and F04 results. Every blocked case needs a prerequisite, retest step and milestone. A carryover never counts as a pass. Verify cross-workspace links on Evergreen in M3 and full portal flows in M4. Resolve F05 before external distribution of software.

## M1 · Run a private development session and recover it

**Depends on M0 technical choices.** Build the smallest production path that can grow into the desktop.

- Extend the Cargo workspace from F04. Provide a documented build, isolated run and clean shutdown path. Verify direct launch and optional systemd user integration. Add continuous tests for formatting, build, unit behavior and a headless smoke session.
- Connect Evergreen’s Rust window manager to River. Enumerate outputs, seats and working windows. Show a real GTK client and a Qt client. Support focus, move, resize, normal close and a safe exit shortcut.
- Validate the [manager and shell boundary](docs/decisions/0005-window-manager-and-shell.md) with a real connection, initial snapshot, ordered updates, stale action rejection and bounded restart. Verify a title bar drawn on the manager connection. Compare it with a client-drawn frame for alignment, scaling and input. Capture first latency, idle and memory measurements before adding visual effects.

**Exit** — A clean checkout can start a private session, operate two applications, recover a failed shell component and stop without leaving processes behind. Verify the expected fate of open clients on each type of failure. Record commands and passing title-bar checks for both frame types in the repository.

## M2 · Make the bottom bar useful

**Depends on M1.** Deliver the everyday launch and switch loop as one working feature.

- Before expanding the bar further, exercise a [dedicated physical session](docs/QUALITY.md) and record input, display, recovery and exit results separately from the private checks.
- Reserve the bottom work area with Iced. Follow [Grove](docs/design/README.md) for the neutral dark bar, two-column menu, separate quick launch, labeled window buttons and task actions. Include a way to launch an existing terminal.
- Filter the [menu entries](docs/decisions/0004-grove.md) in memory. Exercise keyboard navigation, empty results and the Q3 checks for alignment and independence from file and network services.
- Add tray item registration and removal, hidden items, a clock and Show Desktop. Test keyboard traversal, overflow and layout with long and right-to-left sample labels.
- Reconcile initial discovery, focus, minimize, restore, title changes and window closure. Handle late events during panel restart.

**Exit** — Pass [Q1–Q3](docs/QUALITY.md) on a narrow and a normal display. Verify [A1 and A2](docs/COMPATIBILITY.md) for task identity and panel recovery. Same-app documents in separate windows keep separate buttons. A hung tray item cannot hold up menu opening. Restart the panel without duplicating buttons.

## M3 · Make window management predictable

**Depends on M2.** Complete the [interaction walkthrough](docs/INTERACTIONS.md) with real applications.

- Implement decorations where appropriate, snapping, maximize and restore, fullscreen, stacking, Alt+Tab, workspaces and dialog focus. Preserve normal geometry.
- Handle output changes, mixed scales, work area changes, docking and disconnections. Verify keyboard-only control, visible attention and focus restoration. Defer rotation until a target setup needs it.
- Run the [F01 external-link comparison](docs/COMPATIBILITY.md) on Evergreen in Firefox and Google Chrome. Use the [taskbar and Super+T](docs/INTERACTIONS.md) to reach background windows. Defer a separate **Choose window…** control unless those paths prove inadequate.
- Test workspace switching, moving a window with its dialog, Alt+Tab commit and cancellation, tab dragging and fullscreen restore. Check dialogs, legacy apps and shortcut conflicts.

**Exit** — Pass Q4–Q6. No disappearing documents, unreachable dialogs or lost restore sizes in the recorded scenarios. Document every degraded path and the exact application versions.

## M4 · Cover everyday system tasks

**Depends on M3 for integration.** Research standards and service reuse earlier where it reduces risk.

- Integrate notifications, desktop icons and files, an existing file manager, clipboard, default applications, input methods, shortcuts and appearance.
- Apply graphical settings live and recover safely from invalid [TOML](docs/decisions/0003-shell-platform.md). Keep live reload for terminal and quick launch preferences. New settings can read manual edits at startup.
- Default new profiles to [Daybreak](docs/design/README.md). Verify wallpaper selection, readability, focus and persistence under Q8.
- Offer Evergreen as a session in an existing login manager. Follow the [login and locking proposal](docs/research/2026-12-19-login-and-lock.md) for manual, idle and pre-suspend locking.
- Connect network, Bluetooth, audio, brightness, battery, power, authentication, locking and session actions to existing providers. Handle service unavailability and changes.
- Verify file pickers, screenshots, consent and screen sharing, including revocation in both priority browsers. Provide clear user-facing failure states.
- Keep Unicode, mirrored navigation and text composition checks. Add translations when requested and expand keyboard layout or input method testing when a workflow or regression warrants it.

**Exit** — Pass Q8–Q10, including lock, hotplug and suspend tests on real hardware. A user can complete a normal work session without another desktop shell running. Publish a support matrix and explicit limitations.

## M5 · Establish release readiness

**Depends on M4 and F05.** Use [the measurement plan](docs/QUALITY.md) on representative hardware.

- Reserve full GNOME and KDE Plasma comparisons for release milestones. Compare cold and warm launch, input response, idle wakeups, memory, frame pacing and power under matched conditions. Investigate regressions and publish methodology.
- Run sustained sessions, crash and upgrade tests. Check configuration migration, data preservation, rollback, installation alongside existing desktops and removal.
- Prepare packages, license notices, security reporting instructions, user help, troubleshooting, recovery and release notes. Define supported versions and update policy.

**Exit** — Review [A1 and A2](docs/COMPATIBILITY.md) individually on the reference platform and publish remaining limits. A clean installation, an upgrade, recovery and removal all have evidence. No known unresolved loss of data, access to an unlocked session during lock, or inability to reach core controls within the support matrix. Publish performance results. Release publication is a separate action.

## Later candidates

Use existing applications first. A graphical terminal is the first optional Evergreen application to consider after core session and taskbar recovery work. A file manager, resource and process viewer, and basic editor remain later possibilities. See [application priorities](docs/decisions/0003-shell-platform.md).

Evaluate pinned and combined task buttons only after the classic behavior is dependable. Consider previews, jump lists, per-output taskbars, additional gestures, HDR and richer effects against measured costs and user demand. Promote an item by adding an outcome, acceptance case and dependency. A place on this list carries no delivery promise.

## Last priority · Accessibility

**Deferred by the maintainer.** Begin [Q7](docs/QUALITY.md) only after M0–M5 and all other committed desktop work are complete. Screen readers, assistive input, high contrast, large text and reduced motion are outside the initial release criteria. Report support as unverified until tested. Keep ordinary shortcuts, keyboard navigation, clear focus and readable defaults in the core milestones.
