// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use iced::futures::channel::mpsc;
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
};

#[test]
fn connection_and_connectivity_are_distinct() {
    assert_eq!(network(0, 4), "Network —");
    assert_eq!(network(20, 4), "Offline");
    assert_eq!(network(40, 4), "Connecting");
    assert_eq!(network(50, 0), "Local only");
    assert_eq!(network(60, 2), "Portal");
    assert_eq!(network(60, 3), "Limited");
    assert_eq!(network(70, 0), "Connected");
    assert_eq!(network(70, 4), "Online");
    assert_eq!(network(90, 0), "Network —");
}

#[test]
fn power_source_does_not_depend_on_charge() {
    assert_eq!(power(false, 99.8).as_deref(), Some("AC 100%"));
    assert_eq!(power(true, 100.0).as_deref(), Some("Battery 100%"));
    assert_eq!(power(true, 0.0).as_deref(), Some("Battery 0%"));
    for bad in [f64::NAN, f64::INFINITY, -1., 101.] {
        assert!(power(false, bad).is_none());
    }
}

pub struct Bus(Child);
impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Network(u32);
#[zbus::interface(name = "org.freedesktop.NetworkManager")]
impl Network {
    #[zbus(property)]
    fn state(&self) -> u32 {
        self.0
    }
    #[zbus(property)]
    fn connectivity(&self) -> u32 {
        4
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

struct Display(bool, f64);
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
}

#[tokio::test]
#[ignore = "requires a private dbus-daemon"]
async fn trial_services_recover_independently_on_a_private_bus() {
    let (_bus, address) = private_bus();
    let client = || Builder::address(address.as_str());
    let (mut net, mut networks) = mpsc::channel(1);
    let (mut power, mut powers) = mpsc::channel(1);
    let verify = async {
        assert_eq!(networks.next().await, Some(Source::Network.unavailable()));
        assert_eq!(powers.next().await, Some(Source::Power.unavailable()));
        let nm = client()
            .serve_at(NETWORK, Network(70))
            .name(NM)
            .build()
            .await
            .unwrap();
        assert_eq!(networks.next().await, Some(Update::Network("Online")));
        let up = client()
            .serve_at(POWER, Power(false))
            .serve_at(DISPLAY, Display(true, 73.))
            .name(UP)
            .build()
            .await
            .unwrap();
        assert_eq!(
            powers.next().await,
            Some(Update::Power(Some("AC 73%".into())))
        );
        // Hold the interface write lock across a change signal. This keeps
        // Get from responding while the independent power feed stays live.
        let net_iface = nm
            .object_server()
            .interface::<_, Network>(NETWORK)
            .await
            .unwrap();
        let mut busy = net_iface.get_mut().await;
        busy.0 = 40;
        busy.state_changed(net_iface.signal_emitter())
            .await
            .unwrap();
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
        assert_eq!(
            powers.next().await,
            Some(Update::Power(Some("Battery 73%".into())))
        );
        assert_eq!(networks.next().await, Some(Source::Network.unavailable()));
        drop(busy);
        net_iface
            .get()
            .await
            .state_changed(net_iface.signal_emitter())
            .await
            .unwrap();
        assert_eq!(networks.next().await, Some(Update::Network("Connecting")));
        nm.release_name(NM).await.unwrap();
        assert_eq!(networks.next().await, Some(Source::Network.unavailable()));
        let display = up
            .object_server()
            .interface::<_, Display>(DISPLAY)
            .await
            .unwrap();
        display.get_mut().await.1 = 51.;
        display
            .get()
            .await
            .percentage_changed(display.signal_emitter())
            .await
            .unwrap();
        assert_eq!(
            powers.next().await,
            Some(Update::Power(Some("Battery 51%".into())))
        );
        display.get_mut().await.0 = false;
        display
            .get()
            .await
            .is_present_changed(display.signal_emitter())
            .await
            .unwrap();
        assert_eq!(powers.next().await, Some(Update::Power(None)));
        let replacement = client()
            .serve_at(NETWORK, Network(20))
            .name(NM)
            .build()
            .await
            .unwrap();
        assert_eq!(networks.next().await, Some(Update::Network("Offline")));
        up.release_name(UP).await.unwrap();
        assert_eq!(powers.next().await, Some(Source::Power.unavailable()));
        up.request_name(UP).await.unwrap();
        assert_eq!(powers.next().await, Some(Update::Power(None)));
        drop(replacement);
    };
    tokio::select! {
        e = Source::Network.watch(client(), &mut net) => panic!("network stopped: {e:?}"),
        e = Source::Power.watch(client(), &mut power) => panic!("power stopped: {e:?}"),
        result = timeout(Duration::from_secs(10), verify) => result.unwrap(),
    }
}
