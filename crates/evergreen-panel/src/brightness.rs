// SPDX-License-Identifier: GPL-3.0-or-later
//! One short-lived, input-transparent surface on the bar output.
use crate::{Direction, Message, SEMIBOLD, flow};
use evergreen_settings::theme;
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill, Task,
    futures::SinkExt,
    widget::{container, image, progress_bar, text},
    window,
};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings, OutputOption,
};
use std::{os::unix::net::UnixStream, sync::LazyLock, time::Duration};
use tokio::{io::AsyncReadExt, time::timeout};

pub fn listen(stream: Option<&UnixStream>) -> Task<Message> {
    let Some(stream) = stream else {
        return Task::none();
    };
    let Ok(socket) = stream.try_clone() else {
        return Task::none();
    };
    Task::run(
        iced::stream::channel(1, async move |mut output| {
            if socket.set_nonblocking(true).is_err() {
                return;
            }
            let Ok(mut reader) = tokio::net::UnixStream::from_std(socket) else {
                return;
            };
            while let Ok(mut value) = reader.read_u8().await {
                loop {
                    if output.send(Message::Brightness(Some(value))).await.is_err() {
                        return;
                    }
                    match timeout(Duration::from_millis(1250), reader.read_u8()).await {
                        Ok(Ok(next)) => value = next,
                        _ => break,
                    }
                }
                if output.send(Message::Brightness(None)).await.is_err() {
                    return;
                }
            }
        }),
        |message| message,
    )
}

#[derive(Default)]
pub struct Meter {
    pub surface: Option<window::Id>,
    value: u8,
}

impl Meter {
    pub fn show(&mut self, level: Option<u8>, output: Option<u32>) -> Task<Message> {
        let (Some(level), Some(output)) = (level, output) else {
            return self.surface.take().map_or_else(Task::none, window::close);
        };
        self.value = level;
        if self.surface.is_some() {
            return Task::none();
        }
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::px(252, 52),
            anchor: Anchor::Bottom,
            margin: Some(Margin {
                bottom: 86,
                ..Default::default()
            }),
            layer: Layer::Overlay,
            exclusive_zone: Some(-1),
            keyboard_interactivity: KeyboardInteractivity::None,
            events_transparent: true,
            output_option: OutputOption::GlobalName(output),
            namespace: Some("evergreen-brightness".into()),
            ..Default::default()
        });
        self.surface = Some(id);
        task
    }

    pub fn view(&self, dir: Direction) -> Element<'_, Message> {
        static SUN: LazyLock<image::Handle> = LazyLock::new(|| {
            theme::drawing(
                "M17 12a5 5 0 1 1-10 0a5 5 0 1 1 10 0 M12 1.5v2 M12 20.5v2 M1.5 12h2 M20.5 12h2 M4.6 4.6l1.4 1.4 M18 18l1.4 1.4 M4.6 19.4L6 18 M18 6l1.4-1.4",
                "#f5f6f7",
            )
        });
        let sun = image(SUN.clone()).width(22).height(22);
        let content = if self.value <= 100 {
            let bar = progress_bar(0.0..=100.0, f32::from(self.value))
                .girth(6)
                .length(Fill)
                .style(|_| progress_bar::Style {
                    background: Color::from_rgb8(81, 86, 93).into(),
                    bar: theme::ACCENT.into(),
                    border: Border::default().rounded(3),
                });
            let number = text(format!("{}%", self.value))
                .font(SEMIBOLD)
                .size(15)
                .width(43)
                .align_x(dir.opposite().start());
            flow![dir, sun, bar, number]
        } else {
            flow![
                dir,
                sun,
                text("Brightness unavailable")
                    .size(15)
                    .width(Fill)
                    .align_x(Center)
            ]
        };
        container(content.spacing(12).align_y(Center))
            .padding([0, 16])
            .center_y(Fill)
            .width(Fill)
            .style(|_| {
                container::Style::default()
                    .background(theme::SURFACE)
                    .border(Border::default().rounded(12).width(1).color(theme::LINE))
            })
            .into()
    }
}
