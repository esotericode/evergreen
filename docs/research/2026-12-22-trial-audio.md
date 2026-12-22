# L26 · Trial audio playback and output changes

**2026-12-22 · [M4](../../ROADMAP.md) · [Q8](../QUALITY.md) · Arch Linux x86-64**

Both native PipeWire and PulseAudio playback were audible after a clean login with trial package 0.1.0-8. The launcher change is in `f9c6a98`. The panel has no volume control yet.

## Why the connection failed

In release 7, the dedicated login had sockets for PipeWire and its Pulse service under `/run/user/<uid>`. The [session launcher](../../crates/evergreen-session/src/main.rs) gave clients a separate `XDG_RUNTIME_DIR` for Wayland and the session bus. The audio sockets were absent there. Reproducing that layout with private services left both `wpctl` and `pactl` unable to connect even while both providers were running.

The [trial environment](../../crates/evergreen-session/src/trial.rs) now sets two variables after clearing the inherited environment. Both paths use the dedicated account’s verified numeric UID.

| Variable | Value | Purpose |
|---|---|---|
| `PIPEWIRE_RUNTIME_DIR` | `/run/user/<uid>` | Select the [native socket directory](https://docs.pipewire.org/page_man_pipewire_1.html) independently of the display runtime. |
| `PULSE_SERVER` | `unix:/run/user/<uid>/pulse/native` | Override [client server selection](https://man.archlinux.org/man/pulse-client.conf.5.en) with a [local Unix socket](https://www.freedesktop.org/wiki/Software/PulseAudio/Documentation/User/ServerStrings/). |

The launcher neither starts services nor waits for them. Applications can connect when the sockets become available. Existing policy controls the [shared audio graph](../SECURITY.md). Both trial entry paths use this environment. Only graphical login was checked on the physical display. The disposable [private session test](../../crates/evergreen-session/tests/private.rs) verified that neither variable leaked in from the host.

## Reproduce without speakers

Use the [development command](../DEVELOPMENT.md) for `trial::tests::trial_audio`. The Rust test applies the actual trial environment and starts the [Python check](../../scripts/tests/audio.py) under Bubblewrap with private mounts, devices, processes and network. Only the services use the simulated login runtime as their default. The clients keep a separate display runtime throughout. The test uses WirePlumber’s [policy profile](https://pipewire.pages.freedesktop.org/wireplumber/daemon/multi_instance.html) and virtual stereo outputs. No physical sound device or login socket is mounted.

Tested with PipeWire 1.6.12, WirePlumber 0.5.21 and libpulse 17.0 on two Intel laptops. Five consecutive runs of the final fixture passed on each. Each run checked four short synthetic signals for positive and negative samples on the intended virtual output monitor.

| Action | Observed result |
|---|---|
| Start without services, then start them and remove only the two client overrides | Both clients failed before startup and with the original environment. Both found Desk with the overrides. |
| Set Desk to 42% with `wpctl`, mute with [`pactl`](https://man.archlinux.org/man/pactl.1.en) | Both clients agreed on the default, level and mute. |
| Switch the default to Headphones and set 65% | Both `paplay` and `pw-play` reached Headphones. |
| Remove Headphones | Desk became the default again at 42%, still muted. Unmuting preserved the level. |
| Restart WirePlumber and the Pulse service | Pulse was unavailable while stopped. Both clients agreed on Desk at 55% after adjustment. Pulse playback reached Desk. |
| Stop the whole graph and restart with a new output | Both clients reported failure during the outage. Both found Replacement at 35% after adjustment. Native playback reached it. |

One early run changed volume as soon as a node existed. Policy then restored another value. The test now waits for agreement on the default before writing and checks the resulting state separately. These are fresh client connections. The check does not establish that a running stream survives a service restart.

## Physical login

After sign-out, upgraded the [Arch trial](2026-12-21-trial-entry.md) and compared all four installed programs with the release build. A fresh greeter login kept its private Wayland display and D-Bus, with both audio paths set and the sleep delay active.

The operator checked the level, then started each round in the terminal. To repeat, use `mpv` and `sound-theme-freedesktop` on the dedicated laptop. First check the selected device, mute and level locally. Only play at a comfortable volume with a listener present. Run one playback command at a time.

```sh
wpctl status
wpctl get-volume @DEFAULT_AUDIO_SINK@
cd /usr/share/sounds/freedesktop/stereo
mpv --no-config --no-video --volume=55 --ao=pipewire complete.oga bell.oga
mpv --no-config --no-video --volume=55 --ao=pulse complete.oga bell.oga
```

The operator heard both rounds. The output read 40% before and after. Output switching, muting and restarting providers were confined to virtual devices. [HDMI audio](../tracking/SECOND-DISPLAY.md) remains open.

## Next integration

Track output changes away from the panel’s input and drawing paths. Publish the confirmed default, channel levels and mute together. Distinguish a missing service, a placeholder like `auto_null` and a real output at zero volume. Reconnect and read the current default again after loss. Check the old device cannot overwrite a newer selection. Do the [design check](../QUALITY.md) before adding any visible control. The [interaction guide](../INTERACTIONS.md) places quick output adjustments in the tray and separates them from microphone mute.
