# F01 · River client permissions and screen sharing

**2026-12-18 · Partial** · [Run the tests](../DEVELOPMENT.md) · [Interface versions](2026-12-18-river-context.csv) · [Trust boundaries](../SECURITY.md)

An ordinary client captured the synthetic display and sent a key without using a portal. With a Wayland security context, the same tools reported missing protocols. A restricted window still displayed content and accepted normal input. A separate ScreenCast test verified cancellation, a selected stream and teardown. **A portal indicator can only describe shares that pass through the portal.**

## Baseline and setup

Working tree after `7fdbef1`, stable Rust 1.100.1, wayland-client 0.31.15, wayland-protocols 0.32.13, River 0.5.2-1, wlroots 0.20.3, Grim 1.5.0, wev 1.1.0 and wtype 0.4. Each run used the Evergreen manager, disposable homes, private buses, synthetic windows and virtual input. No physical seat or personal application was involved.

- **Native first.** CachyOS 7.3.9, Intel Meteor Lake, i915, Mesa 26.3.2 and River GLES2. The River process showed positive i915 render time on the selected render node in three ordinary test runs and three runs with Bubblewrap 0.13.1.
- **Arch comparison.** Pixman on the [Arch container](2026-12-18-arch-environment.md) and the [disposable VM](2026-12-18-composition.md). The container ran the comparison three times. The VM rebuilt the project with its own Arch 7.3.9 kernel.
- **Version check.** The newest stable tag returned by `git ls-remote https://codeberg.org/river/river.git HEAD 'refs/tags/v*'` was still v0.5.2, peeled to `872d9a4`. Compared with the [prior source review](2026-12-17-integration.md), development HEAD `2ea74a2d8263030ea6df2d774e5967ffbab72d19` had identical `river/Server.zig`. The manager XML gained lock and unlock focus guidance. Only the release ran here.

## Direct clients

The [test](../../crates/evergreen-panel/tests/permissions.rs) opens an ordinary connection and registers a second listening socket with `wp_security_context_manager_v1`. The test identity is synthetic. It records the interface names and versions for each connection. The optional Bubblewrap run exposes only the restricted display socket to wev, Grim and wtype. Each process checks that the ordinary socket path is absent. The registry comparison itself takes place outside Bubblewrap.

| Case and expected result | Observation | Confidence and limit |
|---|---|---|
| Ordinary registry matches the [previous release run](wayland-interfaces.csv) | All 58 GLES2 and 56 Pixman names and versions matched. | High for these builds. Presence alone says nothing about a successful request. |
| Context retains normal desktop protocols and filters privileged ones | 31 GLES2 and 29 Pixman interfaces remained. Both lost the same 27. DMA-BUF and explicit sync accounted for the two renderer differences. | High for the [recorded lists](2026-12-18-river-context.csv). Blank cells mean absent. |
| Ordinary capture can observe the restricted window | Grim returned a full 1280 × 720 PPM. The pixels changed after the restricted wev window appeared. Frames stayed in memory. | High for this output. A context on the window does not hide it from ordinary capture. |
| Context clients cannot use the same direct capture and keyboard tools | Grim and wtype each exited with status 1 and their specific unsupported-protocol message. No image or corresponding key reached the receiver. | High for these client paths, including the Bubblewrap repeat. No claim about every capture or input route. |
| Ordinary input reaches the focused restricted client | wev received the synthetic key from ordinary wtype. The normal window path remained usable. | High for virtual keyboard delivery. Virtual pointer and clipboard checks here cover registry visibility only. |
| Closing the listener stops new admissions | A new connection was refused. The existing connection completed another round trip and the window received a second key. | High. Closing admission did not disconnect an existing window. |

The test does not install a sandbox policy or establish what Flatpak, X11 or every application can access. The Bubblewrap check covers a lab mount layout. Apply the [security checklist](../SECURITY.md) independently to each supported launcher.

## Portal experiment on the native GPU

A separate local probe used xdg-desktop-portal 1.22.2, xdg-desktop-portal-wlr 0.8.4, PipeWire 1.6.12, WirePlumber 0.5.21 and GStreamer 1.28.10. This was an experiment with one backend. Provider selection remains open.

On the prepared machine, build the workspace first, then run `../evergreen-dev/test-portal`. The machine-specific launcher and probe live beside the checkout. To repeat elsewhere, use a disposable compositor with two virtual outputs. Start a private bus, PipeWire, WirePlumber and the portal services in an isolated environment with the test display socket and GPU render node. Keep physical input, cameras, audio devices and personal services outside. Use a temporary portal configuration selecting the wlr backend for ScreenCast and a scripted chooser. Only synthetic content belongs in this session.

The probe used a green 1280 × 720 first output and a dark red 640 × 480 second output. A disposable client generated redraws. It requested a single monitor with persistence disabled, first cancelling and then returning the first output from the chooser. It opened the PipeWire remote returned by the portal and sampled a pixel in memory. The requester shared the isolated service environment. This checks a mediated request independently of the direct client sandbox.

| Case and expected result | Observation in three fresh runs | Confidence and limit |
|---|---|---|
| Cancel source selection | `SelectSources` returned 1, with no stream. | High for scripted cancellation. No human consent UI was tested. |
| Retry with the selected display | `Start` returned one stream. GStreamer received a 1280 × 720 frame matching the first output's test color. | High for this sample. Window selection and persistent grants remain open. |
| Call `Session.Close` while streaming | The consumer stopped, the PipeWire node disappeared and another `OpenPipeWireRemote` for that session returned `AccessDenied`. | High for requester-initiated close. User-initiated stop in Evergreen remains untested. |
| Disconnect the requesting D-Bus client in a separate run | The active consumer stopped and the stream node disappeared. | High for disconnect. Service crash recovery remains open. |

**Setup failures.** With no GPU render node in the service environment, the wlr backend exited with a segmentation fault on start. With the render node and read-only device metadata available, the stream started. A static scene produced no sample in six seconds. Generating redraws made the frame check repeatable. These observations do not establish the cause of either failure. The document portal could not mount without FUSE. This run provides no file portal evidence.

## Open cases for F02 and later milestones

| Case | State and prerequisite | Retest |
|---|---|---|
| A1 Google Chrome and A2 Firefox link activation | Blocked. The current manager has neither two workspaces nor explicit task selection. No capable replacement is configured in the test setup. | M3. Run the [two-window case](../COMPATIBILITY.md) separately in each browser. Record delivery, visibility, focus, attention and manual recovery. |
| Sandboxed application and real consent | Partial. Select a supported application sandbox, an interactive provider and the Evergreen sharing indicator. | M4. Test an actual application with restricted socket access, allow, deny, stop, retry, source loss and provider restart. Check browser and site consent separately. |
| Portal-mediated input | Unavailable. The tested wlr backend declared Screenshot and ScreenCast, with no RemoteDesktop interface. | M4. Select a compatible mediated input provider before testing scoped control, cancellation and revocation. Leave control unavailable when the provider is missing. |
