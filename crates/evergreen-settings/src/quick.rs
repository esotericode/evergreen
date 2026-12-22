// SPDX-License-Identifier: GPL-3.0-or-later
//! The taskbar has three fixed shortcuts. Choosing an app edits a draft,
//! and only the page's Apply action publishes it to the panel.
use super::{
    Message, Preferences,
    chrome::{self, Actions, Fit, MUTED, Symbol, symbol},
    config::{self, Slots, desktop::App, theme},
};
use iced::{
    Border, Center, Color, Element, Fill, Task,
    keyboard::key::Named,
    widget::{button, column, container, keyed_column, operation, row, text, text_input},
};

#[derive(Clone, Debug)]
pub(super) enum Action {
    Open(usize),
    Back,
    Filter(String),
    Pick(String),
    Accept,
}

#[derive(Default)]
pub(super) struct Editor {
    active: Slots,
    draft: Slots,
    slot: usize,
    choices: Vec<App>,
    generation: u64,
    pub icons: config::icons::Cache,
    query: Option<String>,
    results: Vec<usize>,
    cursor: Option<usize>,
    pub error: Option<&'static str>,
}

const SEARCH: &str = "quick-search";
const RESULTS: &str = "quick-results";

impl Editor {
    pub fn load_icons<'a>(&mut self, first: impl Iterator<Item = &'a App>) -> Task<Message> {
        let mut order: Vec<&App> = first.collect();
        order.extend(
            self.draft
                .iter()
                .filter_map(|id| self.choices.iter().find(|app| app.id == *id)),
        );
        order.extend(&self.choices);
        self.icons
            .refresh(order.into_iter().filter_map(|app| app.icon.as_ref()))
            .map(Message::Icons)
    }

    pub fn icon(&self, app: Option<&App>, size: u32) -> Element<'static, Message> {
        if let Some(name) = app.and_then(|app| app.icon.as_ref()) {
            match self.icons.get(name) {
                Some(Some(handle)) => {
                    return iced::widget::image(handle.clone())
                        .width(size)
                        .height(size)
                        .into();
                }
                // Leave a gap while it loads instead of flashing a letter.
                None if self.icons.wants(name) => {
                    return iced::widget::space().width(size).height(size).into();
                }
                _ => (),
            }
        }
        let mark = match app {
            None => '!',
            Some(app) if app.id.is_empty() => {
                return container(symbol(Symbol::Empty, size * 4 / 5).opacity(0.6_f32))
                    .center(size)
                    .into();
            }
            Some(app) => app.name.chars().next().unwrap_or('?'),
        };
        container(text(mark.to_string()).size(14).color(MUTED))
            .center(size)
            .style(|_| {
                container::Style::default()
                    .background(theme::LINE)
                    .border(Border::default().rounded(5))
            })
            .into()
    }

    pub fn refresh(&mut self, mut apps: Vec<App>, terminal: Option<&App>) {
        apps.insert(
            0,
            App {
                id: "@terminal".into(),
                name: "Default terminal".into(),
                icon: terminal.and_then(|app| app.icon.clone()),
                detail: Some(terminal.map_or_else(
                    || "Terminal unavailable".into(),
                    |app| format!("Currently {}", app.name),
                )),
            },
        );
        apps.insert(
            0,
            App {
                id: String::new(),
                name: "No shortcut".into(),
                icon: None,
                detail: Some("Leave this position empty".into()),
            },
        );
        if self.choices == apps {
            return;
        }
        // A newly installed entry must not inherit a pending Enter.
        let old = self.current().map(|app| app.id.clone());
        self.choices = apps;
        self.generation += 1;
        if self.query.is_some() {
            self.filter();
            self.cursor = self
                .results
                .iter()
                .position(|&i| Some(&self.choices[i].id) == old.as_ref());
        }
    }

    pub fn reload(&mut self, slots: Slots) {
        if slots == self.active {
            return;
        }
        let conflict = (self.active != self.draft || self.query.is_some()) && slots != self.draft;
        self.active = slots.clone();
        self.draft = slots;
        self.back();
        self.error = conflict.then_some("Shortcuts changed elsewhere. Choose again.");
    }

    pub fn back(&mut self) {
        self.query = None;
        self.cursor = None;
        self.results.clear();
    }

    fn find(&self, id: &str) -> Option<&App> {
        self.choices.iter().find(|app| app.id == id)
    }

    fn stale(&self) -> bool {
        self.draft
            .iter()
            .zip(&self.active)
            .any(|(new, old)| new != old && self.find(new).is_none())
    }

    fn filter(&mut self) {
        let query = self
            .query
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        self.results = self
            .choices
            .iter()
            .enumerate()
            .filter(|(_, app)| {
                query.is_empty()
                    || app.name.to_lowercase().contains(&query)
                    || app.id.to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        self.cursor = (!query.is_empty() && !self.results.is_empty()).then_some(0);
    }

    fn current(&self) -> Option<&App> {
        self.choices.get(*self.results.get(self.cursor?)?)
    }

    fn choose(&mut self, id: String) {
        if self.find(&id).is_some() {
            self.draft[self.slot] = id;
            self.error = None;
            self.back();
        }
    }

    pub fn update(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::Open(slot) => {
                self.slot = slot;
                self.query = Some(String::new());
                self.filter();
                return operation::focus(SEARCH);
            }
            Action::Back => self.back(),
            _ if self.query.is_none() => (),
            Action::Filter(query) => {
                self.query = Some(query);
                self.filter();
                return operation::snap_to(RESULTS, operation::RelativeOffset::START);
            }
            Action::Pick(id) => self.choose(id),
            Action::Accept => {
                if let Some(app) = self.current() {
                    self.choose(app.id.clone());
                }
            }
        }
        Task::none()
    }

    pub fn key(&mut self, key: Named) -> Task<Message> {
        use Named::*;
        if self.query.is_some() {
            match key {
                Escape => self.back(),
                Enter => return self.update(Action::Accept),
                ArrowUp | ArrowDown if !self.results.is_empty() => {
                    let last = self.results.len() - 1;
                    let i = match (key, self.cursor) {
                        (_, None) => 0,
                        (ArrowUp, Some(i)) => i.saturating_sub(1),
                        (_, Some(i)) => (i + 1).min(last),
                    };
                    self.cursor = Some(i);
                    return operation::snap_to(
                        RESULTS,
                        operation::RelativeOffset {
                            x: 0.,
                            y: i as f32 / last.max(1) as f32,
                        },
                    );
                }
                _ => (),
            }
        } else {
            match key {
                ArrowUp => self.slot = self.slot.saturating_sub(1),
                ArrowDown => self.slot = (self.slot + 1).min(2),
                Home => self.slot = 0,
                End => self.slot = 2,
                Enter | Space => return self.update(Action::Open(self.slot)),
                Delete => self.choose(String::new()),
                Escape => {
                    self.draft = self.active.clone();
                    self.error = None;
                }
                _ => (),
            }
        }
        Task::none()
    }

    pub fn save(&mut self) -> Task<Message> {
        let expected = self.active.clone();
        let next = self.draft.clone();
        self.error = None;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    config::save_shortcuts(&expected, &next)?;
                    Ok(next)
                })
                .await
                .unwrap_or(Err("Could not save settings"))
            },
            Message::QuickSaved,
        )
    }
}

