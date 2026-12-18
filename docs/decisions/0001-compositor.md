# 0001 · Upstream River and the Evergreen window manager

**Accepted** · 2026-12-17 · Maintainer decision · [F03](../../ROADMAP.md) · [Decision register](README.md)

## Decision

Evergreen uses unmodified upstream River as its permanent Wayland compositor. Our independent [Rust](0002-rust-and-updates.md) window manager implements window policy through River’s public protocols. The taskbar, menu and other desktop components belong to Evergreen.

The maintainer selected River to keep control of the desktop experience while relying on upstream for rendering, display devices and input delivery. The [0.5.2 evaluation](../research/river-0.5.2.md) showed that a separate manager could recover running windows and receive usable display areas. The tests used virtual displays and a minimal independent manager. Performance on physical hardware remains unmeasured.

A parallel shell port, a new compositor and a standing River fork are outside the plan. Agents should resolve defects within the accepted design, document limitations and bring any irreconcilable requirement to the maintainer. Changing the foundation requires an explicit maintainer decision and a superseding record.

## Maintenance and recovery

Follow the [stable update policy](0002-rust-and-updates.md). Negotiate supported River protocol versions. Keep optional capabilities conditional and fail clearly when a required capability is absent. For each River update, test task identity, focus, geometry, panel reservations, manager replacement and the permissions below. Preserve the last verified combination for regression diagnosis and rollback.

An Evergreen upgrade normally updates packages and bindings. There is no local compositor branch to rebase. If the protocol cannot express a desired behavior, record the missing capability, effect on a user, feasible fallback and evidence. Do not add a private patch or promise an upstream fix.

River's [upstream contribution policy](https://isaacfreund.com/software/river/) forbids AI-generated contributions, including issue reports and comments. Keep Evergreen work downstream.

## Activation and recovery

The [source check](../research/2026-12-17-integration.md) found that both inspected River revisions ignore XDG activation requests for ordinary windows. This can affect external links, launching an app that reuses a window, and [notification actions](https://specifications.freedesktop.org/notification/latest/protocol.html). Delivering an action and bringing its destination forward are separate outcomes.

For a user-selected task, request focus for the live window handle, respecting dialogs and focus restrictions. For a launcher or notification, dispatch the intended action once. If the destination cannot be identified reliably, preserve focus and offer explicit window selection. Never raise a guessed target, even when only one window advertises the app ID. Record silent background opens as limitations. Require a tested, visible way back to the destination before accepting a fallback.

## F01 · Verify application and permission behavior

These tests establish what Evergreen can promise on River. The compositor decision stands regardless of test outcome.

The [dated source check](../research/2026-12-17-integration.md) covers the inspected revisions only. Record live results separately under `docs/research/` and link them from the [progress log](../tracking/LOG.md). Reuse matching evidence. Run the following checks independently as their prerequisites become available.

1. **Application activation.** Use a manager with two workspaces and explicit window selection. A compatible existing manager can provide early evidence. If absent, carry the [two-browser cases](../COMPATIBILITY.md) into M3 when Evergreen has both capabilities. Always repeat on Evergreen. No temporary manager or working Evergreen panel is required to finish M0.
2. **Trust boundaries.** Compare an ordinary native client, a connection with a security context and a portal-mediated client in a disposable session containing only synthetic content. Record which capture and input capabilities are visible, which are enforced, what a user can revoke and what remains unknown. Never use the operator's display, camera, keystrokes or files. See [security guidance](../SECURITY.md).
3. **Version delta.** If the release changed, inspect the activation handler, security filter and manager protocol changes. Rerun affected cases. Do not repeat all baseline work for a version number alone.

Record a row for each case with versions, setup, steps or safe commands, expected result, observed result, evidence, confidence and unresolved work. If blocked, give a precise prerequisite and finish independent source checks. A blocked integration test stays visible in F02.

## F02 · Verify the baseline and document limitations

| Question | Suggested position for review |
|---|---|
| How does the initial trust policy behave? | [0003](0003-shell-platform.md) accepts River’s native client trust model. Verify sandbox restrictions, portal consent and revocation. Disclose the limits of direct native access. |
| Is a link opening silently on another workspace acceptable? | Prefer reliable target activation or a visible attention path. Treat guessing from app ID as insufficient. Establish whether the limitation is acceptable in the actual tested apps. |
| Can a dialog or task become inaccessible? | Require a reliable recovery path. Exercise unsaved document and authentication dialogs, including on a secondary display. |
| Are full-screen magnification and continuous touchpad navigation required? | Separate keyboard and screen-reader usability from full-scene zoom. Test the intended laptop interaction. Document any excluded use case explicitly. |
| How important are VM shortcuts, browser tab dragging and session restore? | Evaluate fallbacks with real clients. Distinguish manager restart from restoration after logout. |
| Which visual and specialist features can wait? | Defer blur, ornate effects, VR and advanced HDR unless a target workload justifies them. |

Record **required**, **accepted limitation**, **deferred** or **unresolved** with evidence, impact and revisit trigger for each. State who made the product choices. Avoid promising an unannounced upstream feature.
