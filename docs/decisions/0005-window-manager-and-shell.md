# 0005 · Window manager, panel and title bars

**Proposed** · 2026-12-17 · Engineering proposal for F04 through M3 · [Register](README.md)

## Problem

Window operations must continue if the menu crashes. The taskbar needs the manager’s window, workspace, focus and minimized state. Independent discovery cannot reconstruct those decisions. Putting the menu inside the manager would simplify calls but would also put both in the same failure domain.

## Proposed boundary

- Keep the manager and the restartable Iced panel in separate Rust processes. Group the menu, task buttons and tray in the panel. Use ordinary calls within each process. Keep privileged operations outside the panel.
- Start with a private, session-owned channel between the two. An inherited Unix socket pair is a candidate. Pass only intended endpoints, never to launched applications. Negotiate a protocol version and reject incompatible peers. Leave the encoding open until M1.
- The manager publishes a full snapshot, then ordered changes. Include a manager generation, revision, live window handles, labels, workspace membership, geometry, focus, minimized state and available actions. The panel requests an action on a handle in that generation. The manager checks liveness, permissions and current state, then publishes the outcome.
- Never wait for the panel in a River transaction. Bound queues. On disconnect, a revision gap or a generation change, disable stale actions, discard pending requests and acquire a fresh snapshot. Have the session supervisor supply a fresh channel on restart.

## Surface ownership

The manager binds [River’s layer-shell extension](https://isaacfreund.com/docs/wayland/river-layer-shell-v1/) and tracks usable space and seat focus. The panel creates its own layer surfaces. Reserving panel space must change the usable area exactly once.

For title bars, follow [decoration hints](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/protocol/river-window-management-v1.xml#L552-L601) per window, including changes during its lifetime. Leave client-drawn frames alone. When the desktop supplies the frame, the manager owns the [River decoration surfaces](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/protocol/river-window-management-v1.xml#L672-L700), input regions, offsets and synchronized commits. Share Evergreen styling and actions. Do not assume a panel adapter can draw on a manager-owned surface or infer decoration needs from a toolkit name.

### Transient surfaces

| Interaction | Input, state and drawing |
|---|---|
| Snap preview | The manager computes the final rectangle and draws a non-interactive outline on a [manager shell surface](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/protocol/river-window-management-v1.xml#L1251-L1296). Remove it on release, cancellation or loss of the target. |
| Window menu | The manager handles [River’s window menu request](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/protocol/river-window-management-v1.xml#L801-L820) and right-clicks on desktop-drawn title bars. It draws the menu at the requested position within the work area. The panel draws the task button’s context menu. Share the window actions and validate the live handle at invocation. |
| Workspaces | The manager owns membership, focus history and Show Desktop on each workspace. The panel receives the current workspace and its tasks. It sends a chosen destination for switching or moving a window. |
| Alt+Tab | The manager owns the shortcut, traversal order, candidate, commit and cancellation. The panel draws the switcher from manager updates without taking focus. If the panel fails, the manager still handles release and Escape. Discard stale overlays on reconnect. |

## Evidence needed

- **F04** — Use the first reusable part of Evergreen’s manager to verify the panel’s reservation and focus return.
- **M1** — Verify the manager’s decoration path. Compare a desktop-drawn title bar and a client-drawn frame for scale, input and alignment. Check for duplicate frames. Stop the panel while managing two clients, reconnect, close one client and reject a stale command.
- **M2** — Repeat recovery with the full panel.
- **M3** — Exercise Qt and XWayland frames, snap previews and both menus. Interrupt Alt+Tab by stopping the panel, then verify commit, cancellation and recovery. Revisit the split if recovery or measured latency fails.

## Evidence so far

**2026-12-18 · S04.** The [frame comparison](../research/2026-12-18-frames.md) covers manager and client frames, live hint changes, alignment and pointer input at two scales. A native KWrite window remained operable across a panel restart. The state channel, snapshot ordering and stale action checks remain open. This proposal is still under evaluation.

**2026-12-18 · S05.** The [private channel tests](../research/2026-12-18-panel-state.md) exercise an inherited socket pair per panel, versioned length-prefixed JSON, manager-owned handles, ordered state, activation and replacement while a reader is stalled. The provisional encoding reuses locked dependencies and publishes a complete window list for each revision. Measure the cost with many windows before extending it. Keep the proposal open for manager recovery, performance and full taskbar checks.

**2026-12-18 · S06.** [Manager replacement](../research/2026-12-18-manager-recovery.md) preserved two applications and rebuilt the panel while River stayed up. An editor prompt exposed the need to restore focus history. The private launcher now offers one opt-in attempt using only compositor-confirmed identities. Keep this proposal open pending measurements and the full taskbar work.

**2026-12-19 · S08.** [Two-window measurements](../research/2026-12-19-measurements.md) showed a gap between keyboard focus and the captured active task. The observer affected focus timing. These results include client dispatch and rendering, so they cannot isolate the cost of the private channel. Keep the proposal open for full M2 recovery, larger window lists and physical presentation timing.

**2026-12-20 · W06.** [Alt+Tab](../research/2026-12-20-alt-tab.md) committed with a suspended panel and cancelled across panel replacement. The new panel had no stale overlay. The Firefox Alt-menu interaction remains open. This evidence covers the switcher portion of M3. The process split remains proposed.

**2026-12-20 · W07.** [Two workspaces](../research/2026-12-20-workspaces.md) survived panel replacement and a separate manager recovery on one output. The manager checks the workspace before acting on task commands. The two browser link cases still lack a visible attention indication. The split remains proposed.

**2026-12-20 · W10.** [Two-display manager recovery](../research/2026-12-20-display-recovery.md) restored a document and prompt with the secondary present or missing, and a snapped window after rearrangement. The private checkpoint uses live output globals only within the running compositor. Physical docking and lock transitions remain open. The split remains proposed.
