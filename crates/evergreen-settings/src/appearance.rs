// SPDX-License-Identifier: GPL-3.0-or-later
//! An independent draft beside Wallpaper. Changing the preview must never
//! publish a portal signal or commit the other tab.
use super::{
    AppColors, Message,
    chrome::{self, Actions, Fit, Symbol, symbol},
    config,
};
use iced::{
    Border, Center, Color, Element, Fill, Task,
    keyboard::key::Named,
    widget::{button, column, container, row, space, text},
};

pub fn tabs(fit: Fit, colors: bool) -> Element<'static, Message> {
    let tab = |name: &'static str, target| {
        let selected = colors == target;
        button(
            text(name)
                .size(if fit.narrow { 13 } else { 14 })
                .font(chrome::SEMIBOLD),
        )
        .padding([6, if fit.narrow { 8 } else { 12 }])
        .on_press_maybe((!selected).then_some(Message::ShowColors(target)))
        .style(move |_, status| chrome::row_style(selected, status))
    };
    row![tab("Wallpaper", false), tab("App colors", true)]
        .spacing(4)
        .into()
}

#[derive(Default)]
pub struct Editor {
    current: Option<AppColors>,
    selected: AppColors,
    pub error: Option<&'static str>,
}

impl Editor {
    pub fn reload(&mut self, colors: AppColors) {
        if self.current.replace(colors) != Some(colors) {
            self.choose(colors);
        }
    }

    pub fn choose(&mut self, next: AppColors) {
        self.error = None;
        self.selected = next;
    }

    pub fn key(&mut self, key: Named) {
        use Named::*;
        match key {
            Home | ArrowUp | ArrowLeft => self.choose(AppColors::Dark),
            End | ArrowDown | ArrowRight => self.choose(AppColors::Light),
            Escape => self.choose(self.current.unwrap_or_default()),
            _ => (),
        }
    }

    fn dirty(&self) -> bool {
        self.current.is_some_and(|c| c != self.selected)
    }

    pub fn save(&self) -> Option<Task<Message>> {
        let current = self.current.filter(|_| self.dirty())?;
        let next = self.selected;
        Some(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    config::save_app_colors(current, next).map(|()| next)
                })
                .await
                .unwrap_or(Err("Could not save settings"))
            },
            Message::ColorsSaved,
        ))
    }

    pub fn view(
        &self,
        fit: Fit,
        width: f32,
        header: Element<'static, Message>,
        invalid: Option<&str>,
        saving: bool,
    ) -> Element<'static, Message> {
        let error = invalid.or(self.error);
        let status = if let Some(error) = error {
            error.to_owned()
        } else if saving {
            "Saving…".into()
        } else if let Some(current) = self.current {
            format!("{} · Current", label(current))
        } else {
            "Loading…".into()
        };
        let gap = if fit.compact { 6 } else { 16 };
        let choices = row![
            self.choice(fit, AppColors::Dark),
            self.choice(fit, AppColors::Light)
        ]
        .spacing(if fit.narrow { 8 } else { 12 });
        let mut body = column![].spacing(gap);
        if fit.size.height >= 434. {
            body = body.push(chrome::heading(fit, "Apps and websites", None));
        }
        let note = if fit.size.height < 434. {
            "For apps and sites that follow the system."
        } else {
            "Apps and websites that follow the system use this preference. Evergreen stays dark."
        };
        body = body.push(choices).push(
            text(note)
                .size(if fit.compact { 12 } else { 14 })
                .color(chrome::MUTED),
        );
        chrome::page(
            fit,
            width,
            header,
            body.into(),
            Some(Actions {
                status,
                error: error.is_some(),
                ready: self.dirty() && !saving && invalid.is_none(),
                dirty: self.dirty() && !saving,
            }),
        )
    }

    fn choice(&self, fit: Fit, scheme: AppColors) -> Element<'static, Message> {
        let selected = self.selected == scheme;
        let caption = row![
            text(label(scheme)).size(14).font(chrome::SEMIBOLD),
            space::horizontal()
        ]
        .push(selected.then(|| symbol(Symbol::Check, 18)))
        .align_y(Center)
        .height(20);
        let pad: u16 = if fit.compact { 6 } else { 12 };
        let content = column![]
            .push((!fit.compact).then(|| sample(scheme, fit.narrow)))
            .push(caption)
            .spacing(u32::from(pad));
        button(content)
            .padding(pad)
            .width(Fill)
            .on_press(Message::Color(scheme))
            .style(move |_, status| {
                let mut style = chrome::row_style(selected, status);
                if !selected && status == button::Status::Active {
                    style.background = Some(chrome::CARD.into());
                }
                style.border =
                    Border::default()
                        .rounded(chrome::RADIUS)
                        .width(1)
                        .color(if selected {
                            chrome::ACCENT
                        } else {
                            chrome::LINE
                        });
                style
            })
            .into()
    }
}

fn label(scheme: AppColors) -> &'static str {
    match scheme {
        AppColors::Dark => "Dark",
        AppColors::Light => "Light",
    }
}

/// Render the same small document in both palettes. No external assets.
fn sample(scheme: AppColors, narrow: bool) -> Element<'static, Message> {
    let (paper, bar, ink, line, accent) = match scheme {
        AppColors::Dark => (
            Color::from_rgb8(28, 30, 34),
            Color::from_rgb8(57, 61, 68),
            Color::WHITE,
            Color::from_rgb8(100, 108, 118),
            chrome::ACCENT,
        ),
        AppColors::Light => (
            Color::WHITE,
            Color::from_rgb8(221, 226, 234),
            Color::from_rgb8(28, 30, 34),
            Color::from_rgb8(181, 190, 201),
            Color::from_rgb8(35, 101, 170),
        ),
    };
    let stripe = move |color: Color, height| {
        container(space::horizontal())
            .height(height)
            .style(move |_| {
                container::Style::default()
                    .background(color)
                    .border(Border::default().rounded(3))
            })
    };
    let title = container(row![
        container(stripe(accent, 5)).width(24),
        space::horizontal(),
        container(stripe(line, 5)).width(12)
    ])
    .padding([7, 10])
    .style(move |_| container::Style::default().background(bar));
    let document = column![
        text("Aa")
            .size(if narrow { 22 } else { 30 })
            .font(chrome::SEMIBOLD)
            .color(ink),
        stripe(line, 4),
        row![
            container(stripe(line, 4)).width(iced::FillPortion(2)),
            space::horizontal()
        ]
    ]
    .spacing(7)
    .padding(if narrow { 10 } else { 16 });
    container(column![title, document])
        .width(Fill)
        .clip(true)
        .style(move |_| {
            container::Style::default()
                .background(paper)
                .border(Border::default().rounded(5))
        })
        .into()
}
