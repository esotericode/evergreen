# 0006 · New window focus

State — Accepted · maintainer

Date — 2026-12-20

Related work — H01-F, [B07-R](../research/2026-12-19-session-review.md), [D05](0001-compositor.md)

## Problem and constraints

Launching an application could leave it hidden behind the window you were using. River tells the manager when a new window appears. It gives the manager no reliable way to distinguish a launch from a background application opening another window.

## Options considered against the same criteria

- Preserve focus on the current task. This protects uninterrupted typing but requires a second action to see or use a new window.
- Raise and focus new independent windows by default. This makes launches immediately usable and lets background applications interrupt typing.
- Match launches by timing, process or app ID. Slow launches and multiple windows from one application make these guesses unreliable. They could also redirect typing to the wrong existing window.

## Evidence and remaining unknowns

The [console and private session checks](../research/2026-12-20-new-window-focus.md) reproduced the old behavior and verified the change. They do not establish how often background applications will interrupt real work.

## Choice and rationale

The maintainer chose immediate use of new independent windows and accepted the risk of interruption. This supersedes B07-R for new windows. Protect open menus, active drags and explicit selections. Keep the [dialog and close rules](../INTERACTIONS.md).

## Consequences, migration and recovery

The manager applies the rule when a window first appears. [W22-R](../research/2026-12-20-review-focus.md) checks that a window waiting for its first buffer cannot take focus or block Alt+Tab. No setting or data migration is needed. If a launch reuses an existing window, [D05](0001-compositor.md) still applies. Use the taskbar or Super+T and Enter to select it or return to interrupted work.

## Revisit when

Reassess if River exposes a reliable launch association or if ordinary applications frequently interrupt typing. Check launches, reuse and background dialogs separately.
