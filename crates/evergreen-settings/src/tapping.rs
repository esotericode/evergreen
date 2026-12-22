// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    Message, Preferences,
    chrome::{self, ACCENT, Fit, MUTED, SEMIBOLD, Symbol},
    config::{self, touchpad::Status},
};
use iced::{
    Border, Center, Element, Fill, Task,
    futures::{SinkExt, Stream},
    keyboard::key::Named,
    widget::{button, column, container, image, mouse_area, row, space, text},
};
use std::sync::LazyLock;
use tokio::sync::watch;

pub fn observe() -> impl Stream<Item = Message> {
    iced::stream::channel(1, async |mut out| {
        let (tx, mut rx) = watch::channel(Status::Checking);
        tokio::spawn(config::touchpad::run(None, tx));
        while rx.changed().await.is_ok() {
            let status = *rx.borrow_and_update();
            if out.send(Message::Input(status)).await.is_err() || status == Status::Unavailable {
                return;
            }
        }
        let _ = out.send(Message::Input(Status::Unavailable)).await;
    })
}

#[derive(Debug, Clone, Copy)]
pub enum Click {
    Left,
    Right,
}

#[derive(Default)]
pub struct Editor {
    status: Status,
    saved: Option<bool>,
    draft: Option<bool>,
    pub error: Option<&'static str>,
    pub click: Option<(Click, std::time::Instant)>,
}

impl Editor {
    pub fn reload(&mut self, saved: Option<bool>) {
        if self.saved != saved {
            self.saved = saved;
            self.draft = None;
            self.error = None;
        }
    }

    pub fn saved(&mut self, enabled: bool) {
        self.reload(Some(enabled));
        self.click = None;
    }

    pub fn update(&mut self, status: Status) {
        self.status = status;
        self.click = None;
        if !matches!(status, Status::Ready { .. }) {
            self.draft = None;
        }
    }

    fn selected(&self) -> bool {
        self.draft.unwrap_or_else(|| self.baseline())
    }

    fn baseline(&self) -> bool {
        self.saved
            .or(match self.status {
                Status::Ready { enabled, .. } => enabled,
                _ => None,
            })
            .unwrap_or(false)
    }

    pub fn key(&mut self, key: Named) {
        if !matches!(self.status, Status::Ready { .. }) {
            return;
        }
        self.draft = match key {
            Named::Escape => None,
            Named::Space => {
                let next = !self.selected();
                (self.baseline() != next).then_some(next)
            }
            _ => return,
        };
        self.error = None;
        self.click = None;
    }

    pub fn save(&mut self) -> Option<Task<Message>> {
        let next = self.draft?;
        let expected = self.saved;
        self.error = None;
        Some(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    config::save_tapping(expected, next).map(|_| next)
                })
                .await
                .unwrap_or(Err("Could not save settings"))
            },
            Message::TapSaved,
        ))
    }
}

fn guide(two: bool, label: &'static str, action: &'static str) -> Element<'static, Message> {
    static FINGERS: LazyLock<[image::Handle; 2]> = LazyLock::new(|| {
        let edge = "M4 3h16q2 0 2 2v14q0 2-2 2H4q-2 0-2-2V5q0-2 2-2z M2 16h20 M12 16v5";
        ["M12 8v3", "M9 8v3 M15 8v3"]
            .map(|taps| config::theme::drawing(&format!("{edge} {taps}"), "#88caff"))
    });
    row![
        image(FINGERS[usize::from(two)].clone())
            .width(26)
            .height(26),
        column![
            text(label).size(13).color(MUTED),
            text(action).size(15).font(SEMIBOLD)
        ]
        .spacing(3)
    ]
    .spacing(12)
    .align_y(Center)
    .width(Fill)
    .into()
}

