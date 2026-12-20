# B18 · First menu frame on a scaled display

**2026-12-20 · Observed during the [B17 walkthrough](2026-12-20-taskbar-walkthrough.md) · Open**

An early capture of the launcher at 300% showed soft text while the taskbar stayed sharp. The next capture had sharp text. The panel's scale transition can occur without a River frame warning.

## What was measured

On the built-in 1920 × 1080 output, open the menu four times at each scale. Capture the first visible menu with grim and take another capture immediately. Compare the static Applications heading with two captures after 250 ms, avoiding the caret and changing focus indicator. The first sample differed in two of four launches at 125% and three of four at 300%. The two later samples always agreed. The session logged zero frame warnings. Sampling sometimes misses the transition. These counts do not measure how often a person would notice it.

A follow-up on the same built-in display at 200% (960 × 540 logical pixels) reproduced the change on all four opens. Each first capture differed from the settled heading. The immediate second capture and both later captures agreed each time. River logged no frame warnings.

The [panel](../../crates/evergreen-panel/src/main.rs) opens a new 480 × 264 logical layer on each launch. On an Intel-rendered virtual output, River received its first buffer at 480 × 264, then sent the preferred scale. It received a larger buffer shortly afterwards. The following are server-side attachment intervals from one release run.

| Output scale | Preferred scale in 120ths | Next buffer | Interval |
|---|---|---|---|
| 125% | 150 | 600 × 330 | 18.0 ms |
| 200% | 240 | 960 × 528 | 13.4 ms |
| 200% repeated | 240 | 960 × 528 | 6.2 ms |

These intervals exclude display presentation. The same sequence recurred on a second run. The locked exwlshellev 0.21.4 source initializes a new unit at 120 and updates it on the preferred-scale event. Its layer settings have no initial scale field. Changing the application's zoom affects logical layout. The backing dimensions still use the Wayland scale factor in iced_exwlshell 0.21.4.

## Reproduce

Use the [private test setup](../DEVELOPMENT.md) with River and wtype on PATH and the intended Intel render node in `EVERGREEN_TEST_RENDER_NODE`. Run only synthetic input. The temporary River wrapper captures protocol messages, which can include window titles. Keep the trace private and remove it after inspection.

```sh
cargo +stable build --release --workspace --locked --bins
set -eu
umask 077
trace=$(mktemp -d)
printf '#!/bin/sh\nexec env WAYLAND_DEBUG=server "%s" "$@" 2>"%s/river.log"\n' "$(command -v river)" "$trace" > "$trace/river"
chmod 700 "$trace/river"
PATH="$trace:$PATH" "${CARGO_TARGET_DIR:-target}/release/evergreen-session" --private -- sh -ec '
    for scale in 1.25 2 2; do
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

## Next check

Investigate whether a new menu can use the bar output's known scale for its first visible frame. Test the first launch, reopen and scale changes at [100%, 125% and 200% on the laptop](../QUALITY.md#physical-session-on-a-dedicated-test-machine). Preserve keyboard input from the first key, outside-click dismissal, menu geometry and panel recovery. Check for added time to usable content and avoid a fixed delay or an invisible input target.
