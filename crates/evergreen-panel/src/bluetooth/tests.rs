// SPDX-License-Identifier: GPL-3.0-or-later
use super::{state::snapshot, *};
use crate::status::tests::private_bus;
use fake::{Fake, World, adapter, device, home};
use iced::futures::{StreamExt, channel::mpsc};
use std::collections::HashSet;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use zbus::connection::Builder;

#[allow(dead_code)]
#[path = "../../examples/fake-bluetooth.rs"]
mod fake;

const DEVICE: &str = state::DEVICE;

fn look(world: &World, searching: bool) -> Snapshot {
    snapshot(&world.objects, searching, &mut HashSet::new())
}
fn names(devices: &[Device]) -> Vec<&str> {
    devices.iter().map(|device| device.name.as_str()).collect()
}

#[test]
fn known_devices_and_new_ones_with_a_name_are_listed() {
    let mut world = home();
    let seen = look(&world, false);
    assert_eq!(seen.radio, Radio::On);
    assert_eq!(
        names(&seen.known),
        ["Attic Speaker", "Studio Headphones", "Travel Mouse"]
    );
    assert!(seen.known[1].connected);
    assert_eq!(seen.known[1].battery, Some(80));
    // An old battery level says nothing about a device that is off.
    world.connect(&device(1), false);
    assert_eq!(look(&world, false).known[1].battery, None);
    for (number, name, strength) in [(9, "Near", -40_i16), (10, "Far", -80), (11, "", -30)] {
        world.add(number, name, "phone", false);
        world.set(&device(number), DEVICE, "RSSI", strength);
    }
    // This one was seen by an earlier search.
    world.add(12, "Gone", "phone", false);
    assert!(look(&world, false).nearby.is_empty());
    let mut found = HashSet::new();
    let seen = snapshot(&world.objects, true, &mut found);
    assert_eq!(names(&seen.nearby), ["Near", "Far"]);
    // The end of the search takes the strength away, not the devices.
    world.set(&device(9), DEVICE, "RSSI", "none");
    assert_eq!(snapshot(&world.objects, false, &mut found).nearby.len(), 2);
    // Pairing connects it before it is paired. It stays where it is.
    world.connect(&device(9), true);
    let seen = snapshot(&world.objects, false, &mut found);
    assert_eq!((seen.known.len(), seen.nearby.len()), (3, 2));
    world.set(&device(9), DEVICE, "Paired", true);
    let seen = snapshot(&world.objects, false, &mut found);
    assert_eq!((seen.known.len(), seen.nearby.len()), (4, 1));
    // A name cannot turn the row around or add a line.
    world.set(&device(2), DEVICE, "Alias", "A\u{202e}\nB");
    assert!(names(&look(&world, false).known).contains(&"AB"));
    world.set(&device(2), DEVICE, "Adapter", device(1));
    assert!(!names(&look(&world, false).known).contains(&"AB"));
    world.power(false);
    assert_eq!(look(&world, false).radio, Radio::Off);
    world.objects.remove(&adapter());
    assert_eq!(look(&world, false), Snapshot::default());
}

struct Desk {
    world: World,
    list: Bluetooth,
    commands: UnboundedReceiver<Command>,
    found: HashSet<OwnedObjectPath>,
}

impl Desk {
    fn new(world: World, keyboard: bool) -> Self {
        let (sender, commands) = unbounded_channel();
        let mut desk = Self {
            world,
            list: Bluetooth::default(),
            commands,
            found: HashSet::new(),
        };
        desk.list.update(Update::Ready(sender));
        desk.sync(false);
        desk.list.open(keyboard, 800);
        assert!(matches!(desk.next(), Some(Command::Watch(true))));
        desk
    }
    fn sync(&mut self, searching: bool) {
        let snapshot = snapshot(&self.world.objects, searching, &mut self.found);
        self.list.update(Update::Snapshot(snapshot));
    }
    fn find(&mut self, number: u8, name: &str) -> OwnedObjectPath {
        self.world.add(number, name, "", false);
        self.world.set(&device(number), DEVICE, "RSSI", -50_i16);
        self.sync(true);
        device(number)
    }
    fn next(&mut self) -> Option<Command> {
        self.commands.try_recv().ok()
    }
    fn focus(&self) -> Option<Part> {
        self.list.list.as_ref().unwrap().focus.clone()
    }
    fn rows(&self) -> Vec<&str> {
        let (known, nearby) = self.list.devices();
        let devices = known.into_iter().chain(nearby);
        devices.map(|device| device.name.as_str()).collect()
    }
    fn look(&self, path: &OwnedObjectPath) -> Look {
        self.list.look(self.list.device(path).unwrap())
    }
    fn key(&mut self, key: Named) {
        self.list.key(key, Instant::now());
    }
    /// Press once the rows have rested.
    fn press(&mut self, part: Part) {
        self.list.press(part, Instant::now() + SETTLE);
    }
}

