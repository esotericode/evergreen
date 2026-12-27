# 0011 · Keep the last copy after its application closed

**Accepted · 2026-12-26 · L62** · [Register](README.md) · [Checks](../research/2026-12-26-clipboard.md) · [Trust boundaries](../SECURITY.md)

## Decision

The panel keeps the last thing copied, in memory only, and offers it again when its application has closed. There is no history and no file. The maintainer agreed to this extent.

## Rules

- Passwords are kept like any other text, also those that a password manager marks with `x-kde-passwordManagerHint`. People copy them to paste them into a browser. The maintainer decided this, because the copy stays in memory.
- The panel steps in only if a window closed up to 10 seconds before the clipboard became empty, or up to 2 seconds after. Otherwise somebody emptied it on purpose, and the panel forgets its copy too.
- It keeps text, HTML, file lists and PNG pictures up to 32 MiB in total. Of anything larger it keeps nothing.
- Marked text for the middle mouse button is not kept.

## Consequences

- Each copy is read once right away. Programs that let a text be pasted only once, such as `wl-copy --paste-once`, see that as the paste. Klipper in Plasma does the same.
- A password manager that clears the clipboard by itself has the last word, unless a window closed in the 10 seconds before or the 2 seconds after. Then the password stays until something else is copied. That includes closing the password manager.
- The copy ends with the login, and with a restart of the panel.

## Revisit when

Someone asks for a clipboard history, or River cancels refused copies.
