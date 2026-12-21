# L07 · A removable Wayland login entry

**2026-12-21 · [M4](../../ROADMAP.md) · Scripted seat verified · Greeter check pending**

The local Arch [package](../../packaging/arch/PKGBUILD) installs a [session entry](../../packaging/arch/evergreen-trial.desktop) alongside Plasma and River. The entry is visible system-wide. Choose **Evergreen (Trial)** only for the unprivileged `evergreen-trial` account. Selecting it as another user should fail startup and may change the greeter’s remembered session. Keep a working Plasma login and an independent administration path.

The existing display manager owns authentication and virtual terminal (VT) selection. The [entry](https://specifications.freedesktop.org/desktop-entry-spec/latest/recognized-keys.html) starts `/usr/lib/evergreen-trial/evergreen-session --trial-login` directly. The launcher checks [logind’s session properties](../../crates/evergreen-session/src/console.rs) against the actual UID and active VT. It requires an active, local Wayland user on seat0. A greeter may provide no terminal on standard input. The text mode continues to require the active terminal there. Both paths require the [same trial home](2026-12-21-trial-home.md).

## Build and inspect

Use a reviewed checkout on an Arch x86-64 test system. Follow the [toolchain guide](../DEVELOPMENT.md) and install `base-devel`, `desktop-file-utils` and the runtime dependencies listed in the package. The graphics driver must support Vulkan. Build as an ordinary user on the test machine. The package uses the current checkout, including local edits and the vendored dependency. The trial version is fixed, so record the commit separately.

```sh
git status --short --branch
git rev-parse HEAD
out=$(mktemp -d "$HOME/evergreen-package.XXXXXXXX")
(cd packaging/arch && PKGDEST="$out" BUILDDIR="$out" makepkg --clean)
pkg="$out/evergreen-trial-0.1.0-1-x86_64.pkg.tar.zst"
pacman -Qip "$pkg"
pacman -Qlp "$pkg"
```

Keep the value of `out` for the rollback check after reboot. Expect only three binaries under `/usr/lib/evergreen-trial` and one entry under `/usr/share/wayland-sessions`. Check for an existing installation and record the current session entries before proceeding. Leave any existing package or conflicting files in place until their owner is known. The package creates no account, changes no PAM rules and installs no background service.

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

## Hands-on checks still required

1. Arrange a local operator, an independent return path and a dedicated test account with a locally set temporary password. Use no personal files. Disable input and protocol tracing. Save work in other sessions before logging out or rebooting.
2. Verify that Plasma remains selectable. At the existing greeter select **Evergreen (Trial)** for the trial account. Open a synthetic document, press Super+L and unlock locally. Check the first typed letter without clicking. Check the automatic lock after five idle minutes.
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
