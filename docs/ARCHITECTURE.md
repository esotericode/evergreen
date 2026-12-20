# Architecture guide

[Decision register](decisions/README.md) · [Compositor decision](decisions/0001-compositor.md) · [Security](SECURITY.md)

**Settled foundation.** Upstream River runs the Wayland session. Evergreen’s independent manager and desktop components use [the latest stable Rust](decisions/0002-rust-and-updates.md). Use [upstream Iced and one Cargo workspace](decisions/0003-shell-platform.md). Process boundaries below remain design proposals. Prefer the smallest number of components that preserve responsiveness, recovery and meaningful trust boundaries.

## Ownership

| Responsibility | Owns | Must continue to work when… |
|---|---|---|
| Session startup and supervision | Environment, required services, readiness, restart limits and shutdown order | A nonessential service is unavailable |
| Compositor | Client connections, display devices, input delivery, rendering, presentation and protocol enforcement | The panel restarts |
| Window manager | Placement, focus policy, minimize, stacking, workspace membership, snap geometry and preview, restore, window menus, task model and Alt+Tab selection | A tray owner hangs or the menu crashes |
| Desktop shell | Panel, launchers, tasks, switcher display, task and application menus, tray, clock, notifications and desktop surface | A client changes title rapidly, closes unexpectedly or stops responding |
| Settings and integration | Persistent preferences, service adapters, themes, shortcuts and control surfaces | One provider disconnects or an old setting is invalid |
| Trusted session services | Authentication, locking, permissions, shared content and sensitive indicators | Ordinary shell surfaces fail or restart |

