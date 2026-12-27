// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    state::{Link, Profile, Profiles, View, printable, profile},
    *,
};
use crate::status::tests::private_bus;
use fake::{Fake, World, device, home, path, root};
use iced::futures::{StreamExt, channel::mpsc};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use zbus::connection::Builder;

#[allow(dead_code)]
#[path = "../../examples/fake-network.rs"]
mod fake;

const NM: &str = state::NM;

fn saved(entries: &[(u32, &[u8], u64)]) -> Profiles {
    let entry = |&(number, ssid, used): &(u32, &[u8], u64)| {
        let profile = Profile {
            ssid: ssid.to_vec(),
            used,
            own: false,
        };
        (path("Settings", number), profile)
    };
    entries.iter().map(entry).collect()
}
fn known() -> Profiles {
    saved(&[(1, b"Birchwood", 900), (2, b"Maple House", 500)])
}
fn look(world: &World) -> Snapshot {
    View::new(&world.objects, &known()).snapshot(true).unwrap()
}
fn names(networks: &[Network]) -> Vec<&str> {
    networks
        .iter()
        .map(|network| network.name.as_str())
        .collect()
}
fn network(name: &str, access: Access, bars: u8, saved: bool) -> Network {
    let key = Key {
        ssid: name.as_bytes().to_vec(),
        access,
    };
    Network {
        name: name.into(),
        key,
        bars,
        saved,
    }
}

#[test]
fn saved_networks_come_first_and_access_points_are_merged() {
    let mut world = home();
    let seen = look(&world);
    assert_eq!(
        seen.others,
        [
            network("Maple House", Access::Password, 3, true),
            network("Cafe Lumen", Access::Open, 2, false),
            network("Harbor-5G", Access::Password, 2, false),
            network("Printer Room", Access::Password, 1, false),
        ]
    );
    let current = seen.current.unwrap();
    assert_eq!(current.phase, Phase::Connected);
    // The second access point of the same network is neither listed nor used.
    assert_eq!(
        current.network,
        network("Birchwood", Access::Password, 3, true)
    );
    // An open network that borrows the name of a locked one stays apart.
    world.point(7, b"Maple House", 90, 0);
    world.point(8, b"\0\0\0", 90, 0);
    world.point(9, b"", 90, 0);
    world.point(10, b"Office", 90, 0x288);
    let others = look(&world).others;
    assert_eq!(
        names(&others),
        [
            "Maple House",
            "Maple House",
            "Office",
            "Cafe Lumen",
            "Harbor-5G",
            "Printer Room"
        ]
    );
    assert_eq!(others[2].key.access, Access::Other);
    // While the list is closed nobody asks for names.
    let closed = View::new(&world.objects, &known()).snapshot(false).unwrap();
    assert!(closed.others.is_empty());
}

#[test]
fn the_symbol_follows_the_connection() {
    let mut world = home();
    let bars = |bars, limited| Link::Wifi { bars, limited };
    assert_eq!(look(&world).link, bars(3, false));
    for (connectivity, limited, phase) in [
        (0_u32, false, Phase::Connected),
        (1, true, Phase::Limited),
        (2, true, Phase::Portal),
        (3, true, Phase::Limited),
    ] {
        world.set(&root(), NM, "Connectivity", connectivity);
        let seen = look(&world);
        assert_eq!(seen.link, bars(3, limited), "{connectivity}");
        assert_eq!(seen.current.unwrap().phase, phase);
    }
    world.set(&root(), NM, "Connectivity", 4_u32);
    world.set(&root(), NM, "PrimaryConnectionType", "802-3-ethernet");
    assert_eq!(look(&world).link, Link::Cable { limited: false });
    world.end();
    assert_eq!(look(&world).link, Link::Offline);
    assert_eq!(look(&world).current, None);
    let active = world.activate(&path("Settings", 2), &path("AccessPoint", 3));
    let seen = look(&world);
    assert_eq!(seen.link, Link::Joining);
    let current = seen.current.unwrap();
    assert_eq!(current.phase, Phase::Joining);
    assert_eq!(current.network.name, "Maple House");
    world.connect(&active);
    assert_eq!(names(&look(&world).others)[0], "Birchwood");
    world.set(&root(), NM, "WirelessEnabled", false);
    assert_eq!(look(&world).radio, Radio::Off);
    world.set(&root(), NM, "WirelessHardwareEnabled", false);
    assert_eq!(look(&world).radio, Radio::Blocked);
    world.objects.remove(&device());
    assert_eq!(look(&world).radio, Radio::Missing);
    world.objects.remove(&root());
    assert!(View::new(&world.objects, &known()).snapshot(true).is_none());
}

