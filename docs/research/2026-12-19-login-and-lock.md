# M4 · Login and screen locking

**Proposed direction · 2026-12-19.** [Architecture](../ARCHITECTURE.md) · [Security requirements](../SECURITY.md) · [Q9](../QUALITY.md)

## Signing in

Keep the distribution’s display manager. On the reference laptops, start with [Plasma Login Manager](https://wiki.archlinux.org/title/Plasma_Login_Manager). Install an Evergreen entry in `/usr/share/wayland-sessions/` alongside the other desktops. The login manager authenticates the user and starts a normal, persistent Evergreen session. Keep the [direct startup path](../decisions/0003-shell-platform.md) available. The current disposable launcher deletes its temporary home on exit and must stay out of the login menu.

Verify choosing either desktop, signing out, handling a failed start and removing Evergreen without disrupting another session. Later consider an optional Evergreen greeter that shares the lock screen’s appearance and delegates authentication to the existing login service.

## Locking an existing session

Start by evaluating [swaylock](https://github.com/swaywm/swaylock) with the system’s PAM configuration. River 0.5.2 advertised `ext_session_lock_manager_v1`, `ext_idle_notifier_v1` and `zwp_idle_inhibit_manager_v1` to `wayland-info` in a private session on the test laptop. A full lock and unlock cycle remains unverified.

- Offer Super+L and a menu action. Coordinate automatic locking after inactivity and before suspend with the session’s idle and power services.
- Keep authentication in a dedicated locker, separate from the panel. Wait for [compositor confirmation](https://wayland.app/protocols/ext-session-lock-v1) before reporting success. Cover every display, including newly connected ones. If the locker crashes after confirmation, the session must stay locked.
- Test denied and delayed locks, failed authentication, locker death, panel and manager restarts, user switching, monitor changes and suspend/resume on dedicated hardware. Verify that private content never appears before successful authentication, and exercise recovery independently.

A later Rust locker could use the [Grove design](../design/README.md) with a wallpaper, clock, date, avatar and password prompt. Evaluate fingerprint unlock where the device and system authentication policy support it. These are candidates for review. No locker, greeter or biometric provider has been selected.