impl Preferences {
    pub(super) fn quick_ready(&self) -> bool {
        self.active.is_some()
            && self.invalid.is_none()
            && !self.saving
            && self.quick.query.is_none()
            && self.quick.active != self.quick.draft
            && !self.quick.stale()
    }

    pub(super) fn taskbar(&self, fit: Fit) -> Element<'_, Message> {
        match self.quick.query.as_deref() {
            Some(query) => self.quick.chooser(fit, query),
            None => self.shortcuts(fit),
        }
    }

    fn shortcuts(&self, fit: Fit) -> Element<'_, Message> {
        let editor = &self.quick;
        let mut rows = column![].spacing(2);
        for (i, id) in editor.draft.iter().enumerate() {
            let app = editor.find(id);
            let (name, detail) = match app {
                // The chooser explains the action. The slot only needs its state.
                Some(app) if id.is_empty() => (app.name.as_str(), None),
                Some(app) => (app.name.as_str(), app.detail.as_deref()),
                None => ("Unavailable", Some(id.as_str())),
            };
            let color = match app {
                None => chrome::ERROR,
                Some(_) if id.is_empty() => MUTED,
                Some(_) => Color::WHITE,
            };
            let key = container(text(format!("Super+{}", i + 1)).size(12).color(MUTED))
                .center_x(64)
                .padding([4, 0])
                .style(|_| {
                    container::Style::default()
                        .background(chrome::SURFACE)
                        .border(Border::default().rounded(5))
                });
            let line = row![
                key,
                editor.icon(app, fit.icon()),
                chrome::label(fit, name, detail, color),
                symbol(Symbol::Next, 14).opacity(0.7_f32)
            ]
            .align_y(Center)
            .spacing(12);
            let cursor = i == editor.slot;
            rows = rows.push(
                button(container(line).center_y(Fill))
                    .width(Fill)
                    .height(if fit.compact { 36 } else { 56 })
                    .padding([0, 10])
                    .style(move |_, status| chrome::cursor_style(cursor, status))
                    .on_press(Message::Quick(Action::Open(i))),
            );
        }
        let error = self.invalid.or(editor.error);
        let dirty = editor.draft != editor.active;
        let status = if let Some(reason) = error {
            reason
        } else if self.saving {
            "Saving…"
        } else if self.active.is_none() {
            "Loading…"
        } else if editor.stale() {
            "App unavailable. Choose another."
        } else if dirty && fit.narrow {
            "Ctrl+Enter to apply"
        } else if dirty {
            "Unsaved changes · Ctrl+Enter to apply"
        } else if fit.narrow {
            "Enter to choose"
        } else {
            "Enter to choose · Delete to clear"
        };
        chrome::page(
            fit,
            chrome::WIDTH,
            chrome::heading(
                fit,
                "Quick launch",
                Some("The three shortcuts beside Start on the taskbar."),
            ),
            chrome::card(rows),
            Some(Actions {
                status: status.into(),
                error: error.is_some(),
                ready: self.quick_ready(),
                dirty: dirty && !self.saving,
            }),
        )
    }
}