#[test]
fn a_request_takes_the_strongest_point_and_the_newest_entry() {
    let mut world = home();
    world.point(20, b"Maple House", 95, 0x188);
    let newer = world.save(fake::settings(b"Maple House", 700, ""), false);
    let mut profiles = known();
    profiles.extend(saved(&[(4, b"Maple House", 700)]));
    assert_eq!(newer, path("Settings", 4));
    let view = View::new(&world.objects, &profiles);
    let route = |name: &str, access| view.route(&network(name, access, 1, false).key);
    let maple = route("Maple House", Access::Password).unwrap();
    assert_eq!(maple.point, path("AccessPoint", 20));
    assert_eq!(maple.profiles, [newer, path("Settings", 2)]);
    assert_eq!(maple.method, Some("wpa-psk"));
    let cafe = route("Cafe Lumen", Access::Open).unwrap();
    assert_eq!((cafe.method, cafe.profiles.len()), (None, 0));
    assert!(route("Maple House", Access::Open).is_none());
}

#[test]
fn names_stay_on_their_line_and_only_own_entries_are_replaced() {
    assert_eq!(printable("Caf\u{e9} \u{202e}x\n".as_bytes()), "Caf\u{e9} x");
    assert_eq!(printable(b" \t"), "Network without a name");
    assert_eq!(printable(b"a\xffb"), "a\u{fffd}b");
    let own = |account: &str| {
        profile(&fake::settings(b"x", 1, account), Some("ann"))
            .unwrap()
            .own
    };
    assert!(own("ann"));
    assert!(!own("anna") && !own(""));
    assert!(profile(&Default::default(), Some("ann")).is_none());
    // Nothing prints a password.
    let part = Command::Join(
        network("x", Access::Password, 1, false).key,
        Some(Secret("hunter22".into())),
    );
    assert!(!format!("{part:?}").contains("hunter22"));
}

struct Desk {
    wifi: Wifi,
    commands: UnboundedReceiver<Command>,
    world: World,
}

impl Desk {
    fn new(keyboard: bool) -> Self {
        let (sender, commands) = unbounded_channel();
        let mut desk = Self {
            wifi: Wifi::default(),
            commands,
            world: home(),
        };
        desk.wifi.update(Update::Ready(sender));
        desk.sync();
        desk.wifi.open(keyboard, 800);
        assert!(matches!(desk.next(), Some(Command::Watch(true))));
        desk
    }
    fn sync(&mut self) {
        self.wifi.update(Update::Snapshot(look(&self.world)));
    }
    fn next(&mut self) -> Option<Command> {
        self.commands.try_recv().ok()
    }
    fn focus(&self) -> Option<Part> {
        self.wifi.list.as_ref().unwrap().focus.clone()
    }
    fn rows(&self) -> Vec<&str> {
        names(&self.wifi.list.as_ref().unwrap().rows)
    }
    /// Press once the rows have rested.
    fn press(&mut self, part: Part) {
        self.wifi.press(part, Instant::now() + SETTLE);
    }
    fn write(&mut self, password: &str) {
        self.wifi.password(Secret(password.into()));
    }
}
fn row(name: &str, access: Access) -> Part {
    Part::Row(network(name, access, 1, false).key)
}

