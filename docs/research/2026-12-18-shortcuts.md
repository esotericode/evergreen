# S02 · Normal close and private session exit

**2026-12-18** · [Run the checks](../DEVELOPMENT.md) · [Keyboard behavior](../INTERACTIONS.md) · [Status](../../STATUS.md)

The starting point was `e978780` on main, already containing the review fixes and [S01](2026-12-18-session.md). The [manager](../../crates/evergreen-wm/src/shortcuts.rs) uses upstream River 0.5.2 and its [XKB bindings](../../crates/evergreen-wm/protocols/river-xkb-bindings-v1.xml). A standalone manager binds Alt+F4. Only the [private launcher](../../crates/evergreen-session/src/main.rs) also requests Ctrl+Super+Escape.

The private shortcut uses a distinct chord to keep normal close separate from ending the whole test. Two presses with a release between them reduce accidental exits and prevent a held key from confirming itself. Three seconds for the second press and three seconds for willing applications to close are provisional limits. The terminal carries the warning so a stalled panel cannot prevent confirmation. A user can always interrupt the launcher separately. This does not implement a general login or logout service.

## Checks from the checkout

Use the [development instructions](../DEVELOPMENT.md) for the build and render node. The first command includes the two-window Alt+F4 case, which also runs in the full panel suite.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-session --gtk
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-f04
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 ./scripts/check-f01 --sandbox
```

For the Arch comparisons omit the render node, `--gtk` and `--sandbox`. All paths used Rust 1.100.1, virtual outputs and synthetic input. Formatting, Clippy with warnings denied, the locked build and 16 unit tests passed. The table counts distinct live cases.

| Environment | Session | Panel | Permissions |
|---|---|---|---|
| Native CachyOS 7.3.9-1-cachyos, Intel Meteor Lake, Mesa 26.3.2, River GLES2 and Iced Vulkan requested | 10 including GTK | 9 | 1 with Bubblewrap |
| Rootless Arch container, Pixman and tiny-skia | 9 | 9 | 1 |
| Clean offline Arch VM on KVM, Linux 7.3.9-arch1-1, Pixman and tiny-skia | 9 | 9 plus three more complete passes | 1 |

The native software path also passed `./scripts/check-session --gtk`. GTK and PyGObject are optional test dependencies. See the [workflow](../../.github/workflows/session.yml) for the hosted software check.

### What the tests establish

- **Focus.** The [panel case](../../crates/evergreen-panel/tests/river.rs) opened two wev windows. With the menu focused, Alt+F4 left both applications alone. Escape returned typing to the second window. The next Alt+F4 delivered a Wayland close to that window and the first received the next key. The standalone manager allowed the private chord through to the client.
- **Confirmation.** The [private cases](../../crates/evergreen-session/tests/private.rs) put a menu over wev. The first press left the client open. The second requested normal close, the launcher received explicit confirmation and the remaining helper processes and sockets disappeared. A timed-out first press required a fresh pair. The manager could still end the session after the panel was killed, replaced and then frozen.
- **Cancellation.** The [synthetic GTK 4.24.2 document](../../crates/evergreen-session/tests/fixtures/document.py) opened a modal prompt after Alt+F4. Escape cancelled it. Confirming session exit triggered a second prompt, which cancelled the pending exit. Alt+F4 dismissed just the prompt. In both cases the document received the next letter. When the application silently declined a subsequent close, closing it later did not revive the expired request.
- **Limits.** A new window aborts pending exit, including a prompt that needs the user's decision. Windows that accepted close cannot be restored. The existing Ctrl+C, normal panel exit and foreground command completion paths still end the disposable session independently. Keep real documents out of this session. The shortcut is [not an authorization mechanism](../SECURITY.md).

### Additional native applications

Separate local probes ran inside new private homes and buses. They used a virtual keyboard and checked the target application’s Wayland events. In each of three repeated runs per application, i915 render counters on the selected render node were positive for both River and the panel. This verifies GPU activity. No events were sent to the laptop’s personal session.

- **KWrite 26.12.0 on Qt 6.12.1.** Open a synthetic file, type an edit and press Alt+F4. Check for the close request, a separate prompt and unchanged file contents. Press Escape, type another letter and save with Ctrl+S. The saved file contained both edits. The next Alt+F4 closed the editor normally. No River frame timeout was logged in these runs.
- **Firefox 162.0.1.** Start one blank Wayland window with a fresh offline profile and no remote reuse. Alt+F4 delivered one close request and Firefox exited successfully. River reported one frame timeout per run. The visual impact remains unknown. Google Chrome was unavailable. This checks a single Firefox window only. The [browser release cases](../COMPATIBILITY.md) remain open.

### Failures found during testing

- With River using Pixman on a GPU-equipped laptop, GTK attempted Vulkan and reported a lost surface before the test client crashed. The software launcher now selects Cairo and disables Vulkan for GTK in its private environment. The native GPU path leaves the GTK renderer selection alone.
- A parallel Arch run failed to execute the temporary launcher in the missing-panel test with `ETXTBSY`. The fixture now hard-links the built executable in a temporary sibling directory so no writer can overlap execution. Eight consecutive parallel runs of eight session cases each passed after the change. These repeats excluded the optional GTK and frozen-panel cases, which ran separately in the full native suite.
- The [Fcitx diagnostic](2026-12-18-composition.md) remains on menu dismissal. The physical keyboard, non-US layouts, shortcut inhibitors, a locked seat, suspend, DRM scanout and docking remain untested. The laptop had one active personal seat and no dedicated test login. Use the [physical test plan](../QUALITY.md) once the manager can recover safely.
