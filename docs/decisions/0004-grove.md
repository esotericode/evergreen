# 0004 · Grove, Daybreak and menu-only search

**Accepted** · 2026-12-17 · Maintainer decision · D03 · Column contents changed by [0008](0008-start-favorites.md) · [Register](README.md) · [References](../design/README.md)

## Decision

Use the revised **Grove** study as the visual direction for the first complete desktop. Keep a traditional, compact layout, modern typography and quiet feedback. Prioritize one coherent identity and immediate response over theme variants, extensive customization and ornamental effects.

| Choice | Reason |
|---|---|
| A bottom taskbar with distinct launchers, labeled per-window buttons, tray and clock | Users can launch an app or return directly to a particular document without a grouping step. |
| A two-column menu anchored to the Evergreen button | Frequently used apps and common places stay visible together. All applications, system and session actions remain easy to find. |
| Neutral dark shell surfaces with no green tint or pine ornament | Evergreen refers to the lasting usefulness of the traditional desktop. Precise spacing, legible labels and clear states give it character. |
| Daybreak as the default wallpaper | The bright meadow complements the dark controls. Changing the background leaves the shell palette intact. Drift, Canopy, Lagoon and Summit are alternatives. |
| Search only entries in the menu | Filtering a known list keeps typing independent of storage size, indexers and connectivity. A shortcut can match by name without inspecting its target. |

## Alternatives and limits

The pinned grid with recent files and the category browser added other ways to navigate the same tasks. Grove keeps apps and places available side by side. The earlier forest decoration and green accent are retired. Historic desktops inform the behavior while Evergreen keeps its own artwork and styling.

File discovery belongs in a file manager. Web search belongs in a browser. Never fall back to either from the menu, including on an empty result. See [menu behavior](../INTERACTIONS.md) and the [shell data flow](../ARCHITECTURE.md).

## Implementation and review

Use shared Iced controls and test the layout against [Q3](../QUALITY.md). Preserve keyboard navigation, visible focus and legible labels. Exact dimensions, artwork refinements and default shortcut contents remain open to testing. The study establishes the intended appearance and search boundary. It provides no native performance or compatibility evidence.

Apply Daybreak to new profiles. Retain an existing wallpaper choice across upgrades. Verify these settings under [Q8](../QUALITY.md). A change to the accepted defaults or search scope requires a superseding maintainer decision.
