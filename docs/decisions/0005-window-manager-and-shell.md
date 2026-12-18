# 0005 · Window manager, panel and title bars

**Proposed** · 2026-12-17 · Engineering proposal for F04 and M1 · [Register](README.md)

## Problem

Window operations must continue if the menu crashes. The taskbar needs the manager’s window, workspace, focus and minimized state. Independent discovery cannot reconstruct those decisions. Putting the menu inside the manager would simplify calls but would also put both in the same failure domain.

## Proposed boundary

- Keep the manager and the restartable Iced panel in separate Rust processes. Group the menu, task buttons and tray in the panel. Use ordinary calls within each process. Keep privileged operations outside the panel.
- Start with a private, session-owned channel between the two. An inherited Unix socket pair is a candidate. Pass only intended endpoints, never to launched applications. Negotiate a protocol version and reject incompatible peers. Leave the encoding open until M1.
- The manager publishes a full snapshot, then ordered changes. Include a manager generation, revision, live window handles, labels, workspace membership, geometry, focus, minimized state and available actions. The panel requests an action on a handle in that generation. The manager checks liveness, permissions and current state, then publishes the outcome.
- Never wait for the panel in a River transaction. Bound queues. On disconnect, a revision gap or a generation change, disable stale actions, discard pending requests and acquire a fresh snapshot. Have the session supervisor supply a fresh channel on restart.

## Surface ownership

The manager binds [River’s layer-shell extension](https://isaacfreund.com/docs/wayland/river-layer-shell-v1/) and tracks usable space and seat focus. The panel creates its own layer surfaces. Reserving panel space must change the usable area exactly once.

For title bars, follow [decoration hints](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/protocol/river-window-management-v1.xml#L552-L604) per window, including changes during its lifetime. Leave client-drawn frames alone. When the desktop supplies the frame, the manager owns the [River decoration surfaces](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/protocol/river-window-management-v1.xml#L672-L700), input regions, offsets and synchronized commits. Share Evergreen styling and actions. Do not assume a panel adapter can draw on a manager-owned surface or infer decoration needs from a toolkit name.

## Evidence needed

In F04, verify an anchored panel. Test a decoration separately on the manager connection as soon as that path exists, by M1 if the test manager cannot expose it earlier. Check scale, input and frame alignment for both client and desktop frames. Record any renderer gap before depending on it.

In M1, stop the shell participant while managing two clients, reconnect, close one client and reject a stale command. Repeat with the full panel in M2 and check Qt and XWayland frames in M3. Revisit the split if recovery, accessibility or measured latency fails.
