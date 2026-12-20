# H01 and B07-R · Physical testing, launch settings and focus

**2026-12-19 · M2 · Review of the [quick launch work](2026-12-19-quick-launch.md)**

## H01 · Dedicated console test

**Follow-up · [First physical runs](2026-12-19-physical-console.md).** The procedure below has since run on a dedicated laptop.

**Original preflight.** The development laptop has one seat and its built-in display is in use by the ordinary graphical login. This process has no dedicated text login and cannot provision an account. The launcher refused the non-console caller before starting River. The [preflight tests](../../crates/evergreen-session/src/console.rs) cover wrong user, remote login, graphical session, inactive VT, pseudo-terminal and root. Neither these checks nor GPU rendering on a headless output establishes physical behavior.

Use a separate, unprivileged test account on the laptop. Start with the built-in panel only. Use synthetic documents, no accounts, no private data and no existing test applications. The session has **no lock**. Close personal work or secure it before using another console. No display manager changes are required.

1. Follow [Build and test](../DEVELOPMENT.md) for the matching launcher, manager and panel. Provide River, Mesa, D-Bus, systemd-logind, `loginctl`, `wlr-randr`, GNU `timeout`, a terminal and a test editor. Run the headless smoke test first. Do not export a render node for the console run.
2. From an already active local text VT in the test account, verify access to a second text VT and the ability to return. Confirm the [private exit chord](../SECURITY.md) on the test build. Keep a way back independent of the panel and manager. Stop here if either path is unavailable.
3. From that test login, run the [wrapper](../../scripts/test-console) in the checkout. It rejects redirected stdin and graphical sessions. The launcher independently checks logind and the active terminal. It requests DRM and libinput directly. It never switches the active VT. It enables one checked manager replacement. The wrapper prints a private log path under the test account’s home.

```sh
./scripts/test-console "${CARGO_TARGET_DIR:-target}/debug"
```

4. Check the first frame, the panel reservation, keyboard layout, pointer movement, click, secondary click, scrolling and touchpad drag. Open a terminal, type a harmless marker, launch a new editor window and verify [typing reaches it without a click](2026-12-20-new-window-focus.md). Close it and check typing returns to the terminal. Drag and rapidly resize a server-decorated window. Check text position and stretching. Try Alt+F1, Escape, Super+T and Alt+F4. Confirm the clock and task indicators update.
5. With an unsaved test document minimized, press Ctrl+Super+Escape twice within three seconds. Cancel the prompt and check the document is usable. Close the test windows, repeat the chord and verify return to the text console.
6. If stuck, use the independent console to read the supervisor PID in this run’s log. Verify the owner and executable of that exact PID before sending SIGTERM. The wrapper also times out at ten minutes. Either forced shutdown can discard work. Do not signal unrelated processes or use a broad process-name match.
7. Inspect the private log for River’s backend and input device messages, mode, scale, refresh, versions, readiness, errors and exit. Record the revision, results and any visible delay separately from logs. Remove identifiers and application data before sharing. A timeout, missing device or fallback is a failed or incomplete case. Keep the original log private.

The dedicated panel reads the test account’s [Evergreen settings](../DEVELOPMENT.md). Applications use a disposable home that is removed on exit. Multi-output and multi-seat operation, physical latency, lock, suspend and hotplug remain unverified. A second keyboard on the same seat does not establish multi-seat support. Repeat the multi-output cases in [Q4–Q6](../QUALITY.md) when display policy is available.

## B07-R · Review findings

- **Settings.** The [worker](../../crates/evergreen-panel/src/applications/watch.rs) loads the [TOML preferences](../../crates/evergreen-panel/src/applications/settings.rs) and the entry catalog together. The live test creates the config directory after startup, changes the terminal and shortcut, introduces invalid TOML and verifies the error and previous launch target. It replaces the file by rename, checks the error clears, restarts the panel and launches the new target. The last valid snapshot is in memory. A new process with an invalid file uses startup defaults. Graphical editing and keyboard remapping are still open.
- **Search.** Cached generic names and keywords give application results on a name miss without accessing files while typing. Unit coverage includes a matching name, generic name and keyword after the source directory has been removed. The launcher still passes only the desktop entry’s arguments.
- **Focus.** The [manager](../../crates/evergreen-wm/src/main.rs) previously queued focus at window creation. It now waits for the complete batch, including the parent relationship. An idle seat can receive its first window. The active window’s child can take focus. Other windows wait for selection. A launch request cannot identify the destination under [decision 0001](../decisions/0001-compositor.md). This can require an extra click or Super+T even after an intentional launch. Neither a timer nor River’s [unreliable PID](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) grants focus.
- **Exit.** A confirmed exit restores minimized windows before asking them to close. The GTK regression minimizes an unsaved document, cancels the resulting prompt and verifies typing returns to its owner. This does not provide a general logout protocol.
- **Application lifetime.** The optional [user unit](../../systemd/user/evergreen-private.service) launches panel applications in separate transient scopes. The [isolated test](../../scripts/tests/systemd_session.py) verifies two cgroups outside the service, literal arguments, private home, display and bus, a surviving process across panel replacement, both output streams and cleanup on unit stop. The disposable user manager has no journal. Its test captures the streams in files. Journal attribution and memory-pressure behavior are untested. A process can still share resources or reuse an existing application. Direct sessions keep the existing launch path without a user manager.
- **Workflow.** The [first B07 run](https://github.com/esotericode/evergreen/actions/runs/50521871282) failed, and the [focus follow-up](https://github.com/esotericode/evergreen/actions/runs/50522783909) passed. Use a work branch and check the pull request before merging. No repository-wide administrative restriction is required for this workflow.

## Local evidence

The B07-R patch on the ThinkPad T14 Gen 5 used CachyOS, Intel i915, River 0.5.2, Rust 1.100.1 and systemd 262.2. [Session tests](../../crates/evergreen-session/tests/private.rs) use virtual input and output. Two same-identity clients verify a key reaches only the original before explicit selection. The [switch probe](../../crates/evergreen-test-support/examples/measure-switch/main.rs) now clicks the second task first because the original retains focus. Smoke results verify operation only.

Run the [standard checks](../DEVELOPMENT.md) with the GPU selected and again with software rendering. The [application checks](../../scripts/check-apps) exercise real installed programs in fresh offline profiles. In Firefox and Google Chrome, opening a second and third window kept the current task active until the new task was selected. The first two handles survived a panel replacement. Dolphin and KWrite followed the same sequence. Earlier input-method diagnostics and occasional frame warnings remain under observation.
