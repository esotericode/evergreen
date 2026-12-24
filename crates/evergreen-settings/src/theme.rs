// SPDX-License-Identifier: GPL-3.0-or-later
//! Grove's colors and line drawings, shared by the shell and Settings so the
//! same state never has two slightly different tones.
use iced::{
    Border, Color, Element, Theme,
    widget::{container, image, image::Handle, scrollable, text_input},
};
use std::sync::LazyLock;

/// The taskbar, active title bars and the Settings sidebar.
pub const BAR: Color = Color::from_rgb8(26, 26, 26);
/// Menus and the body of a window.
pub const SURFACE: Color = Color::from_rgb8(35, 35, 35);
/// A group of related rows on a surface.
pub const CARD: Color = Color::from_rgb8(45, 45, 45);
pub const LINE: Color = Color::from_rgb8(65, 65, 65);
pub const HOVER: Color = Color::from_rgb8(57, 57, 57);
pub const SELECTED: Color = Color::from_rgb8(45, 58, 72);
pub const PRESSED: Color = Color::from_rgb8(64, 75, 86);
pub const MUTED: Color = Color::from_rgb8(187, 197, 209);
pub const ACCENT: Color = Color::from_rgb8(136, 202, 255);
pub const ERROR: Color = Color::from_rgb8(255, 164, 148);
/// A button that shows its shape before it is pointed at.
pub const RAISED: Color = Color::from_rgb8(50, 50, 50);
pub const RAISED_HOVER: Color = Color::from_rgb8(72, 72, 72);
/// The window and the workspace in use on the taskbar, with their outline.
pub const CURRENT: Color = Color::from_rgb8(62, 62, 62);
pub const CURRENT_EDGE: Color = Color::from_rgb8(150, 188, 227);
/// The outline of menus, hints and raised buttons.
pub const EDGE: Color = Color::from_rgb8(88, 88, 88);
/// The unfilled part of a slider or meter.
pub const TRACK: Color = Color::from_rgb8(84, 88, 93);

/// Key caps, number badges and other marks inside a control.
pub const MARK_RADIUS: u32 = 4;
/// Buttons, rows, fields and tray cells.
pub const RADIUS: u32 = 6;
/// Cards, menus and other surfaces that hold controls.
pub const PANEL_RADIUS: u32 = 8;

/// Every row, cell and button answers in the same order: a press shows first,
/// then the pointer, then the selection.
pub fn fill(rest: Color, selected: bool, hovered: bool, pressed: bool) -> Color {
    match (pressed, hovered, selected) {
        (true, ..) => PRESSED,
        (_, true, true) => Color::from_rgb8(52, 67, 83),
        (_, true, false) => HOVER,
        (_, _, true) => SELECTED,
        _ => rest,
    }
}

/// The outline around the row or cell that Enter would act on.
pub fn ring(selected: bool) -> Border {
    // A transparent outline would still trim the fill inside it.
    Border::default()
        .rounded(RADIUS)
        .width(if selected { 1.5 } else { 0. })
        .color(ACCENT)
}

/// The search field in Start and in the application chooser.
pub fn field(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = text_input::default(theme, status);
    style.background = Color::from_rgb8(25, 25, 25).into();
    style.placeholder = Color::from_rgb8(174, 179, 186);
    style.border = Border::default().rounded(RADIUS).width(1).color(
        if matches!(status, text_input::Status::Focused { .. }) {
            ACCENT
        } else {
            EDGE
        },
    );
    style
}

/// Rasterize an original 24-unit line drawing in one color.
pub fn drawing(path: &str, color: &str) -> Handle {
    shape(path, color, "none")
}

/// The same outline with its inside painted too.
pub fn filled(path: &str, color: &str) -> Handle {
    shape(path, color, color)
}

fn shape(path: &str, color: &str, fill: &str) -> Handle {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path d="{path}" fill="{fill}" stroke="{color}" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"/></svg>"##
    );
    crate::icons::svg(svg.as_bytes()).expect("built-in icon")
}

/// The Evergreen tree, cut into slices. It is the whole label of the Start
/// button, so it has to read at 26 pixels.
pub static TREE: LazyLock<Handle> = LazyLock::new(|| {
    let slices = [
        ("M12 1.6L15.4 6.6H8.6Z", "#a9e6c1"),
        ("M10 9H14L18 13.2H6Z", "#7fcf9f"),
        ("M8.6 15.6H15.4L20.6 20H3.4Z", "#5fb387"),
    ]
    .map(|(path, color)| format!(r#"<path d="{path}" fill="{color}" stroke="{color}"/>"#))
    .concat();
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><g stroke-width="1.4" stroke-linejoin="round">{slices}</g><rect x="10.7" y="21.4" width="2.6" height="2.4" rx=".8" fill="#4f9f76"/></svg>"##
    );
    crate::icons::svg(svg.as_bytes()).expect("built-in icon")
});

pub static CHECK: LazyLock<Handle> = LazyLock::new(|| drawing("M5 12.5l5 5 9.5-11", "#88caff"));

/// The box of an on or off choice. The row around it takes the press.
pub fn checkbox<'a, Message: 'a>(checked: bool) -> Element<'a, Message> {
    container(checked.then(|| image(CHECK.clone()).width(16).height(16)))
        .center_x(20)
        .center_y(20)
        .style(move |_| {
            container::Style::default()
                .background(if checked { SELECTED } else { SURFACE })
                .border(
                    Border::default()
                        .rounded(MARK_RADIUS)
                        .width(1.5)
                        .color(if checked { ACCENT } else { MUTED }),
                )
        })
        .into()
}

/// Pair with [`scrollbar`]. The track stays invisible beside a short list.
pub fn scroller(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    let tone = match status {
        scrollable::Status::Active { .. } => 88,
        _ => 120,
    };
    let rail = &mut style.vertical_rail;
    rail.background = None;
    rail.scroller.background = Color::from_rgb8(tone, tone, tone).into();
    rail.scroller.border = Border::default().rounded(3);
    style
}

pub fn scrollbar(spacing: u32) -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(6)
            .scroller_width(6)
            .spacing(spacing),
    )
}
