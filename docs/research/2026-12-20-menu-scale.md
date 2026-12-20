# B18 · First menu frame on a scaled display

**2026-12-20 · Observed during the [B17 walkthrough](2026-12-20-taskbar-walkthrough.md) · Verified on one laptop**

An early capture of the launcher at 300% showed soft text while the taskbar stayed sharp. The next capture had sharp text. The panel's scale transition can occur without a River frame warning.

## Before the fix

On the built-in 1920 × 1080 output, open the menu four times at each scale. Capture the first visible menu with grim and take another capture immediately. Compare the static Applications heading with two captures after 250 ms, avoiding the caret and changing focus indicator. The first sample differed in two of four launches at 125% and three of four at 300%. The two later samples always agreed. The session logged zero frame warnings. Sampling sometimes misses the transition. These counts do not measure how often a person would notice it.

A follow-up on the same built-in display at 200% (960 × 540 logical pixels) reproduced the change on all four opens. Each first capture differed from the settled heading. The immediate second capture and both later captures agreed each time. River logged no frame warnings.

The [panel](../../crates/evergreen-panel/src/main.rs) opens a new 480 × 264 logical layer on each launch. On an Intel-rendered virtual output, River received its first buffer at 480 × 264, then sent the preferred scale. It received a larger buffer shortly afterwards. The following are server-side attachment intervals from one release run.

| Output scale | Preferred scale in 120ths | Next buffer | Interval |
|---|---|---|---|
| 125% | 150 | 600 × 330 | 18.0 ms |
| 200% | 240 | 960 × 528 | 13.4 ms |
| 200% repeated | 240 | 960 × 528 | 6.2 ms |

These intervals exclude display presentation. The same sequence recurred on a second run. The upstream exwlshellev 0.21.4 source initializes a new unit at 120 and updates it on the preferred-scale event. Its layer settings have no initial scale field. Changing the application's zoom affects logical layout. The backing dimensions still use the Wayland scale factor in iced_exwlshell 0.21.4.

## Repeat the check

Run the [automated test](../DEVELOPMENT.md) with and without `EVERGREEN_TEST_RENDER_NODE`. The [live case](../../crates/evergreen-panel/tests/support/scale.rs) associates the menu's first attachment with its actual shared-memory or DMA-BUF dimensions. It also types a key after focus, dismisses the menu and checks reopening. With unmodified exwlshellev the first 125% check failed at 480 × 264. With the patch both renderers passed.

### Inspect a release trace

Use the [private test setup](../DEVELOPMENT.md) with River and wtype on PATH and the intended Intel render node in `EVERGREEN_TEST_RENDER_NODE`. Run only synthetic input. The temporary River wrapper captures protocol messages, which can include window titles. Keep the trace private and remove it after inspection.

```sh
cargo +stable build --release --workspace --locked --bins
set -eu
umask 077
trace=$(mktemp -d)
printf '#!/bin/sh\nexec env WAYLAND_DEBUG=server "%s" "$@" 2>"%s/river.log"\n' "$(command -v river)" "$trace" > "$trace/river"
chmod 700 "$trace/river"
PATH="$trace:$PATH" "${CARGO_TARGET_DIR:-target}/release/evergreen-session" --private -- sh -ec '
    for scale in 1 1.25 2 2 1.25 1; do
        wlr-randr --output HEADLESS-1 --scale "$scale"
        sleep .3
        wtype -M alt -k F1 -m alt
        sleep .4
        wtype -k Escape
        sleep .3
    done
'
grep -E 'evergreen-menu"|preferred_scale\(|create_immed\(.*(480, 264|600, 330|960, 528)|\.attach\(' "$trace/river.log"
```

Match the layer named `evergreen-menu` to its surface ID. Match each attached buffer to its most recent creation on the same connection. Check the preferred-scale event for the menu separately from the background layer.

## Fix and verification · 2026-12-20

The [event loop](../../vendor/README.md) starts a new layer at the scale of the first configured, non-closing layer on the same single output. For Evergreen this is usually the bar. The hint requires a fractional-scale object and a viewport. With no match, the upstream default remains 100%. Each surface still accepts its own scale updates. The change adds no delay, hidden menu or zoom adjustment. A first bar on a new output can still start at 100%.

On the Latitude 5520 with Intel Iris Xe, Mesa 26.3.1 and River 0.5.2, the first sampled heading matched the settled heading **20 of 20 times** on the built-in display. We opened the launcher four times at each stop from 100% to 125% to 200% and back through 125% to 100%. No River frame warnings occurred during that session. This used injected input. A physical display capture alone cannot prove which buffer appeared first.

### Time to the first correctly sized buffer

Compared release builds on the same Intel GPU with River's private 1280 × 720 output. Each session cycled through 100%, 125% and 200% five times. Run order was baseline (`36cb0ae`), patched, patched, baseline. Each row has ten opens per build. Times are median intervals from River receiving the synthetic F1 key press with Alt held to receiving the menu buffer attachment. They exclude presentation and include tracing overhead.

| Scale | Expected pixels | Original first buffer | Original correct size | Patched first buffer at correct size |
|---|---|---|---|---|
| 100% | 480 × 264 | 17.52 ms | 17.52 ms | 17.71 ms |
| 125% | 600 × 330 | 16.82 ms | 35.70 ms | 17.76 ms |
| 200% | 960 × 528 | 17.03 ms | 35.99 ms | 20.47 ms |

At the two higher scales all 20 original opens started at 480 × 264. All 20 patched opens started at the target size. At 200% the first buffer took about 3.4 ms longer, and the correctly sized one arrived about 15.5 ms sooner. This small sample cannot establish an input-to-display latency budget.

## Input and recovery

Both [browser walkthroughs](2026-12-20-taskbar-walkthrough.md) passed with injected input at 125% and 200% on the built-in display and virtual output. Each physical run logged one River frame warning before the first three-window update and none during the walkthrough. The virtual runs logged two with Firefox and one with Chrome. The first-buffer test passed five consecutive runs per renderer. Outside clicks, focus return, Hangul composition, output removal and panel replacement passed in the live suite.

The [hands-on checks](2026-12-20-taskbar-walkthrough.md) remain open. Keep the automated check when trying a newer event loop. Remove the [local override](../../vendor/README.md) once upstream passes the same cases.
