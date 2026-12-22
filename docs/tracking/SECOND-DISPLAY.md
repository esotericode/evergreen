# Second-display test session

**Maintainer preference · 2026-12-21.** Collect checks here as work lands. Keep running the built-in display and virtual output tests in the meantime. Arrange one hands-on session when the monitor is available. Add a row for each new physical question, combine overlapping steps and link the evidence already collected. After the session, record the build, hardware and results in a dated report and remove only the rows it resolves.

## Before connecting

Use a [dedicated session](../DEVELOPMENT.md) with synthetic documents, device events and a separate way to recover. Keep the personal trial home out of automated checks. Start with HDMI disconnected and the lid open. Record the actual modes and scales before and after reconnection. Aim for 125% on the laptop and 200% on a 4K external screen when supported. Use a local operator for login and unlock. Keep password entry out of captures.

## One monitor and HDMI

| Open check | What to do and what to look for | Evidence so far |
|---|---|---|
| L23–L24 · Q8 · Settings and taskbar | During the checks below, snap Settings on each display. Confirm the categories, preview and Undo stay usable when the window changes scale or moves back to the laptop. Hover over each shortcut and compare active and minimized task labels. | [Virtual output review](../research/2026-12-22-settings-review.md) |
| L22 · Q8 · Open With | In a disposable login with a sandboxed app that asks which browser to use, move Open With to HDMI. Disconnect the monitor and cancel the chooser on the laptop. Verify focus, no navigation and the next ordinary link. | [Single-output cancellation](../research/2026-12-22-portal-links.md) |
| L21 · Q8 · Web links | In a disposable login, select a different browser on HDMI. Unplug before Apply. Verify the pending choice on the laptop, cancel and confirm a link still uses the original browser. Reconnect, apply and open a link from another app. Restore the original setting. | [Settings and browser checks](../research/2026-12-21-web-links.md) |
| L19 · Q8 · Quick launch | With Settings on HDMI, search for another app for Super+2. Unplug with the search open. Check the selection and typing on the laptop before applying. Reconnect and verify the chosen app opens once from both the button and the key. | [Private sessions at three scales](../research/2026-12-21-taskbar-settings.md) |
| L18 · Q8 · Default terminal | In Settings on HDMI, choose another terminal. Unplug before applying. Check the pending selection stays visible and Apply opens nothing. Launch Terminal from the laptop and verify focus and typing in the chosen app. Restore Automatic. | [Single-output and scale checks](../research/2026-12-21-default-terminal.md) |
| L17 · Q8 · Settings and custom pictures | Move Evergreen Settings to HDMI. Under Customization, preview a portrait photo. Apply it and check both crops and taskbar contrast. Disconnect and reattach with Settings open. Check the window stays reachable, then sign back in and verify both screens. | [Private session evidence](../research/2026-12-21-settings.md) |
| L16 · Q8 · Attach and read | Start with a fresh profile. Plug in HDMI. Check Daybreak fills each screen independently with no stretch, seam or empty strip. Try Summit, then restore Daybreak. Keep a search result selected while changing the picture. Check contrast, one bar, and outside-click dismissal on each screen. | [Physical laptop and two virtual outputs](../research/2026-12-21-daybreak.md) |
| W20-C and H01-F · Q4 · Pointer and focus | Move quickly from a resize corner, link and text field across the seam to bare wallpaper. Check the arrow returns. Open a fresh window with the pointer on HDMI, then type without clicking. Check placement, stacking and focus. | [Cursor checks](../research/2026-12-20-cursors.md) used scripted input. [Placement tests](../research/2026-12-21-tab-displays.md) cover independent windows and dialogs. |
| L16-W · Q6 · Workspace arrows | Leave a disposable window on each screen. Use the inline arrow in Start, reopen it and switch back. Check that the number changes once, both displays switch together and typing reaches the previous window. | The [session tests](../../crates/evergreen-session/tests/private.rs) cover the arrows on one output at multiple scales. |
| L16 · Q6 · Disconnect and return | Move a disposable document to HDMI, then unplug with the menu open. Check the window, wallpaper and one usable bar on the laptop. Reconnect. Check the selected picture covers the returned output at the actual scale. Record any flicker or lost focus. | [Earlier prompt and scale results](../research/2026-12-20-display-reconnect.md) predate the wallpaper. Manual scale restoration remains separate. |
| L11 · Q10 · Switch logins | With a synthetic draft visible on HDMI, switch away and back, then repeat with a rapid return. Watch both screens before unlocking. Record any exposure or unintended input and compare the activation and cover events. | [Rapid return on the laptop](../research/2026-12-21-session-switch.md) preceded cover confirmation. Visual observation alone cannot exclude a brief frame. |
| L10, L14–L16 · Q10 · Lock and reconnect | Start Lock from the menu. Check the prompt is readable on both screens. Unplug and reconnect while locked. Check coverage, unlock locally and verify the first edit reaches the original document without a click. | [Physical HDMI wake and replug](../research/2026-12-21-hdmi-resume.md) passed before the [prompt change](../research/2026-12-21-trial-polish.md) and wallpaper. |

## Only with a multi-device dock

- [ ] **W23 · Q6.** Attach one monitor and a mouse or keyboard through the same dock. Disconnect the dock with a save prompt on the external screen. Use the built-in devices to check prompt focus and the next saved edit. Reconnect and verify both external devices. [HDMI alone](../research/2026-12-20-display-reconnect.md) covered the monitor half. Leave this item open if the dock is unavailable.

## Retest on change

- Repeat [suspend and HDMI wake](../research/2026-12-21-hdmi-resume.md) for changes affecting sleep or lock coverage. Arrange a safe time to suspend the whole machine first.
- Recheck [browser tab typing](../research/2026-12-21-tab-keyboard.md) after relevant browser, River or focus changes. Keep the accepted [M3 exceptions](../research/2026-12-21-m3-compatibility.md) distinct from new regressions.
