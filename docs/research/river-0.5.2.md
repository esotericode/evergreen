# River 0.5.2 evaluation

**Baseline from 2026-12-17** · [Compositor decision](../decisions/0001-compositor.md) · [Observed interface versions](wayland-interfaces.csv)

This is a historical record from before Evergreen implementation. It identifies promising paths and unresolved tradeoffs. Keep the versions fixed here. Link later measurements in a new dated report.

## Setup and confidence

The evaluation used an isolated Fedora 45 environment, the Arch River 0.5.2 package, wlroots 0.20.2 and two virtual 1280 × 720 outputs. A disposable C manager exercised River's public interfaces. Pixman, GLES2 and Vulkan were tested in separate runs. The comparator sessions used KWin 6.8.4 in virtual mode and Mutter 51.2 headless with its default plugin. Only River received application tests.

The linked CSV contains the union of 96 interface names from five `wayland-info` snapshots. Cells give advertised versions. A blank means the interface was absent for that connection in that configuration. The snapshots describe compositor sessions without full Plasma or GNOME Shell. A listed interface does not guarantee usable behavior.

This summary publishes the version comparison and selected observations. See the [follow-up check](2026-12-17-integration.md) for the synthetic activation trace, reservation values and capture digest. The original disposable probes, full machine logs and screenshots are outside the repository. Treat the steps below as a test description. Record new commands and retain safe, reproducible fixtures for future runs.

## Observed behavior

| Test performed | Result and limit |
|---|---|
| Kill the external manager with Zenity, KDialog and Xmessage open, then start a replacement | All three windows retained their identifiers. Full-output captures matched pixel for pixel. River remained alive. Workspace history, compositor recovery and session restoration were outside this test. |
| Start two terminals under a manager bound to protocol version 4, then replace the manager with one bound to version 6 | The same two identifiers survived on each renderer. Both bindings ran against the same release and test program. This did not exercise a River upgrade. |
| Reserve 30 logical pixels above and 34 below with two Waybar panels | Usable area was 1280 × 656 at 100% and 1024 × 512 at 125%. Disabling and restoring the scaled output restored the reservations. The two bars were test fixtures. Evergreen's default is one bottom bar. |
| Capture one terminal by identifier, then a full virtual output with Grim | Both worked. Two overlapping, same-size outputs yielded identical images. Hardware cloning and browser screen sharing remain untested. |
| Compare renderer capabilities | DMA-BUF and explicit sync appeared with GLES2 and Vulkan. Only Vulkan exposed the color manager. The renderer logged an experimental warning. No HDR output or latency claim follows. |

## Two questions that affect selection

### Activating an existing window

With two Wayland connections, the target opened first. The source took focus. A simulated button press on the source generated a serial and a token. The target submitted that token. The source remained active and the target stayed inactive.

A compositor may decline individual requests under the [activation protocol](https://wayland.app/protocols/xdg-activation-v1). The stronger evidence is the [release handler](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/river/Server.zig#L514-L525). Its ordinary window branch takes no action. The [development snapshot](https://github.com/riverwm/river/blob/1f036898f232acdd88b7139e4bd80269ac9447cf/river/Server.zig#L521-L532) showed the same gap.

An Evergreen task button can request focus for a specific known window. An unrelated application asking to reveal an existing browser window is a different path. The manager lacks the forwarded target request in this release. App IDs cannot distinguish multiple windows reliably.

### Who can see or control the desktop

A regular client captured the synthetic desktop without a portal prompt. The test pointer also delivered input. River's [global filter](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/river/Server.zig#L303-L410) restricts privileged interfaces for clients identified through a [security context](https://wayland.app/protocols/security-context-v1). Ordinary native connections can see a broader set.

The sandbox behavior was inferred from code. A full permission and revocation flow still needs testing. A portal can provide consent for its own clients. Requiring every client to use it would need enforcement elsewhere.

## Shared omissions

Nine interfaces appeared on both comparator sessions and on none of the River runs. The impact column describes risks to verify in applications.

| Interface | Possible impact or fallback |
|---|---|
| `xdg_wm_dialog_v1` | Explicit modality hints unavailable. Check dialogs, focus restoration and toolkit fallbacks. |
| `xdg_toplevel_drag_manager_v1` | Seamless tab detachment during one drag may degrade. Test browser and IDE workflows. |
| `zwp_keyboard_shortcuts_inhibit_manager_v1` | VM and remote viewers cannot use this request. A deliberate pass-through mode could help. |
| `xdg_session_manager_v1` | Standard cooperative session restoration unavailable. Relaunch alone cannot recover document state. |
| `xdg_toplevel_tag_manager_v1` | Persistent window matching is harder across launches. |
| `wp_fifo_manager_v1` | An application timing constraint is unavailable. Measure actual pacing. |
| `wp_pointer_warp_v1` | Some specialist tools may lack requested pointer relocation. |
| `xdg_system_bell_v1` | Standard bell requests unavailable. Check visual alert alternatives. |
| `ext_background_effect_manager_v1` | Blur requests unavailable. Low impact for opaque surfaces. |

River exposed XDG Shell version 5, KWin version 6 and Mutter version 7. A version 5 binding lacks the suspended hint introduced in [version 6](https://wayland.app/protocols/xdg-shell). Test idle consumption independently.

## Other limits and useful sources

- The [manager protocol](https://github.com/riverwm/river/blob/v0.5.2/protocol/river-window-management-v1.xml) controls geometry, stacking and focus. Check the feasibility of low-latency full-screen zoom and color filters before promising them.
- The [touch interface](https://github.com/riverwm/river/blob/v0.5.2/protocol/river-touch-gestures-v1.xml#L26-L42) covers touchscreens. The [touchpad path](https://github.com/riverwm/river/blob/v0.5.2/river/Seat.zig#L503-L526) routes gestures to pointer clients. Global continuous workspace gestures need separate evaluation.
- [Window identifiers](https://github.com/riverwm/river/blob/v0.5.2/river/Window.zig#L425-L469) help recovery. [Window capture](https://github.com/riverwm/river/blob/v0.5.2/river/Server.zig#L563-L585) makes previews plausible. The [development workspace bridge](https://github.com/riverwm/river/blob/1f036898f232acdd88b7139e4bd80269ac9447cf/protocol/river-workspace-v1.xml) was inspected only.
- The [output state path](https://github.com/riverwm/river/blob/v0.5.2/river/Output.zig#L39-L126) needs comparison with the intended calibration and HDR workflow. [Tablet pad handling](https://github.com/riverwm/river/blob/v0.5.2/river/Seat.zig#L1398-L1432) has explicit omissions.

Accessibility, document-portal and PipeWire connections produced warnings. XWayland logged errors during shutdown. No pass was recorded for these integrations. Physical displays, battery, assistive technology, real calls, suspend, production stability, actual speed and the full login session remain open.
