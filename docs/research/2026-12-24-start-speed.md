# A faster Start

> **Replaced the same day.** The maintainer does not want Evergreen to change priorities, so [L52](2026-12-24-panel-work.md) removed the rules below before any release with them was installed. It also removed the invisible surface.

Work ID: L51. Date: 2026-12-24. The maintainer noticed a delay when opening Start on the second laptop and did not remember it from before.

## What the trace showed

A wrapper around the panel wrote every Wayland message with its time. A virtual pointer opened and closed Start in a private session on the GPU. Each figure runs from the press to the first commit of the menu with contents, and is a median without the first opening. It leaves out the real pointer, the compositor’s frame and the display.

**No release made it slower.** On the idle test laptop (Core i5-1145G7, 1920×1200, 125%, 60 Hz), releases 19, 22, 24, 25, 27 and 30 took between 29 and 33 ms.

**The priority did.** The second laptop (Core Ultra 5 135U) runs CachyOS with ananicy-cpp, which sets priorities by program name. Its rules put the login manager at nice 16 with idle disk access. Evergreen’s launcher, window manager and panel inherited that. River, Google Chrome and Konsole have rules of their own at −12 and −4.

| Release 30 on the second laptop | Idle | All 14 processors busy |
| --- | --- | --- |
| Normal priority | 33 ms | 39 ms |
| Inherited priority | 33 ms | 181 ms once, the other eight not within 0.9 seconds |

In the maintainer’s own session the panel had worked for 7.4 seconds and waited another 4.6 seconds for a processor. Some of that came from the busy runs above. River had waited 0.3 seconds for 22 seconds of work.

**Half of the rest went into something invisible.** While Start is open, a transparent surface behind the windows catches clicks on the empty desktop. It covers the whole output and takes about 15 ms to create, as long as Start itself. It came first.

## What changed

- The package brings [priority rules](https://github.com/esotericode/evergreen/blob/c88b364/packaging/arch/evergreen.rules). The window manager gets the same priority as River. The panel gets the same as Konsole and Google Chrome, because applications opened from Start inherit it.
- Start opens first. The invisible surface follows as soon as the search field can take text, so that no early letter gets lost.
- Start remembers how much room it had. After a change of the display size or scale it measures again before it opens, and so does the first opening after a login.

| Release 30 and the change on the idle test laptop | Before | After |
| --- | --- | --- |
| Median of two runs with nine openings each | 32 and 32 ms | 16 and 15 ms |
| Slowest | 36 ms | 20 ms |
| First opening after a login | 41 and 40 ms | 42 and 36 ms |

Two other orders were tried. Asking for both surfaces at once saved nothing, because one thread creates them one after the other. Creating the invisible one right behind Start was as fast, but lost a letter typed at that moment. The panel tests caught that, and a first frame of the wrong size after a change of scale.

For about 20 ms after Start appears, a click on the empty desktop does not close it yet.

## Checks

- Formatting, Clippy, 259 unit tests and the sound test passed.
- All 37 panel cases passed twice. 77 [session cases](../../crates/evergreen-session/tests/private.rs) passed in software and on the GPU. The 27 GTK cases run in the hosted checks.
- `search`, `tray`, `reuse`, `launch-kwrite`, `notification-list` and four `lock-menu` cases of `./scripts/check-apps` passed, and `wifi` three times.
- With too many suites at once on the laptop, `wifi`, a power case and a focus case failed once each. They passed in the calmer runs of the final version.
- ananicy-cpp 1.2.0 read the three rules from a scratch folder.
- The panel and the window manager of the running session were set to −4 by hand. After that the panel waited 0.01 seconds for 1.8 seconds of work.

## Remaining

- The first opening after a login takes about 40 ms.
- The menus for the volume, networks and notifications still open after their invisible surface.
