# Compatibility limits and recovery · F02

**2026-12-18 · M0 review** · [Current work](../STATUS.md) · [Decision register](decisions/README.md) · [Test cases](QUALITY.md)

Evergreen must keep work reachable. A link arriving in a browser, a window becoming visible and a user deliberately choosing a window are three separate outcomes. A successful share through a portal says nothing about which other applications can capture the display.

The maintainer chose [upstream River and explicit activation](decisions/0001-compositor.md), the [native client trust model](decisions/0003-shell-platform.md) and [Grove](decisions/0004-grove.md). The following assessment applies those decisions and the [product commitments](PRODUCT.md). Fallbacks and test priorities are engineering recommendations unless a decision says otherwise.

**Required** describes behavior to verify. **Accepted limitation** records a consequence of a settled choice. **Deferred** places a feature outside the initial scope. **Unresolved** marks an open question. Each retest belongs to the named milestone's implementation owner. None of these labels certifies a passing application or hardware test.

## Application access and permissions

[Direct client tests and portal experiment](research/2026-12-18-permissions.md) · [Trust policy](SECURITY.md)

| Area | Classification and impact | Fallback or reason to stop | Retest |
|---|---|---|---|
| Native capture and virtual input | **Accepted limitation.** An ordinary River client captured a restricted window and sent input without a portal. | Treat ordinary native software as trusted. Describe indicators and stop controls as applying only to mediated shares. Never promise a global block. | M1 and River upgrades. Run the direct and restricted F01 cases in a fresh session. |
| Sandbox isolation | **Required.** The test context hid 27 interfaces. Existing connections survived listener closure. A different launcher can expose different sockets. | Verify the launcher supplies a restricted connection and cannot reach the ordinary socket. Withhold a sandbox claim if either check fails. | M4. Test the selected sandbox with a packaged app, including direct attempts, disconnect and restart. |
| Consent and revocation | **Required.** Scripted cancellation, selected output, close and disconnect worked. No interactive provider has passed. | Start no share after cancellation. On loss of the selected source or provider, stop the session and require a fresh selection. Never switch to another display silently. | M4, Q9. Test the actual picker, user stop, source loss and backend restart in each browser. |
| Remote input and file access | **Unresolved.** The tested backend lacked RemoteDesktop. The lab lacked a document portal mount. | Keep mediated remote control unavailable without scoped consent. Report file portal failure without broadening file access. | M4. Select providers, enable a disposable document mount and test grant, deny, revoke, open, save and cancel. |
| Lock and suspend | **Required.** The panel tests exercise neither. | Stop a release if protected content can reappear before unlock. Never describe an unconfirmed lock as secure. | M4, Q9. Use a dedicated seat with recovery, hotplug, locker failure and suspend. |

## Focus, dialogs and displays

[Focus and display recovery results](research/2026-12-18-recovery.md) · [Browser plan](COMPATIBILITY.md) · [Interaction proposals](INTERACTIONS.md)

| Area | Classification and impact | Fallback or reason to stop | Retest |
|---|---|---|---|
| Existing browser and notification targets | **Required.** A [link on workspace 2](research/2026-12-20-workspace-attention.md) can open silently. River 0.5.2 exposed the same title event for a routine page update and for link delivery. | Dispatch once, preserve focus and never infer the recipient from an app ID or title. Keep the [taskbar and Super+T](INTERACTIONS.md) available for explicit selection. | M3, A1 and A2 reached both browsers with explicit selection. Visible attention remains open. M4 repeats for notifications. |
| Stale targets and panel loss | **Required.** A window opening under a menu could inherit typing when the previous target closed. | Return only to a surviving focus target. With no survivor, wait for a fresh selection or [new focus decision](decisions/0006-new-window-focus.md). Never transfer a stale action. | M1, Q10. [Panel recovery and stale requests](research/2026-12-18-panel-state.md) passed for two identically titled windows. [Manager replacement](research/2026-12-18-manager-recovery.md) rejected a reused handle and left focus clear after a window disappeared. Repeat with the full M2 taskbar. |
| Alt+Tab cancellation | **Unresolved.** [Windowed Firefox](research/2026-12-20-alt-tab.md) can open its menu bar on Alt release. The first page key then goes to the menu. | Press Escape again if the menu bar appears. Keep standalone Alt available to applications. | M3, Q5. Repeat by hand, check browser updates and review River's modifier handling before changing global shortcuts. |
| Blocking and orphan dialogs | **Required.** Selecting an owner resumed [GTK and KWrite prompts and browser file choosers](research/2026-12-20-dialog-stacking.md) on one output. A synthetic child stayed selectable after its parent unmapped. The [protocol baseline](research/river-0.5.2.md) lacks the explicit XDG dialog hint. | Use reliable parent relationships when available. Keep an orphan selectable. A hidden blocking prompt or an action that loses unsaved work fails the workflow. | M3, Q5–Q6. The [X11 save prompt](research/2026-12-20-xwayland-displays.md) stayed focused and kept its offset when the two windows fit together. [KWrite Save As](research/2026-12-20-save-as.md) survived loss of a virtual second output with the overwrite warning active. The [HTTP challenge](research/2026-12-20-browser-prompts.md) stayed inside each browser window. Repeat with physical input and a cable pull. |
| Display changes | **Required · Partial.** [Reordering and removing outputs](research/2026-12-20-display-changes.md) worked on virtual displays and with one built-in panel and a virtual neighbor. | Keep one bar and relocate affected families. [Manager replacement](research/2026-12-20-display-recovery.md) restored a prompt with its owner even when the secondary disappeared. | M3, Q6. [60 and 75 Hz modes](research/2026-12-20-save-as.md) included a virtual output. Repeat on two physical displays and with a dock. |
| Input methods | **Required.** [Hangul composition](research/2026-12-18-composition.md) worked with a dismissal diagnostic. | Preserve query and focus behavior. Treat lost edits or a failed reopen as regressions. | M1 and adapter updates. Repeat F04. Expand [coverage](QUALITY.md) for reported problems or new workflows. |