#[test]
fn a_new_network_asks_and_a_wrong_password_can_be_corrected() {
    let mut desk = Desk::new(false);
    let harbor = row("Harbor-5G", Access::Password);
    let Part::Row(key) = harbor.clone() else {
        unreachable!()
    };
    let before = desk.wifi.fitting();
    desk.press(harbor.clone());
    assert_eq!(desk.focus(), Some(Part::Field));
    assert!(desk.wifi.fitting() > before);
    desk.write("short");
    desk.press(Part::Join);
    assert!(desk.next().is_none(), "too short to be a password");
    desk.write("wrong horse");
    desk.wifi.key(Named::Space);
    assert!(desk.next().is_none(), "a space belongs to the password");
    desk.wifi.key(Named::Enter);
    let Some(Command::Join(asked, Some(secret))) = desk.next() else {
        panic!("not asked")
    };
    assert_eq!((asked, secret.0.as_str()), (key.clone(), "wrong horse"));
    let current = desk.wifi.current().unwrap();
    assert_eq!(current.phase, Phase::Joining);
    assert_eq!(current.network.name, "Harbor-5G");
    // The old network is in the list meanwhile, and a second Enter is not a
    // cancel.
    assert!(desk.rows().contains(&"Birchwood"));
    desk.wifi.key(Named::Enter);
    assert!(desk.next().is_none());
    // The service still reports the attempt when the answer arrives.
    let entry = desk
        .world
        .save(fake::settings(b"Harbor-5G", 0, "ann"), true);
    desk.world.activate(&entry, &path("AccessPoint", 5));
    desk.sync();
    desk.wifi
        .update(Update::Failed(key.clone(), Failure::Password));
    assert_eq!(desk.wifi.current(), None);
    assert_eq!(desk.focus(), Some(Part::Field));
    let form = desk.wifi.list.as_ref().unwrap().form.as_ref().unwrap();
    assert_eq!(form.password.0, "wrong horse");
    desk.world.end();
    desk.sync();
    assert_eq!(desk.focus(), Some(Part::Field));
    desk.write("correct horse");
    desk.press(Part::Join);
    assert!(matches!(desk.next(), Some(Command::Join(_, Some(_)))));
    desk.wifi.update(Update::Joined(key));
    let list = desk.wifi.list.as_ref().unwrap();
    assert!(list.form.is_none() && desk.wifi.failure.is_none());
    // Closing forgets a password that was not used.
    desk.press(row("Printer Room", Access::Password));
    desk.write("never sent");
    desk.wifi.leave();
    desk.wifi.open(false, 800);
    assert!(desk.wifi.list.as_ref().unwrap().form.is_none());
}

#[test]
fn saved_and_open_networks_connect_with_one_press() {
    let mut desk = Desk::new(false);
    for part in [
        row("Maple House", Access::Password),
        row("Cafe Lumen", Access::Open),
    ] {
        desk.press(part);
        assert!(matches!(desk.next(), Some(Command::Join(_, None))));
    }
    desk.press(Part::Leave);
    assert!(matches!(desk.next(), Some(Command::Leave)));
    assert!(desk.rows().contains(&"Cafe Lumen"));
    // Something the first version cannot join does nothing.
    desk.world.point(10, b"Office", 90, 0x288);
    desk.sync();
    desk.press(row("Office", Access::Other));
    assert!(desk.next().is_none());
    desk.press(Part::Switch);
    assert!(matches!(desk.next(), Some(Command::Power(false))));
    assert_eq!(desk.wifi.parts(), [Part::Switch]);
    desk.wifi.update(Update::Refused(Failure::Denied));
    assert!(desk.wifi.on());
}

#[test]
fn a_refused_cancel_restores_the_real_connection() {
    let mut desk = Desk::new(false);
    desk.press(row("Harbor-5G", Access::Password));
    desk.write(fake::PASSWORD);
    desk.press(Part::Join);
    let entry = desk
        .world
        .save(fake::settings(b"Harbor-5G", 0, "ann"), true);
    desk.world.activate(&entry, &path("AccessPoint", 5));
    desk.sync();
    desk.press(Part::Leave);
    assert!(desk.wifi.current().is_none());
    desk.wifi.update(Update::Refused(Failure::Disconnect));
    assert_eq!(desk.wifi.current().unwrap().phase, Phase::Joining);
    assert!(desk.wifi.parts().contains(&Part::Leave));
    assert!(desk.wifi.failure.is_some());
    assert!(!desk.rows().contains(&"Harbor-5G"));
}

#[test]
fn a_closed_service_cannot_accept_a_disconnect_or_a_switch() {
    let mut desk = Desk::new(false);
    desk.commands.close();
    for part in [Part::Leave, Part::Switch] {
        desk.wifi.failure = None;
        desk.press(part);
        assert_eq!(desk.wifi.failure, Some((None, Failure::Unavailable)));
        assert_eq!(desk.wifi.current().unwrap().phase, Phase::Connected);
    }
}

