# M4 · Login and screen locking

**Proposed direction · 2026-12-19.** [Architecture](../ARCHITECTURE.md) · [Security requirements](../SECURITY.md) · [Q9](../QUALITY.md)

## Signing in

Keep the distribution’s display manager. On the reference laptops, start with [Plasma Login Manager](https://wiki.archlinux.org/title/Plasma_Login_Manager). Install an Evergreen entry in `/usr/share/wayland-sessions/` alongside the other desktops. The login manager authenticates the user and starts a normal, persistent Evergreen session. Keep the [direct startup path](../decisions/0003-shell-platform.md) available. The current disposable launcher deletes its temporary home on exit and must stay out of the login menu.

Verify choosing either desktop, signing out, handling a failed start and removing Evergreen without disrupting another session. Later consider an optional Evergreen greeter that shares the lock screen’s appearance and delegates authentication to the existing login service.

## Locking an existing session

Start by evaluating [swaylock](https://github.com/swaywm/swaylock) with the system’s PAM configuration. River 0.5.2 advertised `ext_session_lock_manager_v1`, `ext_idle_notifier_v1` and `zwp_idle_inhibit_manager_v1` to `wayland-info` in a private session on the test laptop. [Manual locking and local password unlock](2026-12-21-lock-supervision.md) worked in the opt-in console.

- Offer Super+L and a menu action. Coordinate automatic locking after inactivity and before suspend with the session’s idle and power services.
- Keep authentication in a dedicated locker, separate from the panel. Wait for [compositor confirmation](https://wayland.app/protocols/ext-session-lock-v1) before reporting success. Cover every display, including newly connected ones. If the locker crashes after confirmation, the session must stay locked.
- Test denied and delayed locks, failed authentication, locker death, panel and manager restarts, user switching, monitor changes and suspend/resume on dedicated hardware. Verify that private content never appears before successful authentication, and exercise recovery independently.

A later Rust locker could use the [Grove design](../design/README.md) with a wallpaper, clock, date, avatar and password prompt. Evaluate fingerprint unlock where the device and system authentication policy support it. These are candidates for review. No locker, greeter or biometric provider has been selected.

## Test laptop inventory · 2026-12-20

After the W24 reboot, Plasma Login Manager 6.8.4, systemd-logind 262.3, NetworkManager 1.58.1 and UPower 1.91.6 were active. The Wayland session directory listed Plasma and River. Neither swaylock nor swayidle was installed. Recheck with `systemctl is-active display-manager systemd-logind NetworkManager upower`, `pacman -Q plasma-login-manager swaylock swayidle` and `ls /usr/share/wayland-sessions`. An active service still needs to be tested from Evergreen.

The [launcher](../../crates/evergreen-session/src/main.rs) gives applications a temporary home, runtime directory and private bus in both test modes. The console panel can save Evergreen preferences separately. Add a distinct login path in M4 and keep the test modes isolated. Verify that ending a trial never removes its account's files.

## L01 follow-up · 2026-12-21

[Swaylock 1.8.6 on River](2026-12-21-session-lock.md) confirmed locking and covered the built-in and external displays during locker failure and replacement. The test laptop now has swaylock installed. No session entry or PAM policy was changed. A locked manager crash originally ended the private session. [L02](2026-12-21-locked-recovery.md) preserved the editor, with a remaining gap if unlock happens between managers. [L03](2026-12-21-lock-supervision.md) adds an opt-in manual lock and automatically requests a new cycle after a missed unlock. [L04](2026-12-21-idle-lock.md) tests optional idle locking, including video playback and manual override. [L05](2026-12-21-sleep-lock.md) verified a pre-sleep lock and local unlock after one real suspend on the built-in display. A physical external display repeat remains open.

## L06–L09 follow-up · 2026-12-21

The [trial home](2026-12-21-trial-home.md) and [Arch login entry](2026-12-21-trial-entry.md) now support a dedicated account. Local login, password unlock, cancelled logout and re-entry preserved a document. The first greeter selection unexpectedly launched Plasma. A further Evergreen login verified a fix for a wallet process left behind at logout. The [browser draft](2026-12-21-browser-form.md) passed with a synthetic clipboard and file picker in disposable sessions. The [L09 trial](2026-12-21-trial-status.md) passed both logins, the charger cycle, network access, clipboard, file selection, built-in display suspend, a reboot with a document and bookmark, and a new Plasma login after rollback. The initial greeter issue did not recur. The failed start has scripted coverage. Check external display resume before inviting the maintainer to try personal work.

## L10 follow-up · 2026-12-21

[Menu locking](2026-12-21-menu-lock.md) passed with the pointer and keyboard search on the dedicated account. A subsequent switch to Plasma left the trial open and inactive. No locker was running there when inspected. A return to the inactive login was not tested. Verify the behavior on session changes as well as external display resume before offering a personal trial.

## L11 follow-up · 2026-12-21

The [local login switch check](2026-12-21-session-switch.md) preserved both edits and required local authentication. A rapid return can precede compositor confirmation. Keep explicit locking before switching and check external display resume before a first personal trial.

Keep swaylock. The green screen gives little indication that typing can start immediately. For a polish check, evaluate a readable instruction such as “Type your password and press Enter” on the background. The [swaylock 1.8.6 options](https://github.com/swaywm/swaylock/blob/v1.8.6/swaylock.1.scd) support an image and a configurable indicator. They provide no conventional password field. Keep password handling in the locker and verify readability at different scales. The physical test used the unchanged green screen.

**L14 follow-up · 2026-12-21.** Release 2 of the [trial package](2026-12-21-trial-entry.md) supplies that instruction and a padlock on the green background. The [launcher](../../crates/evergreen-session/src/locker.rs) asks swaylock to keep its live indicator visible. The packaging step renders the artwork once. It contains no editable field or user-specific information. Only swaylock handles typing and authentication. The [private checks](../DEVELOPMENT.md) include the fallback if the image cannot load.

## When to offer a first personal trial

**Proposed checkpoint · 2026-12-20.** Notify the maintainer as soon as a short, repeatable work session is ready on the dedicated laptop. Keep Plasma selectable and use a separate trial account. Start with copies of non-sensitive files and a fresh browser profile. The [console test](../../scripts/test-console) remains disposable and expires after ten minutes.

Before the invitation, verify the following on that laptop using synthetic data.

- Choose Evergreen at login. Save a document and a local browser bookmark. Sign out, reboot and verify both survive. Check that cancelling logout keeps an unsaved edit.
- Exercise a failed start and a normal logout. Confirm the login screen returns, Plasma still starts and no test processes remain.
- Check network access, the file picker, clipboard and battery status during the trial workflow. Verify a usable way to suspend and resume.
- Test manual, idle and pre-suspend locking, including the external display and the failure cases above. Verify that the session stays covered through resume until unlock.

Include the tested build, known input limitations and steps to return to Plasma in the invitation. This is a narrower trial than [M4 acceptance](../../ROADMAP.md). Keep the everyday desktop available until longer sessions and recovery have been exercised.

## L12 follow-up · 2026-12-21

[External display resume and a cable change while locked](2026-12-21-hdmi-resume.md) passed with a real greeter login. Together with the L06–L11 checks above, this supports a short personal trial with copies of non-sensitive files on this laptop. Keep explicit locking before switching. See the [trial instructions](2026-12-21-hdmi-resume.md) for the tested build, limits and return to Plasma.
