// SPDX-License-Identifier: GPL-3.0-or-later
//! Each application role keeps its own draft and Apply action.
use super::{
    Message, Preferences,
    chrome::{self, Choice, Fit, Symbol, choice, symbol},
    config::desktop::App,
};
use iced::{
    Element, Task,
    widget::{column, container},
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
        let (note, body, actions) = if self.web {
            (
                "Opens HTTP and HTTPS links for this account.",
                self.browsers(fit),
                self.browser.actions(self.saving),
            )
        } else {
            (
                "Opens from Evergreen’s Terminal shortcuts.",
                self.terminals(fit),
                self.terminal_actions(),
            )
        };
        let part = |name, value, web| chrome::Part {
            name,
            value: Some(value),
            selected: self.web == web,
            show: Message::WebLinks(web),
        };
        let parts = [
            part("Terminal", self.terminal.summary(), false),
            part("Web links", self.browser.summary(), true),
        ];
        let header = column![chrome::tabbed(
            fit,
            chrome::WIDTH,
            "Applications",
            parts,
            None
        )]
        .push((!fit.compact).then(|| chrome::note(note)))
        .spacing(10);
        chrome::page(fit, chrome::WIDTH, header.into(), body, Some(actions))
    }
}
