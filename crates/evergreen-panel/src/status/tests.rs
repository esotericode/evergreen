// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use iced::futures::channel::mpsc;
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
};

pub struct Bus(Child);
impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Power(bool);
#[zbus::interface(name = "org.freedesktop.UPower")]
impl Power {
    #[zbus(property)]
    fn on_battery(&self) -> bool {
        self.0
    }
}

pub fn private_bus() -> (Bus, String) {
    let mut bus = Bus(Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address=1"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap());
    let address = BufReader::new(bus.0.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap();
    (bus, address)
}

struct Display(bool, f64, u32);
#[zbus::interface(name = "org.freedesktop.UPower.Device")]
impl Display {
    #[zbus(property)]
    fn is_present(&self) -> bool {
        self.0
    }
    #[zbus(property)]
    fn percentage(&self) -> f64 {
        self.1
    }
    #[zbus(property)]
    fn state(&self) -> u32 {
        self.2
    }
}

#[tokio::test]
#[ignore = "requires a private dbus-daemon"]
async fn power_recovers_on_a_private_bus() {
    let (_bus, address) = private_bus();
    let client = || Builder::address(address.as_str());
    let (mut power, mut powers) = mpsc::channel(1);
    let unavailable = || Update::Battery(Err(()));
    let shown = |on_battery, charge: f64, state: u32| {
        let own = |value: zbus::Variant<'_>| value.try_to_owned().unwrap();
        let device = [
            ("IsPresent", own(true.into())),
            ("Percentage", own(charge.into())),
            ("State", own(state.into())),
        ]
        .map(|(key, value)| (key.to_owned(), value));
        Some(Update::Battery(Battery::read(on_battery, &device.into())))
    };
    let verify = async {
        assert_eq!(powers.next().await, Some(unavailable()));
        let up = client()
            .serve_at(POWER, Power(false))
            .serve_at(DISPLAY, Display(true, 73., 1))
            .name(UP)
            .build()
            .await
            .unwrap();
        assert_eq!(powers.next().await, shown(false, 73., 1));
        let root = up
            .object_server()
            .interface::<_, Power>(POWER)
            .await
            .unwrap();
        root.get_mut().await.0 = true;
        root.get()
            .await
            .on_battery_changed(root.signal_emitter())
            .await
            .unwrap();
        assert_eq!(powers.next().await, shown(true, 73., 1));
        let display = up
            .object_server()
            .interface::<_, Display>(DISPLAY)
            .await
            .unwrap();
        // Hold the interface write lock across a change signal. This keeps
        // Get from responding.
        let mut busy = display.get_mut().await;
        busy.1 = 51.;
        busy.percentage_changed(display.signal_emitter())
            .await
            .unwrap();
        assert_eq!(powers.next().await, Some(unavailable()));
        drop(busy);
        display
            .get()
            .await
            .percentage_changed(display.signal_emitter())
            .await
            .unwrap();
        assert_eq!(powers.next().await, shown(true, 51., 1));
        display.get_mut().await.0 = false;
        display
            .get()
            .await
            .is_present_changed(display.signal_emitter())
            .await
            .unwrap();
        assert_eq!(powers.next().await, Some(Update::Battery(Ok(None))));
        up.release_name(UP).await.unwrap();
        assert_eq!(powers.next().await, Some(unavailable()));
        up.request_name(UP).await.unwrap();
        assert_eq!(powers.next().await, Some(Update::Battery(Ok(None))));
    };
    tokio::select! {
        e = watch(client(), &mut power) => panic!("power stopped: {e:?}"),
        result = timeout(Duration::from_secs(10), verify) => result.unwrap(),
    }
}
