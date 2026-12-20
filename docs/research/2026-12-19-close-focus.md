# Focus during close and menu dismissal · Q3-R

2026-12-19 · M2 · [Test commands](../DEVELOPMENT.md) · [Interaction rules](../INTERACTIONS.md)

[PR #6](https://github.com/esotericode/evergreen/pull/6) merged at `dc407e3`. Its [post-merge workflow](https://github.com/esotericode/evergreen/actions/runs/50559284192) passed on the third attempt. Two earlier failures deserved separate checks.

## A save prompt can arrive before the other application closes

Minimize a GTK document, open a second application, then confirm exit. The manager restores the document and requests normal close from both clients. The [first fix](2026-12-19-physical-console.md) addressed returning to the document **after** dismissing its dialog. In the [failing run](https://github.com/esotericode/evergreen/actions/runs/50559284192/job/156007489517) the prompt itself never reported focus.

A controlled comparison on the Intel laptop used the [synthetic document](../../crates/evergreen-session/tests/fixtures/document.py) and a second GTK window in a private River session. On `dc407e3`, immediate close passed. Delaying the second close by 600 ms left the document and dialog on screen with no focus, using both Intel and software rendering. With the proposed one-second probe on the unchanged manager, the panel again reported three windows with focus on the second, then two with no focus. The minimized document was absent from the focus history. A dialog of that document was ineligible while the other application still had focus.

The [manager](../../crates/evergreen-wm/src/policy.rs) now remembers the actual windows asked to close on confirmed exit or task-menu Close. It checks the direct parent after River supplies the complete batch. The first eligible child of a visible target can come forward for up to three seconds. A new window still cancels exit immediately. A pending focus choice wins. A user selection, layer focus, lock transition or restored history clears this opportunity. A closed or hidden parent loses eligibility. Other windows still follow the ordinary focus rules. When the last window closes in the same batch that a new one appears, an empty history no longer blocks the first newcomer.

Parentage is a hint about the relationship. An application can open a different child in response to Close. Evergreen cannot identify the contents of that child or guarantee that it is a save prompt. Multiple simultaneous prompts and prompts arriving outside the grace interval can require an explicit window selection.

The [live regression](../../crates/evergreen-session/tests/private.rs) keeps the [second app](../../crates/evergreen-session/tests/fixtures/slow-close.py) alive until both the GTK client and manager report the focused prompt. The test then releases the second app, checks that the dialog retains focus and confirms typing returns to the document after Escape. A separate case closes an inactive document from its task menu and checks that cancelling returns typing to the previously active client. Unit tests cover same-batch closure, surviving history, expiry, a newer selection, a focused layer and repeated prompt attempts.

## Keyboard delivery after Escape

The [earlier panel job](https://github.com/esotericode/evergreen/actions/runs/50559284192/job/156005894278) counted no press at the client after dismissal. A fixed pause after Escape cannot prove focus has returned. The [panel tests](../../crates/evergreen-panel/tests/river.rs) observe the client losing keyboard focus, the manager releasing layer focus and a fresh keyboard enter at the client. Only then do they send the test key once. Both passes still require exactly one press, the expected character and the expected edit sequence. The reopened plain-text case still sends Escape and the next edit together.

Seven session checks now wait for the receiving client's log to catch up. They preserve checks against unintended recipients and the two sequences that deliberately send Return and a letter together. A narrow tray check initially sampled an unscaled task position. It now waits for a new focus report after Escape.

The tests cannot establish that a real keystroke typed during the dismissal transition reaches the application. Under heavy load, repeat rapid Escape and typing by hand on the dedicated login. Keep that observation separate from checking delivery once the app owns focus. The [older Hangul and input method observations](2026-12-18-floating.md) remain open.

## Load checks

Ran the two panel cases on the test laptop with private software-rendered outputs, three test processes at a time and a bounded CPU worker pinned to each of eight logical CPUs. The first pass with the new keyboard focus wait exposed two earlier points of failure. Two plain runs timed out waiting for the pointer to enter the bar after resizing, and one Hangul run observed only one of the two expected preedit updates.

The test now checks the newly covered margin of the 125% bar before positioning the pointer. It waits for each composition and filter update as the sequence advances and verifies both commits. The final run passed all 40 plain and 10 Hangul cases with all eight workers still busy. Each case opens the menu twice. These are correctness checks under load. They do not measure input latency.

## Dedicated laptop

Used the [isolated console](2026-12-19-session-review.md) on the internal 1920 × 1080 display at 100% with injected input. With the second task held open, the manager reported three windows and focus on the prompt. The prompt retained focus when the second task exited. Escape returned typing to the document. Closing the inactive document through Super+T and its commands also focused the prompt. Cancelling returned focus to the other app. After opening and dismissing the launcher the test client received the marker. The session exited normally and the original desktop resumed.

River reported two frame deadline warnings, one near initial document mapping and one during exit cancellation. Physical keyboard timing and visible frame defects were not measured.
