# Evergreen Desktop

A Wayland desktop with a classic taskbar. Every open window gets its own labeled button. Written in Rust on the [River](https://isaacfreund.com/software/river/) compositor, for Arch Linux.

![Three KWrite documents open over a green hillside wallpaper. The Start menu is open above a dark taskbar with a labeled button for each document.](docs/design/desktop.webp)

> **Early trial.** There is no release to download yet. Evergreen runs as a real login session on one test laptop, and a crash can still cost unsaved work. Don't make it your only desktop.

## What works

- **Taskbar.** One button per window, drag to reorder, three quick launch slots, system tray with the menus of your apps, Wi-Fi, Bluetooth, volume, battery, clock, and notifications with a list of missed ones and Do Not Disturb.
- **Start menu.** Your favorites beside every installed app, filtered as you type. Search also finds folders such as Documents by name. It never looks inside them or at the web.
- **Windows.** Move, resize, snap to half the screen, maximize, fullscreen, Alt+Tab and two workspaces.
- **Session.** Sleep, sign out, restart and shut down from Start, password prompts for admin tasks, screen lock, idle dimming, screen off, automatic sleep and the laptop’s brightness, volume, microphone and media keys.
- **Screenshots.** Press Print, then drag over an area or click for the whole display. The picture is saved and ready to paste.
- **Settings.** Wallpaper, light or dark apps, default terminal and browser, quick launch, tap to click, lock and power timers.

Wayland apps built with GTK and Qt work. Firefox and Google Chrome are the browsers it is tested with.

## What's missing

Desktop icons and X11 apps. Screen sharing is untested in real use. [Known limits](docs/LIMITS.md) has the details.

## Try it

You need Arch Linux, River 0.5.2 and the latest stable Rust.

- **As a login session.** [Build the trial package](docs/research/2026-12-21-trial-entry.md). It adds **Evergreen (Trial)** to your login screen, for a separate `evergreen-trial` account or for [your own](docs/OWN-ACCOUNT.md) once you have prepared it. Your current desktop stays installed.
- **For development.** [Build and test](docs/DEVELOPMENT.md) in a private session that doesn't touch your own.

| Keys | Action |
|---|---|
| Alt+F1 | Open Start |
| Alt+Tab | Switch windows |
| Super+Left / Right | Snap to half the screen |
| Super+Up / Down | Maximize / restore |
| Super+D | Show the desktop |
| Super+L | Lock |
| Ctrl+Super+Escape, twice | Sign out |

## Learn more

- [Status](STATUS.md) and [roadmap](ROADMAP.md): what is being worked on and what comes next
- [Interaction guide](docs/INTERACTIONS.md): how every click, key and drag should behave
- [Product direction](docs/PRODUCT.md) and [design reference](docs/design/README.md): what Evergreen is aiming for
- [Architecture](docs/ARCHITECTURE.md) and [decisions](docs/decisions/README.md): how it is built and why

AI coding agents write Evergreen under a maintainer's direction. [AGENTS.md](AGENTS.md) is where they start.

## License

Code is [GPL-3.0-or-later](COPYING) and documentation is [CC BY 4.0](LICENSE.md). Neither covers the artwork, wallpapers and screenshots yet.
