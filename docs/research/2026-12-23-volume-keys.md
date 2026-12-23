# L36 · Volume and mute keys

**2026-12-23 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## Design check

“Turn this down” should not need the mouse. The keys are printed on the laptop, so nobody has to find them. They have to work over any application, keep the keyboard where it is and say what happened.

A speaker, bar and percentage appear above the taskbar, in the place and style of the [brightness meter](2026-12-22-brightness-keys.md). The panel draws the level the audio service last confirmed, never a guess. The [speaker popup](2026-12-22-tray-volume.md) stays the place for a precise level and for the name of the output.

| Question | Answer |
|---|---|
| How big is a step? | 5%, the same as brightness. The popup keeps its 1% steps. |
| Does Up unmute? | Yes. Someone who presses Up wants to hear something. Down leaves mute alone, so it can never make a sudden sound. |
| Can Up get too loud? | It stops at 100%. An output that another program amplified beyond that keeps its level on Up. Down brings it to 100% first. |
| What if headphones are unplugged while a key is held? | The hold ends. It never carries over to the other output. |
| What if there is no output? | The same surface says **No audio output** or **Audio unavailable**. |
| With the popup or Start open? | Both stay open. The popup shows the change itself, without a second meter. |

The keys are off at the lock screen, like every other shortcut. Muting a locked laptop is a fair wish. It would need an exception to the lock boundary, so it is left as an open choice.

## How it works

1. The [manager](../../crates/evergreen-wm/src/shortcuts.rs) binds the three keys and sends a press or release to the panel on the private channel, now version 14. A press older than 350 ms is dropped. A release always counts.
2. The [panel](../../crates/evergreen-panel/src/volume.rs) repeats a held key after 420 ms, then every 120 ms, with at most 20 repeats if the release gets lost.
3. The [audio worker](../../crates/evergreen-panel/src/audio.rs) reads the current level and mute state just before each change. Two quick presses of Mute are therefore two toggles, even when the first is not confirmed yet.
4. The [notice surface](../../crates/evergreen-panel/src/feedback.rs) now keeps its own time. The newest notice wins, whether it comes from a volume key, a brightness key or a cancelled restart.

This also changes two older details in the popup. Right on an output amplified beyond 100% no longer lowers it to 100%. A second change that the audio service refuses should no longer hide the error from the first. Only the first of these has a test.

## Verification

Run on the Intel Iris Xe test laptop in private sessions with virtual outputs.

| Check | Software | Iris Xe |
|---|---:|---:|
| Formatting, Clippy, locked build | Passed | — |
| Unit tests | 208 | — |
| [Private session cases](../../crates/evergreen-session/tests/private.rs), Noto Sans | 103/103 | 103/103 |
| Private session cases, DejaVu | 103/103 | — |
| Panel cases, Noto Sans | 37/37 | 37/37 |
| Panel cases, DejaVu | 37/37 | — |
| [`volume` and `volume-keys`](../../scripts/tests/volume.py), three runs each | 6/6 | 6/6 |
| `check-apps --locks` cases, run in parallel groups | 54/54 | — |
| Other `check-apps` cases | 33/34 | — |
| Sandboxed permission check | Passed | — |

The meter was viewed at 100% with a normal, muted and amplified level and with no output.

**A faulty test, now fixed.** `buttons-breeze-firefox` failed in the parallel run. With six copies at a time it failed 19 of 24 repeats here and 18 of 24 on `main` at `7346840`. Most of them waited ten seconds for Firefox to return to its earlier size after Restore. The desktop had restored the window correctly, to 1242 × 676. The [test](../../scripts/tests/applications.py) had noted the wrong starting size. Under load it read Firefox while the window was still maximized and then waited for that size to return. It now waits for a settled size that is not maximized. After that, 24 of 24 repeats passed under the same load.

`volume-keys` uses virtual speakers and headphones in a private PipeWire graph with synthetic keys. It covers single, quick and held presses, typing with the meter visible, quick mute toggles, an amplified output, switching and removing the output during a hold, the open popup and Start, a missing output, a restart of the audio service and a locked session. Levels were read with both `wpctl` and `pactl`.

**Hosted checks.** [Both jobs](https://github.com/esotericode/evergreen/actions/runs/51416536871) passed in [PR #48](https://github.com/esotericode/evergreen/pull/48).

## Remaining

- **Physical keys.** No one has pressed them yet. Check that one tap gives one step and that the firmware does not add its own.
- **Microphone mute and media keys.** The laptop’s microphone, play and pause keys still do nothing.
- **Volume at the lock screen.** See above.
- **HDMI and Bluetooth audio.** Covered by the [second-display session](../tracking/SECOND-DISPLAY.md).
- **Refused changes.** The message **Volume not changed** was not triggered by a real service.
