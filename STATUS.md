# Current status and handoff

**2026-12-22 · M4 · Trial services**

**L35 · [Brightness keys](docs/research/2026-12-22-brightness-keys.md) on `feat/l35-brightness-keys`, following L33.** Release 19 is installed. A tap changes the built-in display by one step and a hold repeats. A short-lived meter shows the confirmed level. Synthetic input on the physical display passed at 100%, 125% and 200%. Verify the actual Fn row and check for a firmware double step later.

**L33 · [Automatic sleep](docs/research/2026-12-22-automatic-sleep.md) on `feat/l33-automatic-sleep`, following L34.** Release 18 is installed. Both sleep delays default to Never. The journal confirmed the first build requested another suspend one minute after wake. The corrected build slept once for 33 seconds and remained locked for 70 seconds after wake without a second request. Repeat with local unlock and [HDMI](docs/tracking/SECOND-DISPLAY.md).

**L34 · [App colors](docs/research/2026-12-22-app-colors.md) on `feat/l34-app-appearance`, following L32.** Release 17 requests dark colors by default. On the built-in screen, Firefox and Chrome changed their tab strips and offline pages together when Settings → Customization → App colors switched to Light and back. The maintainer confirmed dark toolbars and visible window controls in both browsers after signing in.

**L32 · [Screen off](docs/research/2026-12-22-screen-off.md) on `feat/l32-screen-off`, following L31.** Release 16 adds a second row under Settings → Power. Both screen-off delays start at Never. On the test laptop a 30-second timeout powered down the display, the lock engaged at one minute and touchpad activity returned to the same locker at full brightness. River logged a lock-surface timeout while dark. The maintainer saw no desktop on wake. Check [HDMI](docs/tracking/SECOND-DISPLAY.md) later.

**L31 · [Dimming](docs/research/2026-12-22-idle-dimming.md) on `feat/l31-idle-dimming`.** A charger change selected the 30-second battery delay, and touchpad activity restored the starting level. The separate power controls respect playback inhibition.

