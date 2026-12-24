// SPDX-License-Identifier: GPL-3.0-or-later
//! Shell actions use a consistent stroke even without a desktop icon theme.
use crate::Message;
use evergreen_settings::theme;
use iced::{Element, widget::image};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub enum Symbol {
    Desktop,
    Keys,
    About,
    Exit,
    Search,
    Restore,
    Workspaces,
    Lock,
    Settings,
    Power,
    Sleep,
    Restart,
    Close,
    Bell,
    Play,
    Screenshot,
    Up,
    Star,
    StarFilled,
}

// Original 24-unit line drawings, rasterized once at twice the largest size.
const PATHS: [&str; 19] = [
    "M4 4h16q1 0 1 1v11q0 1-1 1H4q-1 0-1-1V5q0-1 1-1z M12 17v3 M8 20h8",
    "M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2z M6 9h.1M10 9h.1M14 9h.1M18 9h.1 M6 12h.1M10 12h.1M14 12h.1M18 12h.1 M8 15h8",
    "M21 12a9 9 0 1 1-18 0a9 9 0 1 1 18 0 M12 8v.2 M11 11h1v5h1",
    "M10 4H5v16h5 M10 12h11 M16 7l5 5-5 5",
    "M17 10.5a6.5 6.5 0 1 1-13 0a6.5 6.5 0 1 1 13 0 M15.5 15.5L21 21",
    "M4 8h12v12H4z M8 8V4h12v12h-4",
    "M3 5h7v14H3z M14 5h7v14h-7z",
    "M7 10V7a5 5 0 0 1 10 0v3 M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2z M12 14v3",
    "M10.2 5.3 L10.4 2.8 L13.6 2.8 L13.8 5.3 L15.4 6.0 L17.4 4.4 L19.6 6.6 L18.0 8.6 L18.7 10.2 L21.2 10.4 L21.2 13.6 L18.7 13.8 L18.0 15.4 L19.6 17.4 L17.4 19.6 L15.4 18.0 L13.8 18.7 L13.6 21.2 L10.4 21.2 L10.2 18.7 L8.6 18.0 L6.6 19.6 L4.4 17.4 L6.0 15.4 L5.3 13.8 L2.8 13.6 L2.8 10.4 L5.3 10.2 L6.0 8.6 L4.4 6.6 L6.6 4.4 L8.6 6.0z M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0",
    "M12 2.5v9 M6.4 5.5a9 9 0 1 0 11.2 0",
    "M20 14a9 9 0 0 1-10-11a9 9 0 1 0 10 11z",
    "M20 5v6h-6 M20 11a8 8 0 1 0-1 6",
    "M6 6l12 12 M18 6L6 18",
    "M6 17v-6a6 6 0 0 1 12 0v6l1.5 2h-15z M10 21.5h4",
    "M8 5l11 7-11 7z",
    "M4 8V5q0-1 1-1h3 M16 4h3q1 0 1 1v3 M20 16v3q0 1-1 1h-3 M8 20H5q-1 0-1-1v-3 M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0",
    "M5 15l7-7 7 7",
    STAR,
    STAR,
];
const STAR: &str = "M12 3.2l2.7 5.6 6.1.9-4.4 4.3 1 6.1-5.4-2.9-5.4 2.9 1-6.1L3.2 9.7l6.1-.9z";

pub fn icon(symbol: Symbol, size: u32) -> Element<'static, Message> {
    graphic(symbol, size).into()
}

pub fn graphic(symbol: Symbol, size: u32) -> image::Image {
    static IMAGES: LazyLock<[image::Handle; PATHS.len()]> = LazyLock::new(|| {
        let mut images = PATHS.map(|path| theme::drawing(path, "#dbe1e8"));
        images[Symbol::StarFilled as usize] = theme::filled(STAR, "#dbe1e8");
        images
    });
    image(IMAGES[symbol as usize].clone())
        .width(size)
        .height(size)
}
