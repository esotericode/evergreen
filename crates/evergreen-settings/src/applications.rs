// SPDX-License-Identifier: GPL-3.0-or-later
//! Each application role keeps its own draft and Apply action.
use super::{ACCENT, MUTED, Message, Preferences, footer, heading, rgb};
use iced::{
    Border, Center, Color, Element, Fill, Size, Task,
    widget::{button, column, container, row, text},
};

pub(super) fn choice<'a>(
    action: Message,
    current: bool,
    selected: bool,
    name: &'a str,
    detail: Option<String>,
    compact: bool,
) -> Element<'a, Message> {
    let mut label = column![text(name).size(15).wrapping(text::Wrapping::None)]
        .width(Fill)
        .clip(true);
    if let Some(detail) = detail {
        label = label.push(
            text(detail)
                .size(12)
                .color(MUTED)
                .wrapping(text::Wrapping::None),
        );
    }
    let ring = container(iced::widget::space())
        .width(16)
        .height(16)
        .style(move |_| {
            container::Style::default().border(
                Border::default()
                    .rounded(10)
                    .width(if selected { 5 } else { 1 })
                    .color(if selected { ACCENT } else { MUTED }),
            )
        });
    let mut line = row![ring, label].spacing(12).align_y(Center);
    if current {
        line = line.push(text("Current").size(13).color(ACCENT));
    }
    button(container(line).center_y(Fill))
        .width(Fill)
        .height(if compact { 37 } else { 50 })
        .padding([if compact { 1 } else { 2 }, 12])
        .on_press(action)
        .style(move |_, status| {
            let color = match (selected, status) {
                (_, button::Status::Pressed) => rgb(43, 65, 84),
                (true, _) => rgb(45, 58, 72),
                (false, button::Status::Hovered) => rgb(58, 58, 58),
                _ => rgb(41, 41, 41),
            };
            button::Style {
                background: Some(color.into()),
                text_color: Color::WHITE,
                border: Border::default().rounded(7),
                ..Default::default()
            }
        })
        .into()
}

impl Preferences {
    pub(super) fn reveal_application(&self) -> Task<Message> {
        if self.web {
            self.browser.reveal()
        } else {
            self.terminal.reveal()
        }
    }

    fn role<'a>(&self, web: bool, summary: &'a str, narrow: bool) -> Element<'a, Message> {
        let active = self.web == web;
        let title = if web { "Web links" } else { "Terminal" };
        let label = if narrow {
            container(text(title).size(14)).center_x(Fill)
        } else {
            container(
                column![
                    text(title).size(15),
                    text(summary)
                        .size(12)
                        .color(MUTED)
                        .wrapping(text::Wrapping::None)
                ]
                .spacing(3)
                .width(Fill)
                .clip(true),
            )
            .width(Fill)
        };
        button(label)
            .padding([if narrow { 6 } else { 11 }, 12])
            .width(Fill)
            .on_press_maybe((!active).then_some(Message::WebLinks(web)))
            .style(move |_, status| button::Style {
                text_color: if active { ACCENT } else { Color::WHITE },
                background: Some(
                    if active {
                        rgb(42, 55, 68)
                    } else if status == button::Status::Hovered {
                        rgb(52, 52, 52)
                    } else {
                        rgb(35, 35, 35)
                    }
                    .into(),
                ),
                border: Border::default().rounded(7),
                ..Default::default()
            })
            .into()
    }

    pub(super) fn applications(&self, size: Size) -> Element<'_, Message> {
        let compact = size.height < 368.;
        let narrow = size.width < 610. || compact;
        let padding = if compact {
            8
        } else if narrow {
            12
        } else {
            24
        };
        let gap = if compact { 6 } else { 16 };
        let terminal = self.role(false, self.terminal.summary(), narrow);
        let web = self.role(true, self.browser.summary(), narrow);

        let (title, note, body, status, error, ready) = if self.web {
            let (status, error) = self.browser.status(self.saving);
            (
                "Web browser",
                if narrow {
                    "HTTP and HTTPS for this account."
                } else {
                    "Opens HTTP and HTTPS links for this account."
                },
                self.browser.list(compact),
                status,
                error,
                self.browser.ready() && !self.saving,
            )
        } else {
            let (status, error) = self.terminal_status();
            (
                "Default terminal",
                if narrow {
                    "For Evergreen’s Terminal shortcuts."
                } else {
                    "Choose which app opens from Evergreen’s Terminal shortcuts."
                },
                self.terminals(compact),
                status,
                error,
                self.terminal_ready(),
            )
        };
        let mut header = column![].spacing(4);
        if !narrow {
            header = header.push(heading(title, false));
        }
        header = header.push(text(note).size(if compact { 12 } else { 14 }).color(MUTED));
        let editor = column![header, body, footer(status.into(), error, ready)]
            .spacing(gap)
            .width(Fill)
            .height(Fill);
        let content: Element<'_, Message> = if narrow {
            column![row![terminal, web].spacing(5), editor]
                .spacing(gap)
                .into()
        } else {
            row![column![terminal, web].width(158).spacing(5), editor]
                .spacing(22)
                .into()
        };
        container(content)
            .max_width(1000)
            .padding(padding)
            .center(Fill)
            .into()
    }
}