#[test]
fn a_press_connects_disconnects_and_cancels() {
    let mut desk = Desk::new(home(), false);
    // What is in use comes first, and stays there.
    assert_eq!(
        desk.rows(),
        ["Studio Headphones", "Attic Speaker", "Travel Mouse"]
    );
    let (phones, mouse) = (device(1), device(2));
    desk.press(Part::Leave(phones.clone()));
    assert!(matches!(desk.next(), Some(Command::Disconnect(path)) if path == phones));
    desk.press(Part::Leave(phones.clone()));
    assert!(desk.next().is_none(), "it is already leaving");
    desk.world.connect(&phones, false);
    desk.sync(false);
    desk.list.update(Update::Done(phones.clone(), Ok(())));
    assert_eq!(desk.look(&phones), Look::Idle);
    assert_eq!(desk.rows()[0], "Studio Headphones");

    desk.press(Part::Device(mouse.clone()));
    assert!(matches!(desk.next(), Some(Command::Connect(path)) if path == mouse));
    assert_eq!(desk.look(&mouse), Look::Busy);
    desk.press(Part::Device(mouse.clone()));
    assert!(desk.next().is_none());
    desk.press(Part::Leave(mouse.clone()));
    assert!(matches!(desk.next(), Some(Command::Cancel(path)) if path == mouse));
    desk.list
        .update(Update::Done(mouse.clone(), Err(Failure::Cancelled)));
    assert!(desk.list.failure.is_none());
    let before = desk.list.fitting();
    desk.press(Part::Device(mouse.clone()));
    desk.list
        .update(Update::Done(mouse.clone(), Err(Failure::Away)));
    assert!(desk.list.fitting() > before, "a line for the reason");
    // A row that has just moved does not take a click meant for another.
    desk.next();
    desk.list.press(Part::Device(mouse.clone()), Instant::now());
    assert!(desk.next().is_none());

    desk.press(Part::Switch);
    assert!(matches!(desk.next(), Some(Command::Power(false))));
    assert_eq!(desk.list.parts(), [Part::Switch]);
    desk.list.update(Update::Stuck);
    assert!(desk.list.on());
}

#[test]
fn forgetting_asks_first() {
    let mut desk = Desk::new(home(), true);
    let mouse = device(2);
    // The keyboard starts with the first device, not with the switch.
    assert_eq!(desk.focus(), Some(Part::Leave(device(1))));
    desk.key(Named::ArrowDown);
    desk.key(Named::ArrowDown);
    assert_eq!(desk.focus(), Some(Part::Device(mouse.clone())));
    desk.key(Named::Delete);
    assert_eq!(desk.focus(), Some(Part::Keep(mouse.clone())));
    assert_eq!(desk.look(&mouse), Look::Forgetting);
    assert!(!desk.list.escape(), "Escape only answers the question");
    assert_eq!(desk.focus(), Some(Part::Device(mouse.clone())));
    desk.list.tab(false);
    desk.key(Named::Enter);
    desk.list.tab(false);
    assert_eq!(desk.focus(), Some(Part::Forget(mouse.clone())));
    assert!(desk.next().is_none());
    desk.key(Named::Enter);
    assert!(matches!(desk.next(), Some(Command::Forget(path)) if path == mouse));
    desk.world.objects.remove(&mouse);
    desk.sync(false);
    desk.list.update(Update::Done(mouse, Ok(())));
    assert_eq!(desk.rows(), ["Studio Headphones", "Attic Speaker"]);
    assert_eq!(desk.focus(), None);
    assert!(desk.list.escape());
}

#[test]
fn an_empty_list_looks_around_once() {
    let mut world = World::default();
    world.power(true);
    let mut desk = Desk::new(world, false);
    assert!(matches!(desk.next(), Some(Command::Search)));
    desk.sync(true);
    desk.sync(false);
    assert!(desk.next().is_none(), "the next search is a choice");
    desk.press(Part::Search);
    assert!(matches!(desk.next(), Some(Command::Search)));
    // With known devices there is no search until someone asks for it.
    let mut desk = Desk::new(home(), false);
    desk.sync(false);
    assert!(desk.next().is_none());
    desk.press(Part::Search);
    assert!(matches!(desk.next(), Some(Command::Search)));
    desk.press(Part::Search);
    assert!(desk.next().is_none(), "it is already looking");
    // The arrows go on from there, and do not start again at the top.
    let near = desk.find(9, "Near");
    desk.key(Named::End);
    desk.key(Named::ArrowUp);
    assert_eq!(desk.focus(), Some(Part::Search));
    desk.key(Named::ArrowDown);
    assert_eq!(desk.focus(), Some(Part::Device(near)));
}

