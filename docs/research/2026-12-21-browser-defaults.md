# L20 · Which browser opens a web link?

**2026-12-21 · [M4](../../ROADMAP.md) · [A1 and A2](../COMPATIBILITY.md) · [Q8](../QUALITY.md)**

Firefox and Google Chrome both received external links after a change of default, including a change back while both browsers were running. The investigation adds an [offline test](../../scripts/tests/browser-defaults.py). It leaves the installed trial and its preferences alone.

## Where the choice belongs

“Open this link” should go straight to the chosen browser. “Use Chrome for links from now on” belongs in **Settings → Applications**, alongside [Default terminal](2026-12-21-default-terminal.md). [KDE’s Default Applications](https://docs.kde.org/stable_kf6/en/plasma-workspace/kcontrol/componentchooser/index.html) groups these same two choices. Opening Firefox explicitly from Start or a shortcut should still open Firefox. This is a design proposal under [0007](../decisions/0007-settings-and-start.md). There is no new control yet.

Label the choice **Web links**. Say that it affects HTTP and HTTPS for this account. Show both current handlers if they differ. Selecting an app should preview the choice. Apply should verify both results and leave focus in Settings. Escape should cancel without writing. If another program changes either handler while the choice is pending, show the new state and ask the user to choose again. Test that selecting a browser leaves a pending terminal change alone.

## What we verified

The [runner](../../scripts/check-apps) starts private River with a disposable home, bus, clipboard and network namespace. The client uses the [trial desktop names and XDG paths](../../crates/evergreen-session/src/trial.rs) under that home. The browser packages supply the desktop entries. No wrapper substitutes for either browser.

1. Query HTTP and HTTPS before writing. Use a known Firefox baseline for both links and local HTML documents. An unconfigured account can inherit a handler that is not a browser.
2. From one running [GIO client](https://docs.gtk.org/gio/type_func.AppInfo.launch_default_for_uri.html), [xdg-open](https://portland.freedesktop.org/doc/xdg-open.html) and KDE’s `kde-open`, send a different HTTP and HTTPS address each time. Match the HTTP page title to River’s window and app ID. For HTTPS use a reserved loopback port with no listener. Check navigation in the same window and copy the exact address back from that browser. This tests URL delivery only. It makes no claim about loading an HTTPS site.
3. Change only the two scheme handlers with [xdg-mime](https://portland.freedesktop.org/doc/xdg-mime.html) in the sandbox. Repeat with Chrome and then Firefox. Check GIO and xdg-mime agree at each step. If the first Firefox window stays behind Chrome, verify delivery before using Alt+Tab to inspect the address.
4. Verify the HTML handler never changed and the initial file, including its comment, returned byte for byte. Remove the synthetic baseline and check that both inherited choices return. The runner checks process and directory cleanup.

### Results

Tested the binaries from `b79f529` with River 0.5.2, native Wayland, a 1280×720 virtual output at 100% and CachyOS packages. Firefox 162.0.1, Google Chrome stable 159.0.8154.112, GLib 2.90.2, PyGObject 3.58.2, xdg-utils 1.2.1 and KIO 6.33.0 were the same on both hosts. See [reproduction steps](../DEVELOPMENT.md).

| Rendering | Complete runs | HTTP deliveries | HTTPS addresses | Original choices restored |
|---|---:|---:|---:|---:|
| Test laptop, Intel Iris Xe | 5/5 | 45/45 | 45/45 | 5/5 |
| Development laptop, software | 5/5 | 45/45 | 45/45 | 5/5 |
| Development laptop, Intel Meteor Lake | 1/1 | 9/9 | 9/9 | 1/1 |

Two deliberately broken copies of the probe failed on Intel. Dispatching an HTTP link to Firefox while Chrome was selected produced a recipient mismatch. Changing just the HTTPS path in the correct browser failed the exact-address check.

One additional Intel run used the four unpacked `evergreen-trial` 0.1.0-6 binaries from `b71a935` in the same runner. All 18 deliveries and both quick launch cases passed. The later font correction affected tests only. The installed package remained at 0.1.0-2.

The GPU runs check River and panel activity. Browser GPU acceleration and physical displays were outside this check. River logged one or two frame warnings per run in the repeated sets and four on Meteor Lake. Each host also passed both quick launch and both [cross-workspace](2026-12-20-workspaces.md) cases. An incoming link on workspace 2 still did not signal the task strip on workspace 1. Selecting the target explicitly remains the recovery.

In a separate check on each host, a GTK 4 window presented a focused `Gtk.LinkButton` pointing to the local HTTP page. Space opened it in Firefox, then Chrome, then the first Firefox window after restoration. This check used synthetic keyboard input.

## Choosing the storage and scope

The [MIME Apps file order](https://specifications.freedesktop.org/mime-apps/latest/file.html) gives a desktop-specific file precedence over the general per-user file. [Default lookup](https://specifications.freedesktop.org/mime-apps/latest/default.html) can fall through to another installed application. A desktop ID in one file is insufficient evidence of which application will actually open the link.

Additional probes used only throwaway configuration in the same sandbox.

| Probe | Observation |
|---|---|
| No user overrides | The test laptop inherited `com.google.Chrome.desktop`. All three launchers reached Chrome, then Firefox with an override, then Chrome again when the override was removed. The other host reported a non-browser for both schemes. We did not launch it. |
| Evergreen-specific Chrome override above a Firefox baseline | Both schemes went to Chrome and the HTML default stayed Firefox. Asking [xdg-settings](https://portland.freedesktop.org/doc/xdg-settings.html) to set Firefox returned status 4. Its rollback copied Chrome into the shared HTTP field. Removing the override then left HTTP on Chrome and HTTPS on Firefox. |
| General per-user file with the same two Chrome choices | The same external change to Firefox returned status 0. Both link handlers followed it. |
| Chrome for HTTP and Firefox for HTTPS | The generic browser query reported Chrome. It missed the split. Separate scheme lookups exposed it. |
| An uninstalled handler in the override | Both resolvers fell back to Firefox from the general file. |

On this xdg-utils build, setting the whole browser with `xdg-settings` also wrote `text/html` and the `about` and `unknown` schemes. Its browser check can return “no” for Chrome when both links go to Chrome and HTML stays with Firefox. A browser may still offer to make itself the default.

### Different handlers for the two schemes

We repeated a split on both hosts with both browsers open. First assign both schemes to Chrome in the synthetic file, then give just HTTP to Firefox. Reverse the assignments for the second run. Use a new page marker and address for each opener as above.

| HTTP / HTTPS choices | GIO and xdg-open | kde-open 6.33.0 |
|---|---|---|
| Firefox / Chrome | Firefox for HTTP, Chrome for HTTPS | Chrome for both |
| Chrome / Firefox | Chrome for HTTP, Firefox for HTTPS | Firefox for both |

The first KDE result contradicted our initial expectation. Reversing the pair confirmed that this version followed the HTTPS choice for both. Show the split when reading preferences. Offer a single choice for both schemes on Apply and leave the existing split untouched on cancel.

### Recommendation for L21

- Use the two entries in `[Default Applications]` in `$XDG_CONFIG_HOME/mimeapps.list`. This file is shared by desktops using the account. Respect higher-priority overrides and report conflicts. Avoid creating an Evergreen-specific override or a second copy in TOML.
- Read and validate both schemes off the UI thread. List usable browser entries that support both. Preserve the effective ID even if it is [hidden from menus](https://specifications.freedesktop.org/desktop-entry/latest/recognized-keys.html). The test laptop’s hidden and visible Chrome entries pointed at the same program.
- Test a single atomic update in temporary directories before connecting Settings. Preserve unrelated groups, comments and fallback lists. Verify missing apps, split assignments, precedence, cancellation, errors and a concurrent external edit. The test runner’s two-scheme command is a fixture, with no guarantee of atomicity.
- Repeat the external link cases through the actual control, then check a fresh trial login. Portal-mediated links from sandboxed applications and browsers’ own preference buttons remain unverified.
