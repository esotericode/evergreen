# L18 · Default terminal in Evergreen Settings

**2026-12-21 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Design check before implementation

“Open a terminal” should open a window ready for typing. “Use Konsole every time” is a preference about which application handles that action. In [Evergreen Settings](2026-12-21-settings.md), **Applications → Default terminal** groups the choice with other app defaults. The window can stay open while you try a launch. Adding a picker to Start would interrupt the common launch path and put configuration in a menu that closes on activation. See [0007](../decisions/0007-settings-and-start.md).

Select an app with a click or the arrow keys. **Current** marks the saved choice and the radio button marks the pending one. **Apply** or Enter saves just this choice and keeps focus in Settings. Escape discards it. **Automatic** removes the override and shows which app the session would use. The [interaction guide](../INTERACTIONS.md) covers navigation.

## Scope and recovery

- Start’s Terminal action and quick launch slots set to `@terminal` follow the preference. Specific application shortcuts, running terminals, other desktops and file associations are unchanged.
- The [shared scanner](../../crates/evergreen-settings/src/desktop.rs) respects XDG priority, hidden overrides, visibility, category and executable checks. Both processes use workers. Settings lists eligible apps with a storable ID by name, showing IDs for duplicate names. Automatic honors the session fallback or chooses the first eligible desktop ID in lexical order.
- The [picker](../../crates/evergreen-settings/src/terminal.rs) tracks desktop IDs across changes. If the chosen terminal disappears, its ID stays visible and the shortcut becomes unavailable (since [L72](2026-12-27-settings-pages.md) the default terminal stands in). Reinstall it, choose another or restore Automatic. A missing pending choice cannot be applied.
- [Apply](../../crates/evergreen-settings/src/lib.rs) rechecks the chosen entry, reads the latest file and compares the field it intends to change. A conflicting external edit replaces the pending choice and asks you to choose again. Invalid input disables Apply until repaired. The same locked, atomic write path serves both pages. External editors can still race the final rename. [The panel](../../crates/evergreen-panel/src/applications.rs) rechecks the individual entry again on launch.

## Evidence

Use the [build guide](../DEVELOPMENT.md) with Rust 1.100.1 and River 0.5.2. Both environments ran private sessions with temporary homes and injected input. The test laptop used the Intel render node with virtual outputs. No personal login received input.

| Check | Observed result |
|---|---|
| [Two live cases](../../crates/evergreen-session/tests/private.rs) filtered by `terminal_settings` | Passed five consecutive repeats per case on software and Intel after the final adjustment. Confirmed cancellation, selecting a different app from an external edit, launching it from Start, retaining the old wallpaper, removing the preferred app, a disabled slot and a working automatic launch. |
| Unit coverage | Masked entries, duplicate names, invalid IDs, stale writes, comments, quoted keys, CRLF, competing selections and rollback to omission passed. |
| [Release 5](2026-12-21-trial-entry.md) from the unpacked Arch package | Checked all four binaries against the build. Super+3 opened Konsole 26.12.0 after Apply. After Home and Enter restored Automatic, searching for Terminal opened Alacritty 0.17.0. Each shell wrote its own marker in the disposable home and exited. |
| Layout and live changes | Inspected 100%, 125% and a 200% half-width snap. Adjusted the list to fit all five rows at the default window size and reserve scrollbar space only when needed. At 125% a Konsole session fallback, missing ID, invalid edit, external repair and reset preserved the unrelated comment. |
| Regression checks | Formatting, Clippy with denied warnings, locked workspace build, 152 unit tests, one provider, 91 live session cases including GTK, 32 distinct live panel cases and sandbox permissions passed on both renderers. The 43 isolated lock, idle, sleep and seat checks passed on Intel before the final Settings layout adjustment. |
| [Application checks](../../scripts/check-apps) on Intel | Alacritty, Konsole, Firefox and Chrome walkthroughs and loaded search passed. In a separate search run, 24 selected results preceded the delayed icon. For 30 hits the median injected command to capture was 25.0 ms and p95 was 33.0 ms. This does not measure physical latency. |

The initial pointer test could mistake a wallpaper highlight for the terminal row and activate the wrong page. It now waits for the tab and Apply hover states and checks the file and launch result. River logged occasional frame deadlines and an inactive input diagnostic. Konsole warned about an empty shell in the private environment and opened the account shell. The [trial launcher](../../crates/evergreen-session/src/trial.rs) supplies the login shell. Both private terminal launches accepted typing.

Still to observe after a clean upgrade of the trial account — finding the preference without instructions, a new login with the saved choice and [HDMI disconnection](../tracking/SECOND-DISPLAY.md). The installed trial was left unchanged.
