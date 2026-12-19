# F04 · Arch development environment

**2026-12-18 · Partial** · [Status](../../STATUS.md) · [Integration plan](../ARCHITECTURE.md)

The development tools and a private headless River session passed their smoke checks. This run used the checkout at `3bddedb` with a separate local build probe. Evergreen has no desktop sources yet.

## Environment

A rootless Bubblewrap 0.13.1 container ran Arch Linux x86_64 packages on a CachyOS 7.3.9 kernel. The host disallowed privilege elevation. The final guest used Arch's package manager and verified the signatures on all 248 packages. The guest is a build environment. It skips system service hooks and package install scripts. Single-user mappings do not preserve privileged helpers' capabilities or secondary group ownership. No system bus, login manager or hardware session was exercised.

| Component | Versions tested |
|---|---|
| Compositor and libraries | River 0.5.2-1, wlroots0.20 0.20.3-1, Wayland 1.26.0-1, wayland-protocols 1.50-1, libxkbcommon 1.13.3-1 |
| Utilities | wayland-utils 1.3.0-1, wlr-randr 0.5.0-1, D-Bus 1.16.6-1 |
| Build | rustup 1.29.4-1, stable rustc 1.100.1 (20ddd0171), Cargo 1.100.1 (3acc79c0c), rustfmt, Clippy, rust-analyzer and rust-src |
| Probe dependencies | Iced 0.14.0 with Wayland, tiny-skia and thread-pool, iced_exwlshell 0.21.4 with macros, wayland-client 0.31.15 |

## Repeat on the prepared machine

The `evergreen-dev` folder beside the checkout holds the local tools, probe, lockfile and package cache. They are outside Git. From the checkout, run the following commands.

```sh
../evergreen-dev/check
../evergreen-dev/dev with-river wlr-randr
```

The first command should end in `PASS`. The second should list one active headless output and exit. Each invocation gets a temporary home, runtime directory and D-Bus session. The checkout is read-only by default. Toolchain and build caches persist. Use `../evergreen-dev/dev --write` for a shell with checkout edits enabled and `--online` only when network access is needed.

## Method and observations

- Checked `pacman -Dk`, `pacman -Q river`, `rustc +stable -Vv` and `cargo +stable -V`. Generated client headers with `wayland-scanner` from River's shipped window management and layer shell XML.
- Fetched locked dependencies, then ran `cargo +stable fmt --check`, `cargo +stable build --frozen` and `cargo +stable clippy --frozen --no-deps -- -D warnings` on the probe offline. It constructed an Iced button in memory and completed a Wayland round trip using the connection type re-exported by the candidate adapter.
- Started `river -no-xwayland -log-level warning -c true` with `WLR_BACKENDS=headless`, `WLR_RENDERER=pixman` and `WLR_HEADLESS_OUTPUTS=1` in a private session with no host display, input devices, GPU or network. The runner checked socket ownership and readiness before launching clients. `wayland-info` reported river_window_manager_v1 version 6, river_layer_shell_v1 version 1, zwlr_layer_shell_v1 version 4 and wl_seat version 9.
- Applied scales 1, 1.25 and 1 with `wlr-randr`. The logical output changed from 1280 × 720 to 1024 × 576 and back. An immediate query could show the previous size. The check waits for the expected geometry and repeats the client round trip at each step.
- Tested successful and failing child commands. The runner preserved exit codes 0 and 27, stopped its own compositor and left no River process or Wayland socket in the private session. It rejected a pre-set Wayland display.

## Next test

Start the [lasting manager and panel](../ARCHITECTURE.md) in a single Cargo workspace. Repeat in a disposable Arch installation or VM for reference results. No manager bound River layer shell, no Iced surface was mapped and no adapter was selected here. Verify the work area before, during and after panel display, popup typing, input methods, Escape focus return and fractional rendering. [Browser workflows](../COMPATIBILITY.md), permissions, physical display behavior and native performance remain untested.
