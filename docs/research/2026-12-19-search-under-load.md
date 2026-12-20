# B12 · Menu search under load

2026-12-19 · M2 · [Q3](../QUALITY.md) · [Commands](../DEVELOPMENT.md)

Tested `3369815` with the B12 test changes on a dedicated Dell Latitude 5520. The existing filter passed. This work adds checks and measurement tools and leaves the shipping panel unchanged.

## What can match

The [GTK fixture](../../crates/evergreen-session/tests/fixtures/search.py) opens a uniquely named file, displays its contents, adds it to the disposable recent list and reads the saved bookmark back with GLib. On the first physical run GTK reported success but wrote malformed XML because the application lacked a program name. The fixture now sets that name and requires a fresh parser to find the entry. The results below use the corrected fixture.

The [live session test](../../crates/evergreen-session/tests/private.rs) alternates a known application with a filename stem, a word from the file, an entry with a missing required executable and an unmatched URL. Each miss shows the empty state. Enter leaves the menu usable and starts nothing. Removing the current match clears the selection. Installing a matching application while the query is present adds a row without selecting it. Down then Enter launches that application exactly once. A [tray owner](../../crates/evergreen-session/tests/fixtures/tray.py) withholds property replies throughout.

## What the edit does

The [trace](../../scripts/check-search) runs one [unit test](../../crates/evergreen-panel/src/launcher.rs) in a temporary home. It opens the panel model, holds the icon task pending and removes the catalog's source directory. The marked interval covers the [panel handler](../../crates/evergreen-panel/src/main.rs) for name and keyword matches, misses, submission on a miss, clearing and retyping. The late icon is delivered after the interval and preserves selection.

With strace 7.3 following the test's threads, the only traced calls at the boundaries were the two marker writes. No file, network, process or descriptor calls occurred between them, including writes to an already open socket. This checks synchronous dispatch and filtering. It excludes subsequent Iced task execution, drawing, catalog scans, icon decoding and application activation. See also the [earlier live trace](2026-12-19-applications.md). Places needs a separate check when those shortcuts exist.

## Offline timing

CachyOS, Linux 7.3.9, Core i5-1145G7, AC power, balanced profile, Mesa 26.3.1, River 0.5.2, Rust 1.100.1 release build. The [offline runner](../../scripts/check-apps) uses a new network namespace, home, bus and 1280 × 720 virtual output at scale 1 each time. The Intel runs checked GPU activity in both River and the panel. Software runs used Pixman and tiny-skia. River protocol tracing was off.

1. Start a search with no matches. Wait for a tray property request to stall. The service keeps the request unanswered and the panel can time it out.
2. Publish 1,024 desktop entries in one rename. The target icon queues behind 192 SVG paths. Wait for the unselected result, then alternate a letter that gives a miss with Backspace to restore a unique match. Confirm the loaded green icon eventually replaces the letter.
3. The [probe](../../scripts/tests/applications.py) starts a monotonic clock before invoking wtype 0.4 for a single key. It samples a 256 × 64 region with grim 1.5.0 until it sees either the empty-state magnifier or a highlighted row with text. The interval includes process startup, input injection, rendering, readback and pixel checks. No application launches.
4. Run four fresh sessions per renderer, alternating which renderer goes first in each pair. Discard three warm-up pairs per session and record 30 further pairs. Pool the reported microseconds by renderer and result. Times below are milliseconds with p95 by nearest rank.

| Renderer | Result | Samples | Median | p95 | Worst |
|---|---|---:|---:|---:|---:|
| Intel | Match | 120 | 16.82 | 33.30 | 34.76 |
| Intel | Miss | 120 | 16.55 | 33.17 | 35.97 |
| Software | Match | 120 | 32.70 | 33.60 | 35.29 |
| Software | Miss | 120 | 17.06 | 33.78 | 35.54 |

All 480 measured edits passed with no timeouts, panel restarts or River frame warnings. The match appeared before its icon in 106 Intel samples and 100 software samples. Individual session medians varied by about one frame. These captures cannot establish key-to-photon latency or a pass against the presentation target. Repeat with physical input and presentation measurement before drawing that conclusion.

## Built-in display

Used the [dedicated console procedure](2026-12-19-physical-console.md), a debug build, the real 1920 × 1080 output and injected keys. With the document open and the tray owner stalled, all four misses survived Enter at both 100% and 125%. KWrite then appeared as the only selected result. At 125%, adding the same 1,024 entries with lighter SVGs showed the unselected row. Editing to a miss and back showed a selected row with a letter, then the green icon in the same place.

River reported five frame deadlines before the first test window appeared in the panel state and none during the repeated checks. One panel served the session. The manager logged a layout channel failure after confirmed exit. The wrapper returned zero, removed the temporary session and restored the original console. Watch for any such channel failure before shutdown. Manual typing, mirrored layout and the rest of Q3 remain open.
