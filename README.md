# Evergreen Desktop

Evergreen is a Wayland desktop for Arch Linux. Open three documents and each gets its own labeled button on the taskbar. Press Super to find an app, drag a window to the edge to snap it, or press Print to take a screenshot.

![Three KWrite documents over a green hillside, with Start open and a separate taskbar button for each document.](docs/design/desktop.webp)

Evergreen supplies the window manager, taskbar, Start menu and Settings. It uses [River](https://isaacfreund.com/software/river/) and is written in Rust with Iced. You supply the login screen and your apps. The trial supports native Wayland apps. X11 apps and desktop icons are unavailable.

**Still in testing.** A crash can cost unsaved work. Keep your current desktop installed and try Evergreen in a separate account first. Read the [known limits](docs/LIMITS.md) before relying on it.

## Try it

- [Build, install and remove the Arch trial](docs/INSTALL.md). Choose **Evergreen (Trial)** at login. You can choose your previous desktop again when you sign out.
- [Run a private development session](docs/DEVELOPMENT.md) to test without adding a login entry.

| Keys | Action |
|---|---|
| Super or Alt+F1 | Open Start and type to search |
| Super+1, 2 or 3 | Open a quick launch app |
| Alt+Tab | Switch windows |
| Super+Left or Right | Snap to half the screen |
| Super+Up or Down | Maximize or restore |
| Super+D | Show the desktop |
| Super+L | Lock |

## Learn more

[Using Evergreen](docs/INTERACTIONS.md) · [Project status](STATUS.md) · [Roadmap](ROADMAP.md) · [Product direction](docs/PRODUCT.md) · [Design](docs/design/README.md) · [Architecture](docs/ARCHITECTURE.md) · [Decisions](docs/decisions/README.md)

AI coding agents write Evergreen under a maintainer’s direction. [AGENTS.md](AGENTS.md) is where they start.

## License

Code is [GPL-3.0-or-later](COPYING) and documentation is [CC BY 4.0](LICENSE.md). Neither covers the artwork, wallpapers and screenshots yet.
