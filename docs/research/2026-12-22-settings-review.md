# L24-R · Settings and shell review

**2026-12-22 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md)**

## What to keep

The [Settings redesign](2026-12-22-settings-polish.md) puts the application in the Desktop column of Start. Opening it leaves a regular window where the user can compare choices, leave a draft and switch away. Keep this division as features grow. The [sidebar and page frame](../../crates/evergreen-settings/src/chrome.rs) work well with four categories. Check that the top tabs still fit before adding another. [The review checklist](../QUALITY.md) covers both layouts.

For “remove the first shortcut”, the chooser explains that **No shortcut** leaves a position empty. The resulting row repeated this explanation and cut off its last word in a snapped window at 200% and at the minimum width. The row now shows the state alone. The chooser keeps the explanation. Undo restores the previous assignment and Apply stays disabled again until the next edit. The [pointer test](../../crates/evergreen-session/tests/private.rs) checks that Undo creates no settings file.

## What ran

Reviewed [#38](https://github.com/esotericode/evergreen/pull/38) and [#39](https://github.com/esotericode/evergreen/pull/39) together at `60a6347`. Verified that the merged tree at `1f494fe` matched. Tested on the development laptop’s Intel Meteor Lake GPU and with software rendering. Private River 0.5.2 sessions used synthetic input and a 1280 × 720 virtual output. The second laptop went offline during compilation. No physical display or installed trial changes.

- Opened Settings through the new Start entry with the pointer and through search with the keyboard. Viewed all four pages, previewed a second wallpaper, changed the browser draft and searched for a different shortcut. Undo restored each original choice. Checked the default window, maximized pages, a snapped half and the smallest window. Inspected 100%, 125% and 200% layouts. Repeated the two clipped cases after the change.
- Checked [Start and taskbar details](2026-12-22-shell-details.md), including the shortcut key labels. Used the private pointer helper with motion only to expose each of the three launch hints at 100%, 110%, 125%, 150%, 175% and 200%. All 18 captures completed in one panel process. The panel, quick-firefox, quick-chrome, search and browser-defaults cases passed on the GPU.
- After the correction, formatting, Clippy, the locked build, 166 unit tests, one provider, all 95 session cases, 32 panel cases and sandbox permissions passed with software rendering. All nine Settings cases, the 94 session cases outside the failure below, 32 panel cases, sandbox permissions and the Firefox/Chrome link check passed on Intel. See [development commands](../DEVELOPMENT.md).

## Open GPU issue

**L25 follow-up.** The maintainer deferred the two uncommon scales below. The original investigation used all 14 levels. For the same GPU coverage on current code, set `EVERGREEN_TEST_ALL_SCALES=1` in addition to the render node in the command below. The [routine GPU test](../DEVELOPMENT.md) now checks both paths at five common levels.

The [keyboard task menu](2026-12-19-keyboard-tasks.md) still has a size-dependent failure on this machine with Mesa 26.3.2. With two windows open, use Super+T, Home and the Menu key. At 110% the selector appeared, then the panel restarted while opening commands. The same test failed three times in three runs on both `031c80d` and `60a6347`. Two repeats with the system River executable also failed.

A private trace at 110% showed a 282 × 223 buffer, a first-plane stride of 1536 bytes and a Linux DMA-BUF error 6 for invalid stride or height. This identifies the rejected buffer. It does not establish which component caused the mismatch. The redesign did not change the dimensions of this menu.

```sh
EVERGREEN_TEST_RENDER_NODE=/dev/dri/renderD128 cargo +stable test --locked -p evergreen-session --test private -- --ignored --nocapture panel_state_keyboard_tasks_scale_and_menu
```

Use the intended render node. To test beyond the first failure, in a temporary copy of that test use one scale per session and run both keyboard paths at that scale. The two paths are Shift+F10 on the current task and Home then Menu on the other task. Leave the committed test at full coverage.

| Independent runs | Requested scale |
|---|---|
| Panel restarted while opening commands | 110%, 112.5% |
| Both paths passed | 100%, 120%, 125%, 130%, 133⅓%, 140%, 150%, 160%, 175%, 180%, 190%, 200% |

Use 100% or 125% on this GPU for now. Compare the same cases on another GPU and inspect buffer allocation before changing menu geometry. Keep [hands-on checks](../tracking/SECOND-DISPLAY.md) separate.

## Follow-up on buffer allocation

On the same base after merge (`82697f4`), the [14-scale test](../../crates/evergreen-session/tests/private.rs) passed three times on the second laptop's Intel Iris Xe GPU with the default Vulkan settings. It failed again on Meteor Lake with the system River at 110%. Both machines used Mesa 26.3.2. This is a private virtual-output test.

On Meteor Lake, paired River's server-side Wayland trace with the result of seeking to the end of the same DMA-BUF. At 282 × 223 the Intel modifier was `I915_FORMAT_MOD_4_TILED_MTL_RC_CCS_CC` (vendor 1, value 15), with three planes. For plane zero, offset zero plus 1,536 bytes per row times 223 gives 342,528 bytes. The file reported 339,968 bytes. River reported [out of bounds](https://wayland.app/protocols/linux-dmabuf-v1) for that plane. This explains the immediate rejection. It does not assign fault between the tiled allocation, the exported metadata and the compositor's check.

For a controlled comparison, use an isolated checkout. Add `.env("INTEL_DEBUG", "noccs-modifier")` only to the panel command next to [WGPU_BACKEND](../../crates/evergreen-session/src/main.rs) and run the same test. The launcher clears inherited environment variables. [Mesa's ANV debugging guide](https://docs.mesa3d.org/drivers/anv.html) describes the option. To inspect sizes in a private session, put a temporary River wrapper first on PATH that exports `WAYLAND_DEBUG=server` and runs `strace -D -tt -e trace=lseek -o "$trace" /usr/bin/river "$@"` with a private absolute trace path. Match each `create_immed` to `add` on the same parameters object and the immediately following `SEEK_END` on its plane-zero descriptor. Keep raw traces inside synthetic tests.

With compressed modifiers disabled in this temporary build, the menu kept the same dimensions. The driver chose `I915_FORMAT_MOD_4_TILED` (value 9), a single 1,152-byte stride and 258,048 bytes for 256,896 bytes of rows. The full test passed once under tracing and twice without it. A separate experiment with only `anv_disable_drm_ccs_modifiers=true` still produced the original failure.

Keep the 100% or 125% recommendation on affected hardware. No diagnostic flag shipped. Check future Mesa and compositor builds without overrides first. Revisit recovery if a common level also fails or the affected workflow becomes important.
