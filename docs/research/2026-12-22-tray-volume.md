# L28 · Volume beside the clock

2026-12-22 · Trial release 0.1.0-10 · `7f2ea4d`

## A quick adjustment during playback

“Turn this down” starts at the speaker beside the clock. The [popup](../../crates/evergreen-panel/src/volume.rs) puts the current output and confirmed percentage above the mute button and slider. Its dimensions stay fixed across level changes. A muted speaker has a cross, an Unmute label and a subdued track. A missing device or service gets a short explanation in place of the controls.

Use [Super+B, End, Enter](../INTERACTIONS.md) to reach the same popup. The speaker has a fixed place after the app icons even as items move into the overflow grid. Dismissal gives the keyboard back to the previous window. Volume and mute take effect immediately and independently. Device preferences belong in [Settings](../decisions/0007-settings-and-start.md).

## Keeping a drag on the intended output

The [worker](../../crates/evergreen-panel/src/audio.rs) assigns a fresh handle to each observed selection. Adjacent slider positions for that selection can replace one another in a queue of 16 edits. A mute request or keyboard step preserves the order. The worker reads the current default and channel levels before applying an edit, rejects obsolete handles and writes by output index. If the default changes after that read, a write already in flight can still reach the original output. Changing the selection or losing the connection closes the active controls.

The displayed level comes from the loudest channel. Requests scale the channels together up to 100%. If every channel was zero, the first nonzero change starts them equally. Existing levels above 100% remain visible. Muting leaves the level intact.

### Follow-up to L27

We reproduced the [missed update](2026-12-22-output-monitor.md) on the L27 code. During rapid replacements the existing connection could keep reporting a missing default even when fresh clients agreed on the new output. Additional reads over six seconds on that connection still returned `NoEntity`. The precise cause inside the service remains unknown.

After a missing default survives the 120 ms confirmation, reconnect if an output was selected or a new device arrived. An empty graph alone needs no reconnect loop. The updated observer passed three extended runs of 40 device cycles each, using a temporary copy of the [audio fixture](../../scripts/tests/audio.py) with the replacement loop raised from 3 to 40.

## Verification

Run [both isolated checks](../DEVELOPMENT.md) from a checkout. The [volume test](../../scripts/tests/volume.py) uses a real River session with virtual outputs in a private PipeWire graph. It checks the readings with both `wpctl` and `pactl`. The final case passed three times each on Intel Meteor Lake, Iris Xe and software rendering. The GPU runs used virtual displays. Visual review covered 100%, 125% and 200%.

- Muting preserved 42%. Moving to 50% kept the output muted. The keyboard reached 0% and 100%, and Up over the slider changed the level by exactly one point.
- With the mouse held down at 75% on Headphones, switching to Speakers at 51% closed the popup. Continuing the drag and releasing left both levels intact. Removing Speakers with the popup open also dismissed it.
- A test window regained focus and received the next letter after Escape, outside click, output change, removal and a second click on the speaker.

### Installed trial

The test laptop was signed out before upgrading from release 8. The package matched all four release binaries. The installed files matched the archive, the Plasma entry remained available and the previous package was retained. The trial panel used the login’s audio services with its own display and session bus.

On the built-in display the tester found the speaker, lowered the level and muted it. Both clients reported 40% muted. A second drag to 25% while muted matched both channels and the on-screen reading.

Both audio services later reported the output unmuted. The tester confirmed that pressing Escape and typing `b` without clicking left `ab` in KWrite. On the laptop keyboard, Super+B, End, Enter reopened the popup. Right raised the level by one percentage point and Left restored it. After Escape, typing `c` without clicking left `abc` in KWrite.

## Remaining checks

The [second-display session](../tracking/SECOND-DISPLAY.md) includes real HDMI audio. Hardware volume keys, output selection and testing a provider that denies writes remain open. No test played sound or changed levels automatically on the live account.
