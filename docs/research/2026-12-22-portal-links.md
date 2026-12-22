# L22 · Opening a web link from a Flatpak

**2026-12-22 · [M4](../../ROADMAP.md) · [A1 and A2](../COMPATIBILITY.md) · [Q8](../QUALITY.md)**

## Result

**Pass with a provider.** A Flatpak opening a web link through [OpenURI](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.OpenURI.html) followed the browser chosen in [Settings → Applications](2026-12-21-web-links.md). Changes took effect in the running session. There is no need for another preference or a second chooser in Evergreen.

| Operation in one private login | Observed result |
|---|---|
| Start with Firefox, apply Google Chrome, then return to Firefox | HTTP and HTTPS reached the selected browser at each step. The Flatpak and all [three native openers](2026-12-21-browser-defaults.md) agreed. |
| Request a choice explicitly while Chrome is active | GTK showed Open With. Escape returned cancellation to the Flatpak, restored focus to Chrome and left the choice intact. The test server never received the cancelled URL. |
| Choose Automatic | GIO and xdg-mime reported their original handlers again. The local HTML association and comment survived. |

**Unavailable without AppChooser.** In a fresh session, disabling only the [AppChooser backend](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.AppChooser.html) made both schemes return the D-Bus error `UnknownMethod` at all three stages. All nine native pairs still passed. The portal daemon can be running while the OpenURI interface is absent. [Version 1.22.2](https://github.com/flatpak/xdg-desktop-portal/blob/1.22.2/src/open-uri.c) checks for that backend when exporting the interface, even for links that usually open directly. Check the session's [provider configuration](https://flatpak.github.io/xdg-desktop-portal/docs/portals.conf.html) before resetting browser preferences. Repeat in a fresh session with a working provider.

## Reproduce

Follow [the browser checks](../DEVELOPMENT.md). Each invocation uses its own offline namespace, temporary home, private bus, River output, clipboard and browser profiles. Use only the wrapper. The [fixture](../../scripts/tests/portal-links.py) builds a minimal local runtime and installs a single [Rust client](../../crates/evergreen-session/examples/portal-link.rs) from an unsigned repository inside that namespace. No external runtime, remote or installed trial is needed.

1. `browser-defaults` runs GIO, xdg-open and kde-open. Establish this baseline before adding Flatpak.
2. `browser-portal` adds one real Flatpak launch per request, with no network, application file grants or direct display access. It uses the normal filtered bus and skips the unrelated document portal. The chooser monitor filters method headers on its application ID argument, confirming the backend received `org.example.EvergreenLinks`. A host call to the same API would miss that check.
3. The client subscribes to the expected [request path](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Request.html) before sending the call and checks the handle, sender and response. The [runner](../../scripts/tests/browser-defaults.py) independently matches a unique HTTP title to River's application ID and reads the exact HTTPS address in that browser. HTTPS uses a reserved, non-listening loopback port. This checks dispatch only. Success does not guarantee focus or a TLS connection.
4. The extra request sets `ask=true`. Wait for the chooser to take focus and send Escape with the [complete keyboard map](../../crates/evergreen-test-support/examples/app-escape.rs). A preliminary run with wtype's reduced map left the chooser open. The final test requires response 1 and checks the next browser change after cancellation.
5. `browser-no-provider` keeps GTK for other interfaces and sets `org.freedesktop.impl.portal.AppChooser=none` in the disposable portal configuration. A timeout, client failure or unrelated D-Bus error fails the case.

## Evidence and limits

Tested on an Arch-based x86-64 laptop with River 0.5.2, Mesa 26.3.2, Flatpak 1.18.6, xdg-dbus-proxy 0.1.9, xdg-desktop-portal 1.22.2 and its GTK backend 1.15.3. Firefox 162.0.1 and Google Chrome stable 159.0.8154.112 ran as native Wayland recipients. The build used `82697f4` plus the test changes. No shell, Settings or provider selection changes shipped with L22.

On **each** of Intel Iris Xe and software rendering, three provider runs, two missing-provider runs, the native baseline and both browser file-dialog cases passed. These used a virtual 1280 × 720 display with synthetic input. An additional Iris Xe run with no test portal configuration also passed on this installation. The native baseline passed on Intel Meteor Lake and software on the development machine.

Scope is one Flatpak sender opening web URLs with two native browsers. Other backends, Flatpak browsers as recipients, remembered per-app choices, file grants and cross-workspace focus need independent evidence. The installed trial was kept out of the automation.
