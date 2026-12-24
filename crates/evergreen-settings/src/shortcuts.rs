// SPDX-License-Identifier: GPL-3.0-or-later
//! The keys the desktop itself answers to. They are fixed, so this page only
//! lists them. Keep it in step with `evergreen-wm/src/shortcuts.rs`.
use super::{
    Message,
    chrome::{self, Fit},
};
use iced::{
    Center, Element, Fill, Task,
    keyboard::key::Named,
    widget::{Column, column, container, operation, row, scrollable, text},
};

type Keys = [(&'static str, &'static str)];

const LIST: &str = "shortcuts";
const WINDOWS: &Keys = &[
    ("Switch windows", "Alt + Tab"),
    ("Choose from the taskbar", "Super + T"),
    ("Snap to a side", "Super + Left / Right"),
    ("Maximize", "Super + Up"),
    ("Restore, then minimize", "Super + Down"),
    ("Move", "Super + drag"),
    ("Resize", "Super + right drag"),
    ("Close", "Alt + F4"),
    ("Send to the other display", "Super + Shift + Left / Right"),
    ("Send to the other workspace", "Super + Shift + PgUp / PgDn"),
];
const DESKTOP: &Keys = &[
    ("Open Start", "Super, or Alt + F1"),
    ("Quick launch", "Super + 1, 2 or 3"),
    ("Show the desktop", "Super + D"),
    ("Switch workspace", "Super + PgUp / PgDn"),
    ("Tray and volume", "Super + B"),
    ("Notifications", "Super + N"),
    ("Take a screenshot", "Print"),
    ("Lock the screen", "Super + L"),
    ("Sign out", "Ctrl + Super + Esc twice"),
];

/// The page has nothing to select, so the keys move the list itself.
pub fn key(key: Named) -> Task<Message> {
    let step = match key {
        Named::ArrowUp => -40.,
        Named::ArrowDown => 40.,
        Named::PageUp => -240.,
        Named::PageDown => 240.,
        Named::Home => f32::MIN,
        Named::End => f32::MAX,
        _ => return Task::none(),
    };
    operation::scroll_by(LIST, scrollable::AbsoluteOffset { x: 0., y: step })
}

pub fn view(fit: Fit) -> Element<'static, Message> {
    let group = |name, keys: &'static Keys| {
        let rows = keys.iter().map(|&(name, keys)| {
            container(
                row![
                    text(name).size(14).width(Fill),
                    text(keys).size(13).color(chrome::MUTED)
                ]
                .spacing(12)
                .align_y(Center),
            )
            .padding([if fit.compact { 4 } else { 7 }, 10])
            .into()
        });
        column![
            text(name).size(13).font(chrome::SEMIBOLD),
            chrome::card(Column::with_children(rows))
        ]
        .spacing(8)
    };
    let groups = column![group("Windows", WINDOWS), group("Desktop", DESKTOP)].spacing(16);
    chrome::page(
        fit,
        chrome::WIDTH,
        chrome::heading(fit, "Keyboard Shortcuts", None),
        chrome::scrolling(LIST, groups),
        None,
    )
}
