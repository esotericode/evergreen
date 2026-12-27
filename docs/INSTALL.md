# Try Evergreen on Arch Linux

The [Arch package](../packaging/arch/PKGBUILD) adds **Evergreen (Trial)** to your login screen. Back up your files. Keep your current desktop and administrator access.

## Before you build

Use up-to-date x86-64 Arch with a working Vulkan driver. You need a display manager that offers local Wayland sessions through systemd-logind. Evergreen does not install one.

Use a separate unprivileged account named `evergreen-trial`. It must own its home directory. The path must have no symlinks and other users must have no write access. To create a new account and set its password, run

```sh
sudo useradd -m -s /bin/bash evergreen-trial && sudo passwd evergreen-trial
```

**Using your usual account instead?** Follow [Prepare your own account](OWN-ACCOUNT.md) first. Skipping the wallet setup can cost saved browser passwords. Evergreen refuses unprepared accounts.

## Build and install

Use your regular build account with access to sudo. The build runs `cargo +stable`. If you already use rustup, omit it from the package list.

```sh
sudo pacman -S --needed base-devel git rustup desktop-file-utils librsvg
rustup toolchain install stable
git clone https://github.com/esotericode/evergreen.git
cd evergreen
git status --short --branch
git rev-parse HEAD
```

Review the recipe and checkout, including local edits. Keep the package and commit ID. Sign out of Evergreen before an upgrade.

Stay in this shell. Run `makepkg` as yourself. It asks to install missing dependencies, including River and swaylock. Stop if any command fails.

```sh
out=$(mktemp -d "$HOME/evergreen-package.XXXXXXXX")
(cd packaging/arch && PKGDEST="$out" BUILDDIR="$out" makepkg --syncdeps --clean)
pkg=$(cd packaging/arch && PKGDEST="$out" makepkg --packagelist)
pacman -Qip "$pkg"
pacman -Qlp "$pkg"
```

Check the package and file list before installing.

```sh
sudo pacman -U "$pkg"
pacman -Qkk evergreen-trial
desktop-file-validate /usr/share/wayland-sessions/evergreen-trial.desktop
```

## First login

Install the Wayland apps you want to use. For example, `sudo pacman -S --needed dolphin firefox alacritty` supplies a file manager, browser and terminal. For audio we tested PipeWire, WirePlumber and PipeWire Pulse. See the recipe’s optional dependencies for Wi-Fi, Bluetooth and file pickers.

1. Sign out. At the login screen choose the account first, then **Evergreen (Trial)** in the session menu. Enter the account’s password. The same account must be signed out of other desktops.
2. Press Super or Alt+F1 and type **Settings**. On a bare system this may be the only app. Folder shortcuts need a file manager.
3. Super+1, Super+2 and Super+3 open Dolphin, Firefox and the selected terminal by default. A dim number means the app is unavailable. Choose installed apps in **Settings → Taskbar** and press **Apply**.

## Go back or remove it

Save your work and choose **Start → Power → Sign out**. Select your previous desktop at the login screen. If login fails, check the account and [login log](OWN-ACCOUNT.md#go-back).

To remove the entry and Evergreen from a separate session, run `sudo pacman -R evergreen-trial`. This leaves the account, its files and separately installed apps in place.
