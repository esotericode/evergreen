# 0010 · Evergreen asks for administrator passwords itself

**Accepted · 2026-12-24 · L50** · [Register](README.md) · [Checks](../research/2026-12-24-password-prompts.md) · [Trust boundaries](../SECURITY.md)

## Decision

Evergreen registers its own polkit agent for each login. The agent starts a separate process for each question. That process draws the prompt, takes the password and gives it to polkit’s root helper. The agent and the taskbar never see it.

The maintainer asked for password prompts and left the form open.

## Options considered

| Option | Outcome |
|---|---|
| KDE’s agent | Its window needs Plasma’s libraries and look. It would tie an everyday login to packages that Evergreen does not need otherwise. |
| LXQt’s or another small agent | An ordinary window. It can open behind others or on the other workspace, and other windows can take the keyboard from it. |
| A prompt inside the taskbar | Little code. But the taskbar also shows text from any program and restarts after a fault, so a password should not pass through it. |
| An agent and a prompt process | Chosen. The prompt shares the taskbar’s program file and controls, and lives only as long as the question. |

## Consequences

- polkit still decides who may do what. Evergreen adds no rule and no program with special rights. Where polkit’s [helper socket](https://github.com/polkit-org/polkit) is missing, which came with polkit 127, there is no prompt.
- The prompt covers the display it is on and takes the keyboard. Locking the screen covers the prompt.
- If the agent stops, there are no prompts until the next login. It is not restarted silently, and the reason is in the log.
- The password can remain in the memory of the prompt until the process ends, shortly after.

## Revisit when

Someone needs fingerprints, a choice between administrators, or a prompt on every display.
