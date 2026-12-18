# River and Iced integration checks

**2026-12-17 · D04 · F01 source review and F04 prerequisites** · [Handoff](../../STATUS.md)

This check compares published sources with the [earlier River run](river-0.5.2.md). No new live session, application, sandbox or screen-reader tests were run.

## River

The [upstream project](https://isaacfreund.com/software/river/) links to [Codeberg](https://codeberg.org/river/river). The GitHub mirror and Codeberg agreed on these revisions. Use the pinned code when comparing results.

| Check | Observation | What it establishes |
|---|---|---|
| [0.5.2 handler](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/river/Server.zig#L514-L525) and [development handler](https://github.com/riverwm/river/blob/1f036898f232acdd88b7139e4bd80269ac9447cf/river/Server.zig#L521-L532) | Neither acts on an ordinary window’s XDG activation request or forwards it to the manager. | Do not rely on a token to reveal a window. An application can still receive a link, start a new window or handle a notification. Check visibility separately. |
| [Manager protocol in 0.5.2](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/protocol/river-window-management-v1.xml#L1620-L1629) and [development changes](https://github.com/riverwm/river/blob/1f036898f232acdd88b7139e4bd80269ac9447cf/protocol/river-window-management-v1.xml#L1959-L1990) | Version 6 lets the manager request focus for a specific window. Version 7 adds keyboard input notification. | The task button and XDG activation use different paths. Negotiate the advertised version. Version 7 supplies no activation fix. |
| [Release filter](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/river/Server.zig#L303-L411) and [development filter](https://github.com/riverwm/river/blob/1f036898f232acdd88b7139e4bd80269ac9447cf/river/Server.zig#L308-L418) | The development blocklist adds workspace globals. The earlier distinction between ordinary and security-context connections remains. | F01 still needs observed capture, input, consent and revocation outcomes in isolation. |

Recheck the release and development revisions with `git ls-remote https://codeberg.org/river/river.git HEAD 'refs/tags/v*'`. Compare the peeled release commit, the handler, the global filter and the manager XML before reusing a result. [Arch packaged 0.5.2](https://archlinux.org/packages/extra/x86_64/river/) at review time.

### Evidence retained from the original run

The following lines are from the original synthetic activation log. The manager focused newly mapped windows in order, target then source. The source requested a token with its own surface, seat and button serial. A second connection used it on the target. The check ended with the source still active.

```text
target active=1
target active=0
source active=1
button press on source, serial=15
token delivered, submitting request for target
requested=1 final source active=1 target active=0
```

In the panel run, the manager reported `usable 0 30 1280 656` at 100% and `usable 1280 30 1024 512` on the 125% output. The two PNGs taken across manager replacement with three test clients had identical SHA-256 values, `490695d5cac9204195e0ade7b63e69b967867a950e5ac14d4d85d8e0de3af824`. These are historical observations. The disposable manager had no workspace switcher or arbitrary task selection. Future [application checks](../COMPATIBILITY.md) must be runnable from a clean checkout without those probes.

## Iced

Inspected the published 0.14.0 crates `iced`, `iced_core`, `iced_widget` and `iced_winit` at revision `3997291f318a8bc06fa522f5579836fb3feb94df`. The [release features](https://docs.rs/crate/iced/0.14.0/features), [widget interface](https://github.com/iced-rs/iced/blob/3997291f318a8bc06fa522f5579836fb3feb94df/core/src/widget.rs) and crate sources showed no built-in AccessKit or AT-SPI bridge. [PR 1849](https://github.com/iced-rs/iced/pull/1849) and [PR 3111](https://github.com/iced-rs/iced/pull/3111) were drafts.

This leaves a concrete integration risk. [AccessKit’s Unix adapter](https://github.com/AccessKit/accesskit) can expose an application-supplied accessibility tree over AT-SPI. Whether Evergreen can supply correct semantics, bounds, focus and actions for its Iced surfaces is untested. The original D04 recommendation to check this during F04 was superseded by the maintainer’s D05 priority decision.

### D05 follow-up · 2026-12-17

Screen-reader commands need separate verification from widget output. [Niri](https://niri-wm.github.io/niri/Accessibility.html) documents using `org.freedesktop.a11y.KeyboardMonitor` for Orca keyboard handling alongside AccessKit for its UI. River’s [XKB bindings](https://isaacfreund.com/docs/wayland/river-xkb-bindings-v1/) consume matching shortcuts. The [version 7 notification](https://github.com/riverwm/river/blob/1f036898f232acdd88b7139e4bd80269ac9447cf/protocol/river-window-management-v1.xml#L1959-L1990) reports a single physical non-modifier press without identifying the key or changing its routing. Neither observation establishes whether Orca commands work on Evergreen. Both live checks are deferred to [Q7](../QUALITY.md).
