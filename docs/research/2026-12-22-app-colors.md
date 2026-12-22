# L34 · Let apps and websites follow Evergreen’s color preference

**2026-12-22 · Arch trial release 17 · `105ed37`**

The trial originally advertised a preference for light colors while Evergreen’s own surfaces were dark. The installed session now requests dark by default. Choose **Settings → Customization → App colors → Light** and **Apply** for the opposite preference. Evergreen’s taskbar, title bars and Settings keep the Grove palette. Apps and sites can have independent overrides.

## Interaction check

“I want Firefox and Chrome to follow the desktop” is one appearance choice across applications. Customization already handles desktop appearance. [App colors](../../crates/evergreen-settings/src/appearance.rs) sits beside Wallpaper so the existing picture preview remains the first view. Two samples show the same page and identify the selection by label and check mark. Short windows keep the labeled choices. Tab switches sections, arrows select, Enter applies and Escape undoes the visible draft. The wallpaper draft survives a change to app colors. Ctrl+O opens the wallpaper picker.

## What applications see

The [XDG Settings portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html) exposes `org.freedesktop.appearance` → `color-scheme` as an unsigned integer. Zero leaves the choice open, one asks for dark and two asks for light. A browser can expose that preference to [CSS media queries](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@media/prefers-color-scheme). A page has to supply its own dark styling.

The [launcher](../../crates/evergreen-session/src/main.rs) adds the package’s private share directory to the trial D-Bus daemon’s data path. The [desktop configuration](../../packaging/arch/evergreen-portals.conf) selects a single [Settings backend](../../crates/evergreen-session/src/bin/evergreen-appearance.rs). Its [activation file](../../packaging/arch/org.freedesktop.impl.portal.desktop.evergreen.service) stays under the same private prefix. The package leaves Plasma’s providers and the user’s GTK and browser settings alone. A higher-priority [portal configuration](https://flatpak.github.io/xdg-desktop-portal/docs/portals.conf.html) can override the packaged selection. Ordinary private sessions do not advertise the trial provider.

The backend implements [Read, ReadAll and SettingChanged](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.Settings.html). It watches the same validated file as the session. The optional top-level key is `app_color_scheme = "light"` or `"dark"`. Invalid edits keep the last valid preference. Deleting the file restores the default. The service forwards other GTK portal settings when available. In an experiment with two separate providers, the public portal returned dark on reads but forwarded GTK’s later light signal. Filtering that one key in the Evergreen backend kept reads and notifications consistent.

## Repeat the checks

Build the workspace using the [development guide](../DEVELOPMENT.md). The [offline browser checks](../../scripts/tests/appearance.py) require the desktop portal, its GTK provider, GSettings desktop schemas, systemd’s busctl, Firefox and Google Chrome stable. Each case uses its own home, profile, network namespace and bus. The Chrome fixture avoids the empty account’s initial wallet prompt. That option is confined to the disposable profile.

```sh
cargo +stable test --locked -p evergreen-session --test private -- --ignored app_colors
./scripts/check-apps appearance-firefox
./scripts/check-apps appearance-chrome
```

In the installed trial, run this inside a terminal before and after applying a change.

```sh
busctl --user call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop \
  org.freedesktop.portal.Settings ReadOne ss org.freedesktop.appearance color-scheme
```

Expect `v u 1` for dark and `v u 2` for light. With both browsers following the system, compare the tab strips and an open page using `matchMedia("(prefers-color-scheme: dark)")`. Apply each choice and confirm the page changes without reloading. Restore the original preference.

## Results

- Firefox 162.0.1 and Google Chrome 159.0.8154.112 passed on Iris Xe and in software. Each test checked the tab strip and page, including an invalid edit and return to default. Chrome sometimes loaded the page before its first portal reply. The test counts changes after initial agreement.
- On the physical 1920 × 1080 laptop display, an isolated console ran release 17 with a separate bus using the packaged provider. Firefox with Breeze and Chrome were snapped side by side. Settings switched both tab strips and both local pages from dark to light and back. The portal returned 1, 2 and 1. River logged three frame timeouts during the run. Firefox’s unrelated startup tab could not load in the offline namespace.
- With xdg-desktop-portal 1.22.2 and GTK provider 1.15.3, the deployed backend returned the saved Light preference again after termination and reactivation. The same sequence passed with GTK activation unavailable. No browser profiles from the persistent account were used.
- The trial signed out before the upgrade. All five installed binaries matched the release build, all 23 package entries verified and Plasma’s login entry retained its checksum. On the next sign-in, the trial’s real portal returned `v u 1` while the original GTK preference still read `prefer-light`. The maintainer confirmed both browsers opened dark with visible window controls and followed both changes without restarting. The public portal reported 1 → 2 → 1 during the check. The independent Breeze Firefox and Chrome button checks and the sandboxed web link check passed. See [upgrade and rollback](2026-12-21-trial-entry.md).