#[test]
fn rows_rest_while_someone_is_choosing() {
    let mut desk = Desk::new(false);
    assert_eq!(
        desk.rows(),
        ["Maple House", "Cafe Lumen", "Harbor-5G", "Printer Room"]
    );
    // Before the pointer arrives the strongest may still come first.
    desk.world.point(6, b"Printer Room", 95, 0x188);
    desk.sync();
    assert_eq!(desk.rows()[1], "Printer Room");
    // A press that was on its way to another row is not used.
    desk.wifi
        .press(row("Printer Room", Access::Password), Instant::now());
    assert!(desk.wifi.list.as_ref().unwrap().form.is_none());
    desk.wifi.touch();
    desk.world.point(5, b"Harbor-5G", 99, 0x488);
    desk.world.point(12, b"Aspen", 99, 0x188);
    desk.sync();
    assert_eq!(
        desk.rows(),
        [
            "Maple House",
            "Printer Room",
            "Cafe Lumen",
            "Harbor-5G",
            "Aspen"
        ]
    );
}

#[test]
fn the_keyboard_reaches_everything() {
    use Named::*;
    let mut desk = Desk::new(true);
    assert_eq!(desk.focus(), Some(row("Maple House", Access::Password)));
    desk.wifi.key(ArrowUp);
    assert_eq!(desk.focus(), Some(Part::Leave));
    desk.wifi.key(Home);
    assert_eq!(desk.focus(), Some(Part::Switch));
    desk.wifi.key(End);
    desk.wifi.key(ArrowUp);
    let harbor = row("Harbor-5G", Access::Password);
    assert_eq!(desk.focus(), Some(harbor.clone()));
    desk.wifi.key(Enter);
    for part in [Part::Show, Part::Cancel] {
        desk.wifi.tab(false);
        assert_eq!(desk.focus(), Some(part));
    }
    desk.wifi.tab(true);
    desk.wifi.key(Space);
    assert!(
        desk.wifi
            .list
            .as_ref()
            .unwrap()
            .form
            .as_ref()
            .unwrap()
            .visible
    );
    // The arrows leave the form, and it stays open.
    desk.wifi.key(ArrowDown);
    assert_eq!(desk.focus(), Some(row("Printer Room", Access::Password)));
    desk.wifi.tab(true);
    assert_eq!(desk.focus(), Some(Part::Join));
    // Escape closes the form first, then the list.
    assert!(!desk.wifi.escape());
    assert_eq!(desk.focus(), Some(harbor));
    assert!(desk.wifi.escape());
    // A network that disappears takes the selection with it.
    desk.world.point(5, b"", 0, 0);
    desk.sync();
    assert_eq!(desk.focus(), None);
    desk.wifi.key(Enter);
    assert!(desk.next().is_none());
}

#[test]
fn the_list_fits_the_screen_and_shows_the_selection() {
    let mut desk = Desk::new(true);
    for i in 0..30 {
        let name = format!("Neighbor {i:02}");
        desk.world.point(40 + i, name.as_bytes(), 30, 0x188);
    }
    desk.sync();
    let tall = desk.wifi.fitting();
    assert!(tall < 500, "{tall}");
    desk.wifi.output = 360;
    assert_eq!(desk.wifi.fitting(), 360 - 68);
    desk.wifi.key(Named::End);
    let _ = desk.wifi.fit(window::Id::unique());
    let list = desk.wifi.list.as_ref().unwrap();
    let (_, top, height) = list.tops(None).pop().unwrap();
    assert_eq!(list.offset, (top + height - desk.wifi.room()) as f32);
    desk.wifi.key(Named::ArrowUp);
    let _ = desk.wifi.fit(window::Id::unique());
    let list = desk.wifi.list.as_ref().unwrap();
    assert_eq!(list.offset, (top + height - desk.wifi.room()) as f32);
}

