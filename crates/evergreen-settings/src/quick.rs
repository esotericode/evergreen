// SPDX-License-Identifier: GPL-3.0-or-later
//! The taskbar has three fixed shortcuts. Choosing an app edits a draft,
//! and only the page's Apply action publishes it to the panel.
use super::{ACCENT, MUTED, Message, Preferences, config, footer, heading, rgb};
use config::{Slots, desktop::App};
use iced::{
    Border, Center, Color, Element, Fill, Size, Task,
    keyboard::key::Named,
    widget::{
        button, column, container, keyed_column, operation, row, scrollable, text, text_input,
    },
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
    pub fn load_icons(&mut self) -> Task<Message> {
        let assigned = self
            .draft
            .iter()
            .filter_map(|id| self.choices.iter().find(|app| app.id == *id));
        self.icons
            .refresh(
                assigned
                    .chain(&self.choices)
                    .filter_map(|app| app.icon.as_ref()),
            )
            .map(Message::Icons)
    }

    fn icon(&self, app: Option<&App>, size: u32) -> Element<'static, Message> {
        if let Some(handle) = app
            .and_then(|app| app.icon.as_ref())
            .and_then(|name| self.icons.get(name))
            .cloned()
            .flatten()
        {
            return iced::widget::image(handle).width(size).height(size).into();
        }
        let mark = match app {
            None => '!',
            Some(app) if app.id.is_empty() => '–',
            Some(app) => app.name.chars().next().unwrap_or('?'),
        };
        container(text(mark.to_string()).size(14).color(MUTED))
            .center(size)
            .style(|_| {
                container::Style::default()
                    .background(rgb(56, 56, 56))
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

fn style(selected: bool, status: button::Status) -> button::Style {
    let color = match (status, selected) {
        (button::Status::Pressed, _) => rgb(43, 65, 84),
        (button::Status::Hovered, true) => rgb(52, 70, 88),
        (button::Status::Hovered, false) => rgb(58, 58, 58),
        (_, true) => rgb(45, 58, 72),
        _ => rgb(41, 41, 41),
    };
    button::Style {
        background: Some(color.into()),
        text_color: Color::WHITE,
        border: Border::default().rounded(7),
        ..Default::default()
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

    pub(super) fn taskbar(&self, size: Size) -> Element<'_, Message> {
        let editor = &self.quick;
        let compact = size.height < 378.;
        let narrow = size.width < 508.;
        let padding = if compact {
            8
        } else if narrow {
            12
        } else {
            24
        };
        let gap = if compact { 5 } else { 16 };
        let content = if let Some(query) = editor.query.as_deref() {
            let back = button(text("Back").size(14))
                .padding([6, 12])
                .on_press(Message::Quick(Action::Back))
                .style(|_, s| style(false, s));
            let title = row![
                back,
                text(format!("Choose for Super+{}", editor.slot + 1)).size(if narrow {
                    16
                } else {
                    19
                })
            ]
            .spacing(14)
            .align_y(Center);
            let input = text_input("Search applications", query)
                .id(SEARCH)
                .on_input(|s| Message::Quick(Action::Filter(s)))
                .on_submit(Message::Quick(Action::Accept))
                .size(15)
                .padding([8, 10])
                .style(|theme, status| {
                    let mut style = text_input::default(theme, status);
                    style.border = Border::default().rounded(6).width(1).color(
                        if matches!(status, text_input::Status::Focused { .. }) {
                            ACCENT
                        } else {
                            MUTED
                        },
                    );
                    style
                });
            let items =
                keyed_column(editor.results.iter().enumerate().map(|(position, &index)| {
                    let app = &editor.choices[index];
                    let selected = Some(position) == editor.cursor;
                    let mut label =
                        column![text(&app.name).size(15).wrapping(text::Wrapping::None)]
                            .width(Fill)
                            .clip(true);
                    if let Some(detail) = &app.detail {
                        label = label.push(
                            text(detail)
                                .color(MUTED)
                                .size(12)
                                .wrapping(text::Wrapping::None),
                        );
                    }
                    let mut line = row![editor.icon(Some(app), 24), label]
                        .align_y(Center)
                        .spacing(12);
                    if editor.draft[editor.slot] == app.id {
                        line = line.push(text("✓").color(ACCENT));
                    }
                    let entry = button(container(line).center_y(Fill))
                        .width(Fill)
                        .height(if compact { 42 } else { 46 })
                        .padding([2, 12])
                        .on_press(Message::Quick(Action::Pick(app.id.clone())))
                        .style(move |_, s| style(selected, s));
                    ((editor.generation, index), Element::from(entry))
                }))
                .spacing(3)
                .width(Fill);
            let body: Element<'_, Message> = if editor.results.is_empty() {
                container(text("No matching applications").size(15).color(MUTED))
                    .center(Fill)
                    .into()
            } else {
                scrollable(items).spacing(6).height(Fill).id(RESULTS).into()
            };
            column![title, input, body].spacing(gap)
        } else {
            let mut title = column![heading("Quick launch", compact)].spacing(4);
            if !compact || size.height >= 260. {
                let caption = if narrow {
                    "Shortcuts beside Start on the taskbar."
                } else {
                    "Choose the three shortcuts beside Start on the taskbar."
                };
                title = title.push(
                    text(caption)
                        .size(if compact { 12 } else { 14 })
                        .color(MUTED),
                );
            }
            let mut rows = column![].spacing(if compact { 3 } else { 6 });
            for (i, id) in editor.draft.iter().enumerate() {
                let selected = i == editor.slot;
                let shortcut = container(text(format!("Super+{}", i + 1)).size(13))
                    .center_x(if narrow { 66 } else { 78 })
                    .padding([4, 0])
                    .style(|_| {
                        container::Style::default()
                            .background(rgb(32, 32, 32))
                            .border(Border::default().rounded(5))
                    });
                let app = editor.find(id);
                let name =
                    app.map_or_else(|| format!("Unavailable · {id}"), |app| app.name.clone());
                let color = if app.is_none() {
                    rgb(255, 170, 144)
                } else if id.is_empty() {
                    MUTED
                } else {
                    Color::WHITE
                };
                let mut label = column![
                    text(name)
                        .size(if narrow { 14 } else { 15 })
                        .color(color)
                        .wrapping(text::Wrapping::None)
                ]
                .width(Fill)
                .clip(true);
                if !compact
                    && !narrow
                    && let Some(detail) = app.and_then(|app| app.detail.as_ref())
                {
                    label = label.push(
                        text(detail)
                            .color(MUTED)
                            .size(12)
                            .wrapping(text::Wrapping::None),
                    );
                }
                let line = row![
                    shortcut,
                    editor.icon(app, if compact || narrow { 23 } else { 30 }),
                    label,
                    text(if narrow { "›" } else { "Change…" })
                        .size(if narrow { 19 } else { 14 })
                        .color(ACCENT)
                ]
                .align_y(Center)
                .spacing(if narrow { 8 } else { 16 });
                rows = rows.push(
                    button(container(line).center_y(Fill))
                        .width(Fill)
                        .height(if compact {
                            36
                        } else if narrow {
                            50
                        } else {
                            64
                        })
                        .padding([2, if narrow { 7 } else { 12 }])
                        .style(move |_, s| style(selected, s))
                        .on_press(Message::Quick(Action::Open(i))),
                );
            }
            let error = self.invalid.or(editor.error);
            let status = if let Some(reason) = error {
                reason
            } else if self.saving {
                "Saving…"
            } else if self.active.is_none() {
                "Loading…"
            } else if editor.stale() {
                "App unavailable. Choose another."
            } else if editor.draft != editor.active {
                if narrow {
                    "Ctrl+Enter to apply"
                } else {
                    "Unsaved changes · Ctrl+Enter to apply · Esc to undo"
                }
            } else if narrow {
                "Enter to choose"
            } else {
                "Enter to choose · Delete to clear"
            };
            column![
                title,
                container(rows).height(Fill),
                footer(status.into(), error.is_some(), self.quick_ready())
            ]
            .spacing(gap)
        };
        container(content)
            .max_width(1000)
            .padding(padding)
            .center(Fill)
            .into()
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
