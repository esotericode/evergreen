# S06 · Window manager replacement

**2026-12-18 · M1 · Q1 and Q10, partial.** The private launcher can replace one lost manager while River, the private bus and the applications stay up. Use `--private --recover-manager` to opt in. The default still shuts down on manager loss. See the [architecture](../ARCHITECTURE.md), [limits](../LIMITS.md) and [test instructions](../DEVELOPMENT.md).

## What River kept

In a private GPU session on River 0.5.2, open two `wev` windows, move the second 180 logical pixels right and focus the first. Stop only Evergreen's original manager, leaving River and both clients connected. Compare the identifiers reported by the [window protocol](../../crates/evergreen-wm/protocols/river-window-management-v1.xml) with those sent to the replacement.

Both River identifiers survived. The Wayland object numbers changed. The first window received a letter before manager loss and another during the gap. An unmodified replacement centered the second window over the first and sent the next letter to the second. With the saved layout, the two origins remained (320, 120) and (500, 120), and the first window received all three letters. The display had no panel in this comparison. Input can still reach applications during a manager outage.

## What Evergreen restores

- A [layout](../../crates/evergreen-state/src/layout.rs) contains River identifiers, content rectangles and recent focus order. The [launcher](../../crates/evergreen-session/src/recovery.rs) retains the last complete update in memory and drains queued datagrams after reaping the manager. An empty layout invalidates the previous one. Missing identifiers, more than 1,024 windows, lock or an unsupported output or seat count prevent a usable checkpoint.
- The [replacement](../../crates/evergreen-wm/src/recovery.rs) matches only identifiers reported by the still-running compositor. It offers the old content size, accepts the size supplied by the client and fits placement to the work area. If the set changed, discard the old focus order, clear application focus and require a new selection or ordinary focus event. Respect layer focus.
- A new panel receives a fresh generation. The original panel cannot act on a numerically reused handle. No application launch, exit confirmation, pointer operation or pending request is replayed. The usual limit of two independent panel restarts still applies across the session.
- There is one replacement attempt after successful startup with a nonempty layout. A missing layout, failed replacement, second manager loss, River loss or private bus failure ends the private session. Control-C remains an independent stop path.

## Repeatable tests

Follow [the setup guide](../DEVELOPMENT.md) first. To run the full suite with the optional native dependencies, select the intended GPU and run

```sh
export EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128
./scripts/check-session --gtk
./scripts/check-f04
./scripts/check-f01 --sandbox
```

The [launcher tests](../../crates/evergreen-session/tests/private.rs) check two same-title windows, a frozen panel, armed exit, manager loss, unchanged client, bus and compositor processes, fresh buttons, keyboard destinations, a second crash and cleanup. They also cover no layout and the unchanged default shutdown path. The GTK case stops the manager with a modal save prompt active, cancels it and checks that the document receives the next key.

The [direct replacement test](../../crates/evergreen-panel/tests/support/state.rs) moves and resizes the second window to (500, 120) at 580×450. Close the first, focused client while the manager is absent. The survivor inherits the old local handle number and keeps its own rectangle. The new manager rejects both the original request and a request with the old generation but a current revision. Typing reaches the survivor only after explicit selection. Check the restored position independently with River's pointer hit test.

Rust 1.100.1, formatting, Clippy with warnings denied, locked builds and 35 unit tests passed. Six cases from the full panel suite also run in the session script. Count them once.

| Environment | Live session | Live panel | Permissions |
|---|---|---|---|
| Native CachyOS 7.3.9-1-cachyos, Intel Meteor Lake, Mesa 26.3.2 | 15 including GTK | 15 | 1 with Bubblewrap |
| Rootless Arch container, Pixman and tiny-skia | 12 | 15 | 1 |
| Clean offline Arch VM on KVM, Linux 7.3.9-arch1-1, Pixman and tiny-skia | 12 | 15 plus three more full passes | 1 |

The guest returned `EVERGREEN_GUEST_RESULT=0` and the VM wrapper exited successfully. The extended session script also passed on the laptop with software rendering. River reported a frame timeout in the direct test with a deliberate gap between managers. The [inactive text input diagnostic](2026-12-18-composition.md) remains visible.

## Application checks on the laptop

Use a new private home and bus per case. Use synthetic data and the private socket for all input and captures. The local probes checked the manager executable and parent against the test launcher before signalling its child via a PID descriptor. Finish any rebuild first. Two overlapping probes stopped at the executable check during a concurrent rebuild. They passed when repeated with a stable build. The 1.25× probe initially waited for the wrong display dimensions. Check readiness using the current logical output size.

**Firefox 162.0.1 and KWrite 26.12.0.** Repeat the [side-by-side setup](2026-12-18-panel-state.md) with a separate offline browser profile and the synthetic text file. Focus KWrite, capture with `grim`, stop the manager and capture again after the second readiness report. Sample the outer edges against the black background across each window and down its middle. Both captures gave these same pixel rectangles, expressed as x, y, width and height.

| Scale | KWrite | Firefox | River frame timeouts in the whole run |
|---|---|---|---|
| 1× | 20, 78, 600, 520 | 662, 78, 600, 520 | 3 |
| 1.25× | 20, 33, 605, 600 | 654, 33, 626, 600 | 2 |

The first replacement snapshot listed both windows and indicated KWrite focus. Clicking Firefox and then KWrite produced a fresh Wayland keyboard enter in each. Both closed normally. The i915 counters showed render work for River and both panel processes. The [Firefox warning investigation](2026-12-18-frames.md) remains open.

**KWrite save prompt.** Move and resize the editor to 516×396 content. Type into a disposable file. Replace the manager first with the modified document alone and in an independent run while its close prompt is open. Cancel the prompt, type a second edit and save. Check the file for both edits and close the editor. The first implementation restored only the active prompt. Cancelling it left the editor without focus. Restoring recent focus order when the entire live set matches fixed the failure. Both final runs passed with zero frame timeouts.

## Remaining limits

A crash can precede the latest asynchronous update. A saved layout is a recovery point, with no guarantee of the final in-flight change, full stacking order or presentation continuity. Recovery depends on a surviving River instance with window identifiers. It cannot recover a compositor crash or restore work after logout. The private launcher deletes the test home at shutdown.

No dedicated login seat was available. The laptop rendered to virtual outputs with synthetic input. Physical display scanout, hardware input, lock transitions, multiple seats or outputs, XWayland and recovery under sustained load remain unverified. Google Chrome was unavailable. Keep [browser release checks](../COMPATIBILITY.md) separate.
