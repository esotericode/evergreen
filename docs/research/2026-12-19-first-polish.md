# First polish check-in · Q3

2026-12-19 · M2 · [Grove](../design/README.md) · [How to repeat the review](../DEVELOPMENT.md)

## What changed

The old home page left most of the application column empty. The other column offered a panel exit that caused the session supervisor to restart the panel. Repeated exits could use up the restart allowance. The [new menu](../../crates/evergreen-panel/src/launcher.rs) keeps Exit panel in standalone tests only. The supervised session keeps its separate [confirmed exit](2026-12-18-shortcuts.md).

The two columns now each have room for four 40-pixel rows. Keep Terminal and available quick launch apps within one click, with All applications at a fixed position below. Show the terminal's name beside its label. Put the current desktop action, a shortcut guide, About and Close menu on the right. Defer account, lock, power and Places controls until the corresponding actions work. This keeps the current workflow usable within 480 × 264 logical pixels, even on a 640 × 360 desktop.

The search field keeps its position across the home page, app list, help, results and empty states. A miss explains how to start over. Menu actions use [original line icons](../../crates/evergreen-panel/src/launcher/symbols.rs). The launcher, task commands and tray share an outline and corner radius. The [icon cache](../ARCHITECTURE.md) allows the same installed icon to identify the menu entry, shortcut and sufficiently wide task. A missing menu icon falls back to an initial. On narrow buttons the document name takes priority.

## What the review caught

- A pointer left over a list row could hide the blue keyboard selection. The first narrow scrolling check exposed the conflict. A selected row now keeps its fill and brightens its border on hover. Navigation can also activate every home row, including rows beyond the five-item scrolling viewport.
- With the last document active, opening the launcher or tray briefly displayed the first group of tasks. River moves focus to the popup. The [task strip](../../crates/evergreen-panel/src/tasks.rs) now remembers the visible task by handle during that handoff, only within the same manager connection. The active indication still tracks actual focus. Losing the handle or switching connections discards it.
- Show desktop and Restore windows wait for focus to return before acting. Changing the task set while the menu is open can therefore cancel the choice. The [live regression](../../crates/evergreen-session/tests/private.rs) opens the shortcut guide, hides and restores two windows, checks which client receives a key and checks that the original panel is still running.

## Dedicated display

Used the [console procedure](2026-12-19-session-review.md) on the [Intel laptop](2026-12-19-physical-console.md) with River 0.5.2 and its internal 1920 × 1080 display. Input was injected. Inspected compositor captures of the live display. This checks layout and state changes. It cannot establish physical key or touchpad feel, scanout quality or input latency.

| Scale | Logical size | Result |
|---|---|---|
| 100% | 1920 × 1080 | Opened KWrite. Checked menu, application icons, search, shortcut guide and the KWrite task. Show desktop hid it and Restore windows returned focus. |
| 125% | 1536 × 864 | The menu stayed aligned above Evergreen with both columns, command hints and search visible. Focus returned to the last of 15 tasks. |
| 300% | 640 × 360 | KWrite and 14 [GTK documents](../../crates/evergreen-session/tests/fixtures/tasks.py) shared the bar with ten [tray items](../../crates/evergreen-session/tests/fixtures/tray.py), including a stalled item. After panel replacement, Super+T and End reached document 14 and it received the test key. Documents 13 and 14 and the +13 count stayed visible with both the launcher and tray open in turn. Escape returned focus to the same document each time. |

Observed one River frame deadline warning while the extra windows were opening. No further deadline warning appeared during the menu and tray checks. See the [earlier investigation](2026-12-19-firefox-startup.md) for interpretation. After removing the probes and closing KWrite, confirmed session exit returned to the original console.

## Remaining work

[Q3](../QUALITY.md) stays open. Repeat the [search isolation checks](2026-12-19-applications.md) during icon loading and provider stalls. Measure edits to displayed results separately. Arabic document titles exercised mixed-direction text in a left-to-right desktop. Fully mirrored layout, long translations and manual device input remain unverified. Long titles can still clip or shorten alike. A window without an exact catalog match, or with an unavailable icon, can still have a text-only button. The shared cache covers up to 256 distinct icon names at a time.
