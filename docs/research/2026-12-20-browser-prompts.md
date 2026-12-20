# W18 · Switching away from a browser sign-in prompt

**2026-12-20 · [M3](../../ROADMAP.md) · [Q5](../QUALITY.md)**

Firefox 162.0.1 and Google Chrome stable 159.0.8154.112 each showed the HTTP authentication prompt inside the existing browser window. River reported one new managed window from browser launch through dismissal. The bar kept two tasks, KWrite and the browser. Switching to the editor allowed a normal edit and save. Selecting the browser again brought the pending prompt back into view. One Escape dismissed it and the next key reached the page in both browsers.

Evergreen needed no change to its focus policy. The browser controls focus between its prompt and the page. This differs from the [file chooser](2026-12-20-dialog-stacking.md), where the manager sees a separate child window.

## Repeat

Use the [application test prerequisites](../DEVELOPMENT.md), KWrite, the browser under test and a standard keyboard layout. Leave `EVERGREEN_TEST_RENDER_NODE` unset for software rendering or select a GPU render node. Run each case separately.

```sh
./scripts/check-apps auth-firefox
./scripts/check-apps auth-chrome
```

The [runner](../../scripts/check-apps) creates a disposable home and network namespace. The [test](../../scripts/tests/applications.py) serves a blue page on private loopback. Loading the page requests a protected resource on the same origin. The server sends an HTTP 401 Basic challenge, disables request logging and rejects any request with an Authorization header. Leave the fields empty throughout.

1. Check that the challenge was sent. Sample a horizontal strip 200 logical pixels below the top of the browser. Expect a prompt in the center over a dimmed blue background.
2. Select KWrite from the bar. Wait for both keyboard entry and its active button. Type `c` and save. Require `cOriginal` followed by a newline in the temporary document.
3. Select the browser. Check keyboard entry, the active button, the pending page title and the visible prompt again.
4. Press Escape once. Wait for the page to receive the 401 response and the unobscured blue background to return. Send `b` once. The page reports only the first key after cancellation. Check the window count, close both applications and check cleanup.

The visual check depends on these browsers’ prompt placement and page dimming. Reinspect those assumptions after a browser redesign. In a first probe at 200%, Firefox received a key 36 ms after setting the page title but the page never started the request. Starting the request on page load removes that startup dependency. Two temporary controls failed as intended. Omitting the challenge header failed the visible prompt check. Sending a different key after dismissal failed the page check.

## Results

The desktop was built from `2a196c6`. The test laptop used Intel Iris Xe, Linux 7.3.9-1-cachyos, Mesa 26.3.1, River 0.5.2, Rust 1.100.1 and KWrite 26.12.0.

- **Private outputs.** Each browser passed four runs with software rendering on the primary laptop and four with Intel rendering on the test laptop. The checks included launches alongside other tests. River logged zero to two frame deadline warnings with software rendering and one to five with Intel rendering.
- **Built-in display.** The release build ran in a [dedicated console session](2026-12-19-physical-console.md) with private networking and temporary storage. Use one fresh session per browser and scale. On the 1920 × 1080 panel, set 100%, 125% or 200% and target the buttons 22 logical pixels above the bottom edge. All six runs passed with scripted input. Each logged one River frame deadline warning and returned to the original console.
- **Regressions.** Both laptops passed formatting, Clippy with warnings denied, the locked build, 120 unit tests, 82 live session tests, 30 live panel tests, the permission check and measurement smoke. Twenty panel tests overlap between scripts. The test laptop also used the sandbox for the permission check. Both completed the two new cases plus `dialog-*`, `switch-*`, `workspace-*`, `tabs-*`, `documents` and `save-as`. The existing [Firefox menu](2026-12-20-alt-tab.md) and [Chrome reattachment](2026-12-20-browser-tabs.md) recovery steps were still needed on both laptops.

This covers cancellation with synthetic data on a single display. Successful sign-in, stored credentials and physical keyboard input remain untested. System authentication services belong to M4.
