# Architecture guide

[Decision register](decisions/README.md) · [Compositor proposal](decisions/0001-compositor.md) · [Security](SECURITY.md)

**Design proposal.** This maps responsibilities. It does not mandate a process for every row, a directory layout, or a particular framework. Confirm major choices in M0. Prefer the smallest number of components that preserve responsiveness, recovery and meaningful trust boundaries.

## Ownership

| Responsibility | Owns | Must continue to work when… |
|---|---|---|
| Session startup and supervision | Environment, required services, readiness, restart limits and shutdown order | A nonessential service is unavailable |
| Compositor | Client connections, display devices, input delivery, rendering, presentation and protocol enforcement | The panel restarts |
| Window manager | Placement, focus policy, minimize, stacking, workspace membership, snap and restore geometry, authoritative task model | A tray owner hangs or the menu crashes |
| Desktop shell | Panel, launchers, tasks, switcher, menus, tray, clock, notifications, desktop surface and accessible interaction | A client changes title rapidly, closes unexpectedly or stops responding |
| Settings and integration | Persistent preferences, service adapters, themes, shortcuts and control surfaces | One provider disconnects or an old setting is invalid |
| Trusted session services | Authentication, locking, permissions, shared content and sensitive indicators | Ordinary shell surfaces fail or restart |

Start with a thin integration for the chosen compositor and testable window policy. Avoid a speculative abstraction for several compositors. If River is selected, implement the [window management protocol](https://isaacfreund.com/docs/wayland/) outside River, keep policy in Evergreen and let River handle display and rendering work. Negotiate versions and test missing capabilities explicitly.

## One window, one identity

The manager reconciles compositor observations with Evergreen policy. It publishes a consistent view for the taskbar, switcher and workspace controls. The shell sends requests and renders confirmed state. Do not let each widget discover and infer its own list of windows.

| Concept | Minimum information | Invariant |
|---|---|---|
| Window | Session-scoped handle, title, application reference, parent, capabilities and states | Neither a title, app ID nor PID is a unique or trusted identity. |
| Placement | Workspace, output, normal rectangle, present layout and constraints | Snapping and maximizing preserve a reachable normal rectangle. |
| Output | Logical bounds, usable area, scale, transform and availability | Apply work area reservations exactly once. Keep rounding at coordinate boundaries. |
| Focus | Active seat, focused window or shell surface, prior valid focus, attention | Focus order, stacking order and user task order are separate. |
| Shortcut | Desktop entry identity and launch action | A launcher may exist with zero or many running windows. |

### Example transaction

A user clicks the second of two editor tasks. The shell asks to activate that specific handle. The manager checks whether the handle is live, resolves any blocking dialog, restores the target and requests focus in the appropriate compositor transaction. The shell draws the confirmed active task. If the target closed in the meantime, discard the request and reconcile. Never redirect it to the remaining editor.

### Recovery and events

- Start from a complete snapshot. Apply ordered changes. When an update is lost or a producer restarts, refresh the snapshot before accepting stale actions. If state crosses a process boundary, carry a generation and revision or demonstrate an equivalent guarantee.
- Keep the path from compositor event to transaction completion bounded. Never wait there for a synchronous bus round trip, disk, icon decoding, network, another process or an animation. Bound queues and coalesce superseded visual updates. Preserve ordered lifetime and input events.
- Validate incoming requests, handle missing capabilities and provide a useful fallback. Prefer in-process calls when safe. If a private protocol is needed, document permissions, version negotiation, timeouts and reconnection before adding consumers.
- Persist preferences and intentional layout choices separately from transient IDs. Write settings atomically with a schema version, safe defaults and migration tests. Preserve user data on parse failure. Avoid storing sensitive window titles.
- Rebuild panel state from live windows on restart. After a manager restart, reattach only identities the compositor can still confirm. Restore additional policy state where valid. Treat compositor loss as a distinct failure with a tested path to session recovery.

## Reuse Linux infrastructure

| Need | Starting point for investigation | Integration test |
|---|---|---|
| Application discovery and launch | [Desktop Entry](https://specifications.freedesktop.org/desktop-entry/latest/) and [XDG directories](https://specifications.freedesktop.org/basedir/latest/) | Localized names, user overrides, hidden entries, file arguments and D-Bus activation |
| Tray and notifications | [StatusNotifierItem](https://specifications.freedesktop.org/status-notifier-item/latest/) and [Desktop Notifications](https://specifications.freedesktop.org/notification/latest/) | Owner disappears, item returns, menu times out, action targets a vanished window |
| File dialogs, screen sharing and screenshots | [XDG Desktop Portal](https://flatpak.github.io/xdg-desktop-portal/docs/) and PipeWire-compatible services | Real sandboxed client, cancellation, permission denial, revocation and disconnect |
| Connectivity, sound and power | Evaluate existing network, Bluetooth, audio, power and login services in the chosen distribution | No adapter, unplug, provider restart, suspend and session switch |
| Desktop files and defaults | Evaluate existing file managers, MIME associations and trash support | Rename, drag, open with, removable media and recovery from accidental deletion |
| Accessibility and language | Toolkit accessibility support, AT-SPI, input methods, translation and bidirectional layout | Real screen reader, composition, alternate layout, long labels and large text |

Integrate what is already available before writing another daemon. Keep the desktop usable if optional services fail. Document which provider is required and which can be absent.

## First engineering decisions

For F04 compare a small set of viable languages and toolkits on Wayland bindings, accessible controls, input methods, rendering and idle cost, text quality, deployment and testability. Record how to run an isolated session, supported versions, dependency updates and any native interop risks. Start implementation with the real state and lifetimes needed for [M1 and M2](../ROADMAP.md). A mockup can answer a design question. It cannot validate a working desktop.
