# L27 · Tracking the default sound output

**2026-12-22 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md) · Isolated provider checks on two laptops**

The [trial panel](../../crates/evergreen-panel/src/status.rs) can now follow output changes between applications, device removal and service restarts. This is a read-only step. The tray looks the same and has no volume controls yet.

## What the panel knows

The [observer](../../crates/evergreen-panel/src/audio.rs) uses the Pulse socket from [L26](2026-12-22-trial-audio.md). The Arch package now requires the `libpulse` client library. On the tested laptops, PipeWire’s Pulse compatibility service reported the same default and levels as the native tools. If only native PipeWire is available, native applications may play audio while Evergreen reports the service as unavailable.

| Reading | Meaning |
|---|---|
| Unavailable | The local Pulse connection, subscription or query failed. Retry with a delay up to five seconds. |
| No output | The service answered but had no default, or returned its `auto_null` placeholder. |
| Output | The server reported the output name, description, individual channel volumes and mute state together. A silent level and an active mute are independent. |

The observer subscribes to server and output changes before the first read. An event on headphones can arrive while speakers are selected. Each event invalidates the reading. The worker uses the [binding’s sink lookup](https://docs.rs/libpulse-binding/latest/libpulse_binding/context/introspect/struct.Introspector.html#method.get_sink_info_by_name) with [`@DEFAULT_SINK@`](https://man.archlinux.org/man/pactl.1.en) and discards a response if another change arrived during the request. The reported percentage rounds the loudest channel relative to normal volume and can exceed 100%. Raw levels stay available for balance.

The worker waits for events between reads. A connection attempt, subscription or read gets two seconds. A private socket pair wakes the worker when its stream is dropped. There is no periodic device scan and no command execution on each volume change.

## Tests and limits

Run the [isolated audio check](../DEVELOPMENT.md). The [test helper](../../crates/evergreen-test-support/src/lib.rs) rebuilds the [probe](../../crates/evergreen-panel/examples/audio-monitor.rs) through Cargo. One probe runs the panel’s stream throughout each [fixture](../../scripts/tests/audio.py) run. Only the fixture changes virtual devices. The test checks the latest panel reading against both `wpctl` and `pactl`.

- A silent local socket accepted the initial connection. The observer timed out and connected to the replacement service without restarting the probe.
- Desk at 0% was unmuted. Muting at 42% preserved the level. Switching between Desk and Headphones followed the default even when an inactive device changed.
- On removal the observer returned to Desk at 42% muted. Restarting the Pulse and policy services, then the entire graph, produced an unavailable reading followed by the new state. A burst of volume changes ended at 29%. Four synthetic playback checks still passed.
- Removing the last output produced no device. Three successive attachments and removals each reached 37% on the correct device and then returned to no device.

During development, a missing default was mistaken for a failed connection. The context returned positive error 5 for a missing device. Comparing it with the binding’s negative error conversion caused a false outage. The fixture now rejects that transition.

One run also stayed at no device while the replacement was already at 35%. Debug traces showed temporary gaps during default selection. The specific miss did not recur in 120 additional device cycles, so its exact cause is unconfirmed. The observer now rechecks an empty result once after 120 ms, or sooner on change. The test waits for agreement on the new default before writing a level.

Five full runs of the final test passed on each laptop with Rust 1.100.1, `libpulse-binding` 2.30.1, `libpulse-sys` 1.23.0, libpulse 17.0, PipeWire 1.6.12 and WirePlumber 0.5.21. The locally built trial package 0.1.0-9 matched all four release binaries at `e50c5fe`. Release 8 remains installed. Physical playback evidence belongs to [L26](2026-12-22-trial-audio.md). The new observer has yet to run in the installed trial. Include output changes in the [combined HDMI check](../tracking/SECOND-DISPLAY.md).

**L28 follow-up.** The [tray volume work](2026-12-22-tray-volume.md) reproduced the missing update, added a fresh connection on the affected transition and verified recovery across rapid replacements. Release 10 includes the fix.
