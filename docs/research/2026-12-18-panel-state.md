# S05 · Activating windows and recovering the panel

**2026-12-18 · M1.** A private session can now show the manager's windows, focus a chosen one and rebuild the buttons after panel loss. See the [protocol](../ARCHITECTURE.md), [test setup](../DEVELOPMENT.md) and [proposal 0005](../decisions/0005-window-manager-and-shell.md).

## Reproduce the checks

Use a disposable session as an ordinary user. Choose the host's render node or omit the variable for software rendering. Install the extra test dependencies in the development guide before using the optional flags.

```sh
export EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-f01 --sandbox
```

- [Protocol tests](../../crates/evergreen-state/src/lib.rs) exercise descriptor passing, close-on-exec, bad headers, frame bounds, truncated bodies, unexpected command fields and ordered revisions. A gap needs a new snapshot. An update alone cannot initialize a panel. Different handles may carry identical titles. Diagnostics omit the labels.
- [Launcher test](../../crates/evergreen-session/tests/private.rs) checks the foreground shell's descriptors before starting two identically titled `wev` windows. Standard input points to `/dev/null` and no socket is inherited. Click each task and check the destination of the typed key. Pause only the test launcher, terminate its panel, close the second window and type in the first. Resume the launcher and check the replacement snapshot, one visible task and a working click. The test always resumes the launcher on unwinding.
- [Manager test](../../crates/evergreen-panel/tests/support/state.rs) connects a controlled peer in place of the panel. An obsolete revision cannot redirect typing. A current request can. Stop reading replies while submitting requests from a wrong generation until writes stall. Alt+F4 still closes the focused window and its survivor gets input. The supervisor can replace the blocked peer. The new connection rejects a previous generation and a closed handle with the current revision, then accepts the survivor.

An early launcher test sometimes clicked before the buttons appeared. Receipt of a packet only established that the reader had parsed it. The test now waits for the active and inactive fills on the private display and checks that the second slot clears after restart. Six consecutive targeted GPU runs passed after that change.

## Results

Rust 1.100.1 and River 0.5.2. Formatting, Clippy with warnings denied, locked builds and 31 unit tests passed. The five panel tests in the session script also belong to the full panel suite. Count them once.

| Environment | Live session | Live panel | Permissions |
|---|---|---|---|
| Native CachyOS 7.3.9-1-cachyos, Intel Meteor Lake, Mesa 26.3.2 | 12 including GTK | 14 | 1 with Bubblewrap |
| Rootless Arch container, Pixman and tiny-skia | 10 | 14 | 1 |
| Clean offline Arch VM on KVM, Linux 7.3.9-arch1-1, Pixman and tiny-skia | 10 | 14 plus three more full passes | 1 |

The clean VM returned `EVERGREEN_GUEST_RESULT=0` and its wrapper exited successfully. The laptop also passed the extended session script with software rendering. The [input method diagnostic](2026-12-18-composition.md) is still present.

## Applications on the laptop GPU

In a fresh private home and bus at each scale, open an offline, separate Firefox 162.0.1 profile and a synthetic text file in KWrite 26.12.0. Follow the [S04 placement checks](2026-12-18-frames.md). Arrange them side by side, then select Firefox and KWrite in that order using the virtual pointer on the test socket. Check for a new Wayland keyboard enter event in the corresponding application after each click. Inspect the captured display for labels and the active outline. Close the applications with Alt+F4 and check session cleanup. Keep client traces private.

Both applications received focus at 1× and 1.25×. A further 1× run terminated only the launcher's panel with both windows open. The replacement reported both windows in the first snapshot, with KWrite focused. Both task clicks succeeded again. All three sessions exited cleanly. The i915 render counters showed work for River and the panel. The display and input were virtual. River logged three, two and three frame timeouts respectively in these final runs. The [Firefox follow-up](2026-12-18-frames.md) remains open.

## Scope

The initial [buttons](../../crates/evergreen-panel/src/tasks.rs) show placed windows in creation order on one output. Titles are clipped to fit. The basic row scrolls horizontally. A parented window can have its own button. M2 still needs full task eligibility, dialog handling, minimization, icons, reordering, keyboard controls and overflow behavior. A current activation can be rejected if another state change wins the race. No action is replayed.

The launcher still stops the private session on manager loss. Replacing the manager and measuring costs with many active windows are separate M1 work. No dedicated seat was available for hardware input or display scanout. Google Chrome was unavailable. Lock transitions, multiple seats, XWayland and [browser release checks](../COMPATIBILITY.md) remain unverified.
