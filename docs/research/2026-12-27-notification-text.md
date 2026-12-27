# Notifications without formatting codes

Work ID: L70. Date: 2026-12-27. Follows [L69](2026-12-27-default-programs.md).

The quality pass sent notifications the way real programs do. Cards showed `<b>Documents</b>`, `<br>` and `&amp;` as they were sent.

## Why

Evergreen told programs that it does not support markup and relied on them to send plain text. Chrome and Firefox ask first. `notify-send`, `kdialog` and many scripts do not.

## Change

The service offers `body-markup` now, and the [panel](../../crates/evergreen-panel/src/notifications/content.rs) takes the formatting out:

- Known tags disappear. `<br>` and the end of a paragraph become line breaks. A picture becomes its description.
- Entities such as `&amp;` and `&#39;` become their character, once.
- Everything else stays, for example `Ann <ann@example.org>`, `R&D` or `a < b`. Programs that never ask can send these.
- Links are not followed and pictures are not loaded, as before. Bold text looks like the rest.

Browsers now encode the text of a page. What a page writes appears exactly as written, including `<b>`.

## Checks

Unit tests cover both directions and hostile text of a megabyte. `check-apps notifications`, `notification-list`, `notifications-firefox` and `notifications-chrome` pass. Cards of `notify-send`, `kdialog`, a libnotify program, Chrome and Firefox were compared with release 37.

## Remaining

- A program that writes `<b>` literally and does not ask loses these three characters.
- Titles are not changed. By the specification they never have formatting.
