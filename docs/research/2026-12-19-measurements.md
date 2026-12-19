# S08 · Task switching and idle activity

**2026-12-19 · M1 baseline · Q2 partial.** With two windows, every timed task press moved keyboard focus and changed the active task. In the primary workload p95 was **1.61 ms to keyboard focus** and **38.01 ms to a capture showing the change**. This gap merits investigation. A capture includes extra work and cannot establish physical display latency.

## Repeat

Follow [Build and test](../DEVELOPMENT.md) and run the [measurement script](../../scripts/measure-session) as an ordinary user. Use separate private sessions on the same GPU. Keep the background workload stable and avoid overlapping test runs.

```sh
export EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128
./scripts/measure-session switch
./scripts/measure-session eager
./scripts/measure-session idle
```

- Evergreen `f418145` plus the S08 measurement tools. The launcher, panel, manager and dependencies used by the desktop were unchanged. Rust 1.100.1, locked release build, River 0.5.2, Mesa and Vulkan Intel 26.3.2, CachyOS 7.3.9-1-cachyos. Direct private launcher with default recovery settings.
- ThinkPad T14 Gen 5, Core Ultra 5 135U, integrated Intel graphics with i915, balanced platform profile on battery. The script verified nonzero GPU engine time for both River and the panel on the specified render node in each session. The ordinary login stayed active. No builds or other Evergreen sessions ran alongside the reported measurements.
- One headless 1280×720 output at 1×, 44 px bottom panel, adaptive sync disabled. River used GLES2 and the Iced panel used Vulkan. No added effects. `wlr-randr` reported no numeric refresh rate. No physical keyboard, pointer or display was used.

## Task presses

The [test client](../../crates/evergreen-test-support/examples/measure-switch/main.rs) opens two 320×200 Wayland toplevels on one connection. It acknowledges configuration changes and commits static content. A virtual keyboard remains attached. The probe waits for initial focus and checks both task fills before exercising the real panel and manager.

Move the virtual pointer to the opposite task, wait 100–116 ms and verify the preceding focus. Start a monotonic timer immediately before issuing button-down. Send press and release together. Record two independent endpoints on that clock.

1. **Focus** is the target surface's keyboard enter event at the client. It includes input injection and event dispatch.
2. **Active task** is receipt of the first [captured output row](../../crates/evergreen-test-support/examples/measure-switch/capture.rs) with the correct active and inactive fills. The probe samples the plain area above both labels, excluding the cursor. It keeps processing client events while waiting. Capture can affect scheduling and includes readback. No application repaint or physical scanout is timed.

Each method used three fresh sessions, eight warm-up presses per session and 40 measured switches per session. The [240 samples](2026-12-19-switch.csv) use microseconds and zero-based target indices. The table uses milliseconds and the nearest rank for p95. All six sessions exited normally. There were no failed switches, timeouts, panel restarts or River frame warnings.

| Method | Endpoint | Samples | Median | p95 | Worst |
|---|---|---:|---:|---:|---:|
| Wait for output change | Focus | 120 | 1.37 | 1.61 | 2.14 |
| Wait for output change | Active task | 120 | 35.79 | 38.01 | 38.98 |
| Request immediate copies | Focus | 120 | 2.34 | 3.85 | 5.12 |
| Request immediate copies | Active task | 120 | 35.81 | 38.13 | 39.52 |

### Why the gap matters

The primary `switch` mode uses `copy_with_damage`. Its first captured row arrived at a median 19.09 ms and still lacked the expected indication. In 119 of 120 switches the second capture showed the change. One needed a third. The `eager` control uses `copy`. Its first row arrived at 1.91 ms median and all 120 switches needed three captures. The control had slower focus measurements and nearly identical times to the new task indication. A preliminary pair in reverse order showed the same pattern (focus p95 3.66 and 1.62 ms, capture p95 37.90 and 38.07 ms). That pair overlapped an idle test and is excluded from the table.

A separate diagnostic enabled `WAYLAND_DEBUG=client` for the test panel only and `EVERGREEN_TEST_TRACE_STATE=1` for the launcher. After eight warm-ups, match each distinct left button press serial to subsequent panel surface commits. Six presses each had two commits, the first 1.21–1.75 ms after panel receipt and the next 18.51–22.07 ms after receipt. The trace cannot identify a buffer's pixels. The first paint may run before the manager-confirmed update reaches the panel.

The [quality plan](../QUALITY.md) suggests investigating warm switches over 50 ms and aims for task feedback within two refresh intervals, about 33 ms at 60 Hz. All captures took less than 50 ms and more than 33 ms. Keep the targets unchanged. Before adding effects, compare the manager reply, Iced redraw and actual presentation on a dedicated seat. Investigate the cost of drawing the previous state. Preserve confirmed focus and rejection of stale requests.

## Empty desktop

The [idle samples](2026-12-19-idle.csv) cover exactly five processes after a 120 s settling period. We sampled at the start and every 30 s through 300 s. No workload client or capture was running. The five processes used a median **91.71 MiB** of proportional memory (range 91.00–91.71 MiB). The sum of their observed CPU times was **13.28 ms in five minutes**.

| Process | Median PSS, KiB | CPU time, ms | Context switches |
|---|---:|---:|---:|
| Launcher | 1,147 | 0.00 | 0 |
| Private D-Bus | 711 | 0.00 | 0 |
| River | 41,897 | 3.19 | 11 |
| Manager | 2,207 | 0.00 | 0 |
| Panel | 47,949 | 10.08 | 42 |

- PSS comes from `smaps_rollup` and apportions shared pages among processes. Sum each snapshot before taking the median. The measurement excludes the observer, other desktop services, kernel memory and separate GPU allocations.
- CPU time uses changes in the first field of per-thread `schedstat` (`runtime_ns`). The same threads were present at each sample. The coarser process counters (`cpu_s`, 100 ticks/s) registered just 0.01 s. A zero means no observed increase. The sampler can miss transient threads.
- CPU and context switch counters advanced in five alternating 30 s intervals, consistent with the [minute clock](../../crates/evergreen-panel/src/clock.rs). No sustained polling was apparent. Wakeup counters were unavailable on this kernel and are blank in the CSV. The energy counters were restricted, so there is no power estimate. Context switches cannot substitute for either measure.
- A first run overlapped compilation and other test sessions. Its total PSS varied from 35.52 to 90.17 MiB. We excluded that run and repeated the full settling and sampling periods separately. The reported run had no frame warnings, restarts or remaining session processes after shutdown.

## Validation and limits

The [CI smoke check](../../.github/workflows/session.yml) exercises the sampler and both endpoints without imposing a timing threshold on shared hosts. The development check passed in a rootless Arch environment with software rendering and on the native GPU. Formatting, Clippy with warnings denied, locked builds and all 37 unit tests passed. Native GPU regressions passed 21 session tests with GTK, 16 panel tests and the sandboxed permission check. The session script also repeats seven of those panel tests.

The separate panel regression runs logged two River frame timeouts in total and two inactive input diagnostics. They did not run Firefox. Keep the [Firefox startup investigation](2026-12-19-frame-timeouts.md) and [input diagnostics](2026-12-18-composition.md) distinct from these measurements. The probe exercises the actual task buttons with synthetic content. It does not cover real application repaint, multiple client processes, large lists, fractional scale, browser launches, switching under load or a physical display. No comparison with another desktop ran.
