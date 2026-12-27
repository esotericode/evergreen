// SPDX-License-Identifier: GPL-3.0-or-later
//! The menu an application keeps on the bus for its tray icon. Only text and
//! states come from there. It reads one level at a time, and only while the
//! menu is open. A slow application never holds up the tray.
use super::{Change, icon, watcher::Item};
use crate::objects::{self, Properties, get};
use iced::futures::{SinkExt, StreamExt, channel::mpsc::Sender};
use std::{future::Future, pin::pin, time::Duration};
use tokio::{
    sync::mpsc::Receiver,
    time::{sleep, timeout},
};
use zbus::{Connection, Message, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

const MENU: &str = "com.canonical.dbusmenu";
/// The menu opens with an explanation if there is no answer by then.
const FIRST: Duration = Duration::from_millis(1200);
const DEADLINE: Duration = Duration::from_millis(900);
/// Some applications fill a menu when asked, others do not know the question.
const PREPARE: Duration = Duration::from_millis(500);
/// Several changes usually arrive together.
const SETTLE: Duration = Duration::from_millis(80);
const MAX_BYTES: usize = 256 * 1024;
const MAX_ROWS: usize = 200;
const MAX_LABEL: usize = 160;
const WANTED: [&str; 7] = [
    "type",
    "label",
    "enabled",
    "visible",
    "toggle-type",
    "toggle-state",
    "children-display",
];

/// An entry, its properties and the entries below it.
type Node = (i32, Properties, Vec<OwnedVariant>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    None,
    Check(bool),
    Radio(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Separator,
    Command {
        id: i32,
        label: String,
        enabled: bool,
        submenu: bool,
        mark: Mark,
    },
}

/// Dropping the sender closes the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// The entries below this one. Zero is the menu itself.
    Show(i32),
    Choose(i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Entries(i32, Vec<Entry>),
    /// The open submenu went away. The whole menu follows.
    Gone,
    /// The application has no menu for others to show.
    NoMenu,
    Silent,
}

/// Drop access keys. Two underscores stand for a real one.
fn label(value: &str) -> String {
    let spaced = value.replace(char::is_control, " ");
    let mut plain = String::with_capacity(spaced.len());
    let mut rest = spaced.trim().chars().peekable();
    while let Some(c) = rest.next() {
        if c != '_' {
            plain.push(c);
        } else if rest.next_if_eq(&'_').is_some() {
            plain.push('_');
        }
    }
    objects::line(&plain).chars().take(MAX_LABEL).collect()
}

fn entry((id, properties, _): &Node) -> Option<Entry> {
    let text = |key| get::<&str>(properties, key).unwrap_or_default();
    if get::<bool>(properties, "visible") == Some(false) {
        return None;
    }
    if text("type") == "separator" {
        return Some(Entry::Separator);
    }
    let label = label(text("label"));
    let on = get::<i32>(properties, "toggle-state") == Some(1);
    // Zero is the menu itself.
    (*id != 0 && !label.is_empty()).then(|| Entry::Command {
        id: *id,
        label,
        enabled: get::<bool>(properties, "enabled").unwrap_or(true),
        submenu: text("children-display") == "submenu",
        mark: match text("toggle-type") {
            "checkmark" => Mark::Check(on),
            "radio" => Mark::Radio(on),
            _ => Mark::None,
        },
    })
}

/// One line between groups, none at the ends, and every entry only once.
fn entries(children: Vec<OwnedVariant>) -> Vec<Entry> {
    let mut rows: Vec<Entry> = Vec::new();
    for child in children.into_iter().take(MAX_ROWS) {
        let Some(next) = Node::try_from(child).ok().as_ref().and_then(entry) else {
            continue;
        };
        let taken = match &next {
            Entry::Separator => matches!(rows.last(), None | Some(Entry::Separator)),
            Entry::Command { id, .. } => rows
                .iter()
                .any(|row| matches!(row, Entry::Command { id: other, .. } if other == id)),
        };
        if !taken {
            rows.push(next);
        }
    }
    if rows.last() == Some(&Entry::Separator) {
        rows.pop();
    }
    rows
}

struct Menu {
    conn: Connection,
    owner: String,
    path: OwnedObjectPath,
}

impl Menu {
    async fn find(conn: &Connection, item: &Item) -> Option<Self> {
        let path = icon::get::<OwnedObjectPath>(conn, item, "Menu", 512).await?;
        // KDE's libraries use the second name for an icon without a menu.
        (!matches!(path.as_str(), "/" | "/NO_DBUSMENU")).then(|| Self {
            conn: conn.clone(),
            owner: item.owner.clone(),
            path,
        })
    }

    async fn call<B>(
        &self,
        limit: Duration,
        method: &str,
        body: &B,
    ) -> Option<zbus::Result<Message>>
    where
        B: serde::Serialize + zbus::DynamicType + Sync,
    {
        let owner = Some(self.owner.as_str());
        let call = self
            .conn
            .call_method(owner, &self.path, Some(MENU), method, body);
        timeout(limit, call).await.ok()
    }

    async fn layout(&self, level: i32) -> Option<Vec<Entry>> {
        let reply = self
            .call(DEADLINE, "GetLayout", &(level, 1_i32, WANTED.as_slice()))
            .await?
            .ok()?;
        let body = reply.body();
        if body.len() > MAX_BYTES {
            return None;
        }
        let (_, (_, _, children)): (u32, Node) = body.deserialize().ok()?;
        Some(entries(children))
    }

    async fn open(&self, level: i32) -> Option<Vec<Entry>> {
        self.call(PREPARE, "AboutToShow", &(level,)).await;
        self.layout(level).await
    }

    /// True only when the program explicitly refused this event.
    async fn event(&self, id: i32, name: &str) -> bool {
        let body = (id, name, Variant::from(0_i32), 0_u32);
        matches!(self.call(DEADLINE, "Event", &body).await,
            Some(Err(error)) if super::refused(&error))
    }

    async fn changes(&self) -> zbus::Result<MessageStream> {
        let rule = format!(
            "type='signal',sender='{}',path='{}',interface='{MENU}'",
            self.owner,
            self.path.as_str()
        );
        MessageStream::for_match_rule(rule.as_str(), &self.conn, None).await
    }
}

/// Keep reading signals during a call. The reply arrives behind them.
async fn during<T>(
    changes: &mut MessageStream,
    dirty: &mut bool,
    work: impl Future<Output = T>,
) -> T {
    let mut work = pin!(work);
    loop {
        tokio::select! {
            biased;
            result = &mut work => return result,
            Some(_) = changes.next() => *dirty = true,
        }
    }
}

/// Serve one open menu until it closes or the user chose something.
pub async fn serve(
    conn: Connection,
    item: Item,
    token: u64,
    mut requests: Receiver<Request>,
    mut output: Sender<Change>,
) {
    let first = async {
        let Some(menu) = Menu::find(&conn, &item).await else {
            return Err(Answer::NoMenu);
        };
        let mut changes = menu.changes().await.map_err(|_| Answer::Silent)?;
        let mut dirty = false;
        let rows = during(&mut changes, &mut dirty, menu.open(0)).await;
        Ok((menu, changes, rows.ok_or(Answer::Silent)?, dirty))
    };
    let first = timeout(FIRST, first).await.unwrap_or(Err(Answer::Silent));
    let (menu, mut changes, rows, mut dirty) = match first {
        Ok(first) => first,
        Err(answer) => {
            let _ = output.send(Change::Menu(token, answer)).await;
            return;
        }
    };
    let mut level = 0;
    let mut rows = Some(rows);
    let mut opened = true;
    loop {
        let answer = match rows.take() {
            Some(rows) => Answer::Entries(level, rows),
            None if level == 0 => Answer::Silent,
            None => Answer::Gone,
        };
        let gone = answer == Answer::Gone;
        if output.send(Change::Menu(token, answer)).await.is_err() {
            return;
        }
        if gone {
            level = 0;
            rows = during(&mut changes, &mut dirty, menu.layout(0)).await;
            continue;
        }
        if std::mem::take(&mut opened) {
            during(&mut changes, &mut dirty, menu.event(level, "opened")).await;
        }
        // A choice comes before the next of many changes.
        let request = tokio::select! {
            biased;
            request = requests.recv() => Some(request),
            () = std::future::ready(()), if dirty => None,
            Some(_) = changes.next() => None,
        };
        match request {
            // The application changed its menu.
            None => {
                during(&mut changes, &mut false, sleep(SETTLE)).await;
                dirty = false;
                rows = during(&mut changes, &mut dirty, menu.layout(level)).await;
            }
            Some(Some(Request::Show(next))) => {
                during(&mut changes, &mut dirty, menu.event(level, "closed")).await;
                level = next;
                dirty = false;
                rows = during(&mut changes, &mut dirty, menu.open(level)).await;
                opened = true;
            }
            Some(end) => {
                let work = async {
                    if let Some(Request::Choose(id)) = end
                        && menu.event(id, "clicked").await
                    {
                        // The menu has closed. Never retry an uncertain click.
                        let _ = output.send(Change::ActionFailed).await;
                    }
                    menu.event(level, "closed").await;
                };
                during(&mut changes, &mut dirty, work).await;
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
