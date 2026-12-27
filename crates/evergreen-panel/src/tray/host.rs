// SPDX-License-Identifier: GPL-3.0-or-later
//! Track ownership independently of slow property reads or activations.
use super::{
    Change, Command, ITEM, dbusmenu,
    icon::{self, Icon},
    identity,
    watcher::{self, Item, Watcher},
};
use iced::futures::{SinkExt, StreamExt, channel::mpsc::Sender};
use std::time::Duration;
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
    time::{Instant, sleep_until, timeout},
};
use zbus::{Connection, MessageStream, fdo::RequestNameFlags};

const DEADLINE: Duration = Duration::from_millis(900);
// Programs that start together at sign-in can take longer to answer.
const RETRY: Duration = Duration::from_secs(1);
const LAST_RETRY: Duration = Duration::from_secs(30);

fn reconcile(slots: &mut Vec<Slot>, current: &[Item]) {
    slots.retain(|s| current.iter().any(|i| i.id == s.item.id));
    for item in current {
        if !slots.iter().any(|s| s.item.id == item.id) {
            slots.push(Slot {
                item: item.clone(),
                icon: Icon::default(),
                loading: false,
                dirty: true,
                refuses: false,
                failures: 0,
                retry: None,
            });
        }
    }
}

fn invalidate(slots: &mut [Slot], msg: &zbus::Message) {
    let header = msg.header();
    if matches!(
        header.member().map(|n| n.as_str()),
        Some("NewIcon" | "NewTitle" | "NewStatus" | "NewAttentionIcon")
    ) && let (Some(sender), Some(path)) = (header.sender(), header.path())
        && let Some(slot) = slots
            .iter_mut()
            .find(|s| s.item.owner == sender.as_str() && s.item.path == path.as_str())
    {
        slot.dirty = true;
    }
}

/// Some applications only have a menu, and refuse to be activated.
pub(super) async fn activate(conn: Connection, item: Item) -> Option<u64> {
    let call = conn.call_method(
        Some(item.owner.as_str()),
        item.path.as_str(),
        Some(ITEM),
        "Activate",
        &(0i32, 0i32),
    );
    let error = timeout(DEADLINE, call).await.ok()?.err()?;
    super::refused(&error).then_some(item.id)
}

struct Slot {
    item: Item,
    icon: Icon,
    loading: bool,
    dirty: bool,
    /// It did not want to be activated before.
    refuses: bool,
    /// Reads in a row without a picture.
    failures: u32,
    retry: Option<Instant>,
}

impl Slot {
    /// Takes the answer, or `None` if there was none in time. Returns whether
    /// there is something new to draw.
    fn read(&mut self, icon: Option<Icon>, identity: Option<String>) -> bool {
        self.loading = false;
        if icon.as_ref().is_some_and(|icon| icon.image.is_some()) {
            self.failures = 0;
        } else {
            let wait = RETRY.saturating_mul(1 << self.failures.min(5));
            self.retry = Some(Instant::now() + wait.min(LAST_RETRY));
            self.failures += 1;
        }
        let answered = icon.is_some();
        // A busy program keeps everything it said before. One that only
        // left out its picture keeps the last one.
        let mut next = icon.unwrap_or_else(|| self.icon.clone());
        next.image = next.image.or_else(|| self.icon.image.take());
        next.unavailable = next.image.is_none();
        next.identity = identity;
        let new = answered || next.unavailable != self.icon.unavailable;
        self.icon = next;
        new
    }
}

