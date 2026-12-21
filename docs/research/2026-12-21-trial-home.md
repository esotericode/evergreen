# L06 · Keep the trial account’s files across sessions

**2026-12-21 · [M4](../../ROADMAP.md) · [Q9 and Q10](../QUALITY.md) · Synthetic data only**

The [launcher](../../crates/evergreen-session/src/main.rs) now has a persistent mode for one unprivileged account named `evergreen-trial`. Follow the [updated text login instructions](../DEVELOPMENT.md) and use `exec /usr/lib/evergreen-trial/evergreen-session --trial` from its active local login shell. The graphical counterpart `--trial-login` requires an active local Wayland login. Both refuse extra commands, test flags and an existing display. The [console test](../../scripts/test-console) and `--private` still discard their temporary home.

## What persists

The [account check](../../crates/evergreen-session/src/trial.rs) looks up the real UID and requires the account’s canonical home, owned by that UID with no group or world write permission. An exclusive advisory lock on the directory prevents two trial launchers sharing it. The check does not isolate applications from other software running as that user.

Applications start in the home directory and keep their settings, data, state and caches. Absolute [XDG directory](https://specifications.freedesktop.org/basedir-spec/latest/) overrides under the home are honored. Other values fall back to the usual paths there. Use a fresh account without links to personal data. Each session owns a new temporary directory for the Wayland socket, runtime, private D-Bus and temporary files. Cleanup removes that directory. No launcher path treats the trial home as disposable.

The trial enables Super+L, five-minute idle locking, the pre-sleep guard and [manager recovery](2026-12-21-trial-recovery.md). It has no test countdown. Press Ctrl+Super+Escape twice to request exit. Applications can ask about unsaved edits. Cancelling such a prompt keeps the session open. A fatal session error can still discard unsaved edits.

## Hardware procedure and result

With independent administration and a timed return to the previous VT available, use a dedicated login, offline test pages and disposable files. For the text path, replace the active login shell using the `exec` command above. The login must own the active seat. Do not start the compositor over SSH.

1. Preconfigure quick launch for KWrite and both browsers. From a fresh login check the working directory, home, four XDG roots, a new runtime, a Wayland socket and a private bus. Confirm the sleep delay and a 300,000 ms idle timer.
2. Open a document containing `Original`. Move to the beginning and type `x`. Request logout, dismiss the save prompt with Escape and verify the disk still contains the original. Type `y`, save and compare the full file with `xyOriginal` and its original newline. Close the editor and log out.
3. Use an offline local HTML file and clean, persistent Firefox and Google Chrome profiles. Bookmark the page in each, close the browsers completely and log out. Check the URL via a read-only join of Firefox’s bookmark and places tables and the Chrome profile’s Bookmarks JSON.
4. Copy only the session binary to a separate test directory. Start this incomplete copy in a fresh login and require a nonzero missing-manager error. Recheck the file and bookmarks. Start the complete build again and save another letter before the previous contents. Check the old temporary runtime has gone or its private mount namespace has ended.

The physical 1920 × 1080 Intel seat passed with release binaries and scripted input. The account was password-disabled for automation. KWrite, Firefox 162.0.1 and Google Chrome 159.0.8154.112 kept the synthetic data across logout, the failed start and relaunch. Early attempts with a transient virtual keyboard closed the editor unexpectedly at the first shortcut. A persistent keyboard with a fixed layout passed. No physical keyboard or password result is implied.

## Recover a stalled locker before sleep

The [L05 guard](2026-12-21-sleep-lock.md) normally waits for River’s report and the foreground locker’s readiness byte. A stalled client previously risked ending the session even when River could still lock. At half the advertised delay, if River has yet to report a lock, the [guard](../../crates/evergreen-session/src/sleep.rs) now asks for an independent [session lock](https://wayland.app/protocols/ext-session-lock-v1). The original deadline remains three quarters of the advertised delay from receipt. A competing locker can win. In that case the original two confirmations are still required.

The [emergency client](../../crates/evergreen-session/src/cover.rs) commits opaque black lock surfaces for all advertised outputs, including any added during acquisition. Waiting for automatic blanking alone missed the deadline on a two-output test with an empty second display, even with a five-second delay. [River’s lock manager](https://raw.githubusercontent.com/riverwm/river/v0.5.2/river/LockManager.zig) tracks presentation on each enabled output. A submitted frame alone never releases the delay.

Only a compositor `locked` event confirms the emergency lock. The client disconnects without requesting unlock. River 0.5.2 retained the lock and allowed a new swaylock to take over. The supervisor retires the stalled child and requests replacement. A different compositor might keep the screen locked without allowing replacement. The emergency client never authenticates or unlocks.

**Remaining risk.** If neither path confirms in time, the supervisor still ends the session. A missing readiness byte after River reports locking, loss of logind, an early resume or failed renewal can still cost unsaved work. The [delay](https://systemd.io/INHIBITOR_LOCKS/) cannot veto sleep. A failed replacement can leave the screen blank and require independent recovery. Keep an alternate way to end the trial.

## Reproduce without power operations

Run the ten `sleep-*` cases in [Development](../DEVELOPMENT.md). They use a private login1 fixture and real headless River. No physical power action or password input is involved.

| Case | Required observation |
|---|---|
| `sleep-failure` | Reject a bad byte, then stall the retry. Check black on both 100% and 125% outputs before simulated resume, then swaylock green on both. The client stays alive. |
| `sleep-no-lock` | Readiness alone cannot release the delay. Confirm emergency cover and a replacement locker. |
| `sleep-save` | Insert an unsaved letter in KWrite. After emergency cover and a synthetic replacement unlock, type another letter without clicking and save exactly `abOriginal` with the original newline. |
| `sleep-deadline`, `sleep-early`, `sleep-lost` | Stop River before locking, signal an early return or lose login1. Require the specific failing exit and cleanup. |
| `sleep-video`, `sleep-cycle`, `sleep-delayed`, `sleep-lock` | Preserve playback inhibition, repeat locking, delayed readiness and manager recovery from L05. |

Five full rounds passed on software rendering and five on the laptop’s Intel GPU. During development a race let the malformed-byte test mark a subsequent attempt as a replacement too early. The stall now has its own marker. An extra diagnostic check caught a second missing-byte warning when the supervisor intentionally stopped the stalled locker. It now retires the old readiness pipe and flag before stopping that child. A busy build also let the two-second video timer fire before mpv became visible. That case now requires a visible player and inhibition for a full five-second interval. These checks sample frames. Physical sleep with an external display and live recovery after authenticated unlock are still pending.
