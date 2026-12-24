# L09 · Network and battery readings in a trial login

**2026-12-21 · [M4](../../ROADMAP.md) · [Everyday services](../QUALITY.md)**

The [trial launcher](../../crates/evergreen-session/src/main.rs) enables read-only indicators next to the clock. The [panel](../../crates/evergreen-panel/src/status.rs) watches the two services independently. The test console and private sessions leave this path off.

**Since 2026-12-23**, a [symbol with a list of networks](2026-12-23-wifi.md) stands in place of the network label. The power reading works as described here.

- Read [NetworkManager](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.html) properties `State` and `Connectivity`. Show **Online** only for a global connection with a full connectivity result. A global connection without a known result shows **Connected**. See the [state and connectivity values](https://networkmanager.dev/docs/api/latest/nm-dbus-types.html). The panel does not initiate a connectivity check, inspect network names or change connections.
- Use [UPower](https://upower.freedesktop.org/docs/UPower.html) `OnBattery` for the source and its aggregate [display device](https://upower.freedesktop.org/docs/Device.html) for visibility and percentage. A full battery can still be discharging. AC means external power, which does not guarantee charging. Hide the percentage if UPower reports no display device to present.
- A dash means the reading is unavailable. Subscribe before the first read. On property or owner changes, read the service again. Bound the read to two seconds. Retry a failed read after 30 seconds or earlier on a signal. Reconnect to a lost bus after five seconds. Keep service calls off the UI thread.

## Repeat without changing the host

Run `./scripts/check-session --gtk` or run the [provider fixture](../../crates/evergreen-panel/src/status/tests.rs) on its own with an installed `dbus-daemon`.

```sh
cargo +stable test --locked -p evergreen-panel --bin evergreen-panel \
    -- --ignored --nocapture on_a_private_bus
```

The fixture starts an independent bus and provides both service names there. Start with neither name owned. Check the initial unavailable readings, service appearance, loss, replacement and a disconnected network. Hold NetworkManager’s property read past the timeout and verify power still updates. Release it and send a change notification. Check that the network label recovers. Change the power source and percentage separately. Remove the display battery and check the charge disappears. Each check waits for the actual panel data stream. Never stop the machine’s network service to run this test.

## Physical procedure

Use the [Arch trial entry](2026-12-21-trial-entry.md), a dedicated login and synthetic data. Keep an independent way back to Plasma. Install NetworkManager and UPower on the reference machine. From a separate administrative login, compare the trial bar with the following read-only queries.

```sh
nmcli -t -f STATE,CONNECTIVITY general
busctl --system get-property org.freedesktop.UPower /org/freedesktop/UPower org.freedesktop.UPower OnBattery
busctl --system get-property org.freedesktop.UPower /org/freedesktop/UPower/devices/DisplayDevice org.freedesktop.UPower.Device Percentage
```

Unplug only the charger, then reconnect it. Compare both readings before and after each change. For a real suspend or reboot, arrange an operator, save work in every session and follow the [sleep precautions](2026-12-21-sleep-lock.md). Keep the charger connected. Check the active login and sleep delay again after waking. Confirm the first screen seen, keyboard focus, power and network after unlock.

## Observations on the dedicated laptop

The dedicated laptop ran Plasma Login Manager 6.8.4, River 0.5.2, NetworkManager 1.58.1 and UPower 1.91.6. With the new account selected first, the greeter started Evergreen on the first attempt. The initial label read **Online** with **AC 100%**. NetworkManager reported state 70 and connectivity 4.

1. The operator unplugged the charger. The bar showed **Battery** and kept **Online**. The kernel reported discharging and UPower reported battery use at 100%. After reconnection the bar returned to **AC**. UPower reported external power at 99%, later 100%.
2. The operator edited and saved a KWrite document, bookmarked a local Firefox page and closed Firefox. The trial session held a sleep delay. A real suspend with a timed wake increased the kernel’s successful suspend count by one. The failure count stayed unchanged. The operator saw only the lock screen before entering the temporary password locally. The same panel process survived. The delay was active again and the bar showed **Online** and **AC**. Typing without a click and saving produced exactly `abOriginal` plus a newline.
3. The operator signed out. No processes remained under the trial account. With all other work saved, the laptop rebooted. Before login, both the document and the Firefox bookmark database matched their previous checksums. The local URL still had exactly one bookmark. The same account started Evergreen again from the greeter.
4. After login, the operator verified the saved text in KWrite and the filled bookmark star in Firefox. The test page verified the pasted line and read the selected local file through a browser file input. It checked the filename and exact bytes locally. A separate link opened Example Domain successfully. This was an operator check in the installed session. For isolated repeats, use the stricter [offline browser form](2026-12-21-browser-form.md).
5. The second logout returned to the normal greeter. Once the user manager exited, no processes remained for the temporary account. Removed that account and the package. Both original session files matched their initial checksums. The display manager kept running. The operator selected Plasma and confirmed a fresh login to the normal desktop.

The laptop used its built-in screen throughout. HDMI resume, a physical network interruption, network configuration and power controls remain separate checks. No service on the laptop was stopped to simulate provider failure.
