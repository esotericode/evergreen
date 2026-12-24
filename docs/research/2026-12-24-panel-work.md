# Less work for each menu

Work ID: L52. Date: 2026-12-24. After [L51](2026-12-24-start-speed.md) the maintainer asked for performance problems in the code itself and did not want process priorities changed. The rules from L51 never reached a computer in an installed release and are gone from the package. Evergreen runs at the priority that the login gives it.

## What the panel did too much of

A Wayland log of the panel, timers inside a throwaway copy of the shell library, and counters from `/proc` showed three things.

**A surface nobody sees.** While a menu was open, a transparent surface behind the windows caught clicks on the empty desktop. It covered each output, needed a swapchain of that size, and cost as much as the menu. The volume, network, notification and window menus waited for it, and so did the first Start after a login.

**Every new window was set up twice.** The shell library creates the drawing surface at its final size, and then configures it for the same size again. On the GPU that throws the first swapchain away. Each setup asks the compositor about ten questions and waits for the answers.

**A reply to every traffic counter.** NetworkManager can publish how many bytes an interface moved, every half second if any program ever asked for that. On the second laptop it did. The panel took each report as news and read the complete state of NetworkManager again, twice a second, all day.

## What changed

- The [wallpaper](../../crates/evergreen-panel/src/wallpaper.rs) already covers each output, on a thread and a connection of its own. It now takes clicks while a menu is open and tells the panel which menu to close. It ignores them the rest of the time, as before. A panel without a session has a single transparent pixel instead of a picture.
- The size of Start follows from the width of the bar and the height of the output, which the panel knows anyway. Nothing waits for a measurement.
- The panel used a local copy of iced_exwlshell with one change. It remembered the size that a new surface was created with. Upstream 0.21.4 is the latest version and still configures twice. L57 removed the copy again, see below.
- The [network list](../../crates/evergreen-panel/src/network/service.rs) ignores traffic counters.

## Results

Both versions ran in a private session on the GPU of the idle test laptop (Core i5-1145G7, 1920×1200, 125%, 60 Hz). Each time runs from the press on Start to the first commit with contents.

| 38 openings each, alternating | Release 31 | This change |
| --- | --- | --- |
| Median | 15.9 ms | 13.3 ms |
| Slowest tenth from | 28.1 ms | 16.6 ms |
| Slowest | 29.7 ms | 22.2 ms |

| One opening and closing | Release 31 | This change |
| --- | --- | --- |
| Processor time of the panel | 25.1 ms | 19.1 ms |
| Processor time of River | 18.1 ms | 14.6 ms |
| Turns of the panel on a processor | 370 | 191 |

Release 30, which the second laptop still runs, took about 32 ms on the same laptop. A click on the empty desktop now also closes a menu right after it opens. In L51 there was a gap of about 20 ms.

With all processors busy, eight openings each were too few to tell the versions apart. The scheduler decides more than the code there.

## Tried and left alone

- Iced creates a new 2048×2048 image atlas for each window, 16 MB of graphics memory even for a few small icons. An atlas of 256×256 saved another 1 to 2 ms. That would mean a changed copy of Iced itself, so it stays as it is.
- Keeping the closed menu around, hidden, would avoid most of the remaining time. It would also have to change layer, input and keyboard focus on every use. The gain is less than one frame at 60 Hz.

## Checks

- 276 unit tests and 37 panel cases with a private River passed.
- All 77 session cases passed with software rendering in 68 seconds. On the GPU 76 passed. The case for power settings missed a frame while the laptop also compiled, and then passed six times in a row.
- `search`, `volume`, `notification-list`, `wifi`, `tray` and `reuse` of `./scripts/check-apps` passed.
- A new wallpaper case clicks twice without moving the pointer in between. The first click closes the menu, the second reaches the desktop.

## The copy of iced_exwlshell is gone (L57)

The maintainer found a copy to look after too much for a few milliseconds. L57 went back to the published version, together with 17 newer libraries. Same laptop and GPU, 1920×1200 at 125%, three runs of 14 openings for each version, alternating:

| From press to menu | Release 33, with the copy | L57, without it |
| --- | --- | --- |
| Median of each run | 10.3, 12.0 and 12.2 ms | 15.4, 14.8 and 16.5 ms |
| Slowest | 16.4 ms | 22.7 ms |
| First opening | 17.0 to 17.6 ms | 19.3 to 21.3 ms |

Somebody was signed in on the laptop during the runs. Release 30 took about 32 ms. The wallpaper still takes the clicks beside a menu, which needs no copy.
