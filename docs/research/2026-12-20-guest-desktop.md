# W19 · A host shortcut can open the guest Start menu

**2026-12-20 · [M3](../../ROADMAP.md) · [Q5](../QUALITY.md)**

Switching Evergreen workspaces with Super+Page Down or leaving fullscreen with Super+Down can leave the guest Start menu open. Remote Viewer receives the left Super key while Evergreen handles the combination. A [console guest](2026-12-20-m3-review.md) accepted the next letter. IceWM acted on the modifier alone. In an initial probe the next B went to the menu and opened a submenu. Neither terminal received it.

## What to do

Press Escape once if the guest menu is visible. The test checked the intended terminal by typing after dismissal. Alt+Tab to KWrite and back, and Alt+F4 followed by cancellation of the viewer’s close prompt, worked without that extra step.

For this viewer only, the following keymap prevented the surprise menu and preserved a deliberate way to open it. Supply the connection URI as the last argument.

```sh
remote-viewer --keymap=F8=Alt_L+Tab,F9=Alt_L+F4,F10=Super_L,Super_L= "$uri"
```

This gives F8 to guest window switching, F9 to closing the active guest window and F10 to the guest Start menu. It consumes physical left Super in the viewer, including combinations you might want to use in the guest. Omit the option to return to normal. Evergreen keeps control of host switching and fullscreen escape. The choice is per viewer invocation. There is no global filter.

## Repeat the checks

Use the [Arch prerequisites](../DEVELOPMENT.md) and [test isolation](../SECURITY.md). Run the first two cases to establish key delivery, then compare two fresh graphical guests. Leave `EVERGREEN_TEST_RENDER_NODE` unset for software rendering or select the intended render node.

```sh
./scripts/check-apps viewer
./scripts/check-apps vm
./scripts/check-apps vm-desktop
./scripts/check-apps vm-filter
```

The [boot fixture](../../scripts/tests/vm.py) starts QEMU with KVM, the running Linux kernel, a 512 MiB memory allocation and a private SPICE socket. The [graphical fixture](../../scripts/tests/guest.py) adds Xorg, IceWM and two xterm windows from trusted local packages. Xorg uses the guest’s virtual VGA adapter and emulated keyboard. The host viewer runs on Wayland. The test does not require an existing VM, a disk image or a running host X server.

The [viewer checks](../../scripts/tests/applications.py) compare identical mappings with and without the final `,Super_L=`. Both graphical cases use F10 to send Super alone. In the earlier console case F10 sends Super+Page Down.

1. Wait for IceWM and two managed terminals, Alpha and Beta. Require an actual B in Beta. In an early image the terminals could launch after IceWM exited. Checking only the viewer title would miss that failure.
2. In each mode, press F10 and require a visible IceWM menu. Check its mapped state because the menu window can survive dismissal. Press Escape, switch terminals with F8 and verify typing. The first switch selects Alpha and the second selects Beta.
3. Switch Evergreen workspaces away and back. Check the active terminal and the menu. Only the unfiltered test allows a visible menu here or after host restore. It reports the interruption, dismisses the menu once and checks the next letter. The filtered test fails immediately on an unexpected menu.
4. Switch to KWrite, save an edit and return. Request viewer close, cancel and type again. Repeat with the viewer fullscreen. Use Super+Down to restore the viewer and recheck the menu. Remote Viewer still sometimes needs a second F11 after host restore.
5. Re-enter fullscreen. Press F9 and require that only Alpha remains. Type there, disconnect the focused guest and check that the next C reaches KWrite. The host file must contain `yzcOriginal` and a newline. The guest reports its own active window, count, visible menu and synthetic terminal input over the serial port. The test compares all eleven letters with their expected recipients.

## Results on the test laptop

The release build used `d5a742c`, Linux 7.3.9-1-cachyos, Intel Iris Xe, Mesa 26.3.1, River 0.5.2 and KWrite 26.12.0. Remote Viewer 11.0 used spice-gtk 0.43 and QEMU 11.1.4. The guest used IceWM 4.2.0 with `Win95Keys=1`, Xorg 26.1.0, evdev 2.11.0 and xterm 414.

The [dedicated console](2026-12-19-physical-console.md) used the 1920 × 1080 built-in display with a fresh login for each case and scale. Use the scaled logical output dimensions when checking fullscreen. The three opportunities per run were one workspace return in each mode and one host restore.

| Scale | Unexpected menus without filtering | With filtering | Host edit after disconnect |
|---|---|---|---|
| 100% | 3 of 3 | 0 of 3 | Both saved |
| 125% | 3 of 3 | 0 of 3 | Both saved |
| 200% | 3 of 3 | 0 of 3 | Both saved |

All six runs preserved deliberate menu access, delivered the expected letters and returned to the original console. Five logged two River frame deadline warnings and one logged none. The private Intel and software runs repeated the same menu results. A temporary copy of the filtered check with the filter removed failed on the first workspace return.

Input was scripted. These results cover one guest window manager and the left Super key. Check physical keys, other guests and other viewer versions separately. The [known limits](../LIMITS.md) still apply.
