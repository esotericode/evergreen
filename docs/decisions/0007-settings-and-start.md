# 0007 · Start launches Evergreen Settings

**Accepted · Maintainer direction · 2026-12-21 · D07** · [Register](README.md) · [Research and audit](../research/2026-12-21-desktop-design.md)

## Decision

Keep desktop preferences in **Evergreen Settings**, a regular application. Put wallpaper selection, including custom images, under **Customization**. Start may launch Settings and find it by an existing entry’s keywords. Keep the editor out of Start.

This makes the control center in [0003](0003-shell-platform.md) explicit and preserves [0004](0004-grove.md). The [placement examples](../INTERACTIONS.md) for future features are working guidance. This decision does not add categories or features to the roadmap.

## Rationale

Start can disappear as soon as a command is chosen. A wallpaper choice can span a file chooser, a preview, a comparison with the desktop and a failed save. The user should be able to leave that work open, switch away and return to it. A dedicated window provides that behavior and makes the task easy to find again alongside related preferences.

A link to the editor can shorten the path. A second editor would need its own focus, cancellation, validation and recovery behavior. Keep one implementation of the preference.

## Consequences

- Distinguish a command from configuring that command. Switch workspace in Start. Choose a default terminal in Settings. Launching Terminal should still be immediate.
- A setting that the system remembers can also have a quick adjustment where the user already sees its current value. Use the same underlying state. Keep detailed configuration in Settings.
- When a setting lacks a graphical editor, build its page in Settings or record the missing UI. Avoid temporary editors in menus. A later polish pass cannot fix choosing the wrong place by changing its styling.

[The L17 application](../research/2026-12-21-settings.md) demonstrates the separate window and persistence behavior. Revisit the placement if observation of real tasks shows a problem. First consider a clearer name or a shortcut to the existing editor.
