# Password prompts for administrator tasks

Work ID: L50. Date: 2026-12-24. Without a polkit agent, a program that needed an administrator was refused without a word. [Decision 0010](../decisions/0010-password-prompts.md) has the structure.

## Design check

| Question | Choice | Reason |
| --- | --- | --- |
| Where does it appear? | In the middle, over a dimmed desktop and taskbar | It cannot hide behind a window, and nothing else can take the keyboard. |
| What does it say first? | **Password needed**, and which program asks | Someone who did not start anything can tell that something is odd. |
| Where does the program’s name come from? | The file it runs from | A program can call itself anything. |
| What does it want? | polkit’s message, and the full command if the message leaves something out | `pkexec` shortens long commands, and some programs bring a text of their own. |
| Whose password? | **Your password**, or **Password for** and the name | Two accounts on one computer have two passwords. |
| What if it is wrong? | The field is empty again, with a red edge and a line below | A new attempt needs no extra click. |
| What if the account is locked? | The reason and the time left, as the login service tells it | More attempts would not help. |
| What about keys typed too early? | Typing that starts in the first 0.4 seconds is ignored up to the next pause | It was meant for the window below. Half a password would count as a wrong attempt. |
| Several questions? | One at a time, in order | Two prompts would hide each other. |

## Checks

The [test](../../scripts/tests/password.py) stands in for polkit and its helper on a private bus. The final version passed nine times in software and three times on the GPU, with four runs at a time.

- A wrong password, then the right one, finished with the pointer. Escape, and Tab to **Cancel**.
- Typing that starts too early. The first version dropped only the first letters and sent the rest, which a run on a busy laptop showed. Now nothing is sent.
- Three questions at once. One was withdrawn while it waited and one while it was on screen.
- A locked account, a restart of polkit, and an agent that was killed. The prompt left each time.
- A stranger on the bus was refused.
- No key of a password reached the window below, and that window had the keyboard again afterwards.

The real polkit 128 and its helper ran in a virtual machine with a made-up account:

- `pkexec` ran a command after a wrong and the right password, and reported the refusal after Escape.
- A system service changed the time zone after the prompt.
- With the prompt open, Alt+F1 did not open Start. The lock screen covered it, and after unlocking it took the password.
- Restarting polkit and killing `pkexec` both closed the prompt. The next question worked.
- After three wrong passwords the prompt showed the lock and its ten minutes.
- No password appeared in the system log.

Formatting, Clippy, 275 unit tests and the sound test passed. All 37 panel cases and 77 session cases passed, and `wifi`, `volume`, `notification-list` and `lock-menu`, which share controls with the prompt.

## Remaining

- Nobody has used it on a real login yet.
- It cannot switch to another administrator, and appears on one display only.
- Restarting with other people signed in and Wi-Fi changes that need an administrator have not been tried.
- A question asked while the screen is locked waits behind the lock.
