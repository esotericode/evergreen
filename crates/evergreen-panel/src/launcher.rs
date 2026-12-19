// SPDX-License-Identifier: GPL-3.0-or-later
//! Menu filtering and navigation operate only on known entries.
use crate::{Message, QUERY, terminal::Terminal};
use iced::{
    Border, Color, Element, Fill,
    widget::{button, column, container, row, rule, space, text, text_input},
    window,
};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Terminal,
    About,
    Dismiss,
    Exit,
}

impl Entry {
    const ALL: [Self; 4] = [Self::Terminal, Self::About, Self::Dismiss, Self::Exit];

    fn label(self) -> &'static str {
        match self {
            Self::Terminal => "Terminal",
            Self::About => "About Evergreen",
            Self::Dismiss => "Close menu",
            Self::Exit => "Exit panel",
        }
    }

    fn matches(self, query: &str) -> bool {
        self.label()
            .to_lowercase()
            .contains(&query.trim().to_lowercase())
    }
}

#[derive(Default)]
pub struct Launcher {
    pub terminal: Option<Arc<Terminal>>,
    pub query: String,
    selected: Option<Entry>,
    about: bool,
}

impl Launcher {
    pub fn edit(&mut self, query: String) {
        self.query = query;
        self.selected = None;
        self.about = false;
    }

    pub fn toggle_about(&mut self) {
        self.query.clear();
        self.selected = None;
        self.about = !self.about;
    }

    pub fn choice(&self) -> Option<Entry> {
        self.selected(&self.entries())
    }

    pub fn entries(&self) -> Vec<Entry> {
        let query = &self.query;
        Entry::ALL
            .into_iter()
            .filter(|item| match item {
                Entry::Terminal => self.terminal.as_ref().is_some_and(|terminal| {
                    item.matches(query)
                        || terminal
                            .name
                            .to_lowercase()
                            .contains(&query.trim().to_lowercase())
                }),
                _ => item.matches(query),
            })
            .collect()
    }

    pub fn navigate(&mut self, down: bool) {
        let entries = self.entries();
        let n = entries.len();
        if n == 0 {
            return;
        }
        let current = entries.iter().position(|&e| Some(e) == self.selected);
        let index = match (current, down) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.selected = Some(entries[index]);
    }

    fn selected(&self, entries: &[Entry]) -> Option<Entry> {
        match entries {
            [only] => Some(*only),
            _ => self.selected.filter(|entry| entries.contains(entry)),
        }
    }

    pub fn view(&self, id: window::Id, launching: bool) -> Element<'_, Message> {
        let query = &self.query;
        let matches = self.entries();
        let selected = self.selected(&matches);
        let entry = |item: Entry| {
            let active = selected == Some(item);
            let mut label = column![text(item.label()).size(14)];
            if item == Entry::Terminal
                && let Some(app) = &self.terminal
            {
                label = label.push(
                    text(&app.name)
                        .size(12)
                        .color(Color::from_rgb8(187, 197, 209))
                        .wrapping(iced::widget::text::Wrapping::None),
                );
            }
            button(container(label).width(Fill).clip(true))
                .width(Fill)
                .style(move |_, status| {
                    let color = match status {
                        button::Status::Pressed => Color::from_rgb8(64, 75, 86),
                        button::Status::Hovered => Color::from_rgb8(57, 57, 57),
                        _ if active => Color::from_rgb8(45, 58, 72),
                        _ => Color::TRANSPARENT,
                    };
                    button::Style {
                        text_color: Color::WHITE,
                        border: Border {
                            width: 1.,
                            radius: 5.into(),
                            color: if active {
                                Color::from_rgb8(136, 202, 255)
                            } else {
                                Color::TRANSPARENT
                            },
                        },
                        ..Default::default()
                    }
                    .with_background(color)
                })
                .padding([6, 8])
                .on_press(Message::Activate(id, item))
        };
        let content: Element<'_, Message> = if query.is_empty() {
            let mut apps = column![section("APPLICATIONS")].width(Fill);
            if self.terminal.is_some() {
                apps = apps.push(entry(Entry::Terminal));
            } else {
                apps = apps.push(container(text("Terminal unavailable").size(13)).padding([6, 8]));
            }
            row![
                apps,
                rule::vertical(1),
                column![
                    section("PANEL"),
                    entry(Entry::About),
                    entry(Entry::Dismiss),
                    entry(Entry::Exit)
                ]
                .width(Fill)
            ]
            .height(120)
            .spacing(12)
            .into()
        } else if matches.is_empty() {
            container(text("No matches").size(14))
                .padding([6, 8])
                .into()
        } else {
            column(matches.into_iter().map(|item| entry(item).into())).into()
        };
        let search = text_input("Search menu", query)
            .id(QUERY)
            .size(15)
            .padding(9)
            .style(|theme, status| {
                let mut style = text_input::default(theme, status);
                style.background = Color::from_rgb8(25, 25, 25).into();
                style.border.color = if matches!(status, text_input::Status::Focused { .. }) {
                    Color::from_rgb8(191, 213, 242)
                } else {
                    Color::from_rgb8(92, 92, 92)
                };
                style
            })
            .on_input(move |query| Message::Search(id, query))
            .on_submit(Message::Submit(id));
        let mut body = column![content, space::vertical()];
        if launching {
            body = body.push(text("Opening Terminal…").size(13));
        } else if self.about {
            body = body.push(text(concat!("Evergreen ", env!("CARGO_PKG_VERSION"))).size(13));
        }
        container(body.push(search))
            .padding(14)
            .width(Fill)
            .height(Fill)
            .style(|_| container::Style::default().background(Color::from_rgb8(35, 35, 35)))
            .into()
    }
}

fn section(label: &'static str) -> Element<'static, Message> {
    container(text(label).size(12).color(Color::from_rgb8(190, 190, 190)))
        .padding([6, 8])
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_stays_within_menu_entries() {
        assert!(Entry::About.matches("EVER"));
        for miss in ["notes.txt", "https://example.org", "; exit"] {
            assert!(!Entry::ALL.iter().any(|entry| entry.matches(miss)));
        }
    }

    #[test]
    fn edits_reset_selection_and_enter_requires_a_unique_or_chosen_entry() {
        let mut menu = Launcher::default();
        assert_eq!(menu.choice(), None);
        menu.navigate(true);
        assert_eq!(menu.choice(), Some(Entry::About));
        menu.edit("e".into());
        assert_eq!(menu.choice(), None);
        menu.navigate(false);
        assert_eq!(menu.choice(), Some(Entry::Exit));
        menu.edit("close".into());
        assert_eq!(menu.choice(), Some(Entry::Dismiss));
        menu.edit("term".into());
        menu.navigate(true);
        assert_eq!(menu.choice(), None);
    }
}
