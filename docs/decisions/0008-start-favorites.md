# 0008 · Start shows favorites beside every application

**Accepted · Maintainer choice · 2026-12-23 · D08** · [Register](README.md) · [Design check and results](../research/2026-12-23-start-menu.md)

## Decision

Start has one page. A card at the left holds the user’s **favorites**, with Settings and Power below them. Every application is listed from A to Z at the right. Typing replaces the list with matches and selects the best one.

This changes two parts of [0004](0004-grove.md). The columns no longer pair applications with places and system commands, and there is no separate **All applications** page. The rest of 0004 stands: a two-column menu at the Evergreen button, neutral surfaces and a search that covers only entries in the menu.

## Options considered

The maintainer compared four mockups with the menu of release 24. Three were the compact list, the grid and the wide menu with places. The fourth combined their best parts, and the maintainer chose it.

## Consequences

- A star adds or removes a favorite. The list is kept in `start.toml`, next to `settings.toml`. Until the user changes it, Start suggests one application for each everyday task that the taskbar does not cover.
- Show desktop, the workspace switch and the keyboard shortcuts leave the menu. Search still finds them. The shortcuts are now a page in Settings, which follows [0007](0007-settings-and-start.md). The [taskbar](../research/2026-12-23-workspace-switcher.md) shows and switches the workspace.
- The words that find an application include its everyday purpose, such as `photo` for an image viewer. That is still a search over known entries. It never looks at files.
- Part of a name never selects Sleep, Sign out, Restart or Shut down.

## Revisit when

Someone who uses Start every day cannot find something that used to be on its first page.
