# S04-F1 · Separating Firefox startup from the fit request

**2026-12-19 · M1 · Low severity.** The first timeout came before Firefox submitted its first window buffer. In the two-warning cases a separate size request timed out after that submission. Keep the [fit rule](../../crates/evergreen-wm/src/geometry.rs) so an oversized window can fit above the panel. Monitor delays during ordinary use and check physical presentation when a dedicated seat is available.

## What the trace showed

The [first investigation](2026-12-19-frame-timeouts.md) timed Firefox from its acknowledgment to its next commit. That interval misses time spent waiting for the acknowledgment. This follow-up uses River's side of the connection from sending each configure to receiving the matching surface commit. Both intervals omit physical presentation.

1. [Evergreen](../../crates/evergreen-wm/src/main.rs) supplied a 1280×676 work area and initially let the application choose its size. All 24 main client traces showed `configure_bounds(1280, 676)`. These [bounds are advisory](https://github.com/wayland-mirror/wayland-protocols/blob/18c75ca1ac8eb1aaa5f9ef0bb0ceaf01bf4fec95/stable/xdg-shell/xdg-shell.xml#L1191-L1210). Firefox acknowledged the initial configure, River logged one timeout, then the window committed its first buffer.
2. With no saved window settings Firefox requested maximization and committed 1204×700. The manager then requested one more management round and proposed 1204×676. River sent a new configure with a different serial. Every second warning occurred **before Firefox acknowledged that second request**. Neither panel clicks nor a decoration scale change was needed to reproduce it.
3. With saved settings Firefox committed 1054×566. There was no fit request. Although [River can carry a late update across rounds](https://github.com/riverwm/river/blob/872d9a4938625559e4e03662af985f38e6037d91/river/XdgToplevel.zig#L126-L141), each warning here belonged to a distinct configure. A 300 ms response can produce just one warning.

## Main comparison

Each row includes three launches with an empty Firefox-specific Mesa directory and three with a copy of a populated one. All launches used independent copies of the selected data.

| Firefox profile | Saved window settings | Initial timeouts | Fit timeouts | Fit request to commit |
|---|---|---:|---:|---:|
| Fresh | Absent | 6 of 6 | 6 of 6 | 176.2–201.1 ms |
| Fresh | Copied | 6 of 6 | No request | — |
| Reused | Omitted | 6 of 6 | 0 of 6 | 62.5–73.5 ms |
| Reused | Retained | 6 of 6 | No request | — |

The initial response took **290–341 ms with an empty Mesa directory** and **115–143 ms with a populated one**. Both groups crossed River's 100 ms deadline on every launch. Counting warnings alone hid that difference. Reusing the Firefox profile was associated with a faster response to the fit request. The comparison cannot identify a specific Firefox cache or establish that the remaining startup time is unavoidable.

## Does a resize always cause another warning?

No. Removing `xulstore.json` changed the launch mode as well as the size. We made eight more launches with empty Mesa directories to check this.

- **Height control.** Keep the saved window in normal mode. Test fresh and reused profiles once each at the saved 1054×566, then with only the stored height changed to 700. Both oversized windows responded to the fit request within 20 ms. No second warning occurred.
- **Mode control.** In fresh profiles, set the saved dimensions to 1204×700. Run twice each with `sizemode` set to `normal` and `maximized`, reversing the order. The normal windows opened at 1204×700 and responded to the fit request within 18 ms. Both maximized requests opened at 1256×752 and timed out during fitting. The different actual sizes limit attribution.

Only fresh profiles that requested maximization and needed a size correction produced a second warning in these tests. A resize alone was insufficient. The [32 launch records](2026-12-19-firefox-startup.csv) include the observed maximize request and geometry. Times are in milliseconds from the corresponding configure. Empty fit columns mean no second request. The `saved` settings are the unmodified template and `taller` changes only its height.

## Switching and limits

In two additional offline sessions, open fresh Firefox, wait for focus and let it settle, then open a synthetic file in KWrite 26.12.0. Alternate clicks on the two task buttons four times per pair of applications. Check a fresh keyboard enter event in the intended client after every click. Close both normally with Alt+F4.

All eight switches at 1× and eight at 1.25× succeeded. River logged two warnings during Firefox launch at each scale. One more appeared while opening KWrite at 1.25×. Phase counts alone cannot attribute it to a particular window. There were no additional warnings during switching or shutdown. The earlier six traced launches also had none during moves and resizes.

The laptop rendered these sessions on its Intel GPU with synthetic input and a virtual output. We could not verify flicker, a panel overlap or when the display first showed the right size. Revisit initial sizing with [maximize and restore in M3](../../ROADMAP.md). Investigate sooner if ordinary interactions start timing out or a visible stall or overlap reproduces.

## Repeat the startup comparison

Use Evergreen `3f4e03e`, the locked development build, River 0.5.2, Firefox 162.0.1, Mesa 26.3.2 and the [private setup](2026-12-19-frame-timeouts.md) at 1×. Keep networking disabled, isolate the home and runtime and use only disposable profiles. The GPU checks found i915 render activity for River, Firefox and the panel. Keep full traces private.

1. For the diagnostic only, put a wrapper named `river` first on the test PATH. Have it replace the launcher's `-log-level warning` with `-log-level debug` and execute the same upstream River with `WAYLAND_DEBUG=server`. Preserve the other arguments. Set `WAYLAND_DEBUG=client` for Firefox. Use separate logs for each side.
2. Create a temporary Firefox profile, shrink the fitted window by 150×110 to 1054×566, wait one second and close normally. Save this profile and its Firefox-specific Mesa directory as templates. Create a separate template for each series. Discard stale profile lock files when copying the closed profile.
3. Use fresh directories for each launch. Start with either an empty profile or a template copy. Independently include or omit the template's `xulstore.json`. Keep test preferences identical. Repeat three times per combination, rotating the order. Run once with empty Mesa directories and again with copies of the populated template directory. Wait 1.5 s after keyboard enter before closing Firefox. Exclude setup launches.
4. Count River's tracked updates, then match each configure serial and acknowledgment to the first following commit on the surface identified by `get_xdg_surface`. Check the attached buffer, geometry and any timeout between the configure and commit. Time both endpoints in the same server trace. Tracing can affect timing. The [previous untraced controls](2026-12-19-frame-timeouts.md) cover warning counts only.
