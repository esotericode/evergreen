# 0009 · Evergreen runs in an everyday account once it is prepared

**Accepted · Maintainer choice · 2026-12-23 · L47** · [Register](README.md) · [Guide](../OWN-ACCOUNT.md) · [Checks](../research/2026-12-23-own-account.md)

## Decision

The login entry accepts any ordinary account that contains `~/.config/evergreen/allow-login`. The dedicated `evergreen-trial` account keeps working without it. Every other account is refused, as before.

The maintainer asked to use Evergreen with their usual account. The dedicated account was a precaution of the first trial, not a product goal.

## Options considered

| Option | Outcome |
|---|---|
| Accept every account | Someone who picks the entry by mistake would lose the logins Chrome saved under Plasma. |
| Accept a prepared account | Chosen. One file in the account itself. No administrator, no list to maintain. |
| Keep the dedicated account | Safe, but nobody can do everyday work in it. |

## Consequences

- The checks of the home stay: owned by the account, not writable by others, one Evergreen session at a time.
- A second desktop of the same account blocks the start. Two sessions would write to the same wallet file.
- The launcher still deletes nothing outside its own directory in `/tmp`, and stops only processes it started.
- A fault can now cost real work. The guide says so.

## Revisit when

Evergreen can tell by itself which store a browser uses. Then the file is no longer needed.
