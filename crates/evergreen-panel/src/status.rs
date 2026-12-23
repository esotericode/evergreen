// SPDX-License-Identifier: GPL-3.0-or-later
//! Trial indicators and output controls. Disposable sessions never connect to the host bus.
use crate::{
    Message,
    direction::{Direction, flow},
};
use evergreen_panel::audio;
use iced::{
    Alignment, Color, Element, Task,
    futures::{FutureExt, SinkExt, StreamExt, channel::mpsc::Sender, stream::select_all},
    widget::{column, container, rule, text},
};
use std::time::Duration;
use tokio::time::{sleep, timeout};
use zbus::{Connection, MessageStream, as_variant::Deserialize, connection::Builder};

const NM: &str = "org.freedesktop.NetworkManager";
const NETWORK: &str = "/org/freedesktop/NetworkManager";
const UP: &str = "org.freedesktop.UPower";
const POWER: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const DISPLAY: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const DEADLINE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
enum Source {
    Network,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    Network(&'static str),
    Power(Option<String>),
    Audio(audio::Snapshot),
}

#[derive(Default)]
pub struct Status {
    network: Option<&'static str>,
    power: Option<String>,
    pub audio: Option<audio::Snapshot>,
}

impl Status {
    pub fn update(&mut self, update: Update) {
        match update {
            Update::Network(label) => self.network = Some(label),
            Update::Power(label) => self.power = label,
            Update::Audio(reading) => self.audio = Some(reading),
        }
    }

    pub fn view(&self, narrow: bool, dir: Direction) -> Element<'_, Message> {
        // Fixed slots keep a power transition from moving a task under the pointer.
        let label = |value| {
            text(value)
                .size(if narrow { 12 } else { 13 })
                .wrapping(text::Wrapping::None)
                .color(Color::from_rgb8(230, 230, 230))
        };
        let network = label(self.network.unwrap_or("Network …"));
        let power = self.power.as_deref().map(label);
        if narrow {
            return column![network, power]
                .width(88)
                .align_x(Alignment::Center)
                .into();
        }
        flow![
            dir,
            container(network).center_x(94),
            self.power
                .as_ref()
                .map(|_| container(rule::vertical(1).style(crate::divider)).height(16)),
            power.map(|item| container(item).center_x(108))
        ]
        .align_y(Alignment::Center)
        .into()
    }
}

// NetworkManager's global state and last connectivity result. Never initiate
// an Internet probe, inspect connection profiles or report a network name.
fn network(state: u32, connectivity: u32) -> &'static str {
    match (state, connectivity) {
        (10, _) => "Disabled",
        (20, _) => "Offline",
        (30, _) => "Leaving",
        (40, _) => "Connecting",
        (50, _) => "Local only",
        (60 | 70, 2) => "Portal",
        (60, _) | (70, 1 | 3) => "Limited",
        (70, 4) => "Online",
        (70, _) => "Connected",
        _ => "Network —",
    }
}

fn power(on_battery: bool, percentage: f64) -> Option<String> {
    if !(0.0..=100.0).contains(&percentage) {
        return None;
    }
    let source = if on_battery { "Battery" } else { "AC" };
    Some(format!("{source} {:.0}%", percentage.round()))
}

async fn get<T: zbus::Type + serde::de::DeserializeOwned>(
    conn: &Connection,
    service: &str,
    path: &str,
    interface: &str,
    key: &str,
) -> Option<T> {
    let reply = conn
        .call_method(
            Some(service),
            path,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(interface, key),
        )
        .await
        .ok()?;
    Some(reply.body().deserialize::<Deserialize<'_, T>>().ok()?.0)
}

impl Source {
    fn unavailable(self) -> Update {
        match self {
            Self::Network => Update::Network("Network —"),
            Self::Power => Update::Power(Some("Power —".into())),
        }
    }

    async fn read(self, conn: &Connection) -> Option<Update> {
        Some(match self {
            Self::Network => Update::Network(network(
                get(conn, NM, NETWORK, NM, "State").await?,
                get(conn, NM, NETWORK, NM, "Connectivity").await?,
            )),
            Self::Power => {
                if !get::<bool>(conn, UP, DISPLAY, DEVICE, "IsPresent").await? {
                    return Some(Update::Power(None));
                }
                Update::Power(Some(power(
                    get(conn, UP, POWER, UP, "OnBattery").await?,
                    get(conn, UP, DISPLAY, DEVICE, "Percentage").await?,
                )?))
            }
        })
    }

    async fn watch(self, builder: Builder<'_>, output: &mut Sender<Update>) -> zbus::Result<()> {
        let (name, paths): (_, &[&str]) = match self {
            Self::Network => (NM, &[NETWORK]),
            Self::Power => (UP, &[POWER, DISPLAY]),
        };
        // Subscribe before reading. Signals only invalidate a snapshot. Always
        // re-read the named service, including after a change of owner.
        let (conn, mut changes) = timeout(DEADLINE, async {
            let conn = builder.method_timeout(DEADLINE).build().await?;
            let owner = format!("type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{name}'");
            let mut streams = vec![MessageStream::for_match_rule(owner.as_str(), &conn, None).await?];
            for path in paths {
                let change = format!("type='signal',sender='{name}',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path='{path}'");
                streams.push(MessageStream::for_match_rule(change.as_str(), &conn, None).await?);
            }
            zbus::Result::Ok((conn, select_all(streams)))
        }).await.map_err(|_| zbus::Error::Failure("Status bus timeout".into()))??;
        let mut last = None;
        loop {
            let reading = timeout(DEADLINE, self.read(&conn)).await.ok().flatten();
            let retry = reading.is_none();
            let update = reading.unwrap_or_else(|| self.unavailable());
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
}

pub fn start(enabled: bool) -> Task<Message> {
    if !enabled {
        return Task::none();
    }
    let services = [Source::Network, Source::Power].map(|source| {
        Task::run(
            iced::stream::channel(1, async move |mut output| {
                loop {
                    if source.watch(Builder::system(), &mut output).await.is_ok()
                        || output.send(source.unavailable()).await.is_err()
                    {
                        return;
                    }
                    sleep(Duration::from_secs(5)).await;
                }
            }),
            Message::Status,
        )
    });
    let audio = Task::run(audio::observe(), |reading| {
        Message::Status(Update::Audio(reading))
    });
    Task::batch(services.into_iter().chain([audio]))
}

#[cfg(test)]
pub mod tests;
