// SPDX-License-Identifier: GPL-3.0-or-later
//! Send media keys to the player that played last, through MPRIS. Browsers and
//! music players offer it on the session bus. Titles are never read.
use crate::Message;
use evergreen_state::SpecialKey;
use iced::{
    Task,
    futures::{
        SinkExt, StreamExt,
        channel::mpsc::{Receiver, Sender, channel},
        future::join_all,
    },
};
use std::{collections::HashMap, time::Duration};
use tokio::time::{sleep, timeout};
use zbus::{Connection, MessageStream, OwnedVariant, Variant, connection::Builder};

const BUS: &str = "org.freedesktop.DBus";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const PREFIX: &str = "org.mpris.MediaPlayer2.";
/// It repeats another player under a second name.
const PROXY: &str = "org.mpris.MediaPlayer2.playerctld";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
/// One player that hangs must not hold up the others.
const PATIENCE: Duration = Duration::from_millis(400);

#[derive(Clone, Debug)]
pub enum Event {
    Ready(Sender<SpecialKey>),
    Notice(&'static str),
}

/// The way to the players, once there is one.
#[derive(Default)]
pub struct Media(Option<Sender<SpecialKey>>);

impl Media {
    pub fn update(&mut self, event: Event) -> Option<&'static str> {
        match event {
            Event::Ready(sender) => self.0 = Some(sender),
            Event::Notice(words) => return Some(words),
        }
        None
    }

    pub fn press(&mut self, key: SpecialKey) -> bool {
        self.0
            .as_mut()
            .is_some_and(|sender| sender.try_send(key).is_ok())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Playing,
    Paused,
    Stopped,
}

impl Status {
    fn new(text: &str) -> Self {
        match text {
            "Playing" => Self::Playing,
            "Paused" => Self::Paused,
            _ => Self::Stopped,
        }
    }
}

struct Player {
    owner: String,
    status: Status,
}

/// What plays now comes first, then the one that played last.
fn choose<'a>(players: &'a [Player], last: Option<&str>) -> Option<&'a Player> {
    players.iter().min_by_key(|player| {
        let earlier = Some(player.owner.as_str()) != last;
        match player.status {
            Status::Playing => (0, earlier),
            _ if !earlier => (1, false),
            Status::Paused => (2, false),
            Status::Stopped => (3, false),
        }
    })
}

fn method(key: SpecialKey) -> Option<&'static str> {
    Some(match key {
        SpecialKey::Play => "PlayPause",
        SpecialKey::Pause => "Pause",
        SpecialKey::Stop => "Stop",
        SpecialKey::Next => "Next",
        SpecialKey::Previous => "Previous",
        _ => return None,
    })
}

async fn players(conn: &Connection) -> zbus::Result<Vec<Player>> {
    let reply = conn
        .call_method(
            Some(BUS),
            "/org/freedesktop/DBus",
            Some(BUS),
            "ListNames",
            &(),
        )
        .await?;
    let names: Vec<String> = reply.body().deserialize()?;
    let found = names
        .into_iter()
        .filter(|name| name.starts_with(PREFIX) && name != PROXY);
    let ask = found.map(|name| async move {
        let status = conn.call_method(
            Some(name.as_str()),
            PATH,
            Some(PROPERTIES),
            "Get",
            &(PLAYER, "PlaybackStatus"),
        );
        let reply = timeout(PATIENCE, status).await.ok()?.ok()?;
        let owner = reply.header().sender()?.to_string();
        let value: OwnedVariant = reply.body().deserialize().ok()?;
        let status = Status::new(value.downcast_ref::<&str>().ok()?);
        Some(Player { owner, status })
    });
    Ok(join_all(ask).await.into_iter().flatten().collect())
}

/// Runs until the bus goes away, or the panel.
async fn run(
    builder: Builder<'_>,
    keys: &mut Receiver<SpecialKey>,
    output: &mut Sender<Event>,
) -> zbus::Result<()> {
    let conn = builder.build().await?;
    let rule = format!(
        "type='signal',interface='{PROPERTIES}',member='PropertiesChanged',path='{PATH}',arg0='{PLAYER}'"
    );
    let mut changes = MessageStream::for_match_rule(rule.as_str(), &conn, None).await?;
    let mut last: Option<String> = None;
    loop {
        tokio::select! {
            change = changes.next() => {
                let Some(change) = change else {
                    return Err(zbus::Error::Failure("Media bus closed".into()));
                };
                let change = change?;
                let body = change.body();
                let playing = body
                    .deserialize::<(&str, HashMap<&str, Variant<'_>>, Vec<&str>)>()
                    .is_ok_and(|(_, values, _)| {
                        let status = values.get("PlaybackStatus");
                        status.is_some_and(|v| v.downcast_ref::<&str>() == Ok("Playing"))
                    });
                if playing {
                    last = change.header().sender().map(ToString::to_string);
                }
            }
            key = keys.next() => {
                let Some(key) = key else { return Ok(()) };
                let Some(method) = method(key) else { continue };
                let players = players(&conn).await?;
                let notice = if let Some(player) = choose(&players, last.as_deref()) {
                    let name = Some(player.owner.as_str());
                    let call = conn.call_method(name, PATH, Some(PLAYER), method, &());
                    last = Some(player.owner.clone());
                    // A late reply can still mean success. Never send the key twice.
                    match timeout(PATIENCE, call).await {
                        Ok(Ok(_)) => continue,
                        Ok(Err(_)) => "Player command failed",
                        Err(_) => "No reply from player",
                    }
                } else {
                    "Nothing to play"
                };
                if output.send(Event::Notice(notice)).await.is_err() {
                    return Ok(());
                }
            }
        }
    }
}

pub fn start(enabled: bool) -> Task<Message> {
    if !enabled {
        return Task::none();
    }
    Task::run(
        iced::stream::channel(1, async |mut output| {
            let (sender, mut keys) = channel(4);
            if output.send(Event::Ready(sender)).await.is_err() {
                return;
            }
            while run(Builder::session(), &mut keys, &mut output)
                .await
                .is_err()
            {
                sleep(Duration::from_secs(5)).await;
                // Nobody waits for a key from before the interruption.
                while keys.try_recv().is_ok() {}
            }
        }),
        Message::Media,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_queue_reports_the_missed_key() {
        let (sender, mut keys) = channel(0);
        let mut media = Media(Some(sender));
        assert!(media.press(SpecialKey::Next));
        assert!(!media.press(SpecialKey::Previous));
        assert_eq!(keys.try_recv().unwrap(), SpecialKey::Next);
        assert!(keys.try_recv().is_err());
    }

    #[test]
    fn the_playing_player_wins_over_the_one_that_played_last() {
        use Status::*;
        for (states, last, expected) in [
            (&[][..], None, None),
            (&[Stopped], None, Some(0)),
            (&[Stopped, Paused], None, Some(1)),
            (&[Paused, Paused], Some(1), Some(1)),
            (&[Paused, Stopped], Some(1), Some(1)),
            (&[Paused, Playing], Some(0), Some(1)),
            (&[Playing, Playing], Some(1), Some(1)),
            // It is gone.
            (&[Stopped, Paused], Some(7), Some(1)),
        ] {
            let players: Vec<_> = states
                .iter()
                .enumerate()
                .map(|(i, &status)| Player {
                    owner: format!(":1.{i}"),
                    status,
                })
                .collect();
            let last = last.map(|i: usize| format!(":1.{i}"));
            let chosen = choose(&players, last.as_deref()).map(|p| p.owner.clone());
            assert_eq!(chosen, expected.map(|i| format!(":1.{i}")), "{states:?}");
        }
    }
}
