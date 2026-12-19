# Current status and handoff

**2026-12-18 · M0 · Verify the River, Rust and Iced integration**

**F04 integration verified with a known diagnostic.** The [manager and panel](docs/research/2026-12-18-panel.md) passed the [composition and focus checks](docs/research/2026-12-18-composition.md) on the laptop GPU and in a disposable Arch VM. Escape now clears the filter without losing search focus. River logs an inactive text input update on dismissal with Fcitx. Reopening works. One earlier VM assertion failed and has not recurred. All displays and input devices were virtual. M0 remains open.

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
| F04 | Private integration passed | Retest the dismissal diagnostic on adapter or River updates. Physical seat testing follows M1 exit and recovery. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md). On the prepared laptop run `../evergreen-dev/test-f04` first. Use `../evergreen-dev/test-vm` for the Arch reference and `../evergreen-dev/test-f04 --arch` for a container comparison. Expect six unit tests and both live River tests to pass. If the missed clear recurs, compare the panel's event markers across both menu openings without logging text.

**Next ready work · F01.** In a new disposable River session, compare the interfaces advertised to an ordinary client and a client with a security context. Start with [the earlier results](docs/research/river-0.5.2.md) and [trust boundaries](docs/SECURITY.md). Record the two lists and distinguish protocol visibility from actual capture or input results. Record prerequisites and retest milestones for blocked cases. Keep portal and browser checks separate. Update this page and the [log](docs/tracking/LOG.md).

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
