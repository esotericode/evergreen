# 0001 · Compositor for the first permanent session

**Proposed** · 2026-12-17 · [M0, F01–F03](../../ROADMAP.md) · [Decision register](README.md)

## Recommendation

Use unmodified upstream River with an independent Evergreen window manager **if its application behavior and permissions fit the intended desktop**. The project is willing to consider a few limitations. It has yet to decide which ones to accept.

The choice matters because every window action, recovery strategy and display feature will depend on it. A second production implementation would duplicate substantial work. Isolated probes, captured events and compatibility cases can survive the decision.

## Evidence so far

Read the [0.5.2 evaluation](../research/river-0.5.2.md) first. It establishes viable window discovery, manager replacement and panel reservations. It also finds problems with activation of existing windows and broad access for ordinary native clients. The test used virtual displays and a minimal independent manager. There is no production Evergreen session.

| Candidate | Fit for this desktop | Main cost or unresolved question |
|---|---|---|
| Upstream River and our manager | High control over tasks, focus, placement and policy. A versioned interface separates us from River internals. | We depend on the compositor for missing protocol events, privileged access policy and scene operations. |
| KWin with an independent shell | Worth evaluating if River fails a required workflow. The comparison observed several extra application protocols. | Verify independent session integration, privileged APIs, control of window policy, dependencies and measured cost. |
| An Evergreen compositor built on Smithay | Maximum control over policy and rendering design. | Responsibility for protocol integration, input, GPU and display behavior, regressions, recovery and hardware coverage moves to this project. |

No candidate has demonstrated a speed advantage. Maintaining a downstream River patch set also creates ongoing ownership. Treat it as a separate architectural choice with explicit cost, tests, update strategy and exit plan.

## F01 · Collect the missing evidence

Start a dated report under `docs/research/` and link it from the [progress log](../tracking/LOG.md). Use the inspected release if still relevant. Check upstream for changes first. Cite the actual revisions and distinguish source review from live tests. Reuse the prior observations wherever the version and question match.

1. **Application activation.** Follow a link from a mail or test client to an already running browser with two windows on different workspaces. Compare it with an explicit taskbar selection or equivalent manager command. Capture the user action, intended window, actual focus, attention indication and ability to recover. If a full application pair is unavailable, identify the missing integration test and retain the existing synthetic result. Never infer an application outcome solely from the protocol registry.
2. **Trust boundaries.** Compare an ordinary native client, a connection with a security context and a portal-mediated client in a disposable session containing only synthetic content. Record which capture and input capabilities are visible, which are enforced, what a user can revoke and what remains unknown. Never use the operator's display, camera, keystrokes or files. See [security guidance](../SECURITY.md).
3. **Version delta.** If the release changed, inspect the activation handler, security filter and manager protocol changes. Rerun affected cases. Do not repeat all baseline work for a version number alone.

Record a row for each case with versions, setup, steps or safe commands, expected result, observed result, evidence, confidence and unresolved work. If blocked, give a precise prerequisite and finish independent source checks. A blocked integration test stays visible in F02.

## F02 · Decide which limits matter

| Question | Suggested position for review |
|---|---|
| May ordinary native apps be trusted with direct capture or simulated input? | Document who is trusted. If universal mediation is required, show enforcement before accepting this design. A portal chooser covers only its own path. |
| Is a link opening silently on another workspace acceptable? | Prefer reliable target activation or a visible attention path. Treat guessing from app ID as insufficient. Establish whether the limitation is acceptable in the actual tested apps. |
| Can a dialog or task become inaccessible? | Require a reliable recovery path. Exercise unsaved document and authentication dialogs, including on a secondary display. |
| Are full-screen magnification and continuous touchpad navigation required? | Separate keyboard and screen-reader usability from full-scene zoom. Test the intended laptop interaction. Document any excluded use case explicitly. |
| How important are VM shortcuts, browser tab dragging and session restore? | Evaluate fallbacks with real clients. Distinguish manager restart from restoration after logout. |
| Which visual and specialist features can wait? | Defer blur, ornate effects, VR and advanced HDR unless a target workload justifies them. |

Record **required**, **accepted limitation**, **deferred** or **unresolved** with evidence, impact and revisit trigger for each. State who made the product choices. Avoid promising an unannounced upstream feature.

## F03 · Choose and maintain one foundation

If River meets the required cases, record the supported versions, integrations, known limits and rollback plan. Negotiate supported protocol versions, make new capabilities optional where possible and test the oldest supported and current release. Evaluate development snapshots separately. Upgrading an external dependency normally means updating and testing the package. A change to River's own code becomes a downstream patch until removed.

If a required case fails, compare the relevant alternatives with the same workload, compatibility, security, recovery, maintenance and performance criteria. Record the selected option and why, then update the register, architecture, status and evidence log together. Reopen the decision if a required use case becomes impossible, repeated upstream regressions exceed the support budget or a patch becomes necessary.

River's [upstream contribution policy](https://isaacfreund.com/software/river/) forbids AI-generated contributions, including issue reports and comments. Keep Evergreen work downstream. Do not send generated material to River or rely on upstream accepting our changes.
