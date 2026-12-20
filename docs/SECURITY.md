# Trust boundaries and recovery

[Compositor decision](decisions/0001-compositor.md) · [Architecture](ARCHITECTURE.md) · [Test cases](QUALITY.md)

**Initial policy and verification requirements.** Evergreen has no released session, audited permission model or private vulnerability intake yet. Establish a monitored private reporting route before distributing software. Keep sensitive findings, credentials and private traces out of public issues, logs and commits.

## Initial application trust policy

[Decision 0003](decisions/0003-shell-platform.md) adopts River’s ordinary native client trust model and integrates restricted sandbox connections and portal-mediated requests. The [River 0.5.2 evaluation](research/river-0.5.2.md) observed direct capture and virtual input on a regular connection to a synthetic desktop. The [F01 live comparison](research/2026-12-18-permissions.md) on River 0.5.2 found that the restricted connection lacked the protocols used by Grim and wtype. The window on that connection remained visible to ordinary capture. Ending new connections left existing clients connected.

The same investigation observed a PipeWire stream ending when the requester closed its portal session or disconnected. Keep the stop control specific to the mediated session. A stopped share cannot establish that no other capture is active. Repeat the checks for the chosen sandbox and interactive provider before making a support claim.

| Path | What to verify | What to tell users |
|---|---|---|
| Unsandboxed native application | Which capture, clipboard and simulated input interfaces an ordinary client can use directly | Treat installed, unsandboxed software as trusted. Direct access may bypass a portal prompt and sharing indicator. |
| Sandboxed application | Whether the sandbox actually restricts access to the main socket, supplies a security context and blocks direct privileged interfaces | Explain the limits of the tested sandbox. A package format alone establishes no trust boundary. |
| Portal-mediated request | Consent, scope, source selection, stop controls, disconnect and revocation | Indicators describe the mediated sessions the service can observe. |
| Browser session | Test site permission, browser integration and desktop permission independently in [each browser](COMPATIBILITY.md) | A website receiving permission from the browser is distinct from an application having native Wayland access. |

The [X11 application test](research/2026-12-20-xwayland.md) enables XWayland only in a disposable session with separate temporary storage and networking. Only the legacy clients receive the private display number. The ordinary launcher disables XWayland. The compatibility check does not establish isolation between clients sharing an X server.

The [viewer test](research/2026-12-20-viewer-shortcuts.md) uses an unauthenticated VNC server on loopback inside a private network namespace. Keep that server inside the offline runner. Its X event observer uses only the display number returned by the new server.

Only the explicit [VM check](research/2026-12-20-m3-review.md) exposes `/dev/kvm` to the offline test environment. Run it with trusted local packages and the installed kernel. The [guest](../scripts/tests/vm.py) has no disk, network adapter or host input devices. Remote Viewer connects to a private Unix socket with clipboard and file transfer disabled. The guest reports synthetic console key events over its virtual serial port into the disposable test home. Keep the unauthenticated socket there and keep the secure attention test confined to the empty VNC desktop.

Also test shell and service clients. Distinguish Wayland access from broader isolation among processes running under the same account. Avoid any claim of universal capture prevention or detection. Report unexpected behavior without silently loosening isolation.

## Design review checklist

