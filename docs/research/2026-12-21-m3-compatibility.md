# W27 · Window management compatibility review

**2026-12-21 · [M3](../../ROADMAP.md) · [Q4–Q6](../QUALITY.md) · Desktop at `04bd5cd`**

**Keep M3 open.** No completed case lost a document or restore size, or left a dialog out of reach. The keyboard exceptions still matter under Q5 and a physical dock is untested under Q6. No desktop behavior changed in this review.

| Requirement | Assessment | Evidence and remaining work |
|---|---|---|
| Q4 · Placement | Passed | Maximize, restore, edge dragging, snapping and fullscreen passed again. [W20](2026-12-20-m3-checks.md) covers grips, cancellation and fixed-size clients. [W25](2026-12-21-tab-displays.md) placed all eight detached windows on the requested physical display. |
| Q5 · Applications | Partial | Saved edits, task selection, prompts, file choosers, browser sign-in challenges, X11 clients and viewer disconnects completed. A missed first key still violates the input requirement even when recovery works. |
| Q6 · Displays | Partial | [Physical HDMI](2026-12-20-display-reconnect.md), [mixed refresh rates](2026-12-20-m3-exit.md), [manager replacement](2026-12-20-display-recovery.md) and virtual device removal have evidence. We still need to test losing a screen and input device together through one dock. |

## Application results

| Machine and command | Without recovery | With recovery | Failed or incomplete |
|---|---:|---:|---:|
| Test laptop, Intel, `./scripts/check-m3 --full` | 19 | 9 | 0 |
| Development laptop, software, `./scripts/check-m3` | 18 | 4 | 0 |

The [runner](../../scripts/check-m3) counts a workflow once even if several steps need recovery. Of the 22 shared cases, 21 had the same outcome. Single-display Firefox tab detachment needed recovery only on Intel. The full run adds two XWayland workflows that required no recovery and four viewer workflows that did. These counts describe the selected scenarios. They cannot estimate how often problems occur in everyday use.

- **Direct on both machines.** All three maximize cases, both snap cases, drag preview, both fullscreen cases, Chrome switching, both file choosers, both workspace link checks, Save As with and without removal, and both sign-in challenges.
- **Recovery on both machines.** Windowed Firefox needed a second Escape after cancelling Alt+Tab. The detached Firefox page on a second display missed a key. Chrome missed a key on reattachment with one or two outputs.
- **Additional limits.** In both browsers, detached windows appeared only on release. Background links opened on workspace 2 without a visible alert. These observations overlap the tab and workspace results.
- **Remote Viewer.** VNC, a Linux console over SPICE and both IceWM cases needed another F11 after host restore. The unfiltered guest also opened its Start menu. The filtered guest retained deliberate menu access.

Compared with the [post-reboot W24 run](2026-12-20-m3-exit.md), the three extra Intel recoveries were the two new cross-display tab cases and the previously intermittent single-display Firefox case. [W26](2026-12-21-tab-keyboard.md) confirmed the Chrome miss with a physical key and reproduced both tab issues with a continuously attached virtual keyboard.

## Removing a keyboard and display

Compare these three [application checks](../DEVELOPMENT.md). The third is a separate comparison outside `check-m3`.

```sh
./scripts/check-apps save-as
./scripts/check-apps save-as-unplug
./scripts/check-apps save-as-devices
```

The [new case](../../scripts/tests/applications.py) runs KWrite with two same-named drafts, a Save As chooser and an overwrite warning. One [virtual keyboard](../../crates/evergreen-test-support/examples/app-switch.rs) stays connected.

1. Use a second keyboard to transfer the document and both dialogs to a 125%, 75 Hz output. Wait for the active warning to appear there. Remove that keyboard and then disable the output.
2. With only the original keyboard, switch to the other draft, type a lowercase b and save. Verify `cbOriginal` and switch back to the warning.
3. Restore the output at 200% and 120 Hz. Require unchanged positions for all three windows, one taskbar and the active warning. Connect a replacement keyboard. Its first Escape must dismiss only the warning. Check the chooser receives focus. Verify both keyboard lifetimes in River’s protocol trace.
4. Save the copy and edit it again. Require `abcOriginal` in the copy, `cbcOriginal` in the other draft and unchanged contents in the original and declined target. Each file ends in a newline.

The virtual case passed three consecutive times per machine. The original two controls also passed on each machine. The X11 removal case passed again on Intel. Two negative controls in disposable software sessions each failed at the intended step. Omitting the b while still saving failed the file check. Omitting Escape failed the return to the chooser.

**Limit of the comparison.** This sequences Wayland keyboard removal and output configuration in a private River session. It cannot reproduce USB discovery, hardware timing or a physical dock. For a future [dock check](2026-12-20-display-reconnect.md), use the built-in screen plus one external monitor and a keyboard or mouse on the same dock. No additional monitor is needed. A suitable dock was unavailable. The physical HDMI cable checks remain separate evidence.

## What to revisit

| Area | Current workaround | Owner and trigger |
|---|---|---|
| Browser input | Press Escape again for the [Firefox menu](2026-12-20-browser-alt.md). After a tab move use Super+T, check the browser is selected and press Enter. Check before retyping a missed letter. | Window focus. Repeat on browser or River updates, a reliable new focus signal, a failed recovery or a lost edit. Keep [focus policy](../decisions/0006-new-window-focus.md) unchanged. |
| Tab placement and background links | Snap after release. For a [silent link](2026-12-20-workspace-attention.md), switch workspace and select the browser before reopening the link. | Placement and activation. Recheck when the browser exposes a window earlier or River provides a distinct attention signal. |
| Viewer shortcuts | Press F11 again, or Escape for an unexpected [IceWM menu](2026-12-20-guest-desktop.md). | Shortcut handling. Repeat on viewer updates and with another guest desktop. |
| Displays | Set the external scale again if HDMI returns at 100%. Keep the laptop keyboard available. | Display testing. Repeat with a dock when available. Check saved scale and positions in M4. |

The [roadmap](../../ROADMAP.md) allows service research ahead of M4 integration. A useful next step is a [locker evaluation](2026-12-19-login-and-lock.md) in a disposable session. The current console still uses a temporary home and lacks a verified lock. Keep the normal desktop available.

## Reproduction details

Use [Build and test](../DEVELOPMENT.md). The application matrix ran on `04bd5cd` before adding the separate device case. The later checks exercised the changed Save As and X11 paths with the new driver. For Intel, set `EVERGREEN_TEST_RENDER_NODE` to the Iris Xe render node. Unset it for software. Both use virtual displays. No new cable or physical key tests were performed here.

Both laptops passed `./scripts/check-session --gtk`, `./scripts/check-f04`, `./scripts/check-f01` and `./scripts/measure-session smoke`. This includes formatting, Clippy with warnings denied, locked builds, 120 unit tests, 83 live session cases, 32 live panel cases and one permission case. The suites share 22 panel cases. The Intel permission run used `--sandbox`. Both Intel smoke sessions verified GPU use.

Both machines used Rust 1.100.1, River 0.5.2, wlroots 0.20.3, KWrite 26.12.0, Qt 6.12.1, GTK 4.24.2, Firefox 162.0.1 and Google Chrome Stable 159.0.8154.112. The Intel laptop used Linux 7.3.9-1-cachyos, Mesa 26.3.2, libinput 1.33.1, wlr-randr 0.5.0, XWayland 26.1.0, xterm 414, Remote Viewer 11.0, TigerVNC 1.16.2, QEMU 11.1.4 and IceWM 4.2.0.