#[test]
fn both_sides_have_to_show_the_same_number() {
    let mut desk = Desk::new(home(), true);
    let phone = desk.find(5, "Phone");
    desk.press(Part::Device(phone.clone()));
    assert!(matches!(desk.next(), Some(Command::Pair(path)) if path == phone));
    // BlueZ may drop the device while it is being paired.
    desk.world.objects.remove(&phone);
    desk.sync(false);
    assert_eq!(desk.look(&phone), Look::Busy);
    let ask = Update::Question(phone.clone(), Question::Same(42));
    desk.list.update(ask.clone());
    assert_eq!(desk.look(&phone), Look::Asking);
    // The question has just appeared under a second Enter.
    desk.key(Named::End);
    assert_eq!(desk.focus(), Some(Part::Leave(phone.clone())));
    desk.list.tab(false);
    assert_eq!(desk.focus(), Some(Part::Agree(phone.clone())));
    desk.key(Named::Enter);
    assert!(desk.next().is_none());
    desk.list.key(Named::Enter, Instant::now() + SETTLE);
    assert!(matches!(desk.next(), Some(Command::Agree(path)) if path == phone));
    desk.list.update(ask.clone());
    desk.press(Part::Agree(phone.clone()));
    assert!(matches!(desk.next(), Some(Command::Agree(path)) if path == phone));
    assert_eq!(desk.look(&phone), Look::Busy);
    desk.list.update(ask);
    assert!(!desk.list.escape());
    assert!(matches!(desk.next(), Some(Command::Cancel(path)) if path == phone));
    desk.list
        .update(Update::Done(phone.clone(), Err(Failure::Cancelled)));
    assert!(desk.list.device(&phone).is_none());
    // A question about something else changes nothing.
    let other = Update::Question(device(2), Question::Same(1));
    desk.list.update(other);
    assert_eq!(desk.look(&device(2)), Look::Idle);
}

#[test]
fn a_paired_device_is_no_longer_asked_about() {
    let mut desk = Desk::new(home(), true);
    let keys = desk.find(5, "Keys");
    desk.key(Named::End);
    desk.key(Named::Enter);
    assert!(matches!(desk.next(), Some(Command::Pair(path)) if path == keys));
    let code = "031415".to_owned();
    let ask = Update::Question(keys.clone(), Question::Type { code, typed: 0 });
    desk.list.update(ask);
    assert_eq!(desk.look(&keys), Look::Asking);
    assert_eq!(desk.focus(), Some(Part::Leave(keys.clone())));
    // Paired, and still connecting.
    desk.world.set(&keys, DEVICE, "Paired", true);
    desk.sync(false);
    assert_eq!(desk.look(&keys), Look::Busy);
    desk.key(Named::Enter);
    assert!(desk.list.escape());
    assert!(desk.next().is_none());
    // It can still be cancelled on purpose.
    desk.press(Part::Leave(keys.clone()));
    assert!(matches!(desk.next(), Some(Command::Cancel(path)) if path == keys));
}

#[test]
fn a_long_list_scrolls_to_the_selection() {
    let mut desk = Desk::new(home(), true);
    for number in 10..24 {
        desk.world
            .add(number, &format!("Device {number}"), "", true);
    }
    desk.sync(false);
    let room = desk.list.room();
    let last = |list: &Bluetooth| {
        let (_, top, height) = list.list.as_ref().unwrap().tops.last().unwrap().clone();
        top + height
    };
    assert!(last(&desk.list) > room);
    desk.key(Named::End);
    assert_eq!(desk.focus(), Some(Part::Search));
    let _ = desk.list.fit(window::Id::unique());
    let offset = desk.list.list.as_ref().unwrap().offset;
    assert_eq!(offset, (last(&desk.list) - room) as f32);
    desk.key(Named::Home);
    let _ = desk.list.fit(window::Id::unique());
    desk.key(Named::ArrowDown);
    let _ = desk.list.fit(window::Id::unique());
    assert_eq!(desk.list.list.as_ref().unwrap().offset, 0.);
}

