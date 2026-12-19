# F04 · Menu composition and Arch reference run

**2026-12-18** · [Build and run](../DEVELOPMENT.md) · [First panel results](2026-12-18-panel.md) · [Status](../../STATUS.md)

Clearing a search with Escape used to leave the menu open with no focused text field. The next query went nowhere. Both plain typing and Korean composition reproduced the problem on the laptop. The [panel](../../crates/evergreen-panel/src/main.rs) now returns focus to search when it clears the filter. Escape on an empty filter still closes the menu.

## How to repeat

Use the [development guide](../DEVELOPMENT.md) with the changes following `547afbf`. The Cargo lockfile and the [first panel versions](2026-12-18-panel.md) are unchanged. Tests added Fcitx 5.1.25-1, fcitx5-hangul 5.1.11-1 and libhangul 0.2.0-1. The [test profile](../../crates/evergreen-panel/tests/fixtures/fcitx5-profile) uses a US keyboard layout and the Hangul engine. Each test creates a temporary home, bus and headless River. Use only that session for the synthetic pointer, keyboard and test client.

| Run | Setup | Command from the checkout |
|---|---|---|
| Native | CachyOS 7.3.9, Intel Meteor Lake, Mesa 26.3.2, River GLES2 and Iced wgpu with Vulkan | `EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-f04` |
| Reference | Disposable Arch Linux x86_64 VM, kernel 7.3.9-arch1-1, River Pixman and Iced tiny-skia | `./scripts/check-f04` inside the guest |
| Comparison | [Arch container](2026-12-18-arch-environment.md) sharing the native kernel, same software renderers | `./scripts/check-f04` inside the container |

The VM ran under QEMU 11.1.4 with KVM, six virtual CPUs and 8 GiB RAM. It booted the Arch kernel with an in-memory Arch userspace and a separate temporary build directory. No host disk, personal display, input device or network was attached. An unprivileged guest user built the workspace from scratch with cached crates, stable Rust 1.100.1, `CARGO_NET_OFFLINE=true` and `CARGO_PROFILE_DEV_DEBUG=0`. Early setup attempts needed extra temporary build space and executable permissions for the guest test tools. This exercises the guest kernel and user processes. Login, system service integration and package installation remain separate checks.

## Results

Formatting, Clippy with warnings denied, the locked build, six unit tests and both live tests passed on all three paths. With the final two-opening test, both live cases passed six consecutive runs natively, four in the container and four in the VM. In a fresh VM, the composition test passed ten more runs using binaries built in the Arch container.

An earlier single-opening VM run after the focus change reported only one filter clear for two queries. The final test checks each opening independently, counts all key presses reaching the client and uses a consistent interval between keys. The failure did not recur. Its cause remains unknown. If it returns, compare the event order around the first Escape before changing the keyboard timing.

## Observations

The [River tests](../../crates/evergreen-panel/tests/river.rs) start with a focused client at 1280 × 720. The bottom panel reserves 44 logical pixels. The available rectangle changes to 1280 × 676 and then 1024 × 532 at 125%. Opening and closing the menu leaves that rectangle unchanged. Stopping the panel restores 1024 × 576.

| Action | Result |
|---|---|
| Open the menu and type with Fcitx absent | The filter accepts a query. Escape clears it. A second query works immediately. |
| Start Fcitx and compose a consonant, then press Backspace | The unfinished text clears before an edit reaches the filter. |
| Compose a syllable and press Return | The menu accepts the committed text. Escape clears the filter and composition works again. |
| Clear and dismiss with Escape, then type a final key | The client receives just that last key. The virtual keyboard stays connected across dismissal. |
| Reopen the menu on the same seat | Both tests repeat the full input sequence on the new surface and return focus again. |

In a separate native preview, River identified the Intel GLES2 renderer and the panel's i915 counter showed render activity. The unfinished syllable appeared underlined in the field with menu entries still visible. Committing it changed the results to **No matches**. Only the private virtual output was inspected. The panel trace uses event names and omits text.

## Limits and follow-up

River 0.5.2 logs `inactive text input tried to commit an update` on dismissal with Fcitx active. In a private protocol check, the panel destroyed the menu surface, received a text input leave event, then sent disable and commit. The leave handler in `exwlshellev 0.21.4` sends that pair. The diagnostic remains visible. The client regained focus and composition worked on reopening. Retest with the next adapter or River update and before M1 session integration. Keep the current versions under test and avoid patching River.

The display and input devices were virtual in all three runs. Only the native run exercised the laptop GPU. After M1 provides safe exit and recovery, repeat with a [dedicated physical session](../QUALITY.md), real input devices and a connected display. These checks cover a transient layer and one input engine. XDG popup grabs, other input methods, latency and power remain unverified.
