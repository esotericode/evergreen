// SPDX-License-Identifier: GPL-3.0-or-later
//! Shell actions use a consistent stroke even without a desktop icon theme.
use crate::{Message, quick::icons};
use iced::{Element, widget::image};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub enum Symbol {
    Grid,
    Desktop,
    Keys,
    About,
    Close,
    Exit,
    Search,
    Next,
    Back,
    Restore,
    Workspaces,
    ArrowLeft,
    ArrowRight,
    Lock,
}

// Original 24-unit line drawings, rasterized once at twice the largest size.
const PATHS: [&str; 14] = [
    "M4 4h6v6H4z M14 4h6v6h-6z M4 14h6v6H4z M14 14h6v6h-6z",
    "M4 4h16q1 0 1 1v11q0 1-1 1H4q-1 0-1-1V5q0-1 1-1z M12 17v3 M8 20h8",
    "M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2z M6 9h.1M10 9h.1M14 9h.1M18 9h.1 M6 12h.1M10 12h.1M14 12h.1M18 12h.1 M8 15h8",
    "M21 12a9 9 0 1 1-18 0a9 9 0 1 1 18 0 M12 8v.2 M11 11h1v5h1",
    "M6 6l12 12 M18 6L6 18",
    "M10 4H5v16h5 M10 12h11 M16 7l5 5-5 5",
    "M17 10.5a6.5 6.5 0 1 1-13 0a6.5 6.5 0 1 1 13 0 M15.5 15.5L21 21",
    "M9 5l7 7-7 7",
    "M15 5l-7 7 7 7",
    "M4 8h12v12H4z M8 8V4h12v12h-4",
    "M3 5h7v14H3z M14 5h7v14h-7z",
    "M20 12H4 M11 5l-7 7 7 7",
    "M4 12h16 M13 5l7 7-7 7",
    "M7 10V7a5 5 0 0 1 10 0v3 M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2z M12 14v3",
];

pub fn icon(symbol: Symbol, size: u32) -> Element<'static, Message> {
    graphic(symbol, size).into()
}

pub fn graphic(symbol: Symbol, size: u32) -> image::Image {
    static IMAGES: LazyLock<[image::Handle; PATHS.len()]> = LazyLock::new(|| {
        PATHS.map(|d| {
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path d="{d}" fill="none" stroke="#dbe1e8" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"/></svg>"##);
            icons::svg(svg.as_bytes()).expect("built-in icon")
        })
    });
    image(IMAGES[symbol as usize].clone())
        .width(size)
        .height(size)
}
