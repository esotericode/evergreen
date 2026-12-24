# Temporary Wayland adapter fixes · B18, L16-W and L52

The [workspace](../Cargo.toml) substitutes local copies of two crates from the same project: **exwlshellev 0.21.4**, the Wayland event loop, and **iced_exwlshell 0.21.4**, which connects it to Iced. Iced and River are unmodified.

## exwlshellev

See the [first-frame measurements](../docs/research/2026-12-20-menu-scale.md).

- Source is the [crates.io archive](https://crates.io/api/v1/crates/exwlshellev/0.21.4/download), SHA-256 `0f546ff4f979f0e6ada7c629e650bafa450f17f2ea77a4c7d2b4f0987451ef13`. The [MIT notice](exwlshellev/LICENSE) comes from [upstream v0.21.4](https://github.com/waycrate/exwlshelleventloop/blob/v0.21.4/LICENSE).
- The copy contains the library sources and Cargo's normalized manifest, omitting the readme, example and example dependency. Compare the extracted archive's `src` directory with [these sources](exwlshellev/src) to audit the change. The import is a separate commit. Three source changes follow.
- **B18.** [push_shell](exwlshellev/src/lib.rs) initializes new layers with the scale of a live layer on the same output.
- **L16-W.** [Pointer entry](exwlshellev/src/seat.rs) also queues the entry coordinates as motion. The adapter drops the position in the Iced enter event and supplies one final cursor for a batch. A click immediately on entry can otherwise land at the next motion’s destination. The [panel](../crates/evergreen-panel/src/pointer.rs) replays positions in order for Start and the task strip. The extra event is local to the adapter. The Iced conversion uses only its position and pointer. Wayland enter has no timestamp.
- **L56.** A [held key](exwlshellev/src/lib.rs) repeats after the Wayland events that were read with its timer, and only if it is still down. Upstream runs the timer first, so a short press counts twice when the panel is busy at its release. The repeat is also marked as one. Upstream reports it as a new press.
- When updating the adapter, first try the upstream version without the override. Run the [scale regression](../crates/evergreen-panel/tests/support/scale.rs) and the [workspace arrow tests](../docs/DEVELOPMENT.md), including the rapid click on entry, and the [repeat test](../crates/evergreen-panel/tests/river.rs). Repeat the laptop checks. Retire each fix independently when its regression passes without it. Once all pass upstream, remove the local copy, Cargo override and workspace exclusion, CI copy step and vendored path attribute. Regenerate the relevant lock entry. Keep the regression test.

## iced_exwlshell

See the [measurements](../docs/research/2026-12-24-panel-work.md).

- Source is the [crates.io archive](https://crates.io/api/v1/crates/iced_exwlshell/0.21.4/download), SHA-256 `6e6d1a09bfec923b3e34ae898982aca394367629ba438f5556793a029a28dc3b`. The MIT notice is the same as above. The copy leaves out the test and its dependencies. The import is a separate commit. One source change follows.
- **L52.** [handle_refresh_event](iced_exwlshell/src/window.rs) notes the size that a new surface was created with. Iced has already configured the surface for it. Upstream configures it again right away, which creates a second swapchain on the GPU and doubles the questions to the compositor.
- When updating, look for this in the upstream version first. A Wayland log of the panel shows one `create_params` group per buffer of a new menu if it is fixed, and two if not. Then remove the copy, its override, the workspace exclusion and the vendored path attribute.
