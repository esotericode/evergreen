// SPDX-License-Identifier: GPL-3.0-or-later
//! Each application role keeps its own draft and Apply action.
use super::{
    Message, Preferences,
    chrome::{self, Actions, Choice, Fit, Symbol, choice, symbol},
    config::desktop::App,
};
use iced::{
    Border, Center, Element, Fill, Task,
    widget::{button, column, container, row, text},
};

impl Preferences {
    pub(super) fn reveal_application(&self) -> Task<Message> {
        if self.web {
            self.browser.reveal()
        } else {
            self.terminal.reveal()
        }
    }

    /// An installed app, or the drawing for its role when nothing is chosen.
    fn role_icon(&self, app: Option<&App>, web: bool, size: u32) -> Element<'static, Message> {
        if app.is_some() {
            return self.quick.icon(app, size);
        }
        let role = if web { Symbol::Globe } else { Symbol::Terminal };
        container(symbol(role, size * 4 / 5)).center(size).into()
    }

    /// Both roles stay visible with what they open. The chosen one is edited
    /// in the list below.
    fn role<'a>(&'a self, fit: Fit, web: bool) -> Element<'a, Message> {
        let active = self.web == web;
        let (title, summary, app) = if web {
            ("Web links", self.browser.summary(), self.browser.chosen())
        } else {
            ("Terminal", self.terminal.summary(), self.terminal.chosen())
        };
        let content: Element<'a, Message> = if fit.compact || fit.narrow {
            container(text(title).size(13)).center_x(Fill).into()
        } else {
            row![
                self.role_icon(app, web, 28),
                chrome::label(fit, title, Some(summary), iced::Color::WHITE)
            ]
            .spacing(12)
            .align_y(Center)
            .into()
        };
        button(content)
            .padding(if fit.compact || fit.narrow {
                [5, 8]
            } else {
                [9, 12]
            })
            .width(Fill)
            .on_press_maybe((!active).then_some(Message::WebLinks(web)))
            .style(move |_, status| {
                let mut style = chrome::row_style(active, status);
                if !active && status == button::Status::Active {
                    style.background = Some(chrome::CARD.into());
                }
                style.border =
                    Border::default()
                        .rounded(chrome::RADIUS)
                        .width(1)
                        .color(if active {
                            chrome::ACCENT
                        } else {
                            iced::Color::TRANSPARENT
                        });
                style
            })
            .into()
    }

    pub(super) fn choice<'a>(
        &self,
        fit: Fit,
        action: Message,
        app: Option<&'a App>,
        detail: Option<&'a str>,
        current: bool,
        selected: bool,
    ) -> Element<'a, Message> {
        choice(
            fit,
            action,
            Choice {
                icon: self.role_icon(app, self.web, fit.icon()),
                name: app.map_or("Automatic", |app| app.name.as_str()),
                detail,
                current,
                selected,
                cursor: selected,
            },
        )
    }

    pub(super) fn applications(&self, fit: Fit) -> Element<'_, Message> {
        let (note, body, status, error, ready, dirty) = if self.web {
            let (status, error) = self.browser.status(self.saving);
            (
                "Opens HTTP and HTTPS links for this account.",
                self.browsers(fit),
                status,
                error,
                self.browser.ready() && !self.saving,
                self.browser.dirty(),
            )
        } else {
            let (status, error) = self.terminal_status();
            (
                "Opens from Evergreen’s Terminal shortcuts.",
                self.terminals(fit),
                status,
                error,
                self.terminal_ready(),
                self.terminal.dirty(),
            )
        };
        let roles = row![self.role(fit, false), self.role(fit, true)].spacing(if fit.compact {
            6
        } else {
            10
        });
        let gap = if fit.compact { 6 } else { 14 };
        // The two roles already name the page on a short window.
        let header = column![]
            .push((!fit.compact).then(|| chrome::heading(fit, "Default applications", None)))
            .push(roles)
            .push((!fit.compact).then(|| text(note).size(13).color(chrome::MUTED)))
            .spacing(gap);
        chrome::page(
            fit,
            chrome::WIDTH,
            header.into(),
            body,
            Some(Actions {
                status: status.into(),
                error,
                ready,
                dirty: dirty && !self.saving,
            }),
        )
    }
}
