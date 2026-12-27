// SPDX-License-Identifier: GPL-3.0-or-later
//! Trial indicators and output controls. Disposable sessions never connect to the host bus.
use crate::{
    Message,
    battery::{Alarm, Battery, Ending, Gadget, Gadgets, Meter},
    notifications::Change,
    objects::Properties,
};
use evergreen_panel::audio;
use iced::{
    Task,
    futures::{FutureExt, SinkExt, StreamExt, channel::mpsc::Sender, stream::select_all},
};
use std::time::Duration;
use tokio::time::{sleep, timeout};
use zbus::{Connection, MessageStream, OwnedObjectPath, OwnedVariant, connection::Builder};

const UP: &str = "org.freedesktop.UPower";
const POWER: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const DISPLAY: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const DEADLINE: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// An error if the service does not answer or makes no sense.
    Battery(Result<Option<Battery>, ()>),
    /// Everything wireless with a battery of its own.
    Gadgets(Vec<Gadget>),
    Audio(audio::Snapshot),
}

#[derive(Default)]
pub struct Status {
    pub battery: Meter,
    pub audio: Option<audio::Snapshot>,
    alarm: Alarm,
    gadgets: Gadgets,
}

impl Status {
    /// Returns what the user has to know.
    pub fn update(&mut self, update: Update) -> Vec<Change> {
        match update {
            Update::Battery(reading) => {
                let warning = self.alarm.update(&reading);
                self.battery.update(reading);
                return warning.into_iter().collect();
            }
            Update::Gadgets(devices) => return self.gadgets.update(&devices),
            Update::Audio(reading) => self.audio = Some(reading),
        }
        Vec::new()
    }
}

async fn ask<B, T>(
    conn: &Connection,
    path: &str,
    interface: &str,
    method: &str,
    body: &B,
) -> Option<T>
where
    B: serde::Serialize + zbus::DynamicType + Sync,
    T: zbus::Type + serde::de::DeserializeOwned,
{
    let reply = conn
        .call_method(Some(UP), path, Some(interface), method, body)
        .await
        .ok()?;
    reply.body().deserialize().ok()
}

async fn read(conn: &Connection) -> Result<Option<Battery>, ()> {
    let device: Properties = ask(conn, DISPLAY, PROPERTIES, "GetAll", &(DEVICE,))
        .await
        .ok_or(())?;
    let source: OwnedVariant = ask(conn, POWER, PROPERTIES, "Get", &(UP, "OnBattery"))
        .await
        .ok_or(())?;
    let battery = Battery::read(bool::try_from(source).map_err(|_| ())?, &device)?;
    let battery = match battery {
        Some(battery) if battery.low() => battery,
        fine => return Ok(fine),
    };
    let action: Option<String> = ask(conn, POWER, UP, "GetCriticalAction", &()).await;
    let ending = action.map_or(Ending::default(), |action| Ending::parse(&action));
    Ok(Some(battery.ends(ending)))
}

async fn gadgets(conn: &Connection) -> Vec<Gadget> {
    let paths: Option<Vec<OwnedObjectPath>> = ask(conn, POWER, UP, "EnumerateDevices", &()).await;
    let mut found = Vec::new();
    for path in paths.unwrap_or_default() {
        let device: Option<Properties> =
            ask(conn, path.as_str(), PROPERTIES, "GetAll", &(DEVICE,)).await;
        found.extend(device.and_then(|device| Gadget::read(path.as_str(), &device)));
    }
    found
}

async fn watch(builder: Builder<'_>, output: &mut Sender<Update>) -> zbus::Result<()> {
    // Subscribe before reading. Signals only invalidate a snapshot. Always
    // re-read the named service, including after a change of owner.
    let (conn, mut changes) = timeout(DEADLINE, async {
        let conn = builder.method_timeout(DEADLINE).build().await?;
        let owner = format!("type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{UP}'");
        // Any device can come, go or change.
        let change = format!("type='signal',sender='{UP}'");
        let mut streams = Vec::new();
        for rule in [owner, change] {
            streams.push(MessageStream::for_match_rule(rule.as_str(), &conn, None).await?);
        }
        zbus::Result::Ok((conn, select_all(streams)))
    })
    .await
    .map_err(|_| zbus::Error::Failure("Status bus timeout".into()))??;
    let mut last = None;
    let mut seen = Vec::new();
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
        // Never let one of these hold up the computer's own battery.
        if let Ok(devices) = timeout(DEADLINE, gadgets(&conn)).await
            && seen != devices
        {
            seen.clone_from(&devices);
            if output.send(Update::Gadgets(devices)).await.is_err() {
                return Ok(());
            }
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