Implement the [window management protocol](https://isaacfreund.com/docs/wayland/) outside River, keep policy in Evergreen and let River handle display and rendering work. Negotiate versions and test missing capabilities explicitly.

[Proposal 0005](decisions/0005-window-manager-and-shell.md) places the panel and applications menu outside the manager process. It describes the state channel, recovery and who draws title bars, snap previews, window menus and the switcher. Validate it before treating the split as settled.

### Private session startup

The [S01 launcher](../crates/evergreen-session/src/main.rs) starts headless River first. Once its socket exists, the launcher starts the private D-Bus with that display in its activation environment, then the manager. No systemd user manager is needed. Once a seat is present, the private manager pairs logical output dimensions and usable space from the same River transaction in `area-v2 WIDTH HEIGHT WORK_WIDTH WORK_HEIGHT`. A bounded writer keeps pipe I/O off the Wayland transaction path. The launcher keeps only the latest valid geometry. On the bar output, equal sizes mean free space and reduced height means reserved space. With [two outputs](research/2026-12-20-display-changes.md), follow the full-width reservation and use connection order while the bar is absent. The launcher waits for free space to start the panel and for a reservation to start a test client. Readiness precedes proof of presentation. Standalone `--report-area` retains its `area-v1` work size.

On panel failure the manager and application keep their connections. The launcher waits for the [current output to become fully available](research/2026-12-19-recovery-review.md) before starting a replacement. A size or scale change updates service status without consuming a restart. [Shutdown and failure cases](research/2026-12-18-session.md) exercise the Linux child subreaper and cleanup. [S05](research/2026-12-18-panel-state.md) tests the bidirectional window channel. [S06](research/2026-12-18-manager-recovery.md) adds opt-in manager replacement.

### Optional user service · S07

The [manual unit](../systemd/user/evergreen-private.service) runs the same private launcher. Only the launcher supervises the components and applies retry limits. Repeated starts of the active unit reuse it. Independent direct runs still create separate sessions. No component needs to connect to the systemd user bus.

With `NOTIFY_SOCKET` set, the [launcher](../crates/evergreen-session/src/notify.rs) sends `READY=1` once after the panel reservation and successful spawn of any requested foreground program. Failure to send readiness unwinds startup. Replacement progress, updated reservations and the final `STOPPING=1` are best effort. See [S07 results](research/2026-12-18-systemd.md) for shutdown and failure behavior.

### Keyboard shortcuts in the private session

The [manager](../crates/evergreen-wm/src/shortcuts.rs) binds River’s XKB shortcuts per seat at versions 1 through 3. Alt+Tab requires version 3. It enables bindings and requests close during manage sequences. Alt+F4 captures a stable target from that seat’s focus history and rechecks it before issuing `river_window_v1.close`. Layer focus, a pending focus change or a vanished window leaves no valid target.

Only the private launcher requests the exit binding. It monitors the manager pipe while supervising children, including during panel restart. The first press sends `confirm-v1`. On confirmation the manager closes windows cooperatively and sends `exit-v1` only once no managed windows remain within the grace period. A new window invalidates the request. The manager checks expiry on the next manage sequence and reports an abandoned close with `cancel-v1`. Lock transitions and seat removal reset pending shortcuts. [S02 results](research/2026-12-18-shortcuts.md) cover the tested paths.

### Floating windows

The [manager](../crates/evergreen-wm/src/main.rs) centers each normal window on first placement and retains its [logical rectangle](../crates/evergreen-wm/src/geometry.rs). It sends bounds when supported and offers one correction if the client overflows the work area. A client can decline. Keep the top left reachable if a minimum size exceeds the available space.

[Maximize and restore](research/2026-12-20-maximize.md) share one placement rule for shortcuts, title clicks and client requests. The manager remembers a normal rectangle separately from the maximized work area. It informs River and proposes the content size during management, then uses the client's actual dimensions during rendering. An area change updates only the maximized target. While a restore is pending, another maximize or checkpoint can still use the intended normal rectangle. A repeated request for the same area sends no extra size proposal.

The [manager](../crates/evergreen-wm/src/outputs.rs) associates each client with a live River output and its last logical origin. Repositioning the output translates the current rectangle, outstanding geometry proposal and saved floating location. New dialogs inherit their parent's output. Keyboard transfers and drops across displays take the linked family together. If an output disappears, move its clients to the primary and fit them to the new work area. Keep output proxies local to the connection. Checkpoints still require one output.

[Snapping](research/2026-12-20-snapping.md) uses the same restore point. Divide the outer work area at half the logical width rounded down, then subtract each window's own frame. The manager tells River which windows are tiled. For client-drawn frames it clips shadows to the actual window dimensions and, with the viewporter, places one logical pixel of neutral backing below the inner edge. The backing has an empty input region. Leaving the half clears the clip and drops the backing. A client can round an offered size. Anchor its outside edge and avoid repeated layout requests.

[Fullscreen](research/2026-12-20-fullscreen.md) applies to the visible focused window on one output and one unlocked seat, outside pointer operations. Resolve focus before accepting the request. Use both the client notification and the output request in the [River protocol](../crates/evergreen-wm/protocols/river-window-management-v1.xml). River places the window over the top layer. The panel keeps its reservation. Suspend frame painting and report the output rectangle to the panel while retaining the underlying placement for recovery.

On exit, restore the frame, position, size and placement flags together in the manage sequence. Fit the result to the current work area. A repeated fullscreen size after a late redraw cannot consume the pending restore position or trigger a competing fit request. A replacement manager resumes the underlying layout. Fullscreen is temporary and adds no checkpoint field.

A [pointer operation](../crates/evergreen-wm/src/pointer.rs) belongs to one seat and one window. The manager accepts River move and resize requests from the focused window. Super and a button select the window under the pointer. During management, derive each proposal from the starting rectangle and River's cumulative delta. During rendering, position the window using the size the client actually supplied. This preserves the opposite edge when clients round a size. Closing the window ends the operation. Escape, loss of focus, lock or a changed work area cancel it. See the [S03 results and limits](research/2026-12-18-floating.md).

For [drag previews](research/2026-12-20-snap-preview.md), the manager uses one seat, the output under the pointer and the Wayland viewporter. Suppress the outline if another output covers the point immediately beyond that edge. Keyboard and pointer placement share a target with outer and content rectangles. The [preview](../crates/evergreen-wm/src/decorations/preview.rs) stretches two immutable pixels across five nonoverlapping River shell surfaces. Their input regions are empty. Only a change of target or visibility needs a new commit. Render them in the same transaction as the window. On release, propose the content rectangle and retain the original floating geometry. A redraw timeout can repeat the previous dimensions. During restore, keep the intended position until the size changes or a new operation supersedes it. A position-only restore can finish immediately.

### Window frames

The [manager](../crates/evergreen-wm/src/decorations.rs) follows each River decoration hint, including changes on an existing window. Client-only, client-preferred, absent and unknown hints leave framing to the application. Server-preferred and explicitly neutral hints select Evergreen when the viewporter is present. A client that cannot fit its minimum size keeps the upper left of its frame reachable.

Six River decoration surfaces surround the content. Three cover the sides and bottom. Three adjacent strips hold the title, unused space and close control. Empty strips detach. Evergreen insets the available rectangle before placement, movement, sizing and bounds negotiation. Surface offsets and viewport sizes commit with River's render transaction. Logical coordinates also drive [hit testing](../crates/evergreen-wm/src/decorations/input.rs) through the matching Wayland seat. Close checks the live surface and focus before sending a normal request.

The [Iced renderer](../crates/evergreen-wm/src/decorations/paint.rs) shapes each title at its natural width and paints it alongside a square close control on a worker thread. Two bounded queues allow one outstanding paint per frame. Both strips use the same immutable shared memory pool. During a [resize](research/2026-12-19-title-resize.md), the manager crops the title, stretches the solid fill and moves the close control. It rounds both edges of the text strip in output pixels to avoid resampling glyphs at fractional scale. A width change requires no paint job. The manager discards results for a destroyed surface or outdated title, scale, hover or focus state. The [S04 comparison](research/2026-12-18-frames.md) covers single-output operation.

### Integration responsibilities

These are responsibilities for integration and tests. Reuse existing services where possible. Provider selection is open.

| Area | Responsible component and handoff |
|---|---|
| Login | Offer Evergreen alongside other sessions in the existing display manager. See the [M4 login and locking proposal](research/2026-12-19-login-and-lock.md). |
| Idle and lock | Session services coordinate idle timers, inhibitors and display blanking. A dedicated locker owns the lock surfaces and authentication. Blanking alone never counts as locked. |
| Administrative prompts and secrets | Session startup arranges a polkit authentication agent and coordinates with an existing keyring provider. The agent handles administrative prompts. Applications communicate directly with the keyring. Keep passwords out of the panel and TOML. |
| File picker | Integration selects a provider for [FileChooser](https://flatpak.github.io/xdg-desktop-portal/docs/portals.conf.html) independently of screen sharing. GTK is optional. In M4, evaluate the [Arch package](https://archlinux.org/packages/extra/x86_64/xdg-desktop-portal-lxqt/) for [LXQt’s file dialog](https://github.com/lxqt/xdg-desktop-portal-lxqt). Check dependencies and verify open, save, cancellation and focus return in a sandboxed app without requiring GTK or GNOME services. Provider selection remains open. |
| Screen sharing | The portal backend handles source selection and consent. Integration tracks mediated session lifetimes. The shell shows active shares and offers stop controls for sessions it can manage. Verify revocation with [Q9](QUALITY.md). |
| Display layouts | Settings remembers tested output arrangements. The display adapter applies and verifies them. The manager repositions stranded windows. Use a safe visible layout when a saved configuration fails or the monitor set changes. |
| Sound and brightness | Service adapters report confirmed values. The shell owns any transient on-screen feedback and coalesces repeated key presses. |
| Desktop icons | The desktop surface owns layout, selection and keyboard access for items shown on the background. Delegate open, trash and file operations to existing file services. See [interaction rules](INTERACTIONS.md). |

## One window, one identity

The manager reconciles compositor observations with Evergreen policy. It publishes a consistent view for the taskbar, switcher and workspace controls. The shell sends requests and renders confirmed state. Do not let each widget discover and infer its own list of windows.

| Concept | Minimum information | Invariant |
|---|---|---|
| Window | Session-scoped handle, title, application reference, parent, capabilities and states | Neither a title, app ID nor PID is a unique or trusted identity. |
| Placement | Workspace, output, normal rectangle, present layout and constraints | Snapping and maximizing preserve a reachable normal rectangle. |
| Output | Logical bounds, usable area, scale, transform and availability | Apply work area reservations exactly once. Keep rounding at coordinate boundaries. |
| Focus | Active seat, focused window or shell surface, prior valid focus, attention | Focus order, stacking order and user task order are separate. |
| Shortcut | Desktop entry identity and launch action | A launcher may exist with zero or many running windows. |

### Private window state channel · S05

The launcher passes an unnamed Unix datagram socket to the manager on standard input. For each panel start it creates a fresh Unix stream pair, passes one endpoint to the manager with `SCM_RIGHTS` and the other to the panel on standard input. Only those two children receive endpoints. They mark standard input close-on-exec. The foreground client and private bus receive `/dev/null` on standard input. There is no path for applications to connect to.

Both peers exchange the same eight-byte `EVGW` version 11 header before sending state. An incompatible version or a five-second handshake timeout closes the connection. Frames contain a four-byte big-endian length and at most 4 MiB of JSON. Each connection has a fresh generation. The [manager](../crates/evergreen-wm/src/panel.rs) publishes the active workspace and up to 1,024 of its placed windows in task order with an overflow flag, parent handle, bounded title and app ID, logical rectangle, focus and minimized state. It omits windows while locked. A full snapshot starts the stream. Contiguous updates identify the previous revision and replace the ordered window list. When writes lag, the manager retains the newest revision and sends a new full snapshot after a gap. An unexpected gap at the panel or loss of the stream invalidates its controls and ends that panel attempt. The launcher applies the existing two-restart limit.

The [Alt+Tab switcher](../crates/evergreen-wm/src/switcher.rs) uses version 3 of [River's XKB bindings](../crates/evergreen-wm/protocols/river-xkb-bindings-v1.xml). Earlier versions leave the shortcut unbound. The manager builds a list of live handles on the first Tab and keeps the index separate from seat focus. It watches Mod1 during traversal and consumes the next non-modifier key. Tab steps again, an unbound key such as Escape cancels, and the end of Mod1 commits. Watch and key capture stop on cancellation, commitment or loss of eligibility. A lock, focused layer, drag or changed window set interrupts selection.

During selection the panel receives the order and index in each state snapshot. Task requests are blocked. The [panel overlay](../crates/evergreen-panel/src/tasks/switcher.rs) uses the existing titles and icons, takes no keyboard or pointer input and reserves no space. It can display above fullscreen. A new panel uses the current view. Manager recovery keeps focus history and discards an unfinished selection. See [W06 evidence](research/2026-12-20-alt-tab.md).

A per-window [task request](research/2026-12-19-task-menu.md) names a live handle, generation, revision and action. The actions are the [ordinary button press](research/2026-12-19-minimize.md), explicit minimize, normal close and [move to a task slot](research/2026-12-19-task-order.md). A move includes the destination handle. The manager requires the full ordered list and rechecks both endpoints, intervening windows, parent links, visibility and focus before shifting the range. It leaves River node stacking and focus history alone. The manager checks the connection, lock, single-seat focus policy and pointer operations. It uses the last published view and checks live focus and visibility before raising, minimizing, restoring or requesting close. A title or app ID change alone leaves a press valid. The manager rejects revisions before the connection snapshot or the last change in handles, order, parents, geometry, focus, minimized state, availability or overflow. It also rejects future revisions. A response acknowledges the request. The panel displays only manager-confirmed state. A worker handles socket I/O. The manager publishes the latest view after sending `render_finish` and accepts requests during management. The four-slot request queues never make the UI or manager wait for the peer. Each connection processes one action at a time. Workspace changes invalidate old requests even if both lists are empty.

The [workspace manager](../crates/evergreen-wm/src/workspaces.rs) keeps two focus histories and one task order. A parked window belongs to the other workspace. Its visibility within that workspace is independent of the River hide request. A switch parks the active set and restores the destination’s visible windows. A move names the destination and a live task. It follows parent links in both directions and transfers the family’s focus history together. The manager resolves new parent links after the complete batch, before choosing focus. The panel sends a switch with handle zero. The manager checks the source view and the explicit destination before either action.

[Show Desktop](../crates/evergreen-wm/src/desktop.rs) also uses handle zero. The manager rechecks the active workspace’s entire window set and its visibility before accepting it. Super+D goes straight to the same manager operation. The panel sees a separate Show Desktop flag and draws temporarily hidden windows like minimized tasks. Each hidden window retains its place in the stack. Its previous focus rank stays in the manager. Restoring a task separately removes it from the group.

[Super+T](research/2026-12-19-keyboard-tasks.md), [Super+B](research/2026-12-19-tray-expander.md), [Alt+F1](research/2026-12-19-terminal.md) and [Super+1 through Super+3](research/2026-12-19-quick-launch.md) send a transient `PanelShortcut` event identifying the task list, tray, launcher or quick launch position. Only the task list requires an existing window. The manager queues at most one waiting press without blocking River. The panel checks the connection generation, exact published revision, available controls and age under one second on the Linux boot clock, including suspend. For task selection the panel reads the current task area from Iced. The [layout](../crates/evergreen-panel/src/tasks/layout.rs) uses those same bounds to fit whole buttons and position the on-demand layer. [Crowded bars](research/2026-12-19-task-overflow.md) use a paged list anchored at the end of the task area. The selection stays local until the user confirms. No shortcut or selection enters a recovery checkpoint.

The manager reports whether task actions are available, an on-demand layer has focus or actions are blocked. Only the first state accepts a request. A task menu captures its opening view, uses an on-demand layer and closes before sending an action. The panel waits up to one second for the first return to the original focus and window set. It discards the choice on a revision gap, blocked access, a changed target or a lost connection. It sends the original handle with the newly confirmed revision once. A minimized close target is shown and focused so that the application can ask to save.

### Private manager replacement · S06

The private launcher can opt into one replacement after startup. The original manager sends complete layouts back on its unnamed supervisor datagram socket. Each `EVGL` version 8 datagram uses a four-byte magic, a big-endian 32-bit version and JSON, capped at 192 KiB in total. It holds the active workspace and at most 1,024 unique River identifiers across both workspaces. Each task records its workspace, normal logical rectangle and placement (normal, maximized, left or right). The two focus histories, minimized list and Show Desktop groups must name saved windows with no repetition across those collections. Focus entries must belong to the corresponding workspace. Positive Show Desktop ranks are unique per workspace and bounded by 1,024. Zero means no saved focus. A changed window set on replacement discards both immediate and deferred focus. The launcher keeps only the latest complete layout in memory. A valid empty layout allows recovery without windows. A separate eight-byte `EVGI` version 8 message clears the checkpoint on lock, unsupported state or failed layout encoding. The launcher rejects older versions. No titles, app IDs, pending requests or credentials belong in it. A separate worker coalesces updates and writes outside River transactions.

After manager failure, check for pending River or bus exits before and after reaping the old shell. Report those failures directly and announce manager replacement only when a usable checkpoint remains. Send the saved layout as the first datagram on a fresh control socket before starting the replacement. Apply saved visibility and placement once during the initial manage sequence, using River identifiers only. Require the same live set for automatic focus. Recreate the panel with a fresh connection generation. Keep the compositor, private bus and foreground command running. Fall back to shutdown for a missing layout, repeated failure or failed startup. After initial node placement, the manager applies the saved task order to matching windows and appends newcomers in arrival order. The manager reports matched and live window counts and focus restoration on the existing pipe with `restored-v1`. It publishes the first window view before reporting usable space. This path cannot restore a lost compositor.

### Example transaction

A user clicks the second of two editor tasks. The shell asks to activate that specific handle. The manager checks whether the handle is live, resolves any blocking dialog, restores the target and requests focus in the appropriate compositor transaction. The shell draws the confirmed active task. If the target closed in the meantime, discard the request and reconcile. Never redirect it to the remaining editor.

### Recovery and events

- Start from a complete snapshot. Apply ordered changes. When an update is lost or a producer restarts, refresh the snapshot before accepting stale actions. If state crosses a process boundary, carry a generation and revision or demonstrate an equivalent guarantee.
- Keep the path from compositor event to transaction completion bounded. Never wait there for a synchronous bus round trip, disk, icon decoding, network, another process or an animation. Bound queues and coalesce superseded visual updates. Preserve ordered lifetime and input events.
- Validate incoming requests, handle missing capabilities and provide a useful fallback. Prefer in-process calls when safe. If a private protocol is needed, document permissions, version negotiation, timeouts and reconnection before adding consumers.
- Persist preferences and intentional layout choices separately from transient IDs. Write TOML settings atomically with a schema version, safe defaults and migration tests. Validate external edits and graphical changes through one path. Apply graphical changes live. Follow [0003](decisions/0003-shell-platform.md) for manual edits and avoid file watcher feedback loops. Preserve unrelated keys, comments and formatting on GUI edits. Preserve user data on parse failure. Avoid storing sensitive window titles.
- Rebuild panel state from live windows on restart. After a manager restart, reattach only identities the compositor can still confirm. Restore additional policy state where valid. Treat compositor loss as a distinct failure with a tested path to session recovery.

## Menu data and input

The shell owns the [Grove menu](decisions/0004-grove.md). Build a list of visible localized application entries, explicit place shortcuts and available system actions. Refresh it outside the input path when applications, preferences, locale or services change. Use stable entry identities so that refreshing a label or icon cannot redirect an activation.

On each edit, filter the current in-memory list. Do not enumerate directories, resolve shortcut targets, query file indexes, inspect recent documents or open windows, or contact a network service. No results is a complete result. Keep query text transient. Only activation dispatches the selected entry’s existing action. Validate that it is still available first.

[B06](research/2026-12-19-applications.md) extends the [terminal shortcut](research/2026-12-19-terminal.md) to an application list. The panel reads XDG desktop entries on a worker in priority order. An earlier hidden entry masks lower copies of the same desktop ID. The [directory watcher](../crates/evergreen-panel/src/applications/watch.rs) starts before discovery, watches for creation of missing directories and coalesces events for 120 ms. If watches fail, the worker retries after 30 seconds.

The [settings reader](../crates/evergreen-panel/src/applications/settings.rs) validates the terminal and quick launch positions together. The catalog worker watches the settings directory, including creation of missing parents and atomic replacements. It publishes settings and installed entries as one snapshot. A read or validation error retains the running panel’s last valid preferences and displays a short error. The [shipped defaults](../crates/evergreen-panel/defaults.toml) use the same parser.

The [menu](../crates/evergreen-panel/src/launcher.rs) searches cached labels and falls back to generic names and keywords on an application name miss, sorts applications by lowercased name and desktop ID, and renders a five-row viewport with a few extra rows for scrolling. Refiltering and catalog changes preserve the selected entry by value. A removed or changed target loses selection. Catalog changes cancel a held pointer press. Each new keyboard scroll targets a fresh Iced widget ID so a late operation or viewport report cannot move a newer selection off screen. The panel carries the chosen application through dismissal even if a new catalog arrives.

The [search field](../crates/evergreen-panel/src/launcher/search.rs) handles Escape before Iced can blur the input. It immediately resets the local value and publishes Escape in order with edits and Return, even when several keys arrive before the next frame. The panel ignores Escape from an obsolete popup. Task menus handle the same key through the ordinary event subscription.

The [quick launch area](../crates/evergreen-panel/src/quick.rs) resolves three fixed positions against the same application catalog. A press captures the displayed entry. Leaving the button, replacing the target or losing task access cancels the press. A keyboard launch retains the original shortcut deadline. The delayed hint has its own input-transparent layer above the bar.

The [shared icon cache](../crates/evergreen-panel/src/quick/icons.rs) serves quick launch, the menu and labeled tasks. Each catalog refresh selects at most 256 distinct icon names, starting with quick launch and the terminal. One worker batch of up to eight names runs at a time. Ignore late results for names no longer needed. Only an exact Wayland app ID match to an eligible desktop ID without its final `.desktop` can select a task icon. At widths of 150 logical pixels or more, reserve that space before the pixels arrive. Editing the search field never schedules icon lookup.

The [launcher desktop action](research/2026-12-19-first-polish.md) captures the manager view at open. Like a task command it waits for the on-demand layer to release focus. Check generation, window identities, geometry, visibility, restored focus and the one-second deadline before sending. Retaining the last visible task during temporary loss of focus affects layout only.

The supervised [panel](../crates/evergreen-panel/src/tray.rs) owns the [StatusNotifierWatcher](../crates/evergreen-panel/src/tray/watcher.rs) on the private session bus. The [host](../crates/evergreen-panel/src/tray/host.rs) uses zbus and Tokio to receive registrations, resolve service ownership, read icons and activate items. Only the latest item list crosses from the watcher to the host. A provider never runs on the input path. The manager does not handle tray messages. Owners re-register when the panel regains the watcher name. See [B09](research/2026-12-19-tray.md) for supported calls and recovery.

The [tray controls](../crates/evergreen-panel/src/tray/menu.rs) split the same bounded list between the bar and an on-demand layer above the clock. Keyboard selection tracks the registration ID across changes to status and position. Removing that ID dismisses the layer so the next Enter cannot activate another item. A change of bar size cancels selection. Only the panel knows which items are hidden.

On activation from the menu the supervised panel dismisses the menu and waits for the manager to report task access again. The [launch worker](../crates/evergreen-panel/src/applications.rs) checks the same desktop ID, path, display name, executable, arguments and working directory. It drops requests older than one second on the boot clock. A successful spawn creates no task by itself. The manager reports the actual windows. The panel waits asynchronously for its child and the private session adopts surviving descendants on panel loss.

[New window focus](decisions/0006-new-window-focus.md) is decided once per River batch after parent information arrives. On a single unlocked seat, the manager raises and focuses the last eligible new window. An independent window qualifies, as does a dialog of the active window or the candidate chosen so far. Children of minimized windows stay in the background. Only the final choice enters focus history.

A focused layer, active drag, pending selection or manager recovery takes precedence. A pending return to a surviving window also takes precedence over an ordinary launch. Existing tasks still require a live handle for explicit selection. The manager never guesses a target from an app ID, process ID or elapsed time.

[Dialog stacking](../crates/evergreen-wm/src/stacking.rs) uses River parent links between live, visible handles. On a focus change the manager raises the root, then places descendants above their owners with the most recently used branch last. On a link change it also puts background children above their owners at the owners’ existing depth. These operations leave task order alone.

Selecting an inactive task follows the most recently focused branch below that handle, stopping at the selected window if it was used more recently. The manager puts the selected owner and any intermediate dialogs immediately behind the resumed child in focus history. A hidden or vanished window breaks the path. Direct pointer focus, Close and Minimize still use the exact window. See [W05 checks and limits](research/2026-12-20-dialog-stacking.md).

The [focus policy](../crates/evergreen-wm/src/policy.rs) can accept a new window in the same River batch as the last focused window closing when no fallback remains. After task-menu Close or confirmed session exit, the seat remembers the exact windows asked to close for up to three seconds. The first direct child of a still-visible target takes priority over other new windows in that batch, even if another window is finishing its close. Prompt eligibility is separate from the exit deadline because window creation cancels exit before parent information arrives. See [cases and limits](research/2026-12-19-close-focus.md).

## Reuse Linux infrastructure

| Need | Starting point for investigation | Integration test |
|---|---|---|
| Application discovery and launch | [Desktop Entry](https://specifications.freedesktop.org/desktop-entry/latest/) and [XDG directories](https://specifications.freedesktop.org/basedir/latest/) | Localized names, user overrides, hidden entries, file arguments and D-Bus activation |
| Tray and notifications | [StatusNotifierItem](https://specifications.freedesktop.org/status-notifier-item/latest/) and [Desktop Notifications](https://specifications.freedesktop.org/notification/latest/) | Owner disappears, item returns, menu times out, action targets a vanished window |
| File dialogs, screen sharing and screenshots | [XDG Desktop Portal](https://flatpak.github.io/xdg-desktop-portal/docs/) and PipeWire-compatible services | Real sandboxed client, cancellation, permission denial, revocation and disconnect |
| Connectivity, sound and power | Evaluate existing network, Bluetooth, audio, power and login services in the chosen distribution | No adapter, unplug, provider restart, suspend and session switch |
| Files on the desktop and default applications | Evaluate existing file managers, MIME associations and trash support | Rename, drag, open with, removable media and recovery from accidental deletion |
| Language and input | Input methods, Unicode and bidirectional layout | Composition, mirrored navigation and long labels |

Integrate what is already available before writing another daemon. Keep the desktop usable if optional services fail. Document which provider is required and which can be absent.

## Integration work for F04

See [build instructions](DEVELOPMENT.md), the [first panel results](research/2026-12-18-panel.md) and [composition on the native GPU and Arch VM](research/2026-12-18-composition.md) for current coverage.

- Prefer the [dedicated test laptop](QUALITY.md) for native runs. Use an isolated Arch installation or VM for repeatable comparisons. Label the actual runtime and reserve physical display, power and suspend claims for hardware tests. Recheck both [startup paths](DEVELOPMENT.md) after changes to supervision.
- Keep the reusable [Rust window manager](../crates/evergreen-wm/src/main.rs) and the [panel](../crates/evergreen-panel/src/main.rs) in the same [Cargo workspace](../Cargo.toml). Connect to upstream River, track the test output and seat, bind [River layer shell](https://isaacfreund.com/docs/wayland/river-layer-shell-v1/) and handle focus and usable-area updates. Without that binding River may close the panel surface. Keep a safe exit path.
- Run one Iced panel on its own connection. Compare the usable rectangle before mapping it, with it anchored at the bottom and after closing it. Expect exactly one reservation and full restoration. Focus a test client, open a panel popup, type in its field and dismiss it with Escape. Verify focus returns to the client. Check fractional scaling and input methods. Record the adapter and dependency versions.
- The current [panel](../crates/evergreen-panel/Cargo.toml) uses `iced_exwlshell` 0.21.4 with Iced 0.14.0 for layer surfaces, output events and input. Its [event loop](../vendor/README.md) starts a new layer at the scale of a live layer on the same output until the compositor sends its own preference. See [B18](research/2026-12-20-menu-scale.md). Check both crates together on upgrades, including the known [text input diagnostic](research/2026-12-18-composition.md). [Decision 0003](decisions/0003-shell-platform.md) leaves adapter selection to engineering.
- Use the [manager-owned frames](research/2026-12-18-frames.md) when checking panel reconnection under [proposal 0005](decisions/0005-window-manager-and-shell.md).

## Subsequent integration

- Share a small set of Evergreen controls, spacing, type and focus treatments in the Cargo workspace. Grow them with the first actual consumers in [M1 and M2](../ROADMAP.md). Keep the control center, saved preferences and live state consistent even when a provider refuses a change.
- Check existing terminal and file manager integration before considering new applications. Verify default browser selection and multiple window handling through the [browser plan](COMPATIBILITY.md).
