// SPDX-License-Identifier: GPL-3.0-or-later
//! Trial indicators and output controls. Disposable sessions never connect to the host bus.
use crate::{
    Message,
    battery::{Battery, Meter},
    objects::Properties,
};
use evergreen_panel::audio;
use iced::{
    Task,
    futures::{FutureExt, SinkExt, StreamExt, channel::mpsc::Sender, stream::select_all},
};
use std::time::Duration;
use tokio::time::{sleep, timeout};
use zbus::{Connection, MessageStream, OwnedVariant, connection::Builder};

const UP: &str = "org.freedesktop.UPower";
const POWER: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const DISPLAY: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const DEADLINE: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// An error if the service does not answer or makes no sense.
    Battery(Result<Option<Battery>, ()>),
    Audio(audio::Snapshot),
}

#[derive(Default)]
pub struct Status {
    pub battery: Meter,
    pub audio: Option<audio::Snapshot>,
}

impl Status {
    pub fn update(&mut self, update: Update) {
        match update {
            Update::Battery(reading) => self.battery.update(reading),
            Update::Audio(reading) => self.audio = Some(reading),
        }
    }
}

async fn ask<B, T>(conn: &Connection, path: &str, method: &str, body: &B) -> Option<T>
where
    B: serde::Serialize + zbus::DynamicType + Sync,
    T: zbus::Type + serde::de::DeserializeOwned,
{
    let reply = conn
        .call_method(
            Some(UP),
            path,
            Some("org.freedesktop.DBus.Properties"),
            method,
            body,
        )
        .await
        .ok()?;
    reply.body().deserialize().ok()
}

async fn read(conn: &Connection) -> Result<Option<Battery>, ()> {
    let device: Properties = ask(conn, DISPLAY, "GetAll", &(DEVICE,)).await.ok_or(())?;
    let source: OwnedVariant = ask(conn, POWER, "Get", &(UP, "OnBattery"))
        .await
        .ok_or(())?;
    Battery::read(bool::try_from(source).map_err(|_| ())?, &device)
}

async fn watch(builder: Builder<'_>, output: &mut Sender<Update>) -> zbus::Result<()> {
    // Subscribe before reading. Signals only invalidate a snapshot. Always
    // re-read the named service, including after a change of owner.
    let (conn, mut changes) = timeout(DEADLINE, async {
        let conn = builder.method_timeout(DEADLINE).build().await?;
        let owner = format!("type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{UP}'");
        let mut streams = vec![MessageStream::for_match_rule(owner.as_str(), &conn, None).await?];
        for path in [POWER, DISPLAY] {
            let change = format!("type='signal',sender='{UP}',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path='{path}'");
            streams.push(MessageStream::for_match_rule(change.as_str(), &conn, None).await?);
        }
        zbus::Result::Ok((conn, select_all(streams)))
    })
    .await
    .map_err(|_| zbus::Error::Failure("Status bus timeout".into()))??;
    let mut last = None;
    loop {
        let reading = timeout(DEADLINE, read(&conn)).await.unwrap_or(Err(()));
        let retry = reading.is_err();
        let update = Update::Battery(reading);
        if last.as_ref() != Some(&update) {
            if output.send(update.clone()).await.is_err() {
                return Ok(());
            }
            last = Some(update);
        }
        tokio::select! {
            msg = changes.next() => {
                msg.ok_or_else(|| zbus::Error::Failure("Status bus closed".into()))??;
                // Fold a burst into the next read without starving it.
                for _ in 0..32 {
                    let Some(Some(msg)) = changes.next().now_or_never() else { break };
                    msg?;
                }
            }
            _ = sleep(Duration::from_secs(30)), if retry => {}
        }
    }
}

pub fn start(enabled: bool) -> Task<Message> {
    if !enabled {
        return Task::none();
    }
    let power = Task::run(
        iced::stream::channel(1, async move |mut output| {
            loop {
                if watch(Builder::system(), &mut output).await.is_ok()
                    || output.send(Update::Battery(Err(()))).await.is_err()
                {
                    return;
                }
                sleep(Duration::from_secs(5)).await;
            }
        }),
        Message::Status,
    );
    let audio = Task::run(audio::observe(), |reading| {
        Message::Status(Update::Audio(reading))
    });
    Task::batch([power, audio])
}

#[cfg(test)]
pub mod tests;
