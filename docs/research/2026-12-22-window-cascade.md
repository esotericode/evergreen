# W29 · Opening repeated windows

**2026-12-22 · Trial release 13**

## Design check

“I opened ten terminals. Where are the first nine?” Look at the windows themselves. A short diagonal step leaves a strip of the previous title in view to click or drag. Keep the newest window active and leave existing work where the user put it. Closing the new window should reveal the old stack without rearranging it. Leave prompts, snapping, task switching and restore behavior alone.

## Placement

The [manager](../../crates/evergreen-wm/src/main.rs) considers a window once, when it first has content. Use visible, independent floating windows on this workspace and output with the same nonempty application ID and content size. Titles can vary. Minimized windows do not count.

Start at the usual center. [Step down](../../crates/evergreen-wm/src/geometry.rs) one title height (36 logical pixels) and right 12. Shorten the vertical step when space is tight. At the bottom, start another column at the top of the work area, keeping a wider strip of earlier titles exposed. Use current rectangles, including windows placed in this update. Avoid filling a gap at the center if that would cover the start of a later title.

The search is bounded by the matching windows. If the work area fills up, titles can overlap. Very large windows may have room to shift along only one axis or none at all. Preserve the requested size and ordinary fit rules.

## Evidence

- Before the change, four Konsole windows opened at one position. Four Alacritty windows did the same.
- On the laptop's physical 1920×1080 display at 100%, a disposable login ran ten Konsole 26.12.0 windows on River 0.5.2. Seven stepped down and three wrapped to the top. All ten titles were visible with launches spaced 380 ms apart and again at 160 ms. Scripted typing closed all ten in each run. River logged inactive text input warnings during focus changes. No missed input was observed.
- The [isolated application checks](../DEVELOPMENT.md) passed on Iris Xe and software with ten Konsole windows at 1920×1080 and ten Alacritty 0.17.0 windows at 1280×720. Earlier positions stayed fixed. Clicking each earlier title and typing `exit` closed the intended terminal. KWrite, Firefox and Google Chrome regression checks covered documents, snapping and dialogs.
- [Private River checks](../../crates/evergreen-panel/tests/support/frames.rs) cover simultaneous launches, focus, restore, workspace changes, minimizing, other applications, dialogs and two virtual outputs. Under load, opening a window immediately after virtual pointer motion sometimes targeted the previous output. The test now waits for pointer entry or leave before launching. All 21 frame tests then passed six times each on Meteor Lake and Iris Xe.
- Physical [HDMI](../tracking/SECOND-DISPLAY.md) remains queued. Rapid cross-display launches before pointer delivery are outside the synchronized test.