## Input, recovery and optional features

The [River baseline](research/river-0.5.2.md) records the missing protocols. A missing protocol identifies a test to run. It does not establish how a real application behaves.

| Area | Classification and impact | Fallback or reason to stop | Retest |
|---|---|---|---|
| Laptop pointing and scrolling | **Required.** [H01](research/2026-12-19-physical-console.md) opened the touchpad and logged discarded jumps. The complete gesture set remains unverified. | Exercise pointing, click, drag, secondary click and two-finger scrolling. Keep keyboard and menu alternatives. | Compare pointer behavior on the dedicated laptop with the same touchpad under another desktop. Repeat M3 dragging and snapping. |
| Global multi-finger gestures | **Deferred.** Client gesture support alone cannot establish a global workspace swipe. | Provide visible workspace controls and keyboard switching. No initial workflow should depend on swiping. | Revisit after M3 if a device or workload needs it and upstream can arbitrate gestures. |
| VM and remote-viewer shortcuts | **Partial.** [Remote Viewer over VNC](research/2026-12-20-viewer-shortcuts.md) and a [Linux console over SPICE](research/2026-12-20-m3-review.md) received remapped combinations. The guest may see bare modifiers. F11 can need a second press after a host restore. | Keep host shortcuts and use viewer mappings. Super+Down restored the viewer without changing focus. | M3, Q5. Check guest menus and typing with a guest window manager and physical input. |
| Browser tab dragging | **Required · Degraded.** [Both browsers](research/2026-12-20-browser-tabs.md) open a separate window on release. Reattaching the last tab in Chrome can leave the active window without keyboard input. | Snap after release. Minimize and restore Chrome to resume typing. Lost or unreachable tabs fail. | M3, A1 and A2. Retest live dragging and keyboard delivery on updates. Repeat across displays. |
| Restart and logout | **Required** for component recovery. **Deferred** for full cooperative session restore. Restart survival cannot establish restoration after logout. | Rebuild tasks from live windows. Respect app recovery prompts. Never promise restoration of unsaved state or automatically replay an action. | M1–M2, Q10. Private sessions can opt into one manager replacement with a [valid checkpoint, including an empty desktop](research/2026-12-19-recovery-review.md). The test console enables this for [one or two displays](research/2026-12-20-display-recovery.md). A second failure or compositor loss ends the private session. Revisit logout restore with cooperating applications and protocol support. |
| Rendering and specialist devices | **Deferred.** Blur, ornamental effects, advanced HDR, VR and specialist tablet features lack an initial target workload. | Keep opaque Grove surfaces, ordinary SDR and standard controls usable. Record device-specific limits. | Reopen with a target device, user workflow, upstream support and performance measurements after the core desktop works. |

## Choices for the maintainer

- **Background launches.** Keep the no-guessing rule. Decide whether manual recovery is acceptable if a browser still opens a link silently after M3 testing. The recommendation is to require a discoverable path to the right window before accepting that limitation.
- **Guest shortcuts.** Decide which guest combinations are essential once the M3 conflict list exists. Retain host control by default. Require a visible, reversible entry and exit path before adopting pass-through.
- **Optional features.** No change to the [roadmap](../ROADMAP.md) is assumed. Promote a gesture, full session restore or specialist feature only with a concrete workload and acceptance test.
