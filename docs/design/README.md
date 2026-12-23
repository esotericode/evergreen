# Grove and the Evergreen wallpapers

[Home](../../README.md) · [Design decision](../decisions/0004-grove.md) · [Interaction guide](../INTERACTIONS.md)

**Grove** is the reference for the shell. **Daybreak** is the first-login wallpaper. The open menu below shows the layout at a glance.

![Grove with Daybreak, showing Favorites and All applications beside Places and System, above separate launchers and labeled window buttons](grove-daybreak.png)

## Try the mockup

Open [grove.html](grove.html) locally in a browser. On GitHub, download the raw file first. It works offline with no build step. Try typing `term`, then clear the search and try `Field notes.txt`. Terminal is a menu entry. The open document stays on the taskbar without appearing in search.

This is a visual reference. The user, windows, files and system controls are simulated. Example favorites imply no bundled apps or browser preference. The HTML is separate from the [Rust and Iced desktop](../decisions/0003-shell-platform.md). Use the written interaction rules for actual behavior, including overflow and keyboard navigation.

## Wallpaper collection

[Compare all five behind Grove](wallpapers-in-grove.jpg). The links below open the original 1672 × 941 PNGs without desktop controls.

| Wallpaper | Composition |
|---|---|
| **[Daybreak](../../crates/evergreen-settings/wallpapers/evergreen-daybreak.png)** · Default | A lone oak on a sunlit hillside under blue sky. The open left side leaves room for the menu. |
| [Drift](../../crates/evergreen-settings/wallpapers/evergreen-drift.png) | Abstract folds of blue and violet with a warm edge. |
| [Canopy](../../crates/evergreen-settings/wallpapers/evergreen-canopy.png) | Morning light through a lush forest of moss and ferns. |
| [Lagoon](../../crates/evergreen-settings/wallpapers/evergreen-lagoon.png) | A tropical island, white sand and clear blue water. |
| [Summit](../../crates/evergreen-settings/wallpapers/evergreen-summit.png) | The monochrome mountain from the earlier dark Grove study. |

## Using the reference

- Keep the launcher and menu aligned. Compare icon centers, label baselines, column starts, row spacing and the search and power control heights. Check narrow widths, long translations and fractional scale before settling exact measurements.
- Keep the same neutral surfaces and visible focus over every wallpaper. Let applications keep their recognizable colors. Refine the mark, icons, measurements and content where the native result works better. Judge changes by the full interaction, including [focus transitions on a crowded bar](../research/2026-12-19-first-polish.md).
- Take colors and corners from [theme.rs](../../crates/evergreen-settings/src/theme.rs). Do not write a new gray in a widget. A press is blue-gray, the pointer lifts a control to a lighter gray, and the selected row or an open menu's button is dark blue. The light blue outline marks where Enter or the arrow keys act. Corners are 4 for marks inside a control, 6 for controls and 8 for cards and menus. Task buttons keep their own fills, because an active window has to stand out from its neighbors.
- Use the [quality checks](../QUALITY.md) on the native shell. A matching screenshot alone cannot establish performance, keyboard access or application compatibility.

## Provenance

The five original backgrounds were generated for Evergreen with OpenAI’s image generation tool. Daybreak takes inspiration from the open landscape of the Windows XP wallpaper *Bliss* and uses a new composition. The mockup embeds a compressed copy of Daybreak. The screenshots here show the design study. The one on the [home page](desktop.webp) is a capture of the native desktop on 2026-12-23, from a private session with sample documents.

The Firefox and Google Chrome icons in the study come from the respective installed applications. They identify example launchers. Resolve actual installed icons in the desktop. The [documentation license](../../LICENSE.md) covers this guide’s original text. The mockup, images and third-party icons are excluded. Track their terms under [F05](../../ROADMAP.md). Before packaging, review provenance, distribution terms, crop quality and the need for higher-resolution originals.