impl Editor {
    fn chooser<'a>(&'a self, fit: Fit, query: &'a str) -> Element<'a, Message> {
        let title = row![
            button(symbol(Symbol::Back, 18))
                .padding(6)
                .on_press(Message::Quick(Action::Back))
                .style(chrome::plain),
            text(format!("Shortcut for Super+{}", self.slot + 1))
                .size(if fit.compact { 16 } else { 20 })
                .font(chrome::SEMIBOLD)
        ]
        .spacing(8)
        .align_y(Center);
        // The same field as in Start.
        let input = text_input("Search applications", query)
            .id(SEARCH)
            .on_input(|s| Message::Quick(Action::Filter(s)))
            .on_submit(Message::Quick(Action::Accept))
            .size(14)
            .padding([if fit.compact { 6 } else { 9 }, 12])
            .style(|theme, status| {
                let mut style = text_input::default(theme, status);
                style.background = Color::from_rgb8(25, 25, 25).into();
                style.placeholder = Color::from_rgb8(174, 179, 186);
                style.border = Border::default().rounded(6).width(1).color(
                    if matches!(status, text_input::Status::Focused { .. }) {
                        Color::from_rgb8(126, 181, 228)
                    } else {
                        Color::from_rgb8(92, 92, 92)
                    },
                );
                style
            });
        let body: Element<'_, Message> = if self.results.is_empty() {
            container(text("No matching applications").size(14).color(MUTED))
                .center(Fill)
                .into()
        } else {
            let rows = self.results.iter().enumerate().map(|(position, &index)| {
                let app = &self.choices[index];
                let entry = chrome::choice(
                    fit,
                    Message::Quick(Action::Pick(app.id.clone())),
                    chrome::Choice {
                        icon: self.icon(Some(app), fit.icon()),
                        name: &app.name,
                        detail: app.detail.as_deref(),
                        current: false,
                        selected: self.draft[self.slot] == app.id,
                        cursor: Some(position) == self.cursor,
                    },
                );
                ((self.generation, index), entry)
            });
            chrome::list(RESULTS, keyed_column(rows).spacing(2).width(Fill))
        };
        chrome::page(
            fit,
            chrome::WIDTH,
            column![title, input]
                .spacing(if fit.compact { 6 } else { 14 })
                .into(),
            body,
            None,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str) -> App {
        App {
            id: format!("{id}.desktop"),
            name: "Console".into(),
            icon: None,
            detail: None,
        }
    }

    #[test]
    fn refreshing_a_search_never_retargets_enter() {
        let mut editor = Editor::default();
        editor.refresh(vec![app("b"), app("c")], None);
        let _ = editor.update(Action::Open(1));
        let _ = editor.update(Action::Filter("con".into()));
        assert_eq!(editor.current().unwrap().id, "b.desktop");
        editor.refresh(vec![app("a"), app("b"), app("c")], None);
        assert_eq!(editor.current().unwrap().id, "b.desktop");
        editor.refresh(vec![app("a"), app("c")], None);
        let _ = editor.update(Action::Accept);
        assert!(editor.query.is_some());
        assert_eq!(editor.draft, Slots::default());
        let _ = editor.update(Action::Filter("c.desktop".into()));
        let _ = editor.update(Action::Accept);
        assert_eq!(editor.draft, ["", "c.desktop", ""]);
        assert_eq!(editor.active, Slots::default());
    }

    #[test]
    fn missing_saved_slots_do_not_block_unrelated_edits() {
        let mut editor = Editor::default();
        editor.refresh(vec![app("other")], None);
        let original = ["gone.desktop", "", "@terminal"].map(str::to_owned);
        editor.reload(original.clone());
        let _ = editor.update(Action::Open(1));
        let _ = editor.update(Action::Pick("other.desktop".into()));
        assert!(!editor.stale());
        editor.refresh(Vec::new(), None);
        assert!(editor.stale());
        let _ = editor.key(Named::Escape);
        assert_eq!(editor.draft, original);
        assert!(!editor.stale());
        let _ = editor.update(Action::Open(2));
        let _ = editor.key(Named::Escape);
        assert_eq!(editor.draft, original);
    }
}
