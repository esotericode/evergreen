// SPDX-License-Identifier: GPL-3.0-or-later
//! Own org.freedesktop.Notifications on the login's bus. An application may
//! wait for the reply, so answer before anything is drawn.
use super::{Card, Change, OWN, content};
use evergreen_settings::icons;
use iced::futures::{SinkExt, StreamExt, channel::mpsc::Sender};
use std::{collections::HashMap, time::Duration};
use tokio::{sync::mpsc, time::timeout};
use zbus::{
    MessageStream, fdo, fdo::RequestNameFlags, message::Header, object_server::SignalEmitter,
};

pub const NAME: &str = "org.freedesktop.Notifications";
pub const PATH: &str = "/org/freedesktop/Notifications";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Expired = 1,
    Dismissed = 2,
    Withdrawn = 3,
    /// Too many at once. The specification leaves this one undefined.
    Dropped = 4,
}

#[derive(Debug)]
pub enum Command {
    Closed(u32, Reason),
    /// The flag keeps a resident notification after its action.
    Chosen(u32, String, bool),
}

pub struct Server {
    next: u32,
    // The sender of each live notification.
    live: HashMap<u32, String>,
    changes: Sender<Change>,
}

impl Server {
    pub fn new(first: u32, changes: Sender<Change>) -> Self {
        Self {
            next: first.max(OWN),
            live: HashMap::new(),
            changes,
        }
    }

    // Reuse the caller's ID while that notification is up. A stale one from
    // an earlier panel could belong to somebody else by now.
    fn identify(&mut self, replaces: u32) -> u32 {
        if self.live.contains_key(&replaces) {
            return replaces;
        }
        loop {
            let id = self.next;
            self.next = self.next.checked_add(1).unwrap_or(OWN);
            if !self.live.contains_key(&id) {
                return id;
            }
        }
    }

    async fn tell(&mut self, change: Change) -> fdo::Result<()> {
        self.changes
            .send(change)
            .await
            .map_err(|_| fdo::Error::Failed("The desktop panel is closing".into()))
    }

    async fn run(&mut self, command: Command, emitter: &SignalEmitter<'_>) -> zbus::Result<()> {
        let (id, reason) = match command {
            Command::Closed(id, reason) => (id, reason),
            Command::Chosen(id, action, keep) => {
                if !self.live.contains_key(&id) {
                    return Ok(());
                }
                Self::action_invoked(emitter, id, &action).await?;
                if keep {
                    return Ok(());
                }
                (id, Reason::Dismissed)
            }
        };
        // The application may have withdrawn it a moment earlier.
        if self.live.remove(&id).is_some() {
            Self::notification_closed(emitter, id, reason as u32).await?;
        }
        Ok(())
    }

    fn orphans(&self, owner: &str) -> Vec<u32> {
        let mine = self.live.iter().filter(|(_, sender)| *sender == owner);
        mine.map(|(&id, _)| id).collect()
    }
}

async fn named_icon(name: &str) -> Option<iced::widget::image::Handle> {
    if !crate::tray::installed(name) {
        return None;
    }
    let name = name.to_owned();
    let load = tokio::task::spawn_blocking(move || icons::load(&name));
    timeout(Duration::from_millis(400), load).await.ok()?.ok()?
}

#[zbus::interface(name = "org.freedesktop.Notifications", spawn = false)]
impl Server {
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &mut self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<&str>,
        hints: content::Hints<'_>,
        expire_timeout: i32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<u32> {
        let sender = header
            .sender()
            .ok_or_else(|| fdo::Error::AccessDenied("Missing sender".into()))?
            .to_string();
        let mut icon = content::picture(&hints);
        let named = [content::text(&hints, "image-path"), Some(app_icon)];
        for name in named.into_iter().flatten() {
            if icon.is_none() {
                icon = named_icon(name).await;
            }
        }
        let summary = content::plain(summary, 200);
        let body = content::paragraphs(&content::unmarked(body), 600);
        let urgent = content::urgent(&hints);
        let mut choices: Vec<_> = actions
            .as_chunks::<2>()
            .0
            .iter()
            .take(8)
            .filter(|[key, _]| key.len() <= 256)
            .map(|[key, label]| ((*key).to_owned(), content::plain(label, 40)))
            .collect();
        let opens = choices.iter().any(|(key, _)| key == "default");
        choices.retain(|(key, label)| key != "default" && !label.is_empty());
        let id = self.identify(replaces_id);
        self.live.insert(id, sender);
        let stay = content::stay(
            expire_timeout,
            urgent,
            summary.chars().count() + body.chars().count(),
        );
        self.tell(Change::Show(Box::new(Card {
            app: content::plain(app_name, 60),
            entry: content::text(&hints, "desktop-entry").map(|name| content::plain(name, 128)),
            icon,
            opens,
            resident: content::flag(&hints, "resident"),
            transient: content::flag(&hints, "transient"),
            choices,
            ..Card::new(id, summary, body, urgent, stay)
        })))
        .await?;
        Ok(id)
    }

    async fn close_notification(
        &mut self,
        id: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        if self.live.remove(&id).is_none() {
            return Err(fdo::Error::Failed(String::new()));
        }
        self.tell(Change::Withdraw(id)).await?;
        Self::notification_closed(&emitter, id, Reason::Withdrawn as u32).await?;
        Ok(())
    }

    // No sound. A program that asks about markup then marks its text properly.
    // Others send tags without asking, so they have to be taken out anyway.
    // Persistence: one that timed out stays open in the list.
    fn get_capabilities(&self) -> Vec<&str> {
        vec![
            "actions",
            "body",
            "body-markup",
            "icon-static",
            "persistence",
        ]
    }

    fn get_server_information(&self) -> (&str, &str, &str, &str) {
        ("Evergreen", "Evergreen", env!("CARGO_PKG_VERSION"), "1.2")
    }

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}

pub async fn run(address: &str, output: &mut Sender<Change>) -> zbus::Result<()> {
    // Keep IDs ahead of the ones an earlier panel gave out in this login.
    let first = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(1, |t| t.as_secs() as u32);
    let conn = zbus::connection::Builder::address(address)
        .method_timeout(Duration::from_secs(2))
        .serve_at(PATH, Server::new(first, output.clone()))
        .build()
        .await?;
    let iface = conn.object_server().interface::<_, Server>(PATH).await?;
    let mut owners = MessageStream::for_match_rule(
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',path='/org/freedesktop/DBus',arg2=''",
        &conn,
        None,
    )
    .await?;
    let (send, mut commands) = mpsc::unbounded_channel();
    if output.send(Change::Connected(send)).await.is_err() {
        return Ok(());
    }
    conn.request_name_with_flags(NAME, RequestNameFlags::DO_NOT_QUEUE)
        .await?;
    loop {
        tokio::select! {
            command = commands.recv() => {
                let Some(command) = command else { return Ok(()) };
                iface.get_mut().await.run(command, iface.signal_emitter()).await?;
            }
            signal = owners.next() => {
                let msg = signal.ok_or_else(|| zbus::Error::Failure("Notification bus closed".into()))??;
                let body = msg.body();
                let (name, _, new) = body.deserialize::<(&str, &str, &str)>()?;
                // Nobody is left to receive an answer.
                if new.is_empty() {
                    let orphans = iface.get().await.orphans(name);
                    if !orphans.is_empty() && output.send(Change::Orphaned(orphans)).await.is_err() {
                        return Ok(());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
