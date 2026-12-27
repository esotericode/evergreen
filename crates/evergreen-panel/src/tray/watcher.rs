// SPDX-License-Identifier: GPL-3.0-or-later
//! The panel is both the watcher and the host on Evergreen's private bus.
//! Resolve identity against the bus daemon only. No call to an item may
//! delay registration, enumeration or removal of other items.
use tokio::sync::watch;
use zbus::{ObjectPath, fdo, message::Header, names::BusName, object_server::SignalEmitter};

pub const NAME: &str = "org.kde.StatusNotifierWatcher";
pub const PATH: &str = "/StatusNotifierWatcher";
pub const MAX_ITEMS: usize = 32;
const BUS: &str = "org.freedesktop.DBus";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u64,
    pub owner: String,
    pub path: String,
    service: String,
}

impl Item {
    #[cfg(test)]
    pub fn new(owner: &str, path: &str) -> Self {
        Self {
            id: 1,
            owner: owner.into(),
            path: path.into(),
            service: owner.into(),
        }
    }

    fn address(&self) -> String {
        format!("{}{}", self.service, self.path)
    }
}

pub struct Watcher {
    items: Vec<Item>,
    next: u64,
    changed: watch::Sender<Vec<Item>>,
}

impl Watcher {
    pub fn new(changed: watch::Sender<Vec<Item>>) -> Self {
        Self {
            items: Vec::new(),
            next: 1,
            changed,
        }
    }

    pub async fn lost(
        &mut self,
        name: &str,
        owner: &str,
        emitter: &SignalEmitter<'_>,
    ) -> zbus::Result<()> {
        let mut removed = Vec::new();
        self.items.retain(|item| {
            if item.owner == owner && (item.service == name || item.owner == name) {
                removed.push(item.address());
                return false;
            }
            true
        });
        if !removed.is_empty() {
            self.changed.send_replace(self.items.clone());
            for id in removed {
                Self::status_notifier_item_unregistered(emitter, &id).await?;
            }
            self.registered_status_notifier_items_changed(emitter)
                .await?;
        }
        Ok(())
    }
}

fn target<'a>(sender: &'a str, supplied: &'a str) -> fdo::Result<(&'a str, &'a str)> {
    if supplied.len() <= 255 {
        if supplied.starts_with('/') && ObjectPath::try_from(supplied).is_ok() {
            return Ok((sender, supplied));
        }
        if BusName::try_from(supplied).is_ok() {
            return Ok((supplied, "/StatusNotifierItem"));
        }
    }
    Err(fdo::Error::InvalidArgs(
        "Invalid tray service or path".into(),
    ))
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher", spawn = false)]
impl Watcher {
    async fn register_status_notifier_item(
        &mut self,
        service: &str,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let sender = header
            .sender()
            .ok_or_else(|| fdo::Error::AccessDenied("Missing sender".into()))?
            .as_str();
        let (service, path) = target(sender, service)?;
        // KDE's library gives each icon a connection of its own and registers
        // it from the program's first one. The icon belongs to whoever owns
        // the service, and not to the caller.
        // Also check path registrations, in case the sender already left.
        // Owner monitoring starts before we acquire the watcher name.
        let reply = emitter
            .connection()
            .call_method(
                Some(BUS),
                "/org/freedesktop/DBus",
                Some(BUS),
                "GetNameOwner",
                &(service,),
            )
            .await?;
        let owner: String = reply.body().deserialize()?;
        // Only the bus itself goes by a name instead of a number.
        if !owner.starts_with(':') {
            return Err(fdo::Error::AccessDenied("Not an application".into()));
        }
        if self
            .items
            .iter()
            .any(|i| i.owner == owner && i.path == path)
        {
            return Ok(());
        }
        if self.items.len() >= MAX_ITEMS {
            return Err(fdo::Error::LimitsExceeded("Tray is full".into()));
        }
        let item = Item {
            id: self.next,
            owner,
            path: path.into(),
            service: service.into(),
        };
        self.next += 1;
        let id = item.address();
        self.items.push(item);
        self.changed.send_replace(self.items.clone());
        Self::status_notifier_item_registered(&emitter, &id).await?;
        self.registered_status_notifier_items_changed(&emitter)
            .await?;
        Ok(())
    }

    // This host lives exactly as long as the watcher.
    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.iter().map(Item::address).collect()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn service_or_path_never_supplies_both() {
        assert_eq!(target(":1.3", "/A").unwrap(), (":1.3", "/A"));
        assert_eq!(
            target(":1.3", "org.example.App").unwrap(),
            ("org.example.App", "/StatusNotifierItem")
        );
        for bad in [
            "",
            "bad",
            "/../item",
            "/a//b",
            "org.example.App/x",
            &format!("/{}", "x".repeat(256)),
        ] {
            assert!(target(":1.3", bad).is_err());
        }
    }
}
