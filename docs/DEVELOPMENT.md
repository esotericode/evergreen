# Building and testing Evergreen

[Status](../STATUS.md) · [Architecture](ARCHITECTURE.md) · [Testing preference](QUALITY.md) · [F04 results](research/2026-12-18-panel.md)

The first two binaries are [evergreen-wm](../crates/evergreen-wm/src/main.rs) and [evergreen-panel](../crates/evergreen-panel/src/main.rs). Use a private River session for development. The manager currently centers clients on one output and the panel provides a clock and a small menu. There is no complete login session or task list yet.

## Build

Use the latest stable Rust with rustup, rustfmt and Clippy. The initial Arch environment includes `base-devel`, `pkgconf`, `wayland`, `libxkbcommon`, `fontconfig`, a usable font such as `ttf-dejavu`, and the graphics drivers for the host. The desktop sources use a single [Cargo workspace](../Cargo.toml). From the checkout, run

```sh
rustc +stable -Vv
cargo +stable -V
cargo +stable build --workspace --locked
cargo +stable test --workspace --locked
```

The ordinary test command runs the unit tests. It reports the live River test as ignored by design. Use the check below to run it explicitly. For smaller local builds, set `CARGO_PROFILE_DEV_DEBUG=0` before building. Keep debug information when investigating crashes.

## Run the private integration test

Prefer a native build and the real GPU. Use the render node for the intended GPU, with GLES2 and a working Vulkan driver. The example assumes the first render node on the prepared laptop. Install upstream River with its window management protocol, D-Bus, `wlr-randr`, `wev`, `wtype` and `stdbuf` from coreutils. The [test](../crates/evergreen-panel/tests/river.rs) uses synthetic input exclusively in its own session.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-f04
```

Run `./scripts/check-f04` without the variable to compare Pixman and tiny-skia. On the prepared laptop the local wrappers are `../evergreen-dev/test-f04` and `../evergreen-dev/test-f04 --arch` respectively. They supply the tools and caches for this checkout. The [script](../scripts/check-f04) itself has no dependency on those wrappers.

The script checks formatting and Clippy, builds both binaries, runs the unit tests and explicitly runs the integration test. It should end with `panel_reservation_and_focus ... ok`. The test starts its own headless River, with a private runtime directory, temporary home and D-Bus session. It finds the socket inside that directory and clears inherited display variables before launching clients. The test uses a virtual output even when the renderer is hardware accelerated. Child processes are stopped on normal return or test failure. No display manager configuration is needed.

## What to look for

The panel should reserve 44 logical pixels at both scales. A click on Evergreen opens a transient menu. Typing filters its entries in memory. Escape clears a nonempty filter, then a second Escape dismisses the menu and returns focus. Type `exit` in the menu and press Enter for a normal panel exit. The automated test also exercises abrupt panel loss. The work area must return to its original size.

For a hardware claim, verify actual GPU activity independently of the requested backend. Use the [dedicated physical session plan](QUALITY.md) before claiming display scanout, input or power support. Avoid using the development binaries as a daily login session.

## Protocol sources

The [window management](../crates/evergreen-wm/protocols/river-window-management-v1.xml) and [layer shell](../crates/evergreen-wm/protocols/river-layer-shell-v1.xml) descriptions are unmodified files from the Arch `river 0.5.2-1` package under `usr/share/river-protocols/stable/`. Each carries its upstream MIT notice. [wayland-scanner bindings](../crates/evergreen-wm/src/protocol.rs) are generated during compilation. Review protocol version changes and rerun the integration checks when updating the files.
