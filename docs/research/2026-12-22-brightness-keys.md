# L35 · Laptop brightness keys

**2026-12-22 · Trial release 19 · `5c2adcb`**

## Design check

“I want to turn the brightness down and keep typing.” The brightness keys should work over the current application. A small sun, bar and percentage near the bottom of the taskbar display confirm the level. The [meter](../../crates/evergreen-panel/src/brightness.rs) takes no keyboard or pointer input, reserves no space and disappears 1.25 seconds after the last reading. Repeated steps update it in place. Release the key to stop, or press the opposite key to adjust back. This is an immediate action. Idle delays remain in [Settings → Power](2026-12-22-automatic-sleep.md).

A dimmed screen introduces an ambiguity. Pressing Down should lower the brightness you normally work at. Starting from the temporary dim level could make it much darker than expected. Restoring the old level on the next touch could also erase the adjustment. The session uses the saved level only when the device and current value still match its own dim operation.

## Behavior

- [River bindings](../../crates/evergreen-wm/src/shortcuts.rs) recognize unmodified `XF86MonBrightnessUp` and `XF86MonBrightnessDown` in the supervised trial and corresponding test mode. Function keys have no new binding. Like other Evergreen shortcuts these turn off while locked.
- The [session](../../crates/evergreen-session/src/brightness.rs) takes one step immediately. Holding starts repeat after 420 ms, then one step every 120 ms. Release, River’s stop-repeat event, a lock, leaving the seat or a manager replacement stops repeat. A lost release can cause at most 20 additional steps. A bounded queue drops work older than 350 ms.
- One step is 5% of the full hardware range rounded up to a whole unit. The [backlight controller](../../crates/evergreen-session/src/backlight.rs) stops at one step above zero or at the maximum. Down leaves an already lower level alone. An external adjustment takes precedence over a stale dim restore point.
- The active session uses its existing login1 connection, independently of UPower. Only one unambiguous backlight is supported. It reads the requested level back from the kernel and displays a rounded percentage of the range. A missing or ambiguous device or a rejected operation shows **Brightness unavailable**. Another press checks again.
- The session passes a read-only stream to each panel before the existing window-state handshake. The panel receives single-byte percentages or an unavailable indication. No brightness command goes through the panel. A slow or absent panel can miss a reading without holding up input or device changes.

## Physical display

The dedicated Dell Latitude 5520 had a single raw Intel backlight with a maximum of 96,000. This was an unattended session on the built-in 1920 × 1080 display. A virtual Linux keyboard emitting only the two brightness keys exercised the kernel input path through River. Also checked Wayland virtual input with wtype. No one pressed the physical keys.

| Check | Measured result |
| --- | --- |
| Release 18 baseline | Both brightness keys reached wev. Requested and actual levels remained at 45,200. |
| Single steps | Up reached 50,000 (52%). Down restored 45,200 (47%). Both kernel readings agreed. The app received the following letter with no keyboard leave or brightness event. |
| Hold and burst | An 830 ms hold reached 69,200 and stayed there after release. Five fast Down presses returned to 45,200. |
| 30-second AC dim | The backlight reached 22,600. Down set 40,400, one step below the original level. Disabling dimming preserved 40,400. Up restored 45,200. |
| Meter and panel replacement | Checked the layout at 100%, 125% and 200%. After terminating the disposable panel, its replacement showed 42% at 40,400. Returned to 100% scaling and 45,200. |
| Lock | River and swaylock confirmed the lock. Down left both brightness readings at 45,200. The test ended at the greeter. |

The synthetic keyboard cannot establish how the physical Fn row maps keys or whether firmware also adjusts brightness. Try one physical tap in each direction, a hold and release, and an adjustment while dimmed. Confirm each tap produces one step, inspect the meter and restore the starting level. Repeat the [second-display checks](../tracking/SECOND-DISPLAY.md) later. External monitor brightness control remains out of scope.

## Repeating the isolated checks

Use the [private application test setup](../DEVELOPMENT.md). The test account and real backlight are unnecessary for these cases.

- `./scripts/check-apps sleep-brightness` covers the meter appearing and disappearing, retained focus, immediate typing, rapid steps, repeat cancellation, upper and lower limits, absent and ambiguous devices, a rejected write, recovery, an inactive seat and a locked session. This case runs without UPower.
- `./scripts/check-apps sleep-brightness-dim` waits for a real 30-second compositor idle interval with a synthetic backlight. A Down press at 350 must set 651 from the normal 701. Ordinary activity and turning off the idle timer must preserve that choice.
- `./scripts/check-apps sleep-dimming` covers the original video, screen power and retry cases. Unit tests also check low-range arithmetic and the read-only meter stream across a panel restart.

## Verification and installation

Both new cases passed on two Intel GPUs and in software. The shorter brightness case also passed three consecutive repeats on the development laptop. The dedicated laptop passed all 50 cases in `./scripts/check-apps --locks` and the separate volume check. River reported frame warnings in 18 of the 50 cases. Neither new brightness case reported a frame warning. The full development checks passed with 197 unit tests, the private provider test, 100 live session cases, 37 panel cases on hardware and software, and the sandboxed permission check.

The five binaries in the final release package matched the ones used on the physical display. Installed release 19 after signing out of the persistent trial. All 23 files passed the package check. The Plasma entry, dark app preference and tap to click were preserved. Release 18 is available for rollback. A hands-on sign-in with release 19 remains open.