impl Preferences {
    pub fn touchpad(&self, fit: Fit) -> Element<'_, Message> {
        let editor = &self.tapping;
        let header = chrome::heading(fit, "Touchpad", None);
        let Status::Ready {
            fingers,
            enabled,
            right_click,
        } = editor.status
        else {
            let reason = match editor.status {
                Status::Checking => "Checking for a touchpad…",
                Status::Missing => "No touchpad with tap support connected.",
                _ => "Touchpad settings are unavailable in this session.",
            };
            let body = chrome::card(
                container(
                    row![
                        chrome::symbol(Symbol::Touchpad, 22),
                        text(reason).size(14).color(MUTED)
                    ]
                    .spacing(12)
                    .align_y(Center),
                )
                .padding(14),
            );
            return chrome::page(fit, chrome::WIDTH, header, body, None);
        };
        let checked = editor.selected();
        let check = container(
            checked
                .then(|| chrome::symbol(Symbol::Check, 16))
                .map(Element::from)
                .unwrap_or_else(|| space().into()),
        )
        .center_x(20)
        .center_y(20)
        .style(move |_| {
            container::Style::default()
                .background(if checked {
                    chrome::SELECTED
                } else {
                    chrome::SURFACE
                })
                .border(Border::default().rounded(5).width(1.5).color(if checked {
                    ACCENT
                } else {
                    MUTED
                }))
        });
        let description = if fingers >= 2 {
            "One finger to click, two to right-click."
        } else {
            "Tap with one finger to click."
        };
        let title = column![text("Tap to click").size(15).font(SEMIBOLD)]
            .push((!fit.compact && !fit.narrow).then(|| {
                text("Click without pressing down on the touchpad.")
                    .size(13)
                    .color(MUTED)
            }))
            .spacing(4);
        let toggle = button(row![check, title].spacing(12).align_y(Center).width(Fill))
            .padding(if fit.compact { 8 } else { 14 })
            .on_press_maybe(
                (!self.saving && self.invalid.is_none()).then_some(Message::Key(Named::Space)),
            )
            .style(|_, status| chrome::row_style(false, status));
        let mut card = column![toggle];
        if fit.compact || fit.narrow {
            card = card.push(container(text(description).size(13).color(MUTED)).padding([4, 10]));
        } else {
            let guide = row![guide(false, "One finger", "Click")]
                .push((fingers >= 2).then(|| guide(true, "Two fingers", "Right-click")))
                .spacing(16);
            card = card
                .push(chrome::line())
                .push(container(guide).padding([18, 16]));
        }
        let mut body = column![chrome::card(card)].spacing(18);
        if !fit.compact {
            let result = match editor.click {
                Some((Click::Left, _)) => "Left click",
                Some((Click::Right, _)) => "Right click",
                None if enabled == Some(true) => "Tap here to test",
                None if editor.draft == Some(true) => "Apply to try tapping here",
                None => "Click here to test",
            };
            let active = editor.click.is_some();
            let area = container(
                text(result)
                    .size(14)
                    .color(if active { ACCENT } else { MUTED }),
            )
            .center_x(Fill)
            .center_y(if fit.size.height < 440. { 58 } else { 100 })
            .style(move |_| {
                container::Style::default().border(
                    Border::default()
                        .rounded(chrome::RADIUS)
                        .width(1.)
                        .color(if active { ACCENT } else { chrome::LINE }),
                )
            });
            body = body.push(
                mouse_area(area)
                    .on_press(Message::TestClick(Click::Left))
                    .on_right_press(Message::TestClick(Click::Right)),
            );
        }
        let error = self.invalid.or(editor.error);
        let dirty = editor.draft.is_some();
        let (label, warning) = if let Some(error) = error {
            (error, true)
        } else if self.saving {
            ("Saving…", false)
        } else if dirty {
            ("Not applied", false)
        } else if editor.saved.is_some() && editor.saved != enabled {
            ("Saved, but not active", true)
        } else if enabled.is_none() {
            ("Touchpads differ", true)
        } else if checked && !right_click {
            ("Two-finger mapping differs", true)
        } else if checked {
            ("Tapping is on", false)
        } else {
            ("Tapping is off", false)
        };
        chrome::page(
            fit,
            chrome::WIDTH,
            header,
            body.into(),
            Some(chrome::Actions {
                status: label.into(),
                error: warning,
                dirty: dirty && !self.saving,
                ready: dirty && !self.saving && self.invalid.is_none(),
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready(enabled: bool) -> Status {
        Status::Ready {
            fingers: 3,
            enabled: Some(enabled),
            right_click: true,
        }
    }

    #[test]
    fn a_draft_is_local_until_applied_and_cancels_on_removal() {
        let mut page = Editor::default();
        page.key(Named::Space);
        assert!(page.save().is_none());
        page.update(ready(false));
        page.key(Named::Space);
        assert!(page.selected());
        assert_eq!(page.saved, None);
        page.key(Named::Escape);
        assert!(page.save().is_none());
        page.key(Named::Space);
        page.update(Status::Missing);
        assert!(page.save().is_none());
        page.update(ready(true));
        assert!(page.selected());
        page.key(Named::Space);
        page.key(Named::Space);
        assert!(page.save().is_none());
    }

    #[test]
    fn unrelated_reload_preserves_a_draft_but_a_new_value_replaces_it() {
        let mut page = Editor::default();
        page.update(ready(false));
        page.reload(Some(false));
        page.key(Named::Space);
        page.reload(Some(false));
        assert!(page.selected());
        assert_eq!(page.draft, Some(true));
        page.reload(Some(true));
        assert!(page.selected());
        assert!(page.save().is_none());
        page.reload(None);
        assert!(!page.selected());
    }
}
