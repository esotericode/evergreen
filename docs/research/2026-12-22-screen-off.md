# L32 · Screen off after inactivity

**2026-12-22 · Trial release 16**

## Design check

“I want to leave music running with the screen off. When I plug in, leave it on.” Open **Settings → Power**, set **Turn screen off** on battery to a delay, and keep **Plugged in** at **Never**. This is a persistent choice under [decision 0007](../decisions/0007-settings-and-start.md). The [page](../../crates/evergreen-settings/src/power.rs) puts dimming and screen off beside the same power sources. It highlights the active column independently of the edited field. Four lists let the user compare the entire policy at once. A shorter or equal screen-off delay skips the visible dimming period.

The choices take effect together on Apply or Enter. Escape closes an open list before it can undo the page. Leaving the page preserves the draft. An unrelated charger change cannot discard it or change the target of keyboard input. Both new delays default to Never. If the system lacks a backlight, the screen-off row remains usable. Screen Lock is independent. **A dark screen does not mean the session is locked.**

The default, maximized and snapped views use aligned columns. At 125% and 200% the snapped view kept both power sources visible. On a 636 × 688 virtual output at 200%, the top navigation switched to icons and the table used shorter labels. The controls, Undo and Apply remained visible. The first UI test caught a drop-down that remained open on Escape. The fix dismisses its overlay while preserving the draft.

## Display behavior

River advertised v1 of [output power management](https://wayland.app/protocols/wlr-output-power-management-unstable-v1) and v2 of [idle notification](https://wayland.app/protocols/ext-idle-notify-v1). The [launcher](../../crates/evergreen-session/src/screen_off.rs) uses an inhibitor-aware timer on a separate Wayland connection from locking. It shares UPower and settings observation with [dimming](2026-12-22-idle-dimming.md). No external power command is needed by the installed session.

The first hardware probe used wlopm with a timed wake fallback. A key did not turn the panel on by itself. A second controller received the protocol’s failed event while Evergreen held a handle, even though wlopm printed “off” for a lit panel. Verify hardware with the connector’s DPMS state and measured backlight, independently of session logs.

Evergreen acquires controls only when its idle timer fires. It waits for an initial mode from every output, skips outputs already off and sends On only for its own requests. Receiving input before Off is acknowledged still queues a wake. It releases controls after wake. Changes to the effective delay or the output layout cancel the current cycle. Output power does not remove a monitor from the layout. If output power is missing, there is no fallback to disabling the connector. An unavailable or busy control must not block locking.

## Reproduction

Use the [dedicated console](../DEVELOPMENT.md), a synthetic desktop and an independent timeout that ends the session and switches back to the greeter. Use a disposable test login for disruption. The installed trial uses the same display policy. Avoid typing into a black screen. Moving the touchpad is sufficient.

1. With one built-in screen, record the connector state and backlight readings. Choose 30 seconds on AC. Play a visible video with an idle inhibitor for longer than the delay and verify the screen stays on. Stop playback, wait for Off, then wake with a modifier or pointer movement.
2. Repeat with the inactivity lock at one minute. Leave the display off through the lock. Wait for the compositor and locker reports, then wake and check that no desktop is visible. No password entry is needed for this check.
3. Run `./scripts/check-apps sleep-dimming` for the private playback and restore case and `./scripts/check-apps sleep-screen-off` for two outputs. The second checks a switch to Never, a second idle period, a lock and output removal. Only black or the expected cover may appear in the sampled return frames.

## Results

- **Hardware** — Intel Iris Xe, 1920 × 1080 eDP, kernel 7.3.9-1-cachyos, River 0.5.2, UPower 1.91.6 and swaylock 1.8.6. With mpv playing, the panel stayed on at 45,200 beyond the configured 30 seconds. After playback stopped, the dimmer requested 22,600 and panel power fell to Off with a measured backlight of zero. Keyboard activity restored On and both readings to 45,200. wlopm could query the output again. Orderly supervisor shutdown while dark also restored brightness and panel power.
- **Hands-on** — Used the packaged release on a disposable local login. Settings saved a 30-second AC timeout with dimming off. DPMS went Off after 30 seconds and the backlight read zero. The idle lock engaged at 60 seconds. Moving a finger on the physical touchpad restored On at 45,200. The maintainer saw green without any visible desktop. The same swaylock process remained active. This was a wake check, not an authentication test.
- **Warnings** — River timed out waiting for lock surfaces while the panel was off. It reported the lock, and the locker confirmed readiness before wake. A single observation cannot rule out a one-frame flash. libinput also reported discarding one touch jump on wake. Retest on driver or River updates, especially on [HDMI](../tracking/SECOND-DISPLAY.md).
- **Automated** — Rust 1.100.1 formatting, Clippy with warnings denied, locked build, 191 unit tests, one provider case, 98 live session cases, 37 live panel cases and the sandbox permission test passed. The panel suite also passed with software rendering. The desktop UI test passed three additional software runs. All 46 isolated locking, idle, display power and sleep cases passed on Iris Xe. Both display timer cases passed with software rendering too. A frame warning appeared in the two-output case. Missing protocol and missing output checks use inert handles in a unit test.
- **Deployment** — Installed release 16 from `d2d729d`, compared the binaries and verified all 14 package entries and the unchanged Plasma entry. The usual trial account retained tap to click and had no display timers configured. Retained release 15 for [rollback](2026-12-21-trial-entry.md). No suspend, physical HDMI or fresh normal trial sign-in was required for this test.

## Next investigation

For automatic suspend, test from the active local session. A read-only [login1 CanSuspend](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html) query over SSH returned `challenge`. This describes the remote caller. It does not establish the active trial login’s permissions. Test refusal and inhibitors without prompting for authorization on idle. Keep manual suspend independent of Never and preserve the existing [pre-sleep checks](2026-12-21-sleep-lock.md).
