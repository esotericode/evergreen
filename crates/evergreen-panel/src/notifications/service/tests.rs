// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::status::tests::private_bus;
use iced::futures::channel::mpsc::channel;
use zbus::{Connection, Variant};

type Structure = (i32, i32, i32, bool, i32, i32, Vec<u8>);

async fn send(
    client: &Connection,
    replaces: u32,
    summary: &str,
    actions: &[&str],
    hints: HashMap<&str, Variant<'_>>,
) -> u32 {
    let args = (
        "Mail",
        replaces,
        "/tmp/face.png",
        summary,
        "<b>Ready</b> <img alt='2 > 1 &amp; 4 > 3'/>",
        actions,
        hints,
        -1i32,
    );
    let reply = client
        .call_method(Some(NAME), PATH, Some(NAME), "Notify", &args)
        .await
        .unwrap();
    reply.body().deserialize().unwrap()
}

#[tokio::test]
#[ignore = "requires a private dbus-daemon"]
async fn senders_get_ids_answers_and_one_closing_signal() {
    let (_bus, address) = private_bus();
    let (mut output, mut changes) = channel(8);
    let server = tokio::spawn({
        let address = address.clone();
        async move { run(&address, &mut output).await }
    });
    let Some(Change::Connected(commands)) = changes.next().await else {
        panic!("commands come first");
    };
    let client = zbus::connection::Builder::address(address.as_str())
        .build()
        .await
        .unwrap();
    while client
        .call_method(Some(NAME), PATH, Some(NAME), "GetCapabilities", &())
        .await
        .is_err()
    {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let mut signals = MessageStream::for_match_rule(
        "type='signal',interface='org.freedesktop.Notifications'",
        &client,
        None,
    )
    .await
    .unwrap();
    let mut card = async || match changes.next().await {
        Some(Change::Show(card)) => *card,
        other => panic!("expected a card, not {other:?}"),
    };

    let pixels: Structure = (1, 1, 4, true, 8, 4, vec![1, 2, 3, 4]);
    let hints = HashMap::from([
        ("urgency", Variant::from(2u8)),
        ("image-data", Variant::from(pixels)),
        ("desktop-entry", Variant::from("mail")),
        ("x-vendor", Variant::from(vec!["ignored"])),
    ]);
    let actions = ["default", "", "reply", "Reply", "odd"];
    let first = send(&client, 77, "One", &actions, hints).await;
    let shown = card().await;
    assert_eq!((shown.id, shown.urgent, shown.stay), (first, true, None));
    assert_eq!(shown.body.0, "Ready 2 > 1 & 4 > 3");
    assert!(shown.icon.is_some() && shown.opens && first != 77);
    assert_eq!(shown.choices, [("reply".into(), "Reply".into())]);
    assert_eq!(shown.entry.as_deref(), Some("mail"));

    // A supplied path is never opened, and a replacement keeps its ID.
    assert_eq!(
        send(&client, first, "Two", &[], HashMap::new()).await,
        first
    );
    let shown = card().await;
    assert!(shown.icon.is_none() && !shown.opens && shown.title.0 == "Two");
    let second = send(&client, 0, "Three", &["go", "Go"], HashMap::new()).await;
    assert_ne!(second, first);
    card().await;

    let mut signal = async || {
        let msg = signals.next().await.unwrap().unwrap();
        let name = msg.header().member().unwrap().to_string();
        let body = msg.body();
        match name.as_str() {
            "NotificationClosed" => {
                let (id, reason): (u32, u32) = body.deserialize().unwrap();
                (id, reason.to_string())
            }
            _ => body.deserialize::<(u32, String)>().unwrap(),
        }
    };
    commands
        .send(Command::Chosen(second, "go".into(), true))
        .unwrap();
    commands
        .send(Command::Chosen(second, "go".into(), false))
        .unwrap();
    commands
        .send(Command::Closed(second, Reason::Expired))
        .unwrap();
    assert_eq!(signal().await, (second, "go".into()));
    assert_eq!(signal().await, (second, "go".into()));
    assert_eq!(signal().await, (second, "2".into()));
    let close = async |id: u32| {
        client
            .call_method(Some(NAME), PATH, Some(NAME), "CloseNotification", &(id,))
            .await
    };
    close(first).await.unwrap();
    assert!(matches!(changes.next().await, Some(Change::Withdraw(id)) if id == first));
    assert_eq!(signal().await, (first, "3".into()));
    assert!(close(first).await.is_err());

    // Without its sender, nobody would receive an answer.
    let guest = zbus::connection::Builder::address(address.as_str())
        .build()
        .await
        .unwrap();
    let third = send(&guest, 0, "Four", &["go", "Go"], HashMap::new()).await;
    assert!(matches!(changes.next().await, Some(Change::Show(_))));
    guest.close().await.unwrap();
    assert!(matches!(changes.next().await, Some(Change::Orphaned(ids)) if ids == [third]));
    server.abort();
}