async fn wait_until(retry: Option<Instant>) {
    match retry {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

pub async fn run(output: &mut Sender<Change>) -> zbus::Result<()> {
    let trace = std::env::args().any(|arg| arg == "--trace-state");
    let (changed, mut items) = watch::channel(Vec::new());
    // The launcher always provides an explicit private bus. Do not let
    // D-Bus discovery fall back to another session on a misconfigured run.
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS")
        .map_err(|_| zbus::Error::Failure("Missing tray bus".into()))?;
    let conn = zbus::connection::Builder::address(address.as_str())
        .method_timeout(Duration::from_secs(2))
        .serve_at(watcher::PATH, Watcher::new(changed))
        .build()
        .await?;
    let iface = conn
        .object_server()
        .interface::<_, Watcher>(watcher::PATH)
        .await?;
    let mut owners = MessageStream::for_match_rule(
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',path='/org/freedesktop/DBus'",
        &conn, None,
    ).await?;
    let mut updates = MessageStream::for_match_rule(
        "type='signal',interface='org.kde.StatusNotifierItem'",
        &conn,
        None,
    )
    .await?;
    conn.request_name_with_flags(watcher::NAME, RequestNameFlags::DO_NOT_QUEUE)
        .await?;
    let (send, mut actions) = mpsc::channel(4);
    if output.send(Change::Connected(send)).await.is_err() {
        return Ok(());
    }
    let mut slots: Vec<Slot> = Vec::new();
    let mut loads = JoinSet::new();
    let mut calls = JoinSet::new();
    let mut menus = JoinSet::new();
    loop {
        let redraw = tokio::select! {
            signal = owners.next() => {
                let msg = signal.ok_or_else(|| zbus::Error::Failure("Tray bus closed".into()))??;
                let header = msg.header();
                if header.sender().map(|n| n.as_str()) != Some("org.freedesktop.DBus") {
                    continue;
                }
                let body = msg.body();
                let (name, old, _) = body.deserialize::<(&str, &str, &str)>()?;
                if !old.is_empty() {
                    iface.get_mut().await.lost(name, old, iface.signal_emitter()).await?;
                }
                false
            }
            result = items.changed() => {
                if result.is_err() { break; }
                reconcile(&mut slots, &items.borrow_and_update());
                true
            }
            signal = updates.next() => {
                let msg = signal.ok_or_else(|| zbus::Error::Failure("Tray bus closed".into()))??;
                invalidate(&mut slots, &msg);
                false
            }
            Some(result) = loads.join_next() => {
                let Ok((id, icon, name)) = result else { continue };
                let slot = slots.iter_mut().find(|s| s.item.id == id);
                slot.is_some_and(|slot| slot.read(icon, name))
            }
            () = wait_until(slots.iter().filter_map(|s| s.retry).min()) => {
                let now = Instant::now();
                for slot in &mut slots {
                    slot.dirty |= slot.retry.take_if(|at| *at <= now).is_some();
                }
                false
            }
            Some(command) = actions.recv() => {
                // A fresh registration on the same path never reuses the ID.
                let find = |id| items.borrow().iter().find(|item| item.id == id).cloned();
                match command {
                    Command::Activate(id) if calls.len() < 4 => {
                        if let Some(item) = find(id) {
                            calls.spawn(activate(conn.clone(), item));
                        }
                    }
                    Command::Menu(id, token, requests) if menus.len() < 4 => {
                        if let Some(item) = find(id) {
                            let output = output.clone();
                            menus.spawn(dbusmenu::serve(conn.clone(), item, token, requests, output));
                        }
                    }
                    Command::Activate(_) | Command::Menu(..) => {
                        if output.send(Change::ActionFailed).await.is_err() { break; }
                    }
                }
                false
            }
            Some(result) = calls.join_next() => {
                let change = match result {
                    Ok(None) => continue,
                    Ok(Some(id)) => {
                        let Some(slot) = slots.iter_mut().find(|slot| slot.item.id == id) else { continue };
                        // Try the menu once. Do not loop if its Open also failed.
                        if slot.refuses || slot.icon.menu_only {
                            Change::ActionFailed
                        } else {
                            slot.refuses = true;
                            Change::MenuOnly(id)
                        }
                    }
                    _ => Change::ActionFailed,
                };
                if output.send(change).await.is_err() {
                    break;
                }
                true
            }
            Some(_) = menus.join_next() => false,
        };
        // At most one read per item. Collapse signal bursts while it runs.
        for slot in &mut slots {
            if slot.dirty && !slot.loading && loads.len() < watcher::MAX_ITEMS {
                slot.dirty = false;
                slot.retry = None;
                slot.loading = true;
                let item = slot.item.clone();
                let conn = conn.clone();
                let known = slot.icon.identity.clone();
                loads.spawn(async move {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    let name = async {
                        if known.is_some() {
                            return known;
                        }
                        let name = timeout(DEADLINE, identity::read(&conn, &item));
                        name.await.ok().flatten()
                    };
                    let read = timeout(DEADLINE, icon::read(&conn, &item));
                    let (icon, name) = tokio::join!(read, name);
                    (item.id, icon.ok(), name)
                });
            }
        }
        if redraw {
            if trace {
                let unavailable = slots.iter().filter(|s| s.icon.unavailable).count();
                evergreen_state::trace_line(format_args!(
                    "tray items={} unavailable={unavailable}",
                    slots.len()
                ));
            }
            let icons = slots
                .iter()
                .map(|slot| {
                    let mut icon = slot.icon.clone();
                    icon.menu_only |= slot.refuses;
                    (slot.item.id, icon)
                })
                .collect();
            if output.send(Change::Icons(icons)).await.is_err() {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_program_is_asked_again_and_keeps_its_last_icon() {
        let mut slots = Vec::new();
        reconcile(&mut slots, &[Item::new(":1.5", "/StatusNotifierItem")]);
        let slot = &mut slots[0];
        let good = Icon {
            image: Some(iced::widget::image::Handle::from_rgba(1, 1, vec![0; 4])),
            title: "Music".into(),
            ..Icon::default()
        };
        let mut waits = Vec::new();
        for attempt in 0..7 {
            assert_eq!(slot.read(None, None), attempt == 0);
            let wait = slot.retry.unwrap() - Instant::now();
            waits.push(wait.as_secs_f32().round());
        }
        assert_eq!(waits, [1., 2., 4., 8., 16., 30., 30.]);
        assert!(slot.icon.unavailable);
        assert!(slot.read(Some(good), None) && !slot.icon.unavailable);
        // Busy again. The icon stays and the wait starts over.
        assert!(!slot.read(None, None) && slot.icon.image.is_some());
        assert_eq!(slot.icon.title, "Music");
        assert!(slot.retry.unwrap() - Instant::now() <= RETRY);
        // It calls for attention, only without a picture.
        let call = Icon {
            attention: true,
            menu_only: true,
            unavailable: true,
            ..Icon::default()
        };
        assert!(slot.read(Some(call), None));
        assert!(slot.icon.attention && slot.icon.menu_only);
        assert!(slot.icon.image.is_some() && !slot.icon.unavailable);
    }
}