#[tokio::test]
#[ignore = "requires a private dbus-daemon"]
async fn networks_are_joined_on_a_private_bus() {
    let (_bus, address) = private_bus();
    let (mut output, updates) = mpsc::channel(8);
    let (sender, mut commands) = unbounded_channel();
    let send = |command| sender.send(command).unwrap();
    let mut updates = std::pin::pin!(updates);
    let account = Some("ann".to_owned());
    let mut open = false;
    let verify = async {
        let conn = Builder::address(address.as_str()).build().await.unwrap();
        let mut world = home();
        // An older entry of this account with a password that has changed.
        world.save(fake::settings(b"Harbor-5G", 3, "ann"), false);
        let fake = Fake::start(conn, world, Duration::from_millis(300)).await;
        macro_rules! until {
            ($pattern:pat $(if $guard:expr)?) => {
                loop {
                    match updates.next().await.unwrap() {
                        $pattern $(if $guard)? => break,
                        Update::Snapshot(_) => {}
                        other => panic!("{other:?}"),
                    }
                }
            };
        }
        until!(Update::Snapshot(seen) if matches!(seen.link, Link::Wifi { .. }) && seen.others.is_empty());
        send(Command::Watch(true));
        until!(Update::Snapshot(seen) if seen.others.len() == 4 && seen.searched);
        let find = |name| network(name, Access::Password, 1, false).key;
        let harbor = find("Harbor-5G");
        let join =
            |password: &str| send(Command::Join(harbor.clone(), Some(Secret(password.into()))));
        join("wrong horse");
        until!(Update::Failed(key, Failure::Password) if key == harbor);
        join(fake::PASSWORD);
        // The state arrives before the verdict, so the list never shows the
        // old one in between.
        until!(Update::Snapshot(seen) if seen.current.as_ref().is_some_and(|current| {
            current.network.key == harbor && current.phase == Phase::Connected
        }));
        until!(Update::Joined(key) if key == harbor);
        send(Command::Join(
            find("Printer Room"),
            Some(Secret(fake::PASSWORD.into())),
        ));
        until!(Update::Failed(_, Failure::Address));
        send(Command::Join(find("Maple House"), None));
        until!(Update::Joined(_));
        send(Command::Leave);
        until!(Update::Snapshot(seen) if seen.link == Link::Offline);
        // A rejected cancellation must neither hide the connection nor
        // save a password the user just decided against.
        let denied = "org.freedesktop.NetworkManager.PermissionDenied";
        let gone = "org.freedesktop.NetworkManager.ConnectionNotActive";
        let inactive = "org.freedesktop.NetworkManager.Device.NotActive";
        let unknown = "org.freedesktop.DBus.Error.UnknownObject";
        fake.world().stop_error = Some(denied);
        join(fake::PASSWORD);
        until!(Update::Snapshot(seen) if seen.current.as_ref().is_some_and(|current| {
            current.network.key == harbor && current.phase == Phase::Joining
        }));
        send(Command::Leave);
        until!(Update::Refused(Failure::Disconnect));
        until!(Update::Snapshot(seen) if seen.current.as_ref().is_some_and(|current| {
            current.network.key == harbor && current.phase == Phase::Connected
        }));
        send(Command::Leave);
        until!(Update::Snapshot(seen) if seen.link == Link::Offline);
        // The attempt has ended, but its last signal has yet to arrive.
        // The next network must still get its turn.
        for error in [gone, unknown] {
            join(fake::PASSWORD);
            until!(Update::Snapshot(seen) if seen.current.as_ref().is_some_and(|current| {
                current.network.key == harbor && current.phase == Phase::Joining
            }));
            fake.world().stop_error = Some(error);
            send(Command::Join(find("Maple House"), None));
            until!(Update::Joined(key) if key == find("Maple House"));
            fake.world().stop_error = Some(inactive);
            send(Command::Leave);
            until!(Update::Snapshot(seen) if seen.link == Link::Offline);
        }
        send(Command::Join(find("Gone"), None));
        until!(Update::Failed(_, Failure::Range));
        send(Command::Power(false));
        until!(Update::Snapshot(seen) if seen.radio == Radio::Off);
        fake.stop().await;
        until!(Update::Snapshot(seen) if seen.link == Link::Unknown);
        let mut log = std::mem::take(&mut fake.world().log);
        log.retain(|line| line != "search" && line != "disconnect");
        let added = |name: &str, lock: &str| {
            format!(
                "add {name} lock={lock} for=user:ann: address=stable-ssid hostname=0/0 volatile"
            )
        };
        assert_eq!(
            log,
            [
                added("Harbor-5G", "sae"),
                added("Harbor-5G", "sae"),
                "keep 1".into(),
                // The older entry goes once the new password has worked.
                "delete".into(),
                added("Printer Room", "wpa-psk"),
                "activate Maple House".into(),
                added("Harbor-5G", "sae"),
                format!("stop {denied}"),
                added("Harbor-5G", "sae"),
                format!("stop {gone}"),
                "activate Maple House".into(),
                format!("stop {inactive}"),
                added("Harbor-5G", "sae"),
                format!("stop {unknown}"),
                "activate Maple House".into(),
                format!("stop {inactive}"),
                "set WirelessEnabled false".into(),
            ]
        );
    };
    tokio::select! {
        gone = service::run(Builder::address(address.as_str()), account, &mut open, &mut commands, &mut output) => panic!("stopped: {gone}"),
        result = tokio::time::timeout(Duration::from_secs(20), verify) => result.unwrap(),
    }
}
