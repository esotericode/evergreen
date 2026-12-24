// SPDX-License-Identifier: GPL-3.0-or-later
//! Controls that more than one surface uses.
use evergreen_settings::theme;
use iced::{
    Color, Element,
    widget::{button, container, text},
};

/// A labeled button. Without a message it cannot be pressed. The one that
/// Enter stands for is the primary one.
pub fn action<M: Clone + 'static>(
    label: &'static str,
    width: u32,
    press: Option<M>,
    (selected, primary): (bool, bool),
) -> Element<'static, M> {
    let usable = press.is_some();
    let label = text(label).size(14).wrapping(text::Wrapping::None);
    button(container(label).center_x(width).center_y(32))
        .padding(0)
        .on_press_maybe(press)
        .style(move |_, status| {
            let rest = if primary && usable {
                theme::SELECTED
            } else {
                theme::RAISED
            };
            let border = match (selected, primary && usable) {
                (true, _) => theme::ring(true),
                (_, true) => theme::ring(true).width(1),
                _ => theme::ring(true).width(1).color(theme::EDGE),
            };
            button::Style {
                text_color: if usable { Color::WHITE } else { theme::MUTED },
                border,
                ..Default::default()
            }
            .with_background(theme::fill(
                rest,
                selected,
                status == button::Status::Hovered,
                status == button::Status::Pressed,
            ))
        })
        .into()
}