#[test]
#[ignore = "requires dbus-daemon"]
fn devices_are_paired_connected_and_forgotten() {
    let (_bus, address) = private_bus();
    let folder = tempfile::tempdir().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let connect = || Builder::address(address.as_str());
        let conn = connect().build().await.unwrap();
        let fake = Fake::start(conn, home(), Duration::from_millis(30)).await;
        let (sender, mut commands) = unbounded_channel();
        let (mut output, mut updates) = mpsc::channel(64);
        // Never the radio of this computer.
        let rfkill = radio::Rfkill {
            switches: folder.path().into(),
            device: folder.path().join("none"),
        };
        let worker = async {
            let mut open = false;
            service::run(connect(), rfkill, &mut open, &mut commands, &mut output).await
        };
        let send = |command| sender.send(command).unwrap();
        let desk = async {
            let Some(Update::Snapshot(mut last)) = updates.next().await else {
                panic!("no answer")
            };
            assert_eq!(last.known.len(), 3);
            let mut questions = Vec::new();
            // The result of the next request, with what was asked before it.
            let mut done = async |questions: &mut Vec<Question>, last: &mut Snapshot| loop {
                match updates.next().await.unwrap() {
                    Update::Snapshot(snapshot) => *last = snapshot,
                    Update::Question(path, question) => {
                        if question == Question::Same(246_802) {
                            sender.send(Command::Agree(path)).unwrap();
                        }
                        questions.push(question);
                    }
                    Update::Done(path, result) => return (path, result),
                    Update::Ready(_) | Update::Stuck => panic!("unexpected"),
                }
            };
            send(Command::Watch(true));
            send(Command::Search);
            tokio::time::sleep(Duration::from_millis(400)).await;
            // A keyboard types the code that is shown here.
            send(Command::Pair(device(4)));
            assert_eq!(done(&mut questions, &mut last).await, (device(4), Ok(())));
            let code = |typed| Question::Type {
                code: "031415".into(),
                typed,
            };
            assert_eq!(questions, (0..=6).map(code).collect::<Vec<_>>());
            assert_eq!(
                last.known.iter().filter(|device| device.connected).count(),
                2
            );
            assert!(last.known.iter().any(|device| device.name == "Keys Mini"));
            // A phone compares numbers, and offers nothing to connect to.
            questions.clear();
            send(Command::Pair(device(5)));
            assert_eq!(done(&mut questions, &mut last).await, (device(5), Ok(())));
            assert_eq!(questions, [Question::Same(246_802)]);
            questions.clear();
            // It gives a wrong answer, then one is stopped here.
            send(Command::Pair(device(7)));
            let failed = done(&mut questions, &mut last).await;
            assert_eq!(failed, (device(7), Err(Failure::Keys)));
            send(Command::Pair(device(6)));
            tokio::time::sleep(Duration::from_millis(10)).await;
            send(Command::Cancel(device(6)));
            let stopped = done(&mut questions, &mut last).await;
            assert_eq!(stopped, (device(6), Err(Failure::Cancelled)));
            send(Command::Connect(device(3)));
            let away = done(&mut questions, &mut last).await;
            assert_eq!(away, (device(3), Err(Failure::Away)));
            send(Command::Forget(device(3)));
            assert_eq!(done(&mut questions, &mut last).await, (device(3), Ok(())));
            assert!(!names(&last.known).contains(&"Attic Speaker"));
            assert!(questions.is_empty());
            // Nobody may ask about a device that was not chosen here, and only
            // BlueZ may ask at all.
            assert!(!fake.ask("RequestConfirmation", &(device(2), 1_u32)).await);
            assert!(!fake.ask("AuthorizeService", &(device(2), "110b")).await);
            send(Command::Pair(device(6)));
            tokio::time::sleep(Duration::from_millis(10)).await;
            let stranger = connect().build().await.unwrap();
            let agent = fake.agent().unwrap();
            let asked = stranger
                .call_method(
                    Some(agent.as_str()),
                    agent::PATH,
                    Some("org.bluez.Agent1"),
                    "RequestAuthorization",
                    &(device(6),),
                )
                .await;
            assert!(asked.is_err());
            assert_eq!(done(&mut questions, &mut last).await, (device(6), Ok(())));
            // The mouse is switched on.
            fake.change(|world| world.connect(&device(2), true)).await;
            loop {
                let Update::Snapshot(snapshot) = updates.next().await.unwrap() else {
                    panic!("unexpected")
                };
                let mouse = |device: &&Device| device.name == "Travel Mouse";
                if snapshot.known.iter().find(mouse).unwrap().connected {
                    break;
                }
            }
            send(Command::Power(false));
            while last.radio != Radio::Off {
                let Update::Snapshot(snapshot) = updates.next().await.unwrap() else {
                    continue;
                };
                last = snapshot;
            }
            fake.stop().await;
            while last != Snapshot::default() {
                if let Update::Snapshot(snapshot) = updates.next().await.unwrap() {
                    last = snapshot;
                }
            }
        };
        tokio::select! {
            _ = worker => panic!("the worker stopped"),
            result = tokio::time::timeout(Duration::from_secs(20), desk) => result.unwrap(),
        }
        let log = fake.world().log.clone();
        let count = |line: &str| log.iter().filter(|entry| *entry == line).count();
        assert_eq!(log[..3], ["search", "stop search", "agent DisplayYesNo"]);
        assert_eq!(count("set Trusted true Keys Mini"), 1);
        assert_eq!(count("CancelPairing Garden Speaker"), 1);
        assert_eq!(count("remove Attic Speaker"), 1);
    });
}
