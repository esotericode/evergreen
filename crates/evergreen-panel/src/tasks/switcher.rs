// SPDX-License-Identifier: GPL-3.0-or-later
//! A read-only view of the manager's selection. No layer here takes input.
use super::{Tasks, badge, key_hint, label, layout};
use crate::{Direction, Message, direction::flow, quick::icons::Cache};
use iced::{
    Alignment, Color, Element, Fill, Font, Task,
    widget::{column, container, image, space, text},
    window,
};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};

const ROWS: usize = 5;
const WIDTH: u32 = 420;
const ROW: u32 = 44;
const CHROME: u32 = 88;

impl Tasks {
    pub fn sync_switcher(
        &self,
        surface: &mut Option<window::Id>,
        output: Option<u32>,
    ) -> Task<Message> {
        let preview = self.view.as_ref().and_then(|v| v.state.switcher.as_ref());
        let Some((preview, output)) = preview.zip(output) else {
            return surface.take().map_or_else(Task::none, window::close);
        };
        if surface.is_some() {
            return Task::none();
        }
        let height = CHROME + ROW * preview.order.len().min(ROWS) as u32;
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::px(WIDTH, height),
            anchor: Anchor::empty(),
            layer: Layer::Overlay,
            exclusive_zone: Some(-1),
            keyboard_interactivity: KeyboardInteractivity::None,
            events_transparent: true,
            output_option: OutputOption::GlobalName(output),
            namespace: Some("evergreen-switcher".into()),
            ..Default::default()
        });
        *surface = Some(id);
        task
    }

    pub fn switcher<'a>(&'a self, icons: &'a Cache, dir: Direction) -> Element<'a, Message> {
        let Some(state) = self.view.as_ref().map(|v| &v.state) else {
            return space::horizontal().into();
        };
        let Some(preview) = &state.switcher else {
            return space::horizontal().into();
        };
        let total = preview.order.len();
        let header = flow![
            dir,
            text("Switch windows").size(14).font(Font {
                weight: iced::font::Weight::Semibold,
                ..Font::DEFAULT
            }),
            space::horizontal(),
            text(format!("{} / {total}", preview.selected + 1))
                .size(13)
                .color(Color::from_rgb8(187, 193, 201))
        ]
        .align_y(Alignment::Center)
        .height(32);
        let mut rows = column![header].width(Fill);
        for i in layout::page(total, preview.selected, ROWS) {
            let Some((slot, window)) = state
                .windows
                .iter()
                .enumerate()
                .find(|(_, w)| w.handle == preview.order[i])
            else {
                continue;
            };
            let selected = i == preview.selected;
            let number = self.numbers[slot];
            let icon: Element<_> = if let Some(Some(handle)) = icons.window_icon(&window.app_id) {
                image(handle.clone()).width(22).height(22).into()
            } else {
                // A small window outline when no installed icon is available.
                container(container(space::horizontal()).height(4).style(|_| {
                    container::Style::default().background(Color::from_rgb8(172, 184, 201))
                }))
                .width(20)
                .height(16)
                .style(|_| container::Style {
                    border: iced::Border::default()
                        .rounded(3)
                        .width(1.5)
                        .color(Color::from_rgb8(172, 184, 201)),
                    ..Default::default()
                })
                .into()
            };
            let width = WIDTH as f32
                - 90.
                - if number.is_some() { 38. } else { 0. }
                - if window.minimized { 78. } else { 0. };
            let title = text(layout::compact(label(&window.title, &window.app_id), width))
                .size(14)
                .shaping(text::Shaping::Advanced)
                .wrapping(text::Wrapping::None);
            let mut content = vec![
                container(icon).center_x(24).into(),
                container(title)
                    .width(Fill)
                    .align_x(dir.start())
                    .clip(true)
                    .into(),
            ];
            if window.minimized {
                content.push(
                    text("Minimized")
                        .size(12)
                        .color(Color::from_rgb8(191, 201, 213))
                        .into(),
                );
            }
            if let Some(n) = number {
                content.push(badge(n));
            }
            let item = container(
                dir.row(content)
                    .width(Fill)
                    .spacing(10)
                    .align_y(Alignment::Center),
            )
            .width(Fill)
            .center_y(40)
            .padding([0, 12])
            .style(move |_| {
                if selected {
                    container::Style {
                        text_color: Some(Color::WHITE),
                        background: Some(Color::from_rgb8(45, 65, 86).into()),
                        border: iced::Border::default()
                            .rounded(7)
                            .width(2)
                            .color(Color::from_rgb8(134, 191, 249)),
                        ..Default::default()
                    }
                } else {
                    container::Style::default()
                }
            });
            rows = rows.push(container(item).center_y(ROW as f32));
        }
        let footer = flow![
            dir,
            text("Release Alt to switch").size(12),
            space::horizontal(),
            key_hint("Esc", "Cancel", dir)
        ]
        .align_y(Alignment::Center)
        .height(32);
        container(rows.push(footer))
            .padding(12)
            .width(Fill)
            .height(Fill)
            .style(|_| container::Style {
                text_color: Some(Color::from_rgb8(232, 235, 239)),
                background: Some(Color::from_rgb8(32, 34, 38).into()),
                border: iced::Border::default()
                    .rounded(13)
                    .width(1)
                    .color(Color::from_rgb8(77, 81, 89)),
                ..Default::default()
            })
            .into()
    }
}
