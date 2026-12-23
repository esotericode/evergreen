# L07 · A removable Wayland login entry

**2026-12-21 · [M4](../../ROADMAP.md) · Scripted seat, local login and reboot verified on the built-in screen**

The local Arch [package](../../packaging/arch/PKGBUILD) installs a [session entry](../../packaging/arch/evergreen-trial.desktop) alongside Plasma and River. The entry is visible system-wide. Choose **Evergreen (Trial)** only for the unprivileged `evergreen-trial` account. Selecting it as another user should fail startup and may change the greeter’s remembered session. Keep a working Plasma login and an independent administration path.

The existing display manager owns authentication and virtual terminal (VT) selection. The [entry](https://specifications.freedesktop.org/desktop-entry-spec/latest/recognized-keys.html) starts `/usr/lib/evergreen-trial/evergreen-session --trial-login` directly. The launcher checks [logind’s session properties](../../crates/evergreen-session/src/console.rs) against the actual UID and active VT. It requires an active, local Wayland user on seat0. A greeter may provide no terminal on standard input. The text mode continues to require the active terminal there. Both paths require the [same trial home](2026-12-21-trial-home.md).

## Build and inspect

Use a reviewed checkout on an Arch x86-64 test system. Follow the [toolchain guide](../DEVELOPMENT.md) and install `base-devel`, `desktop-file-utils`, `librsvg` and the runtime dependencies listed in the package. The graphics driver must support Vulkan. Build as an ordinary user on the test machine. The package uses the current checkout, including local edits and the vendored dependency. The trial version is fixed, so record the commit separately.

```sh
git status --short --branch
git rev-parse HEAD
out=$(mktemp -d "$HOME/evergreen-package.XXXXXXXX")
(cd packaging/arch && PKGDEST="$out" BUILDDIR="$out" makepkg --clean)
pkg="$out/evergreen-trial-0.1.0-19-x86_64.pkg.tar.zst"
pacman -Qip "$pkg"
pacman -Qlp "$pkg"
```

Keep the value of `out` for the rollback check after reboot. Release 2 adds the [lock instruction](../../packaging/arch/lock-prompt.svg). Release 4 adds [Evergreen Settings](2026-12-21-settings.md). Release 5 adds the [default terminal picker](2026-12-21-default-terminal.md). Release 6 adds [Taskbar settings](2026-12-21-taskbar-settings.md). Release 7 adds [web links](2026-12-21-web-links.md). Release 8 connects [trial audio](2026-12-22-trial-audio.md) and clarifies the image picker error. Release 9 requires `libpulse` for the [panel’s read-only output monitor](2026-12-22-output-monitor.md). Release 10 adds [tray volume and mute](2026-12-22-tray-volume.md). Release 11 adds [tap to click](2026-12-22-touchpad.md). Release 12 adds [title-bar controls](2026-12-22-title-buttons.md). Release 13 [cascades repeated windows](2026-12-22-window-cascade.md). Release 14 adds [Screen Lock](2026-12-22-screen-lock.md). Release 15 adds [Power](2026-12-22-idle-dimming.md). Release 16 adds [Screen off](2026-12-22-screen-off.md). Release 17 adds [App colors](2026-12-22-app-colors.md). Release 18 adds [Automatic sleep](2026-12-22-automatic-sleep.md). Release 19 adds [brightness keys and feedback](2026-12-22-brightness-keys.md). A rollback to 18 needs no settings changes. Before rolling back to release 17, sign out, back up settings.toml and remove `sleep_battery_seconds` and `sleep_plugged_seconds` if present. Before rolling back to release 16, back up settings.toml and remove `app_color_scheme` if present. Before rolling back to release 15, back up settings.toml and remove `off_battery_seconds` and `off_plugged_seconds` if present. Before rolling back from 15, back up settings.toml and remove `dim_battery_seconds` and `dim_plugged_seconds` if present. Before rolling back to release 13, back up settings.toml and remove both `automatic_lock` and `idle_lock_minutes`. Older parsers reject unknown keys. Release 13 always enables the automatic protections.

Before downgrading from release 11 to 10, sign out, back up the account’s `evergreen/settings.toml` and remove the `tap_to_click` key from the working copy. Release 10 rejects unknown keys when loading the file.

Install `kdialog` to browse for custom images. For the tested audio setup use the account’s existing PipeWire, WirePlumber and PipeWire Pulse services. Expect five binaries, `lock-prompt.png` and private portal and D-Bus metadata under `/usr/lib/evergreen-trial` and one entry under `/usr/share/wayland-sessions`. The [button layout default](../../packaging/arch/50_evergreen.gschema.override) installs under `/usr/share/glib-2.0/schemas`. Compatible applications can use it with `gsettings-desktop-schemas` in an Evergreen session. Pacman rebuilds the schema cache on install and removal. The original L07 checks used release 1.

If a browser has a black title bar and invisible controls, check [the Breeze palette](2026-12-22-title-buttons.md) before changing its profile or decoration settings.

Check for an existing installation and record the current session entries before proceeding. Leave any existing package or conflicting files in place until their owner is known. For an upgrade, first sign out of Evergreen and keep a copy of the previous package for rollback. The package creates no account, changes no PAM rules and installs no background service.

```sh
sha256sum /usr/share/wayland-sessions/*.desktop >"$out/before"
sudo pacman -U "$pkg"
pacman -Qkk evergreen-trial
desktop-file-validate /usr/share/wayland-sessions/evergreen-trial.desktop
sha256sum -c "$out/before"
```

## Scripted physical seat

The dedicated Intel laptop used Plasma Login Manager 6.8.4, systemd 262.3, River 0.5.2, swaylock 1.8.6 and the built-in 1920 × 1080 display. An administrator prepared a temporary, password-disabled trial account with a home owned by that user. Each test ran on a free local VT with a separate timed return to the previous VT. The original Plasma session stayed logged in.

To reproduce the automated setup on a dedicated seat, schedule a fallback VT switch first. Use a bounded transient service with `User=evergreen-trial`, `PAMName=login`, `TTYPath` set to that free VT, terminal input, `XDG_SESSION_TYPE=wayland`, `PrivateTmp=yes` and `PrivateNetwork=yes`. Activate that VT and verify `loginctl show-session self` from the service. Pass the installed entry’s exact executable and argument to `/usr/share/plasmalogin/scripts/wayland-session` with standard input redirected from `/dev/null`. Use synthetic files and scripted input only. This exercises the distribution’s session script and a physical Wayland seat. It skips greeter selection and password authentication.

- Verified all three installed binaries against the release build. The installed entry passed validation. The original display-manager process kept running.
- Repeated the [editor and bookmarks procedure](2026-12-21-trial-home.md). Cancelled logout, saved the edit, then added a second local page in Firefox and Google Chrome. Confirmed both sets of bookmarks and the exact file contents after launching an incomplete copy missing the manager. A fresh login reopened the document and saved another letter.
- A second launcher in the same login refused the occupied home. The graphical entry also refused an active text login and a remote shell. Login property tests cover inactive, wrong-seat, wrong-VT, root and mismatched-user cases.
- Removed the package. Both original entry hashes and the display-manager PID matched. KDE was active and the synthetic document and bookmarks still existed. Removed only the temporary test account after these checks. A subsequent change to discard readiness state on emergency replacement was retested on both headless backends and the Arch package was rebuilt. The scripted physical login preceded that change.

## Real greeter and logout

With the original Plasma session locked, the operator chose the temporary account and reported choosing Evergreen. The first login started Plasma instead. The cause is unknown. Confirm the actual running session before testing. The next two logins started the packaged Evergreen session from [PR #31](https://github.com/esotericode/evergreen/pull/31). The sleep delay was active.

- Opened a disposable KWrite document using Super+1. Typed `a` before `Original`, pressed Super+L and unlocked locally. Without clicking, typed `b` and saved. Verified `abOriginal` on disk.
- Left `c` unsaved and pressed Ctrl+Super+Escape twice. Escape cancelled the save prompt. Typed `d` and saved. Confirmed `abcdOriginal` on disk, signed out and verified it again after a new login.
- Each logout left one `ksecretd` process and a closing login session. Both belonged to the temporary account. After checking the saved data, the administrator ended those sessions and removed the account.

### KDE wallet handoff

On this system [KDE’s PAM module](https://raw.githubusercontent.com/KDE/kwallet-pam/v6.8.4/pam_kwallet.c) starts a wallet process. The [daemon](https://raw.githubusercontent.com/KDE/kwallet/v6.33.0/src/runtime/ksecretd/main.cpp) waits for the desktop environment before setting up its session close watcher. The [launcher](../../crates/evergreen-session/src/main.rs) now invokes the distribution’s optional initialization helper once the private bus is ready. See the [socket checks](../SECURITY.md). The package makes no changes to PAM or the display manager.

Rebuilt and reinstalled the package with the fix. A new temporary account signed into Evergreen through the same greeter. The wallet daemon owned both `org.kde.ksecretd` and `org.freedesktop.secrets` on the private bus. After normal logout the process and login session disappeared without administrator intervention. No processes remained under the test account. This verifies the lifecycle on one patched login. Wallet contents and password reuse were outside the test.

Removed the temporary account and package. Both original session entry checksums and the display-manager PID matched. The operator returned to the original Plasma session. The [L09 repeat](2026-12-21-trial-status.md) started Evergreen on the first attempt with another fresh account. A document and Firefox bookmark survived a real reboot. The operator signed in again, checked both, then logged out. After removing the package, a fresh Plasma login worked. Both logouts left no trial processes. The earlier unexpected Plasma selection remains unexplained.

## Repeat and extend the hands-on checks

1. Arrange a local operator, an independent return path and a dedicated test account with a locally set temporary password. Use no personal files. Disable input and protocol tracing. Save work in other sessions before logging out or rebooting.
2. Verify that Plasma remains selectable. At the existing greeter select the trial account first, then **Evergreen (Trial)**. Open a synthetic document, press Super+L and unlock locally. Check the first typed letter without clicking. Check the automatic lock after five idle minutes.
3. Repeat the cancel, save and bookmark procedure. Request logout with Ctrl+Super+Escape twice. Verify return to the greeter and a clean new Plasma login. Reboot only when safe. Re-enter Evergreen and verify the same saved file, bookmarks and preferences. Check that neither startup failure nor rollback prevents a fresh Plasma login.
4. Follow the [remaining trial checks](2026-12-19-login-and-lock.md) for network access, clipboard, file picker, power status and physical suspend with HDMI. An unconfirmed sleep lock can still end the session. Do not use this trial for valuable work.

## Roll back

Leave Evergreen and choose Plasma. From a working separate session remove only the trial package installed above. Check the previous files and confirm the display manager remains active.

```sh
sudo pacman -R evergreen-trial
sha256sum -c "$out/before"
systemctl is-active display-manager
```

Package removal leaves the account and its data intact. Preserve any files needed for a subsequent test. No restart of the display manager was needed for the scripted checks.