| Boundary | Expected behavior and negative test |
|---|---|
| Session lock | Use a supported compositor lock mechanism. Wait for positive lock confirmation before reporting success. Cover every output, including newly attached monitors. Test denial, slow readiness, locker failure, switches and resume without exposing client content. |
| Capture and remote control | Use a consent flow for mediated requests. State the selected window or display, access type and duration. Provide stop controls for active mediated shares. Test cancellation, revoked access, a vanished source and service restart. Reject unintended expansion from one window to a whole display. |
| Window actions and focus | Tie privileged actions to current, authorized requests. Validate identities and lifetimes. A title, icon, PID or app ID cannot authorize an operation. Verify that an unrelated client cannot redirect a stale task action. |
| [Private manager channel](research/2026-12-18-panel-state.md) | Keep the unnamed endpoints in the launcher, manager and panel. Check for descriptor leaks into clients. Reject stale generations and handles, future revisions and requests predating a change in task identity, order, focus, minimized state or policy. [Label-only updates](research/2026-12-19-recovery-review.md) preserve the same targets. Reject moves when either handle has disappeared or the manager has truncated the list. Discard [Super+T](research/2026-12-19-keyboard-tasks.md), [Alt+F1](research/2026-12-19-terminal.md) and [quick launch](research/2026-12-19-quick-launch.md) presses after a second, a generation or revision change, or loss of task access. Keep [task menu](research/2026-12-19-task-menu.md) requests blocked under a focused layer. Drop a pending choice when focus fails to return to the same window set or the panel misses an update. Only request normal close. Keep labels out of traces and socket waits outside River transactions. This does not isolate hostile code running under the same account. |
| Menu, tray, notifications and applets | Treat labels, markup, icon data, paths and messages as untrusted. Bound resource use and waits. Avoid executing interpolated shell text. No third-party code in a privileged or time-critical process by default. |
| [Menu filtering](decisions/0004-grove.md) | Keep typed text inside the shell. Verify that a filename, URL or command used as a query cannot trigger a file lookup, provider request, network submission or execution. Dispatch only the selected menu action on activation. |
| [Application launch](research/2026-12-19-applications.md) | Treat installed desktop entries and programs as trusted native software. Accept exact desktop IDs for the terminal and quick launch preferences. Keep the preferences out of child environments. Limit icon file reads, decode on workers and disable SVG image references. Match a window app ID only against the [cached catalog](ARCHITECTURE.md). Never interpret it as a file path or an icon lookup request. Recheck the displayed entry at launch and use its argument vector directly. Never substitute another match or pass search text, files or URLs. Keep the manager socket and panel rendering overrides out of launched programs. A private home and bus alone do not sandbox the program. |
| Settings and services | Keep ordinary shell components unprivileged. Delegate sensitive operations to appropriate system providers with authorization. Check request origin, arguments and failures. Preserve existing configuration on errors. |
| Clipboard, history and previews | Minimize retention. Avoid recording clipboard contents, window titles, typed queries, tokens or captured frames in routine diagnostics. Exclude private surfaces from lock-screen previews. |

