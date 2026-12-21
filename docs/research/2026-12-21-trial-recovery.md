# L10-R · Trial session recovery

**2026-12-21 · [M4](../../ROADMAP.md) · [Q9 and Q10](../QUALITY.md) · Review of L10 at `ee8714e`**

The first two findings reproduced on the test laptop’s Intel Iris Xe in headless River 0.5.2. After a manager replacement and two supervised locker deaths, a client stayed alive behind a black output. Three more Super+L presses started no locker. In another session the private login1 fixture refused the first renewal after a confirmed lock. The launcher returned an error and shut down the session.

## What changed

- **Locker loss.** The [supervisor](../../crates/evergreen-session/src/locker.rs) waits 750 ms for an unlock report after losing its child. After a confirmed lock, further failures double the interval up to 12 seconds. It keeps trying one foreground locker at a time and cancels a pending retry on River’s unlock report. The startup limit of one retry still applies before confirmation. If the executable stays broken, the screen can remain blank. The [session lock protocol](https://wayland.app/protocols/ext-session-lock-v1) requires the compositor to retain the lock when the client dies.
- **Wake.** The [guard](../../crates/evergreen-session/src/sleep.rs) requests a fresh [logind delay](https://systemd.io/INHIBITOR_LOCKS/) on resume. Failed attempts on the same connection retry after 250 ms, doubling up to eight seconds. A new sleep while River still reports a lock cancels the pending attempt. Resume starts a fresh one. Authentication during a failed renewal triggers another lock request. The supervisor can request a lock only after it learns of the unlock, so a brief unlocked interval is possible. It allows five seconds during an unprotected retry to regain the delay or the lock. Losing the service, missing confirmation or entering sleep without either protection can still cost unsaved edits.
- **Long sessions.** The [launcher](../../crates/evergreen-session/src/main.rs) counts one manager replacement and two independent panel replacements per sliding minute. A minute catches crashes in quick succession without exhausting the budget for the rest of the login. Each replacement manager sends fresh checkpoints. A locked replacement forwards its frozen layout until unlock. A checkpoint records recovery policy and cannot prove that the screen is covered.
- **Text trial.** Follow the [current launch instructions](../DEVELOPMENT.md). The launcher must be the session leader for the terminal on standard input. An ordinary child of the login shell fails before River starts. The greeter continues to use `--trial-login`.

## Evidence and repeat steps

Use [the application runner](../../scripts/check-apps) as an ordinary user. Run `./scripts/check-apps --locks`, then run `./scripts/check-apps recovery-window`, `./scripts/check-apps recover` and `./scripts/check-apps panel-limit` individually. Repeat with the intended render node. Only the fixtures simulate sleep and successful authentication. Keep fault injection away from physical suspend and real credentials.

| Case | Observed with software and Intel rendering |
|---|---|
| `lock-supervised` | After manager loss, killed the real swaylock 1.8.6 twice. Each time the output went black and then returned to the locker without keyboard intervention. The original client survived and no unlock was reported. |
| `lock-early` and `lock-failure` | The successor preserved a pending lock request before either confirmation. Two failed startup attempts stopped. The first suite run exposed an old assertion that equated a frozen layout with compositor confirmation. The revised case checks the layout, River and the readiness byte separately. |
| `sleep-renew` | Repeated refusals preserved the same locker. The fixture observed a fresh delay descriptor released at the next sleep. A second sleep during another refusal recovered on resume. |
| `sleep-reauth` | The synthetic locker unlocked during refusal. A second lock followed. After renewal and another unlock, the same KWrite client saved both edits as `abOriginal` with its trailing newline. |
| `recovery-window` | Replaced the panel twice and manager once, opened another client, waited 61 seconds and replaced the manager and panel again. Both clients matched the fresh layout. |
| `recover` and `panel-limit` | Rapid crashes still ended the disposable Firefox and KWrite sessions at the expected limits. |

Both machines also ran a shell in a disposable pseudoterminal with a display variable set to force early refusal. A child received the login-shell error. Using `exec` reached the separate display check and left no shell to run the next command. This did not exercise a real text login.

The [workflow](../../.github/workflows/session.yml) builds the lock fixtures as an ordinary Arch user. The offline test container drops all capabilities, prevents gaining new privileges and mounts no host checkout. It relaxes Docker’s seccomp, AppArmor and masked path restrictions for Bubblewrap’s nested namespaces and private procfs. These options apply only to that test container on a hosted runner. The normal build job is unchanged.

**Still open.** These tests used virtual outputs. They did not test password entry, a physical VT return or HDMI wake. The [L10 switch](2026-12-21-menu-lock.md) did not establish what would be visible on return. Keep L11 separate and lock before switching. Use disposable work until the outstanding [trial checks](../LIMITS.md) pass.

## First hosted run

The [first CI run](https://github.com/esotericode/evergreen/actions/runs/50857394324) passed the Arch job. The new job reached `lock-menu-keys` and timed out waiting for the exact saved draft. It saw unlock and panel focus. The log lacked the saved bytes and could not establish which key was lost or misplaced. Eight single-core diagnostic repeats on each renderer saved the expected draft. Treat the original cause as unconfirmed.

The [editor check](../../scripts/tests/applications.py) could count an earlier keyboard enter when the menu closed before lock. It now checks KWrite’s modified title before locking, waits for keyboard leave before menu navigation and records its focus baseline while locked. It requires a new enter after that baseline and delivery of the B key release before sending Save. A mismatch reports the disposable draft. The unchanged expectation is exactly `abOriginal` and one newline. No retry or timing allowance was added.

## KWrite without the Breeze widget style

The [second CI run](https://github.com/esotericode/evergreen/actions/runs/50859188503) narrowed the symptom. With Alt+F1 and menu navigation, KWrite had an unsaved edit, received a fresh keyboard enter and received the B key release. Ctrl+S saved only `aOriginal` and a newline. This rules out the earlier focus-count explanation for that failure.

The CI image installed KWrite 26.12.0 and Qt 6.12.1 with Breeze icons alone. Both test machines had the Breeze widget style too. In a temporary copy of the private runner, hide `/usr/lib/qt6/plugins/styles` with a Bubblewrap tmpfs, then expose one style at a time using a read-only bind. Keep the same KWrite and same keyboard.

| Isolated setup | Result on both software and Intel |
|---|---|
| No optional Qt styles | Both Alt+F1 cases saved only the first edit. Escape before B did not help the navigation case. |
| Union only | Alt+F1 navigation saved only the first edit. |
| Breeze only | Alt+F1 navigation saved both edits. |
| No optional Qt styles, Super+L or pointer lock | Both edits saved. |

The test image now includes `breeze` for the two keyboard launcher cases. On software both also passed with only Breeze exposed and extra platform themes hidden. The runner hides optional styles for `lock-normal` and `lock-menu` so that direct and pointer locking stay covered in a minimal environment. The desktop does not force a widget style on applications. This is a [compatibility limitation](../LIMITS.md). The precise internal cause and physical minimal-style behavior remain unverified.
