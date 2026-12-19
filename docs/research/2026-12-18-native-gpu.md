# F04 · Native Intel GPU checks

**2026-12-18 · Development environment passed, F04 partial** · [Quality plan](../QUALITY.md) · [Arch comparison](2026-12-18-arch-environment.md)

The host ran River and two Rust probes directly on CachyOS. The laptop's Intel GPU rendered both River frames and a separate offscreen Iced widget. Displays were virtual. No Evergreen manager or panel ran.

## Repeat on the prepared laptop

From the checkout, run `../evergreen-dev/check-gpu` first. Expect a Mesa Intel renderer, increasing i915 counters for River and Iced, and a final `PASS`. Use `../evergreen-dev/check` for the isolated Arch software-rendering comparison. Both runners and the locked probe projects are local tools outside Git.

For a specific trusted client, use `../evergreen-dev/native with-river-gpu wlr-randr`, replacing `wlr-randr` with the command to test. Native commands have the host user's permissions. The launcher creates a temporary home, private runtime directory and D-Bus session. It clears display variables and the River helper verifies the new socket. Only synthetic data belongs here. The helper stops its own compositor on exit.

## Method

- Checkout `3bddedb` with local documentation changes. Native x86_64 builds used stable Rust and Cargo 1.100.1, host GCC 16.2.1 and a separate target directory. Both probes passed formatting, frozen Clippy with warnings denied and frozen builds.
- CachyOS kernel 7.3.9, Intel Meteor Lake graphics, i915, host Mesa and vulkan-intel 26.3.2. The host loaded the verified Arch River 0.5.2 and wlroots 0.20.3 binaries with local libseat, libliftoff and libxcb-errors. It used the host graphics libraries. The native runs used no container.
- Ran `river -no-xwayland -log-level info -c true` with `WLR_BACKENDS=headless`, `WLR_HEADLESS_OUTPUTS=2`, `WLR_RENDERER=gles2` and `WLR_RENDER_DRM_DEVICE` set to the Intel render node. Checked the renderer string and the process's DRM render counters in `/proc`, counting each client ID once. The check fails if Intel hardware activity cannot be verified.
- Used `wlr-randr` to match the laptop panel's 1920 × 1200 mode on the first virtual output. Waited for `wayland-info` to report the expected logical layout. Read a full frame from that private output into memory with `grim` at each scale and checked its dimensions and payload length. No capture was saved.
- The Rust client completed a Wayland round trip. Separately, Iced 0.14.0 with wgpu 27.0.1 and the host Intel Vulkan driver drew a labeled button at each requested scale. Checked the fill, background outside both edges, visible text, pixel count and advancing per-process i915 render counter. The widget rendered offscreen. Its pixels did not travel through River.

## Results

Three consecutive complete runs passed. River identified `Mesa Intel(R) Graphics (MTL)`. Both processes showed GPU work during their checks. Counters establish activity only. They do not measure user-visible latency.

| Scale | Primary logical size | Offscreen button in pixels | Second virtual output |
|---|---|---|---|
| 100% | 1920 × 1200 | 160 × 40 | 1280 × 720 at 100% |
| 125% | 1536 × 960 | 200 × 50 | Disabled after verifying both outputs. Primary remained reachable. |
| 150% | 1280 × 800 | 240 × 60 | Re-enabled at 100% beside the primary. |

The runner rejected an inherited display. Separate client runs returned 0 and 27 as requested and cleaned up their temporary sessions. The Arch comparison also passed.

## Remaining evidence

Exercise the [F04 manager and panel](../ARCHITECTURE.md) on this path once implemented. Verify the live surface, reservations, popup input and focus return. Repeat on a disposable Arch reference installation. Use a dedicated physical session for display scanout, real keyboard and touchpad behavior, cable changes, suspend and power tests. No physical-device or performance claim follows from these checks.
