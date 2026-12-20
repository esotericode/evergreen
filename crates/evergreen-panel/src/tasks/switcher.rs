// SPDX-License-Identifier: GPL-3.0-or-later
//! A read-only view of the manager's selection. No layer here takes input.
use super::{Tasks, badge, caption, key_hint, layout};
use crate::{Direction, Message, direction::flow, quick::icons::Cache};
use evergreen_state::Window;
use iced::{
    Alignment, Color, Element, Fill, Task,
    widget::{column, container, image, rule, space, text},
    window,
};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
};

const ROWS: usize = 5;
// Five rows and both hints fit on a 640 × 360 logical output.
const WIDTH: u32 = 464;
const ROW: u32 = 52;
const BAND: u32 = 44;
const MUTED: Color = Color::from_rgb8(187, 197, 209);

// The switcher presents a dialog family as one choice. A generic prompt
// title is much easier to identify alongside the document that opened it.
pub(super) fn detail<'a>(
    window: &Window,
    windows: &'a [Window],
    app: Option<&'a str>,
    width: f32,
) -> Option<std::borrow::Cow<'a, str>> {
    if let Some(parent) = window.parent
        && let Some(owner) = windows.iter().find(|w| w.handle == parent)
        && !owner.title.trim().is_empty()
    {
        let document = layout::compact(owner.title.trim(), width - 70.);
        return Some(format!("Dialog for {document}").into());
    }
    app.map(|name| layout::compact(name, width))
}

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
        let height = 2 * BAND + ROW * preview.order.len().min(ROWS) as u32;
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
        let header = container(
            flow![
                dir,
                text("Switch windows").size(16).font(crate::SEMIBOLD),
                space::horizontal(),
                text(format!("{} of {total}", preview.selected + 1))
                    .size(13)
                    .color(MUTED)
            ]
            .align_y(Alignment::Center),
        )
        .padding([0, 10])
        .center_y(BAND);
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
                image(handle.clone()).width(32).height(32).into()
            } else {
                // A small window outline when no installed icon is available.
                container(container(space::horizontal()).height(4).style(|_| {
                    container::Style::default().background(Color::from_rgb8(172, 184, 201))
                }))
                .width(26)
                .height(21)
                .style(|_| container::Style {
                    border: iced::Border::default()
                        .rounded(3)
                        .width(1.5)
                        .color(Color::from_rgb8(172, 184, 201)),
                    ..Default::default()
                })
                .into()
            };
            let (title, app) = caption(window, &state.windows, icons.window_app(&window.app_id));
            let width = WIDTH as f32
                - 92. // margins, padding, icon and gap
                - if number.is_some() { 44. } else { 0. }
                - if window.minimized { 92. } else { 0. };
            let title = layout::title(title, width, 15., crate::SEMIBOLD);
            let subtitle = detail(window, &state.windows, app, width).map(|name| {
                text(name)
                    .size(12)
                    .color(if selected {
                        Color::from_rgb8(205, 225, 247)
                    } else {
                        MUTED
                    })
                    .shaping(text::Shaping::Advanced)
                    .wrapping(text::Wrapping::None)
            });
            let mut content = vec![
                container(icon).center(32).into(),
                container(column![title, subtitle].align_x(dir.start()).spacing(1))
                    .width(Fill)
                    .align_x(dir.start())
                    .clip(true)
                    .into(),
            ];
            if window.minimized {
                content.push(
                    container(text("Minimized").size(12).color(MUTED))
                        .padding([2, 7])
                        .style(|_| container::Style {
                            border: iced::Border::default()
                                .rounded(5)
                                .width(1)
                                .color(Color::from_rgb8(88, 100, 112)),
                            ..Default::default()
                        })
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
            .center_y(48)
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
        let footer = container(
            flow![
                dir,
                text("Release Alt to switch").size(13),
                space::horizontal(),
                key_hint("Tab", "Next", dir),
                space::horizontal().width(16),
                key_hint("Esc", "Cancel", dir)
            ]
            .align_y(Alignment::Center),
        )
        .padding([0, 10])
        .center_y(BAND - 5)
        .style(|_| container::Style {
            text_color: Some(MUTED),
            ..Default::default()
        });
        container(
            rows.push(space::vertical().height(4))
                .push(rule::horizontal(1).style(crate::divider))
                .push(footer),
        )
        .padding([0, 12])
        .width(Fill)
        .height(Fill)
        .style(crate::popup_style)
        .into()
    }
}
