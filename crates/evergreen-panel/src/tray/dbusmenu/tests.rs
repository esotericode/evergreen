// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::status::tests::private_bus;
use iced::futures::channel::mpsc;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[test]
fn labels_drop_access_keys_and_stay_on_one_line() {
    for (given, shown) in [
        ("_Quit", "Quit"),
        ("Save _As…", "Save As…"),
        ("snake__case", "snake_case"),
        ("___x", "_x"),
        ("tail_", "tail"),
        (" two\nlines\t", "two lines"),
        ("\u{202e}drawkcab", "drawkcab"),
    ] {
        assert_eq!(label(given), shown);
    }
    assert_eq!(label(&"水".repeat(500)).chars().count(), MAX_LABEL);
}

type Values = HashMap<&'static str, Variant<'static>>;

fn node(id: i32, values: Values) -> OwnedVariant {
    Variant::from((id, values, Vec::<Variant<'_>>::new()))
        .try_to_owned()
        .unwrap()
}

fn named(id: i32, label: &'static str) -> OwnedVariant {
    node(id, [("label", label.into())].into())
}

fn command(id: i32, label: &str, enabled: bool, submenu: bool, mark: Mark) -> Entry {
    Entry::Command {
        id,
        label: label.into(),
        enabled,
        submenu,
        mark,
    }
}

#[test]
fn only_useful_entries_remain() {
    let separator = |id| node(id, [("type", "separator".into())].into());
    let rows = entries(vec![
        separator(1),
        named(2, "Open"),
        separator(3),
        separator(4),
        node(
            5,
            [("label", "Hidden".into()), ("visible", false.into())].into(),
        ),
        node(
            6,
            [
                ("label", "Mute".into()),
                ("toggle-type", "checkmark".into()),
                ("toggle-state", 1_i32.into()),
                ("enabled", false.into()),
            ]
            .into(),
        ),
        node(
            7,
            [
                ("label", "Away".into()),
                ("toggle-type", "radio".into()),
                ("toggle-state", (-1_i32).into()),
                ("children-display", "submenu".into()),
            ]
            .into(),
        ),
        named(8, ""),
        named(2, "Again"),
        named(0, "The menu itself"),
        Variant::from("not an entry").try_to_owned().unwrap(),
        separator(9),
    ]);
    assert_eq!(
        rows,
        [
            command(2, "Open", true, false, Mark::None),
            Entry::Separator,
            command(6, "Mute", false, false, Mark::Check(true)),
            command(7, "Away", true, true, Mark::Radio(false)),
        ]
    );
    let many = (1..=999).map(|id| named(id, "Row")).collect();
    assert_eq!(entries(many).len(), MAX_ROWS);
}

type Row = (i32, Values, Vec<OwnedVariant>);

struct Icon(&'static str);
#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Icon {
    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(self.0).unwrap()
    }
}

#[derive(Default)]
struct Fake {
    log: Arc<Mutex<Vec<String>>>,
    /// The submenu is only there until the application changes its menu.
    changed: bool,
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Fake {
    fn about_to_show(&self, id: i32) -> bool {
        self.log.lock().unwrap().push(format!("about {id}"));
        false
    }

    fn get_layout(
        &self,
        parent: i32,
        depth: i32,
        properties: Vec<String>,
    ) -> zbus::fdo::Result<(u32, Row)> {
        assert_eq!((depth, properties.len()), (1, WANTED.len()));
        let children = match (parent, self.changed) {
            (0, false) => vec![
                named(1, "Open"),
                node(
                    2,
                    [
                        ("label", "More".into()),
                        ("children-display", "submenu".into()),
                    ]
                    .into(),
                ),
            ],
            (0, true) => vec![named(3, "Quit")],
            (2, false) => vec![named(4, "Help")],
            _ => return Err(zbus::fdo::Error::InvalidArgs("gone".into())),
        };
        Ok((1, (parent, Values::new(), children)))
    }

    async fn event(
        &self,
        id: i32,
        event: &str,
        _data: Variant<'_>,
        _time: u32,
    ) -> zbus::fdo::Result<()> {
        self.log.lock().unwrap().push(format!("{event} {id}"));
        if event == "clicked" {
            match id {
                1 => return Err(zbus::fdo::Error::Failed("refused".into())),
                4 => sleep(DEADLINE * 2).await,
                5 => return Err(zbus::fdo::Error::NoReply("gone".into())),
                _ => {}
            }
        }
        Ok(())
    }

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

const PATH: &str = "/MenuBar";
const ITEM: &str = "/StatusNotifierItem";

#[tokio::test]
#[ignore = "requires a private dbus-daemon"]
async fn a_menu_follows_the_application_and_the_choice() {
    let (_bus, address) = private_bus();
    let client = || zbus::connection::Builder::address(address.as_str());
    let fake = Fake::default();
    let log = fake.log.clone();
    let app = client()
        .serve_at(PATH, fake)
        .serve_at(ITEM, Icon(PATH))
        .serve_at("/Plain", Icon("/NO_DBUSMENU"))
        .serve_at("/Broken", Icon("/Nothing"))
        .build()
        .await
        .unwrap();
    let host = client().build().await.unwrap();
    let item = |path| Item::new(app.unique_name().unwrap().as_str(), path);
    let start = |path| {
        let (requests, receiver) = tokio::sync::mpsc::channel(4);
        let (output, answers) = mpsc::channel(4);
        let task = tokio::spawn(serve(host.clone(), item(path), 7, receiver, output));
        (requests, answers, task)
    };
    let work = async {
        let (requests, mut answers, task) = start(ITEM);
        let mut next = async || match answers.next().await {
            Some(Change::Menu(7, answer)) => answer,
            other => panic!("unexpected {other:?}"),
        };
        let more = command(2, "More", true, true, Mark::None);
        let menu = vec![command(1, "Open", true, false, Mark::None), more];
        assert_eq!(next().await, Answer::Entries(0, menu));
        requests.send(Request::Show(2)).await.unwrap();
        let help = vec![command(4, "Help", true, false, Mark::None)];
        assert_eq!(next().await, Answer::Entries(2, help));
        // The submenu goes away while it is open.
        let menu = app
            .object_server()
            .interface::<_, Fake>(PATH)
            .await
            .unwrap();
        menu.get_mut().await.changed = true;
        for revision in 2..40 {
            Fake::layout_updated(menu.signal_emitter(), revision, 0)
                .await
                .unwrap();
        }
        assert_eq!(next().await, Answer::Gone);
        let quit = vec![command(3, "Quit", true, false, Mark::None)];
        assert_eq!(next().await, Answer::Entries(0, quit));
        requests.send(Request::Choose(3)).await.unwrap();
        task.await.unwrap();
        assert!(answers.next().await.is_none());
        let log = log.lock().unwrap();
        assert_eq!(
            log.join(", "),
            "about 0, opened 0, closed 0, about 2, opened 2, clicked 3, closed 0"
        );
    };
    timeout(Duration::from_secs(10), work).await.unwrap();
    // Only an explicit refusal is conclusive. A program may take its
    // time or even quit as a result of the click.
    for choice in [1, 4, 5] {
        let (requests, mut answers, task) = start(ITEM);
        assert!(matches!(answers.next().await, Some(Change::Menu(..))));
        requests.send(Request::Choose(choice)).await.unwrap();
        timeout(Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap();
        if choice == 1 {
            assert!(matches!(answers.next().await, Some(Change::ActionFailed)));
        }
        assert!(answers.next().await.is_none());
    }
    // This icon has nothing to activate. Nobody is at the second address.
    use crate::tray::host::activate;
    assert_eq!(activate(host.clone(), item(ITEM)).await, Some(1));
    assert_eq!(
        activate(host.clone(), Item::new(":1.999", ITEM)).await,
        None
    );
    for (path, expected) in [("/Plain", Answer::NoMenu), ("/Broken", Answer::Silent)] {
        let (_requests, mut answers, _task) = start(path);
        let answer = timeout(Duration::from_secs(3), answers.next())
            .await
            .unwrap();
        assert!(matches!(answer, Some(Change::Menu(7, answer)) if answer == expected));
    }
}
