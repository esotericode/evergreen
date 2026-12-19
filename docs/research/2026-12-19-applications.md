# B06 · Browse and launch installed applications

**2026-12-19 · M2 · [Grove](../decisions/0004-grove.md) · [Q3](../QUALITY.md) partial**

Open Evergreen with Alt+F1. Choose **All applications** or type an application name. The two-column home and the list share one popup and a fixed search field. The full width of the list leaves room for a desktop ID beside a duplicate name. [Keyboard and pointer behavior](../INTERACTIONS.md) applies to the installed programs visible inside the session.

## Targets and updates

The [catalog](../../crates/evergreen-panel/src/applications.rs) uses the existing desktop entry parser. It accepts visible applications with a usable default Exec command and checks TryExec when supplied. It excludes entries requiring a terminal. The [terminal preference](2026-12-19-terminal.md) controls the shortcut independently. Other eligible terminals remain available by name.

The [watcher](../../crates/evergreen-panel/src/applications/watch.rs) observes application directories and their creation. It can miss changes confined to an executable elsewhere. The [launch worker](../ARCHITECTURE.md) checks the displayed entry again before spawning. A missing command can therefore produce a launch error even while its row is visible. D-Bus-only activation, launching inside a terminal, icons and live locale changes remain open.

The [private tests](../../crates/evergreen-session/tests/private.rs) install programs that record their own ID and map a window. They check the program that actually ran, focus and menu dismissal. Run the targeted and full checks in [Development](../DEVELOPMENT.md).

- Two programs shared the same name. Installing a third above the highlighted one moved the selection with its target. Removing a selected program left the other match unselected until the next deliberate choice.
- Changing the list during a held click cancelled it. The first implementation then lost text focus and ignored Return. The panel now restores focus after a press outside the input without moving the cursor when editing text.
- On a 640 × 360 logical output, keyboard paging reached the eleventh of fourteen fixtures. Escape backed out and closed without a launch. Reopening, filtering and clicking the scrolled row started that exact fixture.
- Early pointer tests intermittently missed a press or highlight. Waiting for the new pointer's visible hover before pressing gave eight consecutive passes of all four application cases on Intel. The tests still check the pressed state and the launched ID.
- Unit tests cover a hidden override of a nested desktop ID, command replacement under the same ID, filtering after the source directory disappears and keyboard navigation across a longer list. The earlier terminal recheck test holds its changed file open through activation so the close notification cannot win the race.

## Native checks

ThinkPad T14 Gen 5, Intel graphics with i915 and Mesa 26.3.2, private River 0.5.2, Rust 1.100.1. The GPU runs use a real render node with virtual displays and input. The [offline runner](../../scripts/check-apps) isolates the applications from the network and login profile. Each menu case started with no existing application windows at 125% scale and used the installed desktop entry. Both River and the panel showed GPU activity.

| Application | Action | Result | River frame warnings in the run |
|---|---|---|---|
| Firefox 162.0.1 | Type firefox and press Enter | One focused task, Alt+F4 emptied the bar | 2 |
| Google Chrome stable 159.0.8154.112 | Type google chrome and press Enter | One focused task, Alt+F4 emptied the bar | 1 |
| KWrite 26.12.0 | Type kwrite and click the result | One focused task, Alt+F4 emptied the bar | 0 |

The warnings count waits across each run. See the [startup investigation](2026-12-19-firefox-startup.md) for the distinction from visible frame defects. Reuse with existing browser windows, launch tokens and quick launch remain separate [compatibility checks](../COMPATIBILITY.md).

## Search and display checks

Used grim on private 1280 × 720 outputs at 100%, 125% and 200%. The 125% list showed 39 eligible installed applications on this host. Paging held the search box in place and kept the highlight visible. At 200% the panel and search field fit below five rows. Mixed Arabic and Latin text rendered in a selected row. Long duplicate names clipped at the ID column. Very long names or IDs can still be cut off. Mirroring and physical display timing remain untested.

For a separate GPU spot check, opened a uniquely named synthetic document in KWrite and added its name to the private recent list. Typed a Firefox match, the unique name and an unmatched URL. Captures showed one match, then zero and zero. Enter on each miss left the menu open.

Traced the private session with `strace -ff -ttt -e trace=%file,%process,socket,connect,sendto`. Used timestamps around the three queries and followed the panel PID and its threads. In the cold run the only calls in that set touched the Mesa shader cache. After first exercising a hit and a miss, a repeat showed no calls in that set during the query interval. Neither run showed application discovery on edits. This limited trace cannot exclude traffic over existing sockets or establish keystroke latency. River also emitted the [known inactive text input diagnostic](2026-12-18-floating.md). Q3 still needs provider stalls, icons, mirrored layout, tray interaction and latency checks.
