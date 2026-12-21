# L14 and L15 · First trial polish check

**2026-12-21 · [M4](../../ROADMAP.md) · [Grove](../decisions/0004-grove.md) · [Test guide](../DEVELOPMENT.md)**

The [first personal trial](2026-12-21-hdmi-resume.md) went well overall. The Start menu felt short and its icons and text needed more consistent spacing. Keep the two columns, quick launch order and menu-only search. A second concern was how to start typing on the plain green lock screen.

## Menu layout

The [panel](../../crates/evergreen-panel/src/main.rs) waits for the background on the bar’s output, then measures the usable height before requesting the first menu frame. This avoids guessing from the bar width or the scale factor. The search field stays in place across pages. The two footer actions align on the home page. The menu closes if a display change would move actions under a held pointer by switching layouts.

| Usable logical height | [Menu](../../crates/evergreen-panel/src/launcher.rs) | Application rows on home | Search and All applications |
|---|---|---|---|
| At least 372 px | 496 × 360 | 60 px, 32 px icon | Six rows of 40 px |
| Shorter, tested down to 316 px | 496 × 268 | 40 px, 22 px icon | Five rows of 32 px |

The previous menu was 480 × 264. The larger layout gives three application shortcuts and four desktop commands equal total space. Aligned headers and footers give both columns common boundaries. The app name sits above its role when available. Skip redundant or empty roles. Keep search keywords out of captions. Lock has its own button at the outer edge of Desktop. [Paging](../INTERACTIONS.md) follows the visible list, including scroll limits, selection and activation.

## Physical checks

Used the three binaries and PNG extracted from the [Arch trial package](2026-12-21-trial-entry.md) 0.1.0-2, verified against the release build. Ran two bounded `--test-console --test-lock` sessions under a separate unprivileged test login with a temporary home, private network and independent return path. The established trial login stayed locked on 0.1.0-1. Only the disposable sessions received scripted input and captures.

- River 0.5.2 used DRM, libinput and GLES2 on the built-in 1920 × 1080 Intel display. Reviewed Grim captures of Home, `term` and All applications at 100%, 125% and 200%. Both columns, Lock, the app names and roles, the selected result and all six list rows fit. At 200% this display still has 540 logical pixels of height.
- Searching for `lock screen` and pressing Enter at 100% and using Super+L at 200% each started one swaylock 1.8.6. Both swaylock and River confirmed lock. Both captures showed the instruction, padlock and live ring with space between them.
- On the first run wlroots reported a failed display controller disable after switching away and pausing the DRM device. Stopping the disposable session before returning on the second run produced no such error. The internal panel was on and the original trial locker was still running after both returns.
- The captures check rendered content. No local password entry, physical wake, HDMI change or human evaluation of the new build took place. Check readability and a real unlock with a local operator after an upgrade. [Earlier wake and HDMI evidence](2026-12-21-hdmi-resume.md) used the plain locker.

## Regression checks

With software rendering and the laptop’s Intel render node, ran `./scripts/check-session --gtk`, `./scripts/check-f04`, `./scripts/check-f01 --sandbox` and `./scripts/check-apps --locks`. Final results on each renderer included formatting, Clippy, build, 142 unit tests, one service test, 83 session cases, 32 panel cases, one permission case and 43 isolated cases. The panel suites overlap. Both runs reproduced the [known missed unlock between managers](2026-12-21-locked-recovery.md) and completed a second lock cycle.

- [First buffers](../../crates/evergreen-panel/tests/support/scale.rs) on 1280 × 720 were 496 × 360, 620 × 450 and 992 × 536 at 100%, 125% and 200%. The last uses the compact layout. Checked the mirrored layout, Back, scrolling, a held press, workspace navigation, both directions of lock activation and Hangul composition.
- Two initial terminal assertions sampled a glyph. Moved the selection sample into the row gutter. The first full Intel panel run also timed out waiting for a key after dismissal when the original window had closed. The [case](../../crates/evergreen-panel/tests/river.rs) now keeps the keyboard attached, requires a fresh keyboard enter on the survivor and sends a single key. An enter on the newcomer fails the test. It passed 20 Intel and 12 software repeats, then both full panel reruns. This tests recovery after focus returns. The initial timeout alone does not establish why the key went missing.
- [Prompt tests](../../scripts/tests/sleep.py) used a private sleep service, tested confirmation and renewal, and checked screen coverage, gaps, synthetic typing and clearing without submitting to PAM. An early 200% capture put the ring too close to the letters. Reduced the radius and checked the gaps on 1280 × 720 at 100% and 200% and 960 × 600 at 125%. Unreadable artwork kept a green background. A build without the image follows the original lock path.
- Intel runs of `./scripts/check-apps` passed `walkthrough-firefox`, `walkthrough-chrome`, `launch-firefox`, `launch-chrome`, `launch-kwrite` and `reuse`. River logged frame timeouts in the browser runs. Both walkthroughs restored the documents at 125% and 200%.

The release `search` case measured time from the input command to a captured result with 30 hits and 30 misses per renderer. These samples include capture overhead.

| Renderer | Hit median | Hit p95 | Miss median | Miss p95 |
|---|---|---|---|---|
| Intel | 24.0 ms | 33.4 ms | 16.8 ms | 35.7 ms |
| Software | 16.6 ms | 34.0 ms | 17.2 ms | 33.6 ms |
