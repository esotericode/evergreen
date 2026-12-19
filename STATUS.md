# Current status and handoff

**2026-12-18 · M0 · Verify the River, Rust and Iced integration**

**F04 partial.** The [Rust manager and Iced panel](docs/research/2026-12-18-panel.md) passed the reservation, keyboard and focus checks on the native Intel GPU and in the Arch container with virtual displays. Physical input, input methods and a disposable Arch reference run remain open. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed.

## Settled direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live TOML settings, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. Native Q3 checks remain pending.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| F01 | Source checked, live cases pending | Test native, sandboxed and portal access in isolation. Run [browser activation](docs/COMPATIBILITY.md) when two workspaces and explicit focus are available. Repeat on Evergreen in M3. |
| F02 | Policy decided, limits unresolved | Never raise a guessed window. Test the [proposed recovery UI](docs/INTERACTIONS.md) and track permission limits separately. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | First integration passed | Test composition, repeat on the Arch reference system and retain hardware limits. Title bars are M1. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md). From this checkout on the prepared laptop, run `../evergreen-dev/test-f04` first and `../evergreen-dev/test-f04 --arch` for comparison. Expect six unit tests and a passing `panel_reservation_and_focus` test.

Next, test a real input method in the private session. In the [panel](crates/evergreen-panel/src/main.rs) check preedit, commit, cancellation and Escape focus return to the test client. Keep typed data out of logs. Repeat on a disposable Arch installation or VM. Save the versions, results and limitations under `docs/research/` and update this page and the [log](docs/tracking/LOG.md).

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
