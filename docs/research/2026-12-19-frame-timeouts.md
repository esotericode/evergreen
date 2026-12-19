# S04-F1 · River frame timeouts when Firefox opens

**Review outcome · 2026-12-19.** [Follow-up traces](2026-12-19-firefox-startup.md) separate the first timeout from the later fit request. The issue is under observation. The original request and measurements follow.

**2026-12-19 · M1 · Open for the next reviewer.** Please investigate whether the startup delay is visible and whether Evergreen adds to it. Start with the second launch of an offline Firefox profile. Keep [S08 measurements](../QUALITY.md) separate.

## What the message means

```text
error(wm): timeout occurred, some imperfect frames may be shown
```

[River 0.5.2](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/river/WindowManager.zig#L363-L412) normally waits up to 100 ms for pending window updates before it proceeds with rendering. A window may briefly show old content or geometry. River can [wait again for the same late update](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/river/XdgToplevel.zig#L126-L141), so counting log lines cannot tell us how many frames looked wrong.

Other desktops also limit the wait. [Sway](https://github.com/swaywm/sway/blob/390329ede8267c991234ee515e1d6df3b1903b1e/sway/desktop/transaction.c#L796-L803) logs a transaction timeout at debug level and proceeds. [COSMIC](https://github.com/pop-os/cosmic-comp/blob/c907151978994d241b975a232fd6f76dd94acd79/src/shell/layout/tiling/blocker.rs#L39-L53) puts deadlines on tiled windows responding to layout changes. These are source comparisons. We have no comparative rates for Firefox across desktops.

## What reproduced

Evergreen `2743cc5`, River 0.5.2, Firefox 162.0.1 and Mesa 26.3.2 on the Intel laptop. River, Firefox and the panel each recorded nonzero i915 render time in every measured session. The output was virtual at 1280×720, 1×, with a 44 px panel. Keyboard and pointer input were synthetic. No physical display timing was measured.

Three pairs of private sessions used Firefox's client trace. The interval below runs from its first `xdg_surface.ack_configure` to the next `wl_surface.commit` on the corresponding surface. This measures part of startup. River's [own tracking](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/river/XdgToplevel.zig#L292-L375) and physical presentation have different endpoints.

| Firefox data | First acknowledgment to commit, ms | Startup warnings per run | Later warnings |
|---|---|---|---|
| New profile and empty Mesa cache | 322, 311, 317 | 2, 2, 2 | 0 |
| Reuse both from the first run | 109, 119, 111 | 1, 1, 1 | 0 |

All six sessions completed a short idle, resize, move, second resize and Alt+F4. Each recorded one close request and Firefox exited normally. In all three fresh runs, Firefox first reported 1204×700 and then 1204×676, the available height above the panel. All three reused profiles started at 1172×631 with no second startup size. Check whether the extra size change matters before attributing the difference to caching.

We repeated startup and close **12 times without tracing**. Each of three groups began with a fresh profile and empty Mesa cache. After a normal exit we copied the profile, the Mesa directory or both into three independent sessions. We rotated the order of those three repeats. Each fresh profile logged two warnings, even with the earlier Mesa directory. Each reused profile logged one, even with an empty Mesa directory. All warnings came before close. We still need to explain which part of startup took the time.

## How to repeat the launch check

This reduced check runs from the checkout after the [workspace build](../DEVELOPMENT.md). Use a disposable environment with networking disabled, Firefox and `wtype` on PATH and `EVERGREEN_TEST_RENDER_NODE` set to the intended GPU. The original runs used Bubblewrap with a private network, home, runtime directory and bus. PipeWire and the document portal mount were unavailable. The launcher alone does not isolate the network.

```sh
(
  set -eu
  : "${EVERGREEN_TEST_RENDER_NODE:?Set the test GPU render node}"
  export EVERGREEN_TEST_RENDER_NODE
  session=${CARGO_TARGET_DIR:-target}/debug/evergreen-session
  root=$(mktemp -d /tmp/evergreen-firefox.XXXXXXXX)
  trap 'rm -rf -- "$root"' EXIT
  mkdir "$root/profile" "$root/cache"
  cat > "$root/profile/user.js" <<'PREF'
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
PREF
  for run in fresh reused
  do
    echo "$run"
    timeout -k 4 40 "$session" --private -- bash -ec '
      [[ $XDG_RUNTIME_DIR == /tmp/evergreen-session-*/run &&
         $WAYLAND_DISPLAY == "$XDG_RUNTIME_DIR"/wayland-* &&
         -S $WAYLAND_DISPLAY && -z ${DISPLAY:-} ]] || exit 2
      sleep infinity | wtype - &
      MESA_SHADER_CACHE_DIR="$1/cache" GDK_BACKEND=wayland MOZ_ENABLE_WAYLAND=1 \
        firefox -offline -no-remote -new-instance -profile "$1/profile" about:blank &
      pid=$!
      sleep 4
      kill -0 "$pid"
      wtype -s 150 -M alt -k F4 -m alt
      wait "$pid"
    ' probe "$root"
  done
)
```

Expect two ready reports and two normal exits. Count the River messages separately for each launch. For the four combinations above, copy the selected directories immediately after the fresh run and give each repeat its own copy.

For timing, add `WAYLAND_DEBUG=client` to Firefox alone. Match the surface IDs in `get_xdg_surface`. Log phase boundaries alongside River's output. End startup 1.5 s after the first keyboard enter. Idle for two seconds, resize inward by 150×110, move by 70×45, resize outward by 150×110 and close. Allow 600 ms after each drag. Record actual sizes since the work area can constrain them.

## Questions for the reviewer

1. Hold initial window size constant. Match River's configure serial to Firefox's acknowledgment, surface commit and first presentation. Check whether Evergreen asks for another size before Firefox finishes opening. Compare the [earlier KWrite and Firefox cases](2026-12-18-frames.md) at 1× and 1.25×. Keep the [GTK cache experiment](2026-12-18-session.md) separate.
2. On a dedicated physical session when available, check opening, switching, moving and resizing after startup. Record stale content, jumps, stalls and delayed input by phase. Repeat without tracing to check its overhead.
3. Report whether there is a visible problem or avoidable Evergreen work before M1 exit. If either reproduces, attach a minimal case and timing evidence. If only startup warnings remain, document their frequency and the limits of the check. Keep [River unmodified](../decisions/0001-compositor.md).
