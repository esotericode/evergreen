# Evergreen in an everyday account

Work ID: L47. Date: 2026-12-23. [Decision 0009](../decisions/0009-own-account.md). [Guide](../OWN-ACCOUNT.md).

The maintainer asked to sign in to Evergreen with their usual account on a second laptop, next to Plasma. The [launcher](../../crates/evergreen-session/src/trial.rs) accepted only `evergreen-trial`.

## What a real account has to lose

| Question | Finding |
| --- | --- |
| What does signing out stop? | Only processes the launcher started, and their children. Programs of another login stay. |
| What does it delete? | Its own directory in `/tmp`. Nothing in the home. |
| What does it write in the home? | `~/.config/evergreen`, an imported wallpaper, and `mimeapps.list` if a default browser is chosen in Settings. |
| What if Plasma is still open? | Both would write to one wallet file and one browser profile. The launcher now refuses. |
| What happens to saved logins? | **Google Chrome would have deleted them.** See below. |

## Chrome and the wallet

Chrome encrypts cookies and passwords with a key it keeps outside the profile. It picks the place by the name of the desktop. A throwaway profile, a throwaway wallet and Google Chrome 159.0.8154.112 on a private bus showed what that means:

| Step | Default | With `--password-store=kwallet6` |
| --- | --- | --- |
| Plasma: a site saves a login cookie | Saved | Saved |
| Evergreen: open the profile once | Not signed in. **The cookie is deleted** | Signed in |
| Plasma again | Not signed in | Signed in, with the cookies of both desktops |

Under Plasma, Chrome asks `org.kde.kwalletd6`. Under Evergreen it asks `org.freedesktop.secrets` and makes a new key there. Only cookies were tested. Passwords use the same key.

The ChatGPT desktop app is built on Chromium too. It asked for the same two places, and with the setting it read its key from the KDE wallet under Evergreen. Its login itself was not tested.

The setting names the store that Plasma uses anyway. Evergreen does not set it for everyone, because a profile that was created under Evergreen keeps its key in the other place.

## Signing in

A disposable virtual machine ran systemd-logind, River and the built-in lock screen with an ordinary account named `ann`. The launcher was started with `--trial-login` in a Wayland login, as the login screen does.

| Check | Result |
| --- | --- |
| Account not prepared | Refused, with the reason in the log |
| Another Wayland login of the same account is open | Refused |
| That login has ended | Desktop, taskbar and Start appear |
| Environment of the programs | Name, home and shell of `ann` |
| Super+L, then the locker is killed | A new locker takes over. The screen stays locked |
| Session stopped | No process and no temporary directory left. The files in the home are unchanged. Mesa added its shader cache |

Formatting, Clippy and 258 unit tests passed. The [sound test](2026-12-22-trial-audio.md) passed with the changed account code.

## A package for another computer

The first package of release 28 did not run on the second laptop. The test laptop’s `makepkg.conf` tunes Rust programs to its own processor, and `evergreen-session` stopped with an illegal instruction on a newer one without AVX-512. The [package](../../packaging/arch/PKGBUILD) now always builds for any x86-64 processor.

## Remaining

- The maintainer signed in to their everyday account on 2026-12-24. [KDE’s colors were missing](2026-12-24-kde-colors.md).
- Programs that Plasma starts at login do not start here, and there is no prompt for administrator passwords.
- The login screen returns without a word when Evergreen refuses. The reason is only in the log of that login.
- Evergreen could find out by itself which store a browser profile uses.