[Session lock semantics](https://wayland.app/protocols/ext-session-lock-v1), [Wayland security contexts](https://wayland.app/protocols/security-context-v1) and the [ScreenCast portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html) are references for verification. Check behavior on the selected versions.

Use the [login and locking proposal](research/2026-12-19-login-and-lock.md) to exercise the session lock boundary in M4. Current development sessions have no working locker.

## Development shortcuts

The [private launcher](DEVELOPMENT.md) receives exit requests over the manager’s stdout pipe. Clients have no write endpoint. The manager requires two separate presses on the same seat and disables its bindings when River reports a lock. These checks reduce accidental exit. An ordinary trusted Wayland client can still inject virtual keyboard input, as the [S02 tests](research/2026-12-18-shortcuts.md) demonstrate. Neither the chord nor its confirmation proves physical presence or authorizes privileged actions. Keep it out of general login and lock handling. No physical lock test was performed.

A background application can [open an independent window](decisions/0006-new-window-focus.md) and receive subsequent keystrokes. Focus alone proves neither identity nor user intent. Keep privileged actions separate from focus and never infer which existing window should receive an activation request.

[Workspaces](research/2026-12-20-workspaces.md) organize windows within the same session. They share the seat, compositor and application privileges. Task snapshots omit other workspaces. A workspace change invalidates outstanding task requests. The manager checks the live window family before moving it. A confirmed private exit exposes hidden windows from both workspaces so applications can ask about unsaved data.

The [window switcher](research/2026-12-20-alt-tab.md) accepts no activation commands from the overlay. Selection and release stay with the manager. The panel checks the index and rejects duplicate or unknown handles. Do not record titles or typed keys in selection traces. As with other shortcuts, virtual input can trigger switching.

A [dialog link](research/2026-12-20-dialog-stacking.md) can cross process boundaries, as with a portal file chooser. It gives a stacking relationship. It proves neither trust nor modality. An inactive task press can resume only a visible descendant that previously held focus and was used more recently than its owner. A newly linked background window gets no typing privilege from that link alone.

A [close prompt](research/2026-12-19-close-focus.md) is identified by its live parent relationship. This does not authenticate its contents. Only one new child of a requested window can use the focus exception within three seconds. Explicit selection, layer focus, a lock transition or replacement of the focus history clears the exception. Removing or minimizing a parent removes its eligibility. No pending exception survives manager replacement.

The guarded [console test](research/2026-12-19-session-review.md) checks the calling process’s active local login and terminal. It relies on the operator to use a dedicated test account and a separate recovery path. It provides no screen lock. Do not use it for personal work.

The [launcher](../crates/evergreen-session/src/main.rs) clears ambient Linux capabilities before starting any session components. The [console investigation](research/2026-12-19-physical-console.md) found that passing a login capability to GTK prevented its sandboxed icon loader from starting. Keep the sandbox enabled. The session still runs with the test account’s ordinary file and device permissions.

## Failure handling

- The [private service](research/2026-12-18-systemd.md) accepts readiness from its main process. The launcher leaves `NOTIFY_SOCKET` out of child environments and reports only session geometry and recovery progress. A failed readiness send stops the test tree. Service stop can discard unsaved changes. Use trusted test programs and synthetic data. A private home and bus alone do not isolate arbitrary code from other resources owned by the same user.
- The [optional service](DEVELOPMENT.md) places applications launched from the panel into separate user scopes. The scope helper contacts the user manager. The program receives the private session runtime and bus. The service captures stdout and stderr, which can contain application data. Keep logs private. No out-of-memory behavior or application isolation boundary is inferred from the cgroups.
- The [tray watcher](../crates/evergreen-panel/src/tray/watcher.rs) checks bus name ownership against the caller. Calls target the unique connection and object path. Each registration gets a new local ID. Ignore results for removed IDs. [Icon reads](../crates/evergreen-panel/src/tray/icon.rs) accept bounded pixel data or simple icon theme names. Ignore paths and markup from the provider. Limit optional title replies to 1 KiB and 180 ms. Display up to 96 characters of plain text, filtering control characters, line separators, directional overrides and isolates. The [B09 limits](research/2026-12-19-tray.md) cover application processing. D-Bus still receives the message before the panel can check its size.
- A failed menu, notification or tray provider must leave switching and session recovery usable. Cap retries and provide a visible degraded state.
- A failed locker must never be treated as an unlock. Test recovery with a disposable account and a known safe exit path. If lock cannot be confirmed, report the failure and avoid claiming the session is secure.
- [Manager replacement](research/2026-12-20-display-recovery.md) retains only River window identifiers in task order, live output globals, output-relative normal rectangles, placement tags, workspace membership, visibility (including Show Desktop) and focus histories on the private supervisor channel. Reject duplicate output globals and invalid references. Discard this mapping with the compositor. Monitor serials, hardware descriptions and window titles stay out of the checkpoint. Recheck the live set before restoring focus. Clear both current and deferred focus on a mismatch. Start a new panel generation, discard any pending move, close, exit confirmation or activation, and retain no layout file. Lock or unsupported state invalidates the checkpoint explicitly. Only an eligible empty desktop can send a valid zero-window layout. Lock transitions during replacement have not been tested.
- Compositor termination can end client connections. Separate that outcome from panel and manager restarts in diagnostics and user guidance.
- Run capture, input, hotplug, lock, power and failure tests in an isolated session or on explicitly designated test hardware. Stop if the target could be a personal session. Use synthetic documents, identities and notifications. Check artifacts for sensitive data before sharing.

For changes to these boundaries, record the protected resource, requesting actor, enforcement point, allowed and denied behavior, failure path and observed tests. Escalate a design conflict to the [decision register](decisions/README.md) while continuing independent safe work.