**L30 · [Screen Lock](docs/research/2026-12-22-screen-lock.md) merged in [#42](https://github.com/esotericode/evergreen/pull/42).** Five minutes, sleep and login switching remain the default triggers. Verify typing after a local password unlock and repeat with sleep and HDMI.

**W29 · [Repeated windows](docs/research/2026-12-22-window-cascade.md) and W28 · [Title-bar buttons](docs/research/2026-12-22-title-buttons.md) merged along with L22 and L25–L29 via [#41](https://github.com/esotericode/evergreen/pull/41) at `c938d0a`.** The [PR](https://github.com/esotericode/evergreen/actions/runs/51137298837) and [main](https://github.com/esotericode/evergreen/actions/runs/51139218650) checks passed. The built-in screen showed all ten Konsole titles. Retest the trial’s Firefox header colors if the Breeze palette changes.

**L29 · [Tap to click](docs/research/2026-12-22-touchpad.md) verified on `feat/l29-touchpad`.** Settings → Mouse & Touchpad now controls tapping. One-finger clicks and two-finger right-clicks worked on the physical touchpad before and after signing back in. Physical clicks, dragging and two-finger scrolling passed. Tapping stays enabled for the trial account. Multiple touchpads and physical hotplug remain untested.

**L28 · [Tray volume](docs/research/2026-12-22-tray-volume.md) verified on `feat/l28-tray-volume`.** The speaker beside the clock adjusts the active output. Super+B, End, Enter and Escape passed on the laptop. Changing outputs mid-drag passed on two Intel GPUs and software. HDMI audio and dedicated volume keys remain open.

**L27 · [Audio monitoring](docs/research/2026-12-22-output-monitor.md) verified on `feat/l27-audio-monitor`.** The trial panel follows output, level and mute. L28 resolved a missed update on rapid device replacement.

**L26 · [Trial audio](docs/research/2026-12-22-trial-audio.md) verified on `feat/l26-audio-output`.** Both PipeWire and Pulse playback were audible at the laptop. Virtual outputs covered default changes, volume, mute, unplug and provider restarts.

**L25 · Uncommon scales deferred.** Both keyboard task menu paths passed at 100%, 125%, 150%, 175% and 200% on Meteor Lake and Iris Xe. [Extended checks](docs/DEVELOPMENT.md) retain all 14 levels on software and by request on GPUs. No renderer or display settings changed.

**L22 · [Sandboxed links](docs/research/2026-12-22-portal-links.md) checked on `test/l22-portal-links`.** Flatpak OpenURI and three native clients followed Firefox → Chrome → Firefox. Verified chooser cancellation, focus return and missing-provider behavior separately. The [upgraded trial](docs/research/2026-12-22-settings-login.md) retained wallpaper, terminal, shortcuts and Firefox across logins. Use Choose image… for local pictures. Dragging from Dolphin failed.

**L24-R · [Settings review](docs/research/2026-12-22-settings-review.md) merged via [#40](https://github.com/esotericode/evergreen/pull/40) at `82697f4`.** Use the [Settings checklist](docs/QUALITY.md) as pages grow. The keyboard task menu can [restart the panel](docs/LIMITS.md) on Intel Meteor Lake at 110% or 112.5%. A diagnostic build without compressed modifiers passed. The original build passed on Iris Xe. Use 100% or 125% on Meteor Lake for now.

**L24 · [Start and taskbar details](docs/research/2026-12-22-shell-details.md) merged via [#39](https://github.com/esotericode/evergreen/pull/39) at `1f494fe`.** [PR checks](https://github.com/esotericode/evergreen/actions/runs/50997723261) passed. Refined hover, minimized tasks, quick launch hints, alignment and keyboard shortcuts.

**L23 · [Settings polish](docs/research/2026-12-22-settings-polish.md) merged via [#38](https://github.com/esotericode/evergreen/pull/38) at `54636a4`.** [PR checks](https://github.com/esotericode/evergreen/actions/runs/50991040388) passed. Start opens Settings. The app has responsive categories, a larger wallpaper preview, tiles for application defaults and a visible Undo.

**L20–L21 · [Web links](docs/research/2026-12-21-web-links.md) merged via [#37](https://github.com/esotericode/evergreen/pull/37) at `031c80d`.** Both [PR](https://github.com/esotericode/evergreen/actions/runs/50981331753) and [main checks](https://github.com/esotericode/evergreen/actions/runs/50982641333) passed. [Split defaults](docs/research/2026-12-21-browser-defaults.md) produced different results across clients. Applications chooses one browser for HTTP and HTTPS.

**L16–L19 · [PR #36](https://github.com/esotericode/evergreen/pull/36) merged at `e881674`.** The [PR checks](https://github.com/esotericode/evergreen/actions/runs/50969437254) passed after correcting a font-dependent test. [Main checks](https://github.com/esotericode/evergreen/actions/runs/50970702500) also passed. Start switches workspaces directly. [Evergreen Settings](docs/research/2026-12-21-settings.md) handles wallpaper, the default terminal and quick launch. Follow [0007](docs/decisions/0007-settings-and-start.md) and [review placement](docs/QUALITY.md) before each user-facing change.

**L14–L15 · [PR #35](https://github.com/esotericode/evergreen/pull/35) merged at `e75e32e`.** Both [PR](https://github.com/esotericode/evergreen/actions/runs/50932362055) and [main](https://github.com/esotericode/evergreen/actions/runs/50933580794) checks passed. [Start menu proportions and lock guidance](docs/research/2026-12-21-trial-polish.md) shipped in the installed trial.

**L13 · [First personal trial](docs/research/2026-12-21-hdmi-resume.md) complete.** Positive overall feedback with a request for better visual consistency. Preserve the dedicated account and its home.

**L12 · [External display resume](docs/research/2026-12-21-hdmi-resume.md) merged in [PR #34](https://github.com/esotericode/evergreen/pull/34) at `59eb508`.** The PR and [main checks](https://github.com/esotericode/evergreen/actions/runs/50895016025) passed. Both displays stayed covered on wake and through HDMI removal and reconnect. All 41 isolated cases passed with software and Intel rendering.

**L11 · [Login switching](docs/research/2026-12-21-session-switch.md) merged in [PR #33](https://github.com/esotericode/evergreen/pull/33) at `ee6fbfb`.** Both PR and [main checks](https://github.com/esotericode/evergreen/actions/runs/50891678620) passed. Two physical unlocks preserved the KWrite draft. A rapid return preceded lock confirmation. Keep locking explicitly before switching.

**L08–L10 and L10-R · Merged in [PR #32](https://github.com/esotericode/evergreen/pull/32) at `5635995`.** Both [post-merge jobs](https://github.com/esotericode/evergreen/actions/runs/50863112006) passed. Includes the wallet handoff, [browser forms](docs/research/2026-12-21-browser-form.md), [power and network status](docs/research/2026-12-21-trial-status.md), [menu lock](docs/research/2026-12-21-menu-lock.md) and [trial recovery](docs/research/2026-12-21-trial-recovery.md). Keep all EVGW 12 components together. See [KWrite’s Alt+F1 limitation](docs/LIMITS.md).

**L05–L07 · Merged in [PR #31](https://github.com/esotericode/evergreen/pull/31) at `e2a4ce3`.** Both CI runs passed. Two [real greeter logins](docs/research/2026-12-21-trial-entry.md) preserved an edit across unlock, cancelled logout and re-entry. Each left a KWallet process. The L08 branch completes KDE’s optional startup handoff. The third Evergreen logout left no trial processes.

**L05 · [Lock before sleep](docs/research/2026-12-21-sleep-lock.md).** Two physical suspends returned to the locker on the built-in screen. Both preserved keyboard focus. L12 adds HDMI wake.

**L04 · [Idle locking](docs/research/2026-12-21-idle-lock.md) merged via [PR #30](https://github.com/esotericode/evergreen/pull/30) at `7ba6daf`.** An initial GTK fullscreen focus timeout did not recur in 20 Intel repeats. The PR rerun and main workflow passed.

**L03 · [Supervised manual locking](docs/research/2026-12-21-lock-supervision.md) merged via [PR #29](https://github.com/esotericode/evergreen/pull/29) at `90b62a0`.** The PR and main checks passed. Super+L and local password unlock worked on the dedicated laptop, including after a manager restart.

**L02 · [Locked manager recovery](docs/research/2026-12-21-locked-recovery.md) merged with W25–W27 and L01 via [PR #28](https://github.com/esotericode/evergreen/pull/28) at `8624ec5`.** Both GitHub checks passed. River 0.5.2 missed unlock between managers. L03 requests a fresh lock after a missed unlock.

**L01 · [Session lock research](docs/research/2026-12-21-session-lock.md) merged in PR #28.** River kept both screens covered after swaylock stopped. A replacement locker took over.

**W27 · [M3 compatibility](docs/research/2026-12-21-m3-compatibility.md) accepted for now with exceptions.** All 28 Intel workflows completed, nine with recovery. Q4 passed. Q5 missed keys and Q6 physical dock removal remain exceptions. Revisit on changed conditions. W25–W27 merged in PR #28.

**W26 · [Keyboard checks](docs/research/2026-12-21-tab-keyboard.md) on `test/w26-tab-keyboard`, based on W25 at `c7c87e8`.** After verified tab reattachment, Firefox counted the physical X and Chrome missed it. Super+T then Enter restored typing in Chrome. Both browsers also reproduced their respective misses with a continuously connected virtual keyboard. Focus policy is unchanged. Q5 remains partial.

**W25 · [Tabs across displays](docs/research/2026-12-21-tab-displays.md) on `test/w25-tabs-across-displays`.** New independent windows open on the display under the pointer, including keyboard launches. Dialogs stay with their owner. All eight physical tab drops opened on the intended display. Chrome still missed the first key after reattachment. One detached Firefox page missed it. Super+T then Enter restored typing.

**W24 · [Exit review](docs/research/2026-12-20-m3-exit.md) merged via [PR #27](https://github.com/esotericode/evergreen/pull/27) at `9f721c2`.** Both GitHub checks passed. See W27 for the follow-up.

**Trial scope.** Use copies of non-sensitive files and a fresh browser profile. Keep Plasma available. Save often. A failed lock confirmation can still cost unsaved work.

**W23 · [HDMI reconnect](docs/research/2026-12-20-display-reconnect.md) merged via [PR #26](https://github.com/esotericode/evergreen/pull/26) at `fbb98cc`.** Both GitHub checks passed. Two cable cycles preserved a KWrite save prompt and a nested overwrite warning. Keyboard input and saved contents passed. The external screen returned at 100% after a manual 200% setting. Recheck saved layouts in M4.

**W22-R · [Launcher and first-frame focus](docs/research/2026-12-20-review-focus.md) merged via [PR #25](https://github.com/esotericode/evergreen/pull/25) at `658047a`.** Both GitHub checks passed. One click reopens a dismissed launcher. Windows waiting for their first frame leave typing and Alt+Tab with visible tasks. All 18 scripted reopen checks passed on the built-in display. The four reported cases passed ten times each under CPU load. The final run under load passed all 82 session and 32 panel tests. Watch for a repeat of the earlier GTK overflow selection failure. Q5 and Q6 remain open.

**W22 · [Keyboard focus after tab moves](docs/research/2026-12-20-tab-focus.md) merged with W21 via [PR #24](https://github.com/esotericode/evergreen/pull/24) at `8f538b7`.** Super+T then Enter restored typing without hiding Chrome after reattachment. It also helped a detached Firefox page on software rendering. Chrome still lost the first key on return. All nine scripted display runs completed. Q5 and Q6 remain open.

**W21 · [Browser keyboard focus](docs/research/2026-12-20-browser-alt.md) merged in PR #24.** Physical keyboard checks confirmed that cancelling Alt+Tab in windowed Firefox needs a second Escape. Chrome and fullscreen Firefox took the first letter. Shift+Escape while holding Alt avoided the menu with scripted input. Standalone Alt still works. No desktop shortcut changed.

**W20-C · Merged with W20 via [PR #23](https://github.com/esotericode/evergreen/pull/23) at `7439e57`.** Both GitHub checks passed. [Cursor restoration](docs/research/2026-12-20-cursors.md) returns the arrow on leaving a frame and keeps the resize cursor until release or cancellation. Verified on the built-in display with KWrite, Firefox and Chrome using a scripted pointer.

**W20 · [M3 review](docs/research/2026-12-20-m3-checks.md) merged in PR #23.** All 26 application workflows completed with both Intel and software rendering. Six needed recovery. Hands-on checks confirmed pull, snap, Alt+Tab and a focused save prompt after a real HDMI unplug. Scripted input verified edits after dismissal and recovery on two physical screens. Q5 and Q6 remain open.

**W19 · Merged via [PR #22](https://github.com/esotericode/evergreen/pull/22) at `f1a8812`.** Both GitHub checks passed. Host workspace switches and Super+Down can open [IceWM’s Start menu](docs/research/2026-12-20-guest-desktop.md) inside Remote Viewer. Escape dismisses it. Filtering left Super in the viewer kept the menu closed at 100%, 125% and 200%. F10 still opened it deliberately. KWrite received the next key after disconnect.

**W18 · Merged via [PR #21](https://github.com/esotericode/evergreen/pull/21) at `d5a742c`.** Both GitHub checks passed. Firefox and Google Chrome kept [sign-in prompts](docs/research/2026-12-20-browser-prompts.md) in the existing task. KWrite saved an edit while it was pending. One Escape restored typing in the page. Both passed on the built-in display at 100%, 125% and 200% with scripted input and empty fields.

**W17 · Merged via [PR #20](https://github.com/esotericode/evergreen/pull/20) at `2a196c6`.** Both GitHub checks passed. Keyboard transfers and output removal keep [floating dialogs with their owner](docs/research/2026-12-20-xwayland-displays.md) when the group fits. Verified with an X11 save prompt at 100%, 125% and 200% on the built-in screen plus a virtual neighbor.

**W15–W16 · Merged via [PR #19](https://github.com/esotericode/evergreen/pull/19) at `58b019c`.** Both GitHub checks passed. The [M3 review](docs/research/2026-12-20-m3-review.md) covers guest shortcuts over SPICE. [KWrite Save As](docs/research/2026-12-20-save-as.md) survived losing a virtual output with a pending overwrite warning.

**W12–W14 · Merged via [PR #18](https://github.com/esotericode/evergreen/pull/18) at `fdb6027`.** Both GitHub checks passed. [Legacy application checks](docs/research/2026-12-20-xwayland.md) keep XWayland isolated. [Remote Viewer](docs/research/2026-12-20-viewer-shortcuts.md) can need two F11 presses after host restore. [Shell polish](docs/research/2026-12-20-shell-polish.md) improved Back, document labels and Alt+Tab. All three used scripted input on the built-in display at 100%, 125% and 200%.

**W11 · Merged via [PR #17](https://github.com/esotericode/evergreen/pull/17) at `6a3356b`.** Both GitHub checks passed. [Links](docs/research/2026-12-20-workspace-attention.md) can open silently in either browser. River 0.5.2 reported only a title change. Switch with Super+Page Down and choose the browser by task button or Super+T.

**W10 · Merged via [PR #16](https://github.com/esotericode/evergreen/pull/16) at `9a30f27`.** Both GitHub checks passed. [Manager recovery on two displays](docs/research/2026-12-20-display-recovery.md) restored save prompts, workspace focus and window placement with an unchanged, rearranged or missing output. Verified on virtual displays and with the built-in panel plus one virtual neighbor. Rebuild all three executables together for panel channel 11 and checkpoint 9.

**W08–W09-F · Merged via [PR #15](https://github.com/esotericode/evergreen/pull/15) at `36f259c`.** Both GitHub checks passed. [Free dragging](docs/research/2026-12-20-free-drag.md) follows the grab to an exposed edge and keeps a grip after release. [Display transfers](docs/research/2026-12-20-display-changes.md) move linked dialogs with their owner. Physical docking remains open. In the [browser tab checks](docs/research/2026-12-20-browser-tabs.md), Chrome could lose focus after reattachment. Minimize and restore the surviving browser to type again.

**W07 · Merged via [PR #14](https://github.com/esotericode/evergreen/pull/14) at `bb1a34e`.** Both GitHub checks passed. [Two workspaces](docs/research/2026-12-20-workspaces.md) are available. Super+Page Up or Page Down switches. Add Shift to send a window with its dialogs. The Desktop column in Evergreen shows the current workspace. Verified on the built-in display at 100%, 125% and 200%.

**W06 · Merged via [PR #13](https://github.com/esotericode/evergreen/pull/13) at `a9d203d`.** Both GitHub checks passed. [Alt+Tab](docs/research/2026-12-20-alt-tab.md) commits on Alt release. In windowed Firefox, cancelling can expose the menu bar. Press Escape again before typing.

**W05 · Merged via [PR #12](https://github.com/esotericode/evergreen/pull/12) at `363e77d`.** Both GitHub checks passed. A selected task resumes its [last-used visible dialog](docs/research/2026-12-20-dialog-stacking.md). River lacks a reliable blocking hint, so dialogs keep separate buttons.

**W04 · Merged via [PR #11](https://github.com/esotericode/evergreen/pull/11) at `5c48a44`.** Both GitHub checks passed. [Fullscreen](docs/research/2026-12-20-fullscreen.md) covers one display. F11 and Super+Down restore the previous placement.

**B19, W01–W03 and H01-F · Merged via [PR #10](https://github.com/esotericode/evergreen/pull/10) at `7d03531`.** Both GitHub checks passed. Main includes the [M2 review](docs/research/2026-12-20-m2-review.md), [maximize](docs/research/2026-12-20-maximize.md), [keyboard snapping](docs/research/2026-12-20-snapping.md), [edge previews](docs/research/2026-12-20-snap-preview.md) and [new window focus](docs/research/2026-12-20-new-window-focus.md). Background apps can interrupt typing by opening a new independent window. [Decision 0006](docs/decisions/0006-new-window-focus.md) keeps explicit selection for existing windows.

**B16–B18 · Merged via [PR #9](https://github.com/esotericode/evergreen/pull/9) at `5022f28`.** [Application reuse](docs/research/2026-12-19-application-reuse.md), [minimized tasks and recovery](docs/research/2026-12-20-taskbar-walkthrough.md) and [sharp first menu frames](docs/research/2026-12-20-menu-scale.md) are on main. Both GitHub checks passed. Retest without the [temporary Wayland override](vendor/README.md) on adapter upgrades. The [live test helper](crates/evergreen-test-support/src/lib.rs) follows the active Cargo checkout.

[Task order](docs/research/2026-12-19-task-order.md) survives panel and manager replacement. Use Super+T for [crowded taskbars](docs/research/2026-12-19-task-overflow.md), Super+B for [hidden tray items](docs/research/2026-12-19-tray-expander.md) and Super+D for [Show Desktop](docs/research/2026-12-19-show-desktop.md). Left-to-right remains the default. Set `EVERGREEN_TEST_RTL=1` for the [mirrored preview](docs/research/2026-12-19-mirrored-layout.md). The [session review](docs/research/2026-12-19-session-review.md) covers live preferences and the earlier launch behavior. See the [log](docs/tracking/LOG.md) for earlier merges.

[M1](docs/research/2026-12-19-m1-exit.md) covered private development sessions. [Manager recovery](docs/research/2026-12-20-display-recovery.md) is opt-in for private sessions and enabled on the test console. It allows one replacement after startup with a valid checkpoint. An empty desktop qualifies. The last layout can lag an in-flight change. River or private bus loss still ends the session.

## Project direction

- [Upstream River](docs/decisions/0001-compositor.md), [latest stable Rust](docs/decisions/0002-rust-and-updates.md) and [upstream Iced](docs/decisions/0003-shell-platform.md). One Cargo workspace, shared Evergreen widgets, live graphical settings backed by TOML, Arch Linux first and optional systemd integration. See [license scope](LICENSE.md).
- [Grove and Daybreak](docs/decisions/0004-grove.md) are settled. Use the neutral dark two-column menu and filter only menu entries. [D03 checks](docs/tracking/LOG.md) cover the reference. [Native Q3 checks](docs/research/2026-12-19-applications.md) cover the menu and part of the taskbar.
- Build the [classic desktop](docs/PRODUCT.md) first. Integrate an existing terminal, file manager and editor. A native graphical terminal is the first optional candidate. No new application is scheduled.
- [Google Chrome and Firefox](docs/COMPATIBILITY.md) are independent release checks. Use River’s [native client trust model](docs/SECURITY.md) with sandbox and portal support. Test what each path actually enforces.
- [Login and locking](docs/research/2026-12-19-login-and-lock.md) use the existing display manager and swaylock for M4 trials. Disposable modes require explicit lock flags.
- Keep keyboard controls and visible focus in the core desktop. Dedicated accessibility work and [Q7](docs/QUALITY.md) come last, after M0–M5 and all other committed work.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| H01-F | Verified · Single display | [Launch checks](crates/evergreen-session/tests/private.rs) cover stacking and typing without a click. Watch for interruptions from background apps. |
| W20-C | Verified · Scripted input | [Cursor restoration](docs/research/2026-12-20-cursors.md) passed on the physical display. Try quick movements between resize handles, application content and the desktop by hand. |
| L36 | Ready | Add dedicated volume and mute keys to the trial. Verify the active output and keep focus in the current app. |
| L35 | Trial installed · Scripted input | [Brightness keys](docs/research/2026-12-22-brightness-keys.md) adjusted the physical display and survived idle restoration and panel restart. Check physical keys and [HDMI](docs/tracking/SECOND-DISPLAY.md) later. |
| L34 | Trial installed | [App colors](docs/research/2026-12-22-app-colors.md) passed in a disposable physical session. Both browsers also opened dark and followed Light and Dark on the persistent account. |
| L33 | Trial installed | [Automatic sleep](docs/research/2026-12-22-automatic-sleep.md) passed the physical retest on AC. Check local unlock and a fresh idle cycle later. |
| L32 | Trial installed | [Screen off](docs/research/2026-12-22-screen-off.md) passed. Repeat locked wake and output removal on [HDMI](docs/tracking/SECOND-DISPLAY.md). |
| L31 | Trial installed | [Dimming checks](docs/research/2026-12-22-idle-dimming.md) passed. Repeat with [HDMI](docs/tracking/SECOND-DISPLAY.md). |
| L30 | Merged | [Screen Lock checks](docs/research/2026-12-22-screen-lock.md) passed with scripted input. Confirm typing after a local unlock. |
| W29 | Trial installed | [Repeated launches](docs/research/2026-12-22-window-cascade.md) passed. Repeat on [HDMI](docs/tracking/SECOND-DISPLAY.md). |
| W28 | Trial installed | [Button checks](docs/research/2026-12-22-title-buttons.md) cover client and manager frames. Repeat on [HDMI](docs/tracking/SECOND-DISPLAY.md). |
| L29 | Verified · Built-in touchpad | [Settings and device checks](docs/research/2026-12-22-touchpad.md) passed across sign-in. Repeat the [probe](docs/DEVELOPMENT.md) on River updates. |
| L28 | Checked · Tray volume | The [speaker](crates/evergreen-panel/src/volume.rs) adjusts the current playback output. Run `./scripts/check-apps volume` to verify dismissal, keyboard control and device replacement. |
| L27 | Checked · Isolated output changes | [The observer](crates/evergreen-panel/src/audio.rs) tracks default, volume and mute. Repeat the [isolated audio test](docs/DEVELOPMENT.md) on service and control changes. |
| L26 | Checked · Trial audio | [Session launcher](crates/evergreen-session/src/trial.rs) uses the login’s audio services. Repeat the [isolated check](docs/DEVELOPMENT.md) on connection changes. Queue [HDMI playback](docs/tracking/SECOND-DISPLAY.md). |
| L24 | Merged · Start and taskbar details | [Visual review](docs/research/2026-12-22-settings-review.md). Check hover and dimming on a physical display. |
| L23 | Checked · Settings polish | [Built-in display](docs/research/2026-12-22-settings-login.md) and [layout review](docs/research/2026-12-22-settings-review.md). Check moving between displays later. |
| L22 | Checked · Sandboxed links | [OpenURI from a Flatpak](docs/research/2026-12-22-portal-links.md) reached both native browsers. A working AppChooser provider is required on the tested stack. |
| L21 | Verified · Single display | [Applications → Web links](docs/research/2026-12-21-web-links.md) survived a fresh login. Firefox opened a link from Konsole. |
| L20 | Verified · Native dispatch | [HTTP and HTTPS](docs/research/2026-12-21-browser-defaults.md) reached both browsers. |
| L19 | Verified · Single display | [Quick launch](docs/research/2026-12-21-taskbar-settings.md) retained KWrite and the default terminal. |
| L18 | Verified · Single display | [Terminal](docs/research/2026-12-21-default-terminal.md) retained Konsole after sign-in. |
| L17 | Partial · Settings | [Custom import](docs/research/2026-12-22-settings-login.md) worked through KDialog. File drops failed. Repeat on a Wayland windowing library update. |
| L16 | Checked · Wallpaper | [Live settings, restart and independent crops](docs/research/2026-12-21-daybreak.md). Physical HDMI remains open. |
| L15 | Checked · Menu proportions | [Regular and compact layouts](docs/research/2026-12-21-trial-polish.md) on Intel and software. L16 checked the menu over bright and dark images. |
| L14 | Checked · Local unlock | Packaged swaylock and the first edit after unlock worked on the [upgraded trial](docs/research/2026-12-22-settings-login.md). |
| L13 | First trial run complete | [Trial login](docs/research/2026-12-21-hdmi-resume.md) remains available. |
| L12 | Verified on one laptop | [Two displays through sleep and HDMI reconnect](docs/research/2026-12-21-hdmi-resume.md). Check dock behavior separately. |
| L11 | Checked with limits · Local login switches | [Six isolated checks and a physical return](docs/research/2026-12-21-session-switch.md). No first-frame or first-key guarantee during immediate reactivation. |
| L10-R | Checked · Recovery review | [Guard renewal, repeated locker loss and crash limits](docs/research/2026-12-21-trial-recovery.md). Use the updated text login command. |
| L10 | Checked · Menu lock | [Button, navigation and search](docs/research/2026-12-21-menu-lock.md) share the Super+L path. The physical test used one output. |
| L09 | Checked · Trial services | The [read-only indicators](docs/research/2026-12-21-trial-status.md) recovered from simulated loss of each service. Network and power controls remain open. |
| L08 | Checked · Native clients | [Browser drafts](docs/research/2026-12-21-browser-form.md) survived a panel restart under a test lock. Sandboxed document access and the SaveFile portal remain open. |
| L07 | Checked · Arch trial | [Login, reboot and rollback](docs/research/2026-12-21-trial-entry.md) passed. The earlier unexpected Plasma selection did not recur. |
| L06 | Checked · Synthetic files | [Saved data](docs/research/2026-12-21-trial-home.md) survived restart. Verified emergency lock recovery in simulation. |
| L05 | Verified on the built-in display | [Sleep delay and resume](docs/research/2026-12-21-sleep-lock.md). See L12 for HDMI. |
| L04 | Opt-in test | [Idle locking](docs/research/2026-12-21-idle-lock.md) with activity, mpv inhibition, Super+L, manager replacement and bounded failures. |
| L03 | Verified in the opt-in console | [Manual lock](docs/research/2026-12-21-lock-supervision.md) tested with the physical keyboard. Repeat the five private checks after changes to River or swaylock. |
| L02 | Verified with a gap | [Locked replacement](docs/research/2026-12-21-locked-recovery.md) kept applications alive. A missed unlock needed another lock cycle. |
| L01 | Evaluated · Partial | [Swaylock and River](docs/research/2026-12-21-session-lock.md) covered both screens. L03 and L05 add authentication and suspend evidence. |
| W27 | Accepted with exceptions | [Compatibility and device removal](docs/research/2026-12-21-m3-compatibility.md) record Q5 and Q6 retest conditions. |
| W26 | Verified with limits | [Keyboard comparison](docs/research/2026-12-21-tab-keyboard.md) reproduced Chrome’s missed input on a physical keyboard. |
| W25 | Verified with limits | [Both browsers](docs/research/2026-12-21-tab-displays.md) opened tabs on the intended display. Retest after browser or River changes. |
| W24 | Reviewed · M3 open | [Q4–Q6 review](docs/research/2026-12-20-m3-exit.md) lists each remaining limit, owner and retest. |
| W23 | Verified · HDMI | [Reconnect](docs/research/2026-12-20-display-reconnect.md) kept the prompt and saved both edits. A multi-device dock remains untested. |
| W22 | Verified with limits | Repeat [keyboard recovery](docs/research/2026-12-20-tab-focus.md) after River or browser updates. See [physical keys after tab moves](docs/research/2026-12-21-tab-keyboard.md). |
| W21 | Verified with limits | [Cancellation comparison](docs/research/2026-12-20-browser-alt.md) reproduced the Firefox menu. Repeat Shift+Escape by hand and plain Escape after browser or River updates. |
| W20 | Reviewed · Q4 passed, Q5 and Q6 partial | [M3 checks](docs/research/2026-12-20-m3-checks.md) distinguish first-attempt results, recovery actions and other limits. See W24 for the comparison after W21–W23. |
| W19 | Verified with limits | Repeat [guest shortcuts](docs/research/2026-12-20-guest-desktop.md) with physical keys and a different guest desktop. Keep filtering opt-in. |
| W18 | Verified · Single display | Repeat the [browser challenge](docs/research/2026-12-20-browser-prompts.md) with physical keys. System authentication remains in M4. |
| W17 | Verified with limits | [X11 prompt transfer](docs/research/2026-12-20-xwayland-displays.md) and removal passed on [two physical screens](docs/research/2026-12-20-m3-checks.md). Check text quality by eye. |
| W16 | Verified with limits | [Save As](docs/research/2026-12-20-save-as.md) survived disabling a real HDMI output at 60 and 120 Hz. Try a cable pull during the nested overwrite warning. |
| W15 | Reviewed · Q5 and Q6 partial | See [W20](docs/research/2026-12-20-m3-checks.md) and [W24](docs/research/2026-12-20-m3-exit.md) for follow-up to the [first review](docs/research/2026-12-20-m3-review.md). |
| W14 | Built-in display | Repeat the [menu and switcher walkthrough](docs/research/2026-12-20-shell-polish.md) by hand and on a mixed-scale dock. |
| W13 | Verified with limits | [VNC](docs/research/2026-12-20-viewer-shortcuts.md) and [SPICE](docs/research/2026-12-20-m3-review.md) passed with a second F11 after restore. Repeat with physical keys. See W19 for guest menu behavior. |
| W12 | Verified · Isolated session | Repeat [X11 switching and placement](docs/research/2026-12-20-xwayland.md) with physical input and mixed displays. |
| W11 | Limited · Silent links | Retest [attention](docs/research/2026-12-20-workspace-attention.md) when River changes. Keep explicit selection. |
| W10 | Verified with limits | [Manager replacement](docs/research/2026-12-20-display-recovery.md) preserved the document and prompt through [HDMI disable and return](docs/research/2026-12-20-m3-checks.md). Keep compositor loss separate. |
| W09 | Verified with limits | [Physical HDMI removal](docs/research/2026-12-20-m3-checks.md) and [return](docs/research/2026-12-20-display-reconnect.md) passed. Check dock removal separately. |
| W08 | Verified with limits | Repeat [tab and popup checks](docs/research/2026-12-20-browser-tabs.md) on River or browser updates. Check for a window during drag and direct typing after Chrome reattachment. |
| W07 | Verified · Single display | [Workspace checks](docs/research/2026-12-20-workspaces.md) passed. Confirm the controls by hand. |
| W06 | Verified with limits | [Switching checks](docs/research/2026-12-20-alt-tab.md) cover release, cancellation, target loss, panel interruption and both browsers. See W21 for physical keyboard results. |
| W05 | Verified · Single display | [Dialog checks](docs/research/2026-12-20-dialog-stacking.md) cover task selection, stacking, cancellation and a vanished parent. Automated Escape needs a standard keymap. Try the built-in keyboard during the next hands-on pass. |
| W04 | Verified · Single display | [Fullscreen checks](docs/research/2026-12-20-fullscreen.md) cover scale, delayed redraw, launcher access and manager replacement. [Browser removal checks](docs/research/2026-12-20-display-changes.md) used a virtual second display. |
| W03 | Verified | [Preview and release](docs/research/2026-12-20-snap-preview.md) with KWrite and both browsers. [Hands-on checks](docs/research/2026-12-20-m3-checks.md) confirmed pulling out of maximize and snapping at pointer contact. |
| W02 | Verified · Single display | [Mixed frames](docs/research/2026-12-20-snapping.md) meet on an odd width. At 200% on the test laptop each browser needs more than a half. |
| W01 | Verified · Single display | [Placement checks](docs/research/2026-12-20-maximize.md) passed with both kinds of frame. Monitor one unexplained Firefox restore timeout at 125%. |
| H01 | [Hands-on baseline passed](docs/research/2026-12-20-m2-review.md) | Try title double-click, pull and Escape by hand. Watch for busy DRM commits, visible jumps and clipped frames. |
| Q3 | Ongoing polish | Keep [search under load](docs/research/2026-12-19-search-under-load.md) and [mirrored layout](docs/research/2026-12-19-mirrored-layout.md) in the next hands-on pass. Very long titles can still clip. |
| B18 | Verified · First menu frame | Repeat the [first-buffer test](docs/research/2026-12-20-menu-scale.md) before removing the local event loop patch. |
| S08 | Baseline recorded | Use the [GPU measurements](docs/research/2026-12-19-measurements.md) before effects. Verify the delay between focus and the active indication on a dedicated display. Check the two panel commits per press. |
| S04-F1 | Low severity · Monitor | [Startup](docs/research/2026-12-19-firefox-startup.md) and [early focus changes](docs/research/2026-12-19-m1-exit.md) can miss River’s deadline. Check on a dedicated display, investigate sustained delays and keep [initial maximize](docs/research/2026-12-20-maximize.md) in startup comparisons. |
| F01 | Partial | [Browser links](docs/COMPATIBILITY.md) opened silently on workspace 2. Both recovery paths worked. Repeat consent, sharing and revocation with a supported application sandbox and interactive provider in M4. |
| F02 | Limits recorded | The [complete bar](docs/research/2026-12-19-task-recovery.md) recovered on one display. Keep [recovery limits](docs/LIMITS.md) visible. Both browsers passed explicit selection and target loss across workspaces. |
| F03 | Decided | Maintain the settled foundation. No alternative port. |
| F04 | Intermittent input failures | Track [tray and dismissal timeouts](docs/research/2026-12-20-fullscreen.md) and investigate [an extra key during composition and a menu timeout under load](docs/research/2026-12-18-floating.md) alongside River’s inactive input diagnostic on dismissal. Keep the one-key assertion. Repeat on a dedicated seat when available. The [process split](docs/decisions/0005-window-manager-and-shell.md) remains proposed. |
| F05 | Software license and metadata present | Review dependency and artwork terms, third-party marks, resolutions and package names before packaging. |

## Resume here

**L36 · Next for [M4](ROADMAP.md).** Run `./scripts/check-apps volume` for a baseline on the isolated audio server. Expect keyboard and pointer adjustments, mute and device changes to pass. Review the [brightness meter](crates/evergreen-panel/src/brightness.rs), [shortcuts](crates/evergreen-wm/src/shortcuts.rs) and [audio worker](crates/evergreen-panel/src/audio.rs) before adding volume and mute keys. Check focus, one mute toggle per press, device replacement during repeat and missing outputs. Keep unattended tests off the real speakers.

**L26-P · Daily laptop essentials for M4.** Prioritize [Evergreen Settings](docs/decisions/0007-settings-and-start.md) for these tasks alongside sound, brightness keys, session actions, Wi-Fi, notifications, authentication prompts and Bluetooth.

- **Screen Lock.** Test [the installed choices](docs/INTERACTIONS.md) with `./scripts/check-apps sleep-settings`. Expect nine lock cycles and the original document with both letters saved.
- **Power.** Set idle dimming, screen off and automatic sleep independently, each with **Never**. Allow different choices on battery and plugged in. Check that disabling automatic sleep still permits manual sleep and that dimming alone never changes lock settings.

**Physical follow-up.** Keep HDMI checks in the [second-display session](docs/tracking/SECOND-DISPLAY.md). Retest dragging from Dolphin when the [Wayland adapter](docs/research/2026-12-22-settings-login.md) supports file transfers.

**Trial installation.** The [dedicated account](docs/research/2026-12-21-trial-entry.md) runs 0.1.0-19 (release binaries at `5c2adcb`). Retained 0.1.0-18 (`fc9d810`) for rollback. Keep this dedicated test laptop updated as tested changes land. You may stop and restart its trial session as needed. Preserve its home, sign out before upgrades and keep automation in disposable sessions. Keep Plasma available.

For the [M3 exceptions](docs/research/2026-12-21-m3-compatibility.md), recheck Q5 on browser or River changes or failed recovery. Repeat Q6 with a monitor and an input device on one dock when available.

Read [AGENTS.md](AGENTS.md) and [Build and test](docs/DEVELOPMENT.md). [Prefer real hardware](docs/QUALITY.md) with `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU render node. Use a dedicated account and disposable session for disruptive tests. The primary laptop is also available for development and installing build tools.

- Run `./scripts/check-session --gtk`, `./scripts/check-f04` and `./scripts/check-f01` as in [CI](.github/workflows/session.yml). Expect 197 unit tests, one private provider test, 100 live session cases (74 without GTK), 37 live panel cases and one permission case. Twenty-seven panel cases overlap. Add `--sandbox` to the permission check where supported.
- Run `./scripts/check-apps --locks` for 50 isolated lock, idle, display power, sleep and login switch checks. Run `./scripts/check-apps recovery-window` for two manager replacements and three panel restarts over a minute.
- Run [`./scripts/check-m3`](scripts/check-m3) for the 22 browser and editor cases or `./scripts/check-m3 --full` for all 28 on the prepared KVM host. The summary separates recovery from first-attempt results. Reproduce an individual case with `./scripts/check-apps NAME` as below.
- Run `cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture display_reordered gtk_display` for the nine two-output cases, including three manager replacements. Compare the new cases with the [single-display controls](docs/research/2026-12-20-browser-tabs.md) using `./scripts/check-apps tabs-firefox` and `./scripts/check-apps tabs-chrome`.
- Compare `./scripts/check-apps vm-desktop` and `./scripts/check-apps vm-filter` with [IceWM](docs/research/2026-12-20-guest-desktop.md). Only the first case allows an unexpected guest menu after host workspace switching or restore.
- Run `./scripts/check-apps viewer` for [VNC](docs/research/2026-12-20-viewer-shortcuts.md) and `./scripts/check-apps vm` for [Linux over SPICE](docs/research/2026-12-20-m3-review.md). Expect keyboard input to return to KWrite after a fullscreen disconnect.
- Run `./scripts/check-apps xwayland` and `./scripts/check-apps xwayland-unplug` with xterm, XWayland and KWrite. Expect [both editors](docs/research/2026-12-20-xwayland.md) to save the intended text and the X11 socket to disappear at shutdown.
- Run `./scripts/check-apps workspace-firefox` and `./scripts/check-apps workspace-chrome` with KWrite and GIO. Compare [a routine title change and an incoming link](docs/research/2026-12-20-workspace-attention.md). Expect the editor to keep typing and explicit selection to restore the receiving page.
- Run `./scripts/check-apps switch-firefox` and `./scripts/check-apps switch-chrome` with KWrite. Expect fullscreen to survive cancellation, Shift+Escape to preserve typing and both edits to survive the prompt. Use the [offline counter](scripts/tests/alt.html) to repeat by hand.
- Run `./scripts/check-apps save-as`, `./scripts/check-apps save-as-unplug` and `./scripts/check-apps save-as-devices`. Check [Save As](docs/research/2026-12-20-save-as.md) and the first edit with the [surviving keyboard](docs/research/2026-12-21-m3-compatibility.md). Verify only the copy and the other draft change.
- Run `./scripts/check-apps auth-firefox` and `./scripts/check-apps auth-chrome` for the [private HTTP challenge](docs/research/2026-12-20-browser-prompts.md). Expect KWrite to keep the edit and the browser page to receive the first key after Escape.
- Run `./scripts/check-apps dialog-firefox` and `./scripts/check-apps dialog-chrome` with KWrite and the GTK portal backend. Expect the chooser and save prompt to return on owner selection. Verify typing after dismissal.
- Run `./scripts/check-apps fullscreen-firefox` and `./scripts/check-apps fullscreen-chrome`. Expect seven returns to the previous placement per browser, with a visible active task and typing in the page.
- Run `./scripts/check-apps drag-preview` with KWrite. Verify free movement before contact on both sides. The [slow restore case](docs/research/2026-12-20-snap-preview.md) in the frame tests deliberately misses River’s redraw deadline.
- Repeat [snapping checks](docs/research/2026-12-20-snapping.md) with `./scripts/check-apps snap-firefox` and `./scripts/check-apps snap-chrome`.
- Repeat [placement checks](docs/research/2026-12-20-maximize.md) with `./scripts/check-apps maximize-kwrite`, `maximize-firefox` and `maximize-chrome`.
- Run [`./scripts/check-search`](scripts/check-search) with strace and `./scripts/check-apps search` for the offline timings.
- Run `./scripts/measure-session smoke` for two short sessions and four switches. Run `./scripts/check-apps resize-title` with KWrite to sample the title during rapid resizing. Use [`./scripts/check-apps`](scripts/check-apps) for nine offline cases, including `documents` and `profiles`. Run `./scripts/check-apps walkthrough-firefox` and `./scripts/check-apps walkthrough-chrome` with KWrite and PyGObject. Add `./scripts/check-apps reuse` with KDE System Monitor and KWrite, `./scripts/check-apps tray` with PyGObject and `./scripts/check-apps chrome` with Google Chrome stable. Add `./scripts/check-apps alacritty` and `./scripts/check-apps konsole` where installed. Test the menu separately with `launch-firefox`, `launch-chrome` and `launch-kwrite`. Check quick launch with `quick-dolphin`, `quick-firefox`, `quick-chrome` and `quick-kwrite`.
- Run [`./scripts/check-systemd`](scripts/check-systemd) separately with a [delegated cgroup](docs/research/2026-12-18-systemd.md). Expect one session after repeated starts, deliberate failures, recovery, separate app scopes and clean shutdown.

[Roadmap](ROADMAP.md) · [Decision register](docs/decisions/README.md)
