// SPDX-License-Identifier: GPL-3.0-or-later
//! Controls that more than one surface uses.
use crate::{SEMIBOLD, direction::Direction, tasks};
use evergreen_settings::theme;
use iced::{
    Border, Color, Element,
    widget::{button, column, container, image, keyed, keyed_column, space, text},
};

/// Rows that keep their state when others come and go. Iced expects each key to
/// stay the same kind of widget, and panics when a card turns into a button.
/// The column around each row looks at the kind too.
pub fn keyed<'a, M: 'a>(
    rows: impl IntoIterator<Item = (u64, Element<'a, M>)>,
) -> keyed::Column<'a, u64, M> {
    keyed_column(
        rows.into_iter()
            .map(|(key, row)| (key, column![row].into())),
    )
}

/// A symbol from the paths of a 24 pixel square.
pub fn glyph(body: &str) -> image::Handle {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round">{body}</svg>"#
    );
    evergreen_settings::icons::svg(svg.as_bytes()).expect("built-in icon")
}

pub fn small<'a>(value: impl text::IntoFragment<'a>, color: Color) -> text::Text<'a> {
    text(value)
        .size(13)
        .color(color)
        .wrapping(text::Wrapping::None)
}

/// A name from outside, cut to the width that is left for it.
pub fn title(name: &str, width: f32, strong: bool) -> text::Text<'static> {
    let font = if strong {
        SEMIBOLD
    } else {
        iced::Font::DEFAULT
    };
    text(tasks::layout::fitted(name, width, 14., font).into_owned())
        .size(14)
        .font(font)
        .shaping(text::Shaping::Advanced)
        .wrapping(text::Wrapping::None)
}

pub fn card(_: &iced::Theme) -> container::Style {
    container::Style {
        border: Border::default().rounded(theme::RADIUS),
        ..Default::default()
    }
    .background(theme::CARD)
}

pub fn switch<M: Clone + 'static>(
    on: bool,
    selected: bool,
    dir: Direction,
    press: M,
) -> Element<'static, M> {
    let knob = container(space()).width(14).height(14).style(|_| {
        container::Style {
            border: Border::default().rounded(7),
            ..Default::default()
        }
        .background(Color::WHITE)
    });
    let track = container(knob)
        .width(38)
        .height(20)
        .padding(3)
        .align_x(if on { dir.opposite() } else { dir }.start())
        .style(move |_| {
            container::Style {
                border: Border::default().rounded(10),
                ..Default::default()
            }
            .background(if on {
                Color::from_rgb8(77, 134, 184)
            } else {
                theme::TRACK
            })
        });
    button(track)
        .padding(4)
        .on_press(press)
        .style(move |_, status| {
            button::Style {
                border: theme::ring(selected),
                ..Default::default()
            }
            .with_background(theme::fill(
                theme::SURFACE,
                false,
                status == button::Status::Hovered,
                status == button::Status::Pressed,
            ))
        })
        .into()
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::widget::Tree;

    #[test]
    fn a_row_can_turn_into_another_kind_of_widget() {
        let card = || Element::<()>::from(container("Name"));
        let row = || Element::<()>::from(button("Name"));
        let list = |row| Element::from(keyed([(1, row)]));
        let mut tree = Tree::new(list(card()));
        for now in [row, card, row] {
            tree.diff(list(now()));
            assert!(tree.children[0].children[0].tag == now().as_widget().tag());
        }
    }
}
