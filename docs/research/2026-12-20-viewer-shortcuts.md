# W13 · Keyboard shortcuts in Remote Viewer

**2026-12-20 · M3 · [Q5](../QUALITY.md) · [Interaction rules](../INTERACTIONS.md)**

Evergreen kept its shortcuts while Remote Viewer had focus, both windowed and fullscreen. The viewer could send equivalent combinations to the guest through its own mappings. Keep host control by default. A desktop-wide pass-through mode would need a visible state and a dependable way to release it.

## What reached the guest

The right column uses explicit mappings for this test. They replace the normal meaning of those keys in this viewer. The guest was an empty VNC desktop. We checked key delivery and modifier state there, independent of any guest window manager.

| Physical key combination simulated | Host result | How the test sent the combination to the guest |
|---|---|---|
| Alt+Tab | KWrite received focus. The next edit saved in the host document. | F8 delivered Tab with Alt. |
| Alt+F4 | Remote Viewer received a close request and opened a confirmation. Escape kept the connection. | F9 delivered F4 with Alt. |
| Super+Page Down | Evergreen switched to the empty second workspace. Repeating it returned to the viewer. | F10 delivered Page Down with Super. |
| Super+Down in fullscreen | The viewer returned to a window and kept keyboard focus. | No mapping in this test. |

The tested Remote Viewer option was `--keymap=F8=Alt_L+Tab,F9=Alt_L+F4,F10=Super_L+Page_Down`. The spelling matters. A preliminary run using `Alt` printed a warning and delivered unmodified Tab and F4. The test also bound the viewer’s secure attention command to F12 **only for the empty desktop**. The receiver observed Ctrl+Alt+Delete. This combination can have consequences in a real guest.

The guest could see a bare Alt or Super press and release during a host shortcut. A guest that acts on a modifier alone could still react. The following ordinary letter arrived once with no modifiers. The test switched the virtual keyboard between US and German layouts. The same position produced Z and Y respectively. The host editor saved both expected letters and a further edit after the server disconnected in fullscreen.

## Fullscreen limitation

Switching away from a fullscreen client, opening the close prompt or pressing Super+Down restored the viewer to a window. After a host restore the first F11 sent `unset_fullscreen` to River even though the viewer was already windowed. The second sent `set_fullscreen` and the viewer covered the output. The test reports `DEGRADED` for the extra press and checks the actual output size before continuing. Check the viewer’s outgoing request again after updates. Preserve the [host escape behavior](2026-12-20-fullscreen.md).

## Repeat the comparison

Use the [offline application runner](../DEVELOPMENT.md) with `virt-viewer`, `tigervnc`, `xorg-xev`, `kate` and `xkeyboard-config` on Arch. Run as an ordinary user, first with software rendering and then with `EVERGREEN_TEST_RENDER_NODE` pointing to the intended GPU.

```sh
./scripts/check-apps viewer
```

The [fixture](../../scripts/tests/applications.py) uses the runner’s private network, temporary storage and home. Only loopback is available. TigerVNC’s Xvnc creates an empty display, reports its number on a pipe and listens locally for the viewer. Clipboard transfer is disabled. The viewer runs on native Wayland. Only the synthetic guest display receives the X event observer. The [keyboard helper](../../crates/evergreen-test-support/examples/app-switch.rs) drives actual key positions and modifier changes. The runner stops the server while the viewer has focus, checks that typing returns to the editor and checks process and socket cleanup.

## Evidence and scope

River 0.5.2, Remote Viewer 11.0, GTK-VNC 1.6.1, TigerVNC 1.16.2, xev 1.2.7, GTK 3.24.52 and KWrite 26.12.0. The private sessions used 1280 × 720 outputs. On the test laptop the release build ran in a [dedicated login](2026-12-19-physical-console.md) with separate temporary storage and networking. The same workflow used the built-in 1920 × 1080 display at 100%, 125% and 200%, adjusting the expected size and taskbar samples to the logical display. Each run exited to the original console with zero River frame deadline warnings.

The [River baseline](river-0.5.2.md) lacked the keyboard shortcut inhibitor. This comparison covers one Wayland viewer and its VNC backend. Repeat with a booted VM, a SPICE connection, other viewers and physical keys before generalizing. Test the guest’s own menus for side effects of a bare modifier.
