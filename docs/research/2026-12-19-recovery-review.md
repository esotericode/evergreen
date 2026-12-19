# S07-R1 · Display changes and recovery review

**2026-12-19 · M1 · Q1, Q2 and Q10 partial.** The baseline was `fe7a473`. Follow [Build and test](../DEVELOPMENT.md) for the same isolated display and input tools. The private launcher and manager must come from the same build.

## Reproductions and changes

- **Panel loss after rescaling.** Start `wev` in a private session, change HEADLESS-1 to 1.25× with `wlr-randr`, confirm typing and stop only the launcher's panel. The original launcher exited with `panel space was not released`. Its cached full size was 1280×720 and the next report was the resized work area. The [manager](../../crates/evergreen-wm/src/main.rs) now reports full and usable dimensions together. The [launcher](../../crates/evergreen-session/src/main.rs) waits for the current full area before replacing the panel and a current reservation before reporting success. It updates service status without sending a second startup signal.
- **Repeated rescaling.** With no crash, the ninth alternating scale change ended the original session with `too many manager area reports`. Eight changes filled a queue that went unread while the panel ran. A single latest value replaces the queue. Exit and recovery messages are still read separately. Both [display regressions](../../crates/evergreen-session/tests/private.rs) passed. Typing survived 12 changes with the same panel. In the crash case the same manager and client survived two panel replacements. Work areas were 1024×532 after 125% scaling and 800×556 after changing the physical mode to 1000×750 at that scale.
- **Click during a title change.** A [delayed panel request](../../crates/evergreen-panel/tests/support/state.rs) originally got a negative reply for the first window after the second changed its title. The [manager](../../crates/evergreen-wm/src/panel.rs) now allows revisions covering only label or app ID changes. The first window received the next key. A future revision and a request preceding a focus change were rejected. The existing replaced-peer, closed-target and reused-handle tests still pass. An early test fixture lacked a virtual pointer. Once supplied, the test reproduced the rejection. Servicing configure events during the test removed two artificial River frame timeouts.
- **Empty desktop.** With `--recover-manager -- sleep 60`, stopping the manager after startup used to fail for lack of a usable checkpoint. A [version 2 layout](../../crates/evergreen-state/src/layout.rs) can represent an empty desktop. Lock, unsupported topology or an unusable layout now invalidates the checkpoint explicitly. No report, a legacy layout or an invalidation still blocks replacement. The live case retained River and the foreground command, restored zero windows with no focus and stopped on the second failure.
- **Compositor failure.** The original control flow could announce manager replacement on pipe closure before checking for River loss. The first live crash already reported River correctly. To cover the competing exit order, the [supervisor](../../crates/evergreen-session/src/processes.rs) checks the original compositor and bus before announcing recovery. Eight targeted GPU runs each of the River failure, empty desktop and service notification cases passed. River loss produced a failed session, no replacement status and no second manager.
- **Frame colors.** Iced's quad path already draws the expected red hover. The [painter](../../crates/evergreen-wm/src/decorations/paint.rs) now uses the same blue, green, red, alpha byte order for direct tiny-skia and solid pixels. A unit assertion compares an actual hover pixel against the non-grey conversion. Live frame captures still check the displayed color at both scales. [Decision 0003](../decisions/0003-shell-platform.md) now names the tested adapter.

## Run the checks

Use an ordinary account and the render node for the intended GPU. A software run omits the export. Run the systemd check only with [the isolated prerequisites](2026-12-18-systemd.md).

```sh
export EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-f01 --sandbox
./scripts/check-systemd
```

The [workflow](../../.github/workflows/session.yml) previously ran six out of 15 live panel cases. It now installs Fcitx and Hangul and runs the extended session script, the full panel script and the permission script without its optional sandbox. Seven panel cases overlap. The full suite includes outside clicks, focus return, display removal and Korean composition.

Formatting, Clippy with warnings denied, locked builds and 37 unit tests passed with Rust 1.100.1 and River 0.5.2. The laptop also passed the extended session script and isolated service check with software rendering.

| Environment | Session | Panel | Permission | Isolated systemd |
|---|---|---|---|---|
| Native CachyOS 7.3.9-1-cachyos, Intel Meteor Lake, Mesa 26.3.2 | 21 with GTK | 16 | 1 with Bubblewrap | Passed |
| Rootless Arch container, software | 18 | 16 | 1 | Skipped in this container |
| Clean Arch VM, KVM, Linux 7.3.9-arch1-1, software | 18 | 16 | 1 | Passed |

The offline guest ran the four repository scripts without GTK or the permission sandbox and returned `EVERGREEN_GUEST_RESULT=0`. An additional native stress run finished 120 scale changes with one panel process. To repeat that run after building the workspace, use the private foreground command below.

```sh
session="${CARGO_TARGET_DIR:-target}/debug/evergreen-session"
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 "$session" --private -- bash -ec '
    for i in {1..120}; do
        if ((i%2)); then scale=1.25; else scale=1; fi
        wlr-randr --output HEADLESS-1 --scale "$scale"
    done
    echo "120 scale changes completed"
    sleep 0.3
'
```

## Applications on the laptop

Repeat the [S07 private service setup](2026-12-18-systemd.md) with offline Firefox 162.0.1 and KWrite 26.12.0 on synthetic text. Start once at 1× and once at 1.25×. With both windows open, alternate between these values 11 times at 200 ms intervals. Wait for the correct service dimensions. Capture the private output, stop just the verified panel child using a PID descriptor, wait for its replacement snapshot and reservation, then capture again. Activate Firefox and KWrite in turn. A first local probe hit its 12-second setup deadline while arranging the windows. The repeat allowed 28 seconds for setup and kept the recovery checks unchanged.

Both runs retained the manager, River and both applications. At each final scale, captures immediately before and after panel replacement were byte-identical. Both task presses produced fresh keyboard focus events. The i915 counters showed rendering by River and both panel generations. Service stop removed all 32 recorded processes per run. River logged two frame timeouts during the run ending at 125% and three during the run ending at 100%. The [frame investigation](2026-12-18-frames.md) and [inactive input method diagnostic](2026-12-18-composition.md) remain open.

The laptop had only a personal login. All display and input devices used for these checks were virtual. No physical scanout, lock transition, hotplug or Google Chrome checks ran. The private launcher still assumes a single bottom reservation on one output.
