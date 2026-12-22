# L24 · Small corrections to Start and the taskbar

**2026-12-22 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Design check

The maintainer asked for very fine refinements to Start and the taskbar. Layout, commands, shortcuts and sizes stay as they are. Each change below fixes something visible in captures at 200%.

| Where | Before | Now |
|---|---|---|
| Task button under the pointer | A near-white outline, stronger than the blue one on the active window | A soft gray outline and white text. The active window keeps a blue outline, slightly lighter |
| Minimized task | Darker button and a dash, with icon and text at full strength | Icon and text are dimmed too, until the pointer is over the button |
| Quick launch hint | Always 300 pixels wide, mostly empty for short names | As wide as its text. Long names are cut at the same length as before |
| Separators beside quick launch and in the task menu | Iced’s default tone | The tone used by the other separators |
| Network and battery text | A faint green tint | The neutral light gray used elsewhere |
| Search field in Start | Text began 6 pixels before the names in the list | Icon and text line up with the list |
| Workspace arrow in Start | 2 pixels off the chevron below | Centered above it |
| Keyboard shortcuts page | Text 2 pixels inside the header, one cap holding two shortcuts, spaces around `+` | Lined up, one cap per complete shortcut, written `Super+T` as in the rest of the panel |
| Search without results | “0 matches” above “No matches” | “No matches” only |

Alternatives that share a modifier, such as `Super+PgUp / PgDn`, stay in one cap. Separate caps read as if PgDn worked alone.

The hint measures its text before opening its surface. Drawing a small box inside the old 300-pixel surface looked right on a graphics card, but software rendering has no transparency and left a black block beside it.

## Verification

Run on the Intel Iris Xe test laptop in private sessions with virtual outputs.

| Check | Software | Iris Xe |
|---|---:|---:|
| Formatting, Clippy | Passed | — |
| Unit tests | 166 | — |
| [Private session cases](../../crates/evergreen-session/tests/private.rs) | 95/95 | 49/49 taskbar and menu cases |
| Panel cases | 32/32 | — |
| Sandbox permissions | 1/1 | — |

`check-apps` passed `panel`, `lock-menu`, `lock-menu-rtl`, `lock-menu-keys`, `lock-menu-search`, `quick-firefox`, `quick-dolphin`, `konsole`, `search` and `browser-defaults` with software rendering. Two session cases sample the new hover outline.

## Remaining

- Physical display and the installed trial are untouched.
- The hint was viewed left to right. The mirrored session case checks its position from the right edge.
