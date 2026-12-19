# Hidden tray items and keyboard selection · B10

2026-12-19 · M2 · [Q3](../QUALITY.md) remains partial.

## What changed

[B09](2026-12-19-tray.md) showed a count when the bar ran out of room. The [panel](../../crates/evergreen-panel/src/tray.rs) now puts a chevron before the visible icons whenever there are hidden items. Passive items go straight into the grid. The remaining items fill five slots in registration order, or two below 760 logical pixels. This keeps the tray from spreading across the task buttons. At the watcher's limit of 32 items the five-column grid needs at most seven rows.

[Super+B](../INTERACTIONS.md) works with an empty desktop if the tray has items. The chevron shows the hidden count when selected. Blue marks keyboard focus and amber marks attention. Hidden attention also marks the chevron. The caption uses a bounded plain-text title or a local item number. The [selection](../../crates/evergreen-panel/src/tray/menu.rs) follows the registration even when it moves between the grid and the bar. A removed selection cancels the interaction. Pointer activation requires a matching press and release.

## Physical display

Used the [dedicated console procedure](2026-12-19-session-review.md) on the [Intel laptop](2026-12-19-physical-console.md) with River 0.5.2 and its internal 1920 × 1080 display at scale 1. Input came from a virtual keyboard and pointer on the test session. Checked captures, registration counts and activation messages with KWrite open.

1. Started the [Gio fixture](../../crates/evergreen-session/tests/fixtures/tray.py) with `--many`. Ten items included a passive Messages icon and one stalled item. Super+B showed five hidden icons. Enter and Right selected Notes. Changing Messages to `NeedsAttention` moved it onto the bar with an amber outline. Enter still activated Notes (`/Icon6`). Clicking the chevron and Cloud activated `/Icon5`.
2. Released the selected named service. The count fell to nine, the popup closed and focus returned to KWrite. Show Desktop worked in both directions.
3. Added the [Qt 6.12.1 probe](../../crates/evergreen-session/tests/fixtures/tray-qt.cpp) and set Messages back to passive. Super+B, Up, End and Enter turned the hidden Qt check mark from blue to green. Two levels of Escape returned focus to KWrite on a later traversal. A long mixed Arabic and English caption stayed inside the popup.
4. Disconnected the synthetic provider with the Qt icon selected. Selection followed Qt onto the bar. After replacing the panel, the single Qt icon returned in green and Super+B selected it. Stopping the probe left zero items. The session exited with status zero and the previous desktop resumed.

## Repeatable checks and limits

Follow [Test status items](../DEVELOPMENT.md) for the fixture and focused command. The [live tests](../../crates/evergreen-session/tests/private.rs) verify activation by object path, attention, focus after owner loss, keyboard dismissal, pointer access and re-registration. They use private 1280 × 720 outputs at scales 1 and 2. The 640 logical pixel case initially sampled the first scaled frame while the bar still showed five slots. The test now waits for the correct pair of inline icons and a visible hover before clicking. Five consecutive runs of the tray group passed across Intel and software after that change. The final full suites passed on both renderers.

The narrow case used a virtual output. Long captions clip to one line. Full-title inspection, a right-to-left desktop locale, provider menus, multiple outputs, manual touchpad targeting and display latency remain unverified. The physical run establishes behavior on one display with injected input.
