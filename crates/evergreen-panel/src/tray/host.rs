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
    /// Reads in a row without an answer in time.
    failures: u32,
    retry: Option<Instant>,
}

impl Slot {
    /// Returns whether there is something new to draw.
    fn read(&mut self, icon: Icon) -> bool {
        self.loading = false;
        if !icon.unavailable {
            self.failures = 0;
            self.icon = icon;
            return true;
        }
        let wait = RETRY.saturating_mul(1 << self.failures.min(5));
        self.retry = Some(Instant::now() + wait.min(LAST_RETRY));
        self.failures += 1;
        // Keep a good icon while its program is busy.
        let new = self.icon.image.is_none() && !self.icon.unavailable;
        if new {
            self.icon = icon;
        }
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
                let Ok((id, icon)) = result else { continue };
                let slot = slots.iter_mut().find(|s| s.item.id == id);
                slot.is_some_and(|slot| slot.read(icon))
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
                    let mut icon = icon.unwrap_or_else(|_| Icon {
                        unavailable: true,
                        ..Icon::default()
                    });
                    icon.identity = name;
                    (item.id, icon)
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
        let icon = |unavailable| Icon {
            unavailable,
            image: (!unavailable).then(|| iced::widget::image::Handle::from_rgba(1, 1, vec![0; 4])),
            ..Icon::default()
        };
        let mut waits = Vec::new();
        for attempt in 0..7 {
            assert_eq!(slot.read(icon(true)), attempt == 0);
            let wait = slot.retry.unwrap() - Instant::now();
            waits.push(wait.as_secs_f32().round());
        }
        assert_eq!(waits, [1., 2., 4., 8., 16., 30., 30.]);
        assert!(slot.icon.unavailable);
        assert!(slot.read(icon(false)) && !slot.icon.unavailable);
        // Busy again. The icon stays and the wait starts over.
        assert!(!slot.read(icon(true)) && slot.icon.image.is_some());
        assert!(slot.retry.unwrap() - Instant::now() <= RETRY);
    }
}
