# Use Evergreen with your own account

[Project status](../STATUS.md) · [Known limits](LIMITS.md) · [Security](SECURITY.md)

Evergreen started out in an account of its own, `evergreen-trial`, so that a fault could only cost test files. It now also runs in the account you use every day, once you have prepared it. Your current desktop stays installed, and you choose between the two on the login screen.

This is still early software. Save often, and keep a backup of anything you cannot lose.

## Before the first login

**1. Tie your browser to the KDE wallet. Do not skip this if you use Plasma.** Google Chrome and apps built on Chromium encrypt their saved logins. Under Plasma they keep the key in the KDE wallet. Under Evergreen they would look somewhere else, find no key and [delete the logins they cannot read](research/2026-12-23-own-account.md), also for Plasma. One setting prevents that. It changes nothing in Plasma.

```sh
grep -qs -- --password-store ~/.config/chrome-flags.conf ||
    echo '--password-store=kwallet6' >> ~/.config/chrome-flags.conf
```

Arch’s Google Chrome package reads this file. For another app of this kind, add `--password-store=kwallet6` to the `Exec` line of a copy of its menu entry in `~/.local/share/applications`. Firefox does not need this.

**2. Prepare the account.** Evergreen refuses any other account, so that nobody lands in it by mistake.

```sh
mkdir -p ~/.config/evergreen && touch ~/.config/evergreen/allow-login
```

**3. Sign out of your current desktop.** Evergreen does not start while the same account is signed in to another one, because both would write to the same wallet and browser profiles.

Then choose **Evergreen (Trial)** on the login screen and sign in with your usual password.

On CachyOS, restart the computer once after installing Evergreen, or run `sudo systemctl reload ananicy-cpp` before you sign in. That service then learns [which priority](research/2026-12-24-start-speed.md) Evergreen needs. Otherwise Start opens late while the computer is busy.

## What is different

- A program that needs an administrator asks for your password in a prompt of Evergreen, not of Plasma. After three wrong passwords Arch locks the account for ten minutes, also for `sudo`.
- Programs that Plasma starts at login, such as KDE Connect or an update notifier, do not start.
- `systemctl --user` does not reach your services from inside the session.
- X11 programs do not run. [Known limits](LIMITS.md) has the rest.

## Go back

Sign out from **Start → Power** and choose your previous desktop. If Evergreen returns to the login screen at once, the reason is in the log of that login. With Plasma’s login screen, read it from Plasma or a text console before the next graphical login overwrites it:

```sh
grep Error ~/.local/share/plasmalogin/wayland-session.log
```

Delete `~/.config/evergreen/allow-login` to close the account again. Keep the browser setting.
