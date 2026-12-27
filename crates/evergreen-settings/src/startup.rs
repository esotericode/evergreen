// SPDX-License-Identifier: GPL-3.0-or-later
//! Programs that start at login. Packages and applications leave entries in
//! the autostart folders. The user switches them off here for this desktop,
//! or adds any installed application. Apply saves both lists.
use super::{
    Message, Preferences,
    chrome::{self, Actions, Fit, MUTED, Symbol, symbol},
    config::{self, desktop::App},
};
use iced::{
    Center, Color, Element, Fill, Task,
    keyboard::key::Named,
    widget::{button, column, container, operation, row, text, text_input},
};

const LIST: &str = "startup-list";
const SEARCH: &str = "startup-search";
const RESULTS: &str = "startup-results";

pub use config::lists::StartupLists as Lists;

fn holds(list: &Option<Vec<String>>, id: &str) -> bool {
    list.iter().flatten().any(|name| name == id)
}

fn set(list: &mut Option<Vec<String>>, id: &str, present: bool) {
    let names = list.get_or_insert_default();
    names.retain(|name| name != id);
    if present {
        names.push(id.to_owned());
    }
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Toggle(String),
    Open,
    Back,
    Filter(String),
    Pick(String),
    Accept,
}

struct Row<'a> {
    id: &'a str,
    /// Missing once an added application is no longer installed.
    app: Option<&'a App>,
    on: bool,
    added: bool,
}

/// A selected row. It is lost once its program went away. Space and Enter must
/// not act on the one that took its place.
#[derive(Clone, Copy, Default)]
struct Place {
    at: usize,
    lost: bool,
}

impl Place {
    fn new(at: usize) -> Self {
        Self { at, lost: false }
    }

    fn row(self) -> Option<usize> {
        (!self.lost).then_some(self.at)
    }

    /// From a lost place, the first press takes the neighbor.
    fn step(self, up: bool, last: usize) -> Self {
        let at = match (self.lost, up) {
            (true, _) => self.at,
            (_, true) => self.at.saturating_sub(1),
            (_, false) => self.at + 1,
        };
        Self::new(at.min(last))
    }

    fn follow(self, found: Option<usize>) -> Self {
        let lost = found.is_none();
        let at = found.unwrap_or(self.at);
        Self { at, lost }
    }
}

#[derive(Default)]
pub(super) struct Editor {
    /// From the autostart folders.
    entries: Vec<App>,
    choices: Vec<App>,
    saved: Option<Lists>,
    draft: Lists,
    cursor: Place,
    query: Option<String>,
    hit: Place,
    pub error: Option<&'static str>,
}

impl Editor {
    /// Both selections stay on their program while a list changes.
    fn stay(&mut self, change: impl FnOnce(&mut Self)) {
        let row = self.row().map(str::to_owned);
        // The last row, which adds an application. A list that is still empty
        // begins at the top.
        let adds = self.adds() && self.cursor.at > 0;
        let hit = self.hit().map(|app| app.id.clone());
        change(self);
        let rows = self.rows();
        let found = rows.iter().position(|at| Some(at.id) == row.as_deref());
        let empty = row.is_none() && !self.cursor.lost;
        self.cursor = match found {
            None if adds => Place::new(rows.len()),
            None if empty => Place::default(),
            found => self.cursor.follow(found),
        };
        let found = self.results().position(|app| Some(&app.id) == hit.as_ref());
        self.hit = self.hit.follow(found);
    }

    /// The program that Space changes.
    fn row(&self) -> Option<&str> {
        self.rows().get(self.cursor.row()?).map(|row| row.id)
    }

    fn adds(&self) -> bool {
        self.cursor.row() == Some(self.rows().len())
    }

    /// The program that Enter adds.
    fn hit(&self) -> Option<&App> {
        self.results().nth(self.hit.row()?)
    }

    pub fn refresh(&mut self, entries: Vec<App>, choices: Vec<App>) {
        self.stay(|editor| {
            editor.entries = entries;
            editor.choices = choices;
        });
    }

    pub fn reload(&mut self, lists: Result<Lists, &'static str>) {
        match lists {
            Err(error) => {
                // Return to the list where the read error is visible.
                self.back();
                self.saved = None;
                self.error = Some(error);
            }
            Ok(lists) if self.saved.as_ref() != Some(&lists) => {
                let dirty = self.dirty() && self.draft != lists;
                self.stay(|editor| {
                    editor.saved = Some(lists.clone());
                    editor.draft = lists;
                });
                self.error = dirty.then_some("Startup changed elsewhere. Choose again.");
            }
            Ok(_) => (),
        }
    }

    pub fn icons(&self) -> impl Iterator<Item = &App> {
        self.rows().into_iter().filter_map(|row| row.app)
    }

    fn dirty(&self) -> bool {
        self.saved
            .as_ref()
            .is_some_and(|saved| *saved != self.draft)
    }

    fn rows(&self) -> Vec<Row<'_>> {
        let mut rows: Vec<_> = self
            .entries
            .iter()
            .map(|app| Row {
                id: &app.id,
                app: Some(app),
                on: !holds(&self.draft.off, &app.id),
                added: false,
            })
            .collect();
        // An application that was just unchecked stays until Apply.
        let saved = self.saved.iter().flat_map(|saved| &saved.apps);
        for id in saved.chain(&self.draft.apps).flatten() {
            if rows.iter().all(|row| row.id != id) {
                rows.push(Row {
                    id,
                    app: self.choices.iter().find(|app| app.id == *id),
                    on: holds(&self.draft.apps, id),
                    added: true,
                });
            }
        }
        rows
    }

    fn toggle(&mut self, id: &str) {
        let rows = self.rows();
        let Some(index) = rows.iter().position(|row| row.id == id) else {
            return;
        };
        let Row { on, added, .. } = rows[index];
        if added {
            set(&mut self.draft.apps, id, !on);
        } else {
            set(&mut self.draft.off, id, on);
        }
        self.cursor = Place::new(index);
        self.settle();
    }

    /// Two changes that undo each other leave nothing to apply.
    fn settle(&mut self) {
        self.error = None;
        let Some(saved) = &self.saved else { return };
        let same = |a: &Option<Vec<String>>, b: &Option<Vec<String>>| {
            let sorted = |list: &Option<Vec<String>>| {
                let mut names = list.clone().unwrap_or_default();
                names.sort();
                names
            };
            sorted(a) == sorted(b)
        };
        if same(&saved.off, &self.draft.off) {
            self.draft.off.clone_from(&saved.off);
        }
        if same(&saved.apps, &self.draft.apps) {
            self.draft.apps.clone_from(&saved.apps);
        }
    }

    /// Installed applications that do not start yet.
    fn results(&self) -> impl Iterator<Item = &App> {
        let query = self.query.as_deref().unwrap_or_default();
        let query = query.trim().to_lowercase();
        self.choices.iter().filter(move |app| {
            app.id != "evergreen-settings.desktop"
                && !holds(&self.draft.apps, &app.id)
                && self.entries.iter().all(|entry| entry.id != app.id)
                && (query.is_empty()
                    || app.name.to_lowercase().contains(&query)
                    || app.id.to_lowercase().contains(&query))
        })
    }

    pub fn back(&mut self) {
        self.query = None;
        self.hit = Place::default();
    }

    pub fn update(&mut self, action: Action) -> Task<Message> {
        // A queued choice can arrive after the list has become unreadable.
        if self.saved.is_none() {
            return Task::none();
        }
        match action {
            Action::Toggle(id) => self.toggle(&id),
            Action::Open => {
                self.query = Some(String::new());
                self.hit = Place::default();
                return operation::focus(SEARCH);
            }
            Action::Back => self.back(),
            Action::Filter(query) => {
                self.query = Some(query);
                self.hit = Place::default();
                return operation::snap_to(RESULTS, operation::RelativeOffset::START);
            }
            // It can have been removed just before the click.
            Action::Pick(id) if self.query.is_none() || self.results().all(|app| app.id != id) => {}
            Action::Pick(id) => {
                set(&mut self.draft.apps, &id, true);
                self.back();
                self.settle();
                let added = self.rows().iter().position(|row| row.id == id);
                self.cursor = Place::new(added.unwrap_or(0));
                return self.reveal();
            }
            Action::Accept => {
                let id = self.hit().map(|app| app.id.clone());
                if let Some(id) = id {
                    return self.update(Action::Pick(id));
                }
            }
        }
        Task::none()
    }

    fn reveal(&self) -> Task<Message> {
        let y = self.cursor.at as f32 / self.rows().len().max(1) as f32;
        operation::snap_to(LIST, operation::RelativeOffset { x: 0., y })
    }

    pub fn key(&mut self, key: Named) -> Task<Message> {
        use Named::*;
        if self.saved.is_none() {
            return Task::none();
        }
        if self.query.is_some() {
            let last = self.results().count().saturating_sub(1);
            match key {
                Escape => self.back(),
                Enter => return self.update(Action::Accept),
                ArrowUp | ArrowDown => {
                    self.hit = self.hit.step(key == ArrowUp, last);
                    let y = self.hit.at as f32 / last.max(1) as f32;
                    return operation::snap_to(RESULTS, operation::RelativeOffset { x: 0., y });
                }
                _ => (),
            }
            return Task::none();
        }
        // The last row adds an application.
        let last = self.rows().len();
        match key {
            ArrowUp | ArrowDown => self.cursor = self.cursor.step(key == ArrowUp, last),
            Home => self.cursor = Place::default(),
            End => self.cursor = Place::new(last),
            Enter | Space if self.adds() => return self.update(Action::Open),
            Enter | Space => {
                let id = self.row().map(str::to_owned);
                id.inspect(|id| self.toggle(id));
            }
            Escape => {
                self.draft = self.saved.clone().unwrap_or_default();
                self.error = None;
                self.cursor.at = self.cursor.at.min(self.rows().len());
            }
            _ => return Task::none(),
        }
        self.reveal()
    }

    pub fn save(&mut self) -> Option<Task<Message>> {
        let saved = self.saved.clone().filter(|_| self.dirty())?;
        let next = self.draft.clone();
        self.error = None;
        Some(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || saved.write(&next).map(|()| next))
                    .await
                    .unwrap_or(Err("Could not save settings"))
            },
            Message::StartupSaved,
        ))
    }

    pub fn finish(&mut self, result: Result<Lists, &'static str>) {
        match result {
            Ok(lists) => {
                self.stay(|editor| {
                    editor.saved = Some(lists.clone());
                    editor.draft = lists;
                });
            }
            Err(error) => self.error = Some(error),
        }
    }
}

impl Preferences {
    pub(super) fn startup(&self, fit: Fit) -> Element<'_, Message> {
        match self.startup.query.as_deref() {
            Some(query) => self.startup_chooser(fit, query),
            None => self.startup_list(fit),
        }
    }

    fn startup_list(&self, fit: Fit) -> Element<'_, Message> {
        let editor = &self.startup;
        let line = |index: usize, content, action| {
            let cursor = Some(index) == editor.cursor.row();
            button(container(content).center_y(Fill))
                .width(Fill)
                .height(fit.row())
                .padding([0, 10])
                .style(move |_, status| chrome::cursor_style(cursor, status))
                .on_press_maybe(editor.saved.is_some().then_some(Message::Startup(action)))
        };
        let rows = editor.rows();
        let count = rows.len();
        let mut list = column![].spacing(2);
        for (index, entry) in rows.into_iter().enumerate() {
            let id = entry.id.to_owned();
            let (name, detail) = match entry.app {
                Some(app) => (app.name.as_str(), app.detail.as_deref()),
                None => ("Unavailable", Some(entry.id)),
            };
            let color = match entry.app {
                None => chrome::ERROR,
                Some(_) if entry.on => Color::WHITE,
                Some(_) => MUTED,
            };
            let content = row![
                config::theme::checkbox(entry.on),
                self.quick.icon(entry.app, fit.icon()),
                chrome::label(fit, name, detail, color),
            ]
            .push((entry.added && !fit.narrow).then(|| text("Added").size(12).color(MUTED)))
            .spacing(12)
            .align_y(Center);
            list = list.push(line(index, content, Action::Toggle(id)));
        }
        let add = row![
            container(symbol(Symbol::Plus, 18)).center(20),
            text("Add an application").size(14)
        ]
        .spacing(12)
        .align_y(Center);
        list = list.push(line(count, add, Action::Open));
        let body = column![chrome::list(LIST, list)]
            .push((!fit.compact).then(|| {
                chrome::note("Changes apply the next time you sign in, and only to Evergreen.")
            }))
            .spacing(14);
        chrome::page(
            fit,
            chrome::WIDTH,
            chrome::heading(
                fit,
                "Startup",
                Some("Programs that start when you sign in."),
            ),
            body.into(),
            Some(Actions::new(
                self.invalid.or(editor.error),
                self.saving,
                editor.saved.is_some(),
                self.invalid.is_none() && editor.dirty(),
                editor.dirty(),
                "",
            )),
        )
    }

    fn startup_chooser<'a>(&'a self, fit: Fit, query: &'a str) -> Element<'a, Message> {
        let title = row![
            button(symbol(Symbol::Back, 18))
                .padding(6)
                .on_press(Message::Startup(Action::Back))
                .style(chrome::plain),
            text("Start when you sign in")
                .size(if fit.compact { 16 } else { 20 })
                .font(chrome::SEMIBOLD)
        ]
        .spacing(8)
        .align_y(Center);
        let input = text_input("Search applications", query)
            .id(SEARCH)
            .on_input(|s| Message::Startup(Action::Filter(s)))
            .on_submit(Message::Startup(Action::Accept))
            .size(14)
            .padding([if fit.compact { 6 } else { 9 }, 12])
            .style(config::theme::field);
        let input = config::field::Field::new(input);
        let mut rows = column![].spacing(2);
        let mut empty = true;
        for (index, app) in self.startup.results().enumerate() {
            empty = false;
            rows = rows.push(chrome::choice(
                fit,
                Message::Startup(Action::Pick(app.id.clone())),
                chrome::Choice {
                    icon: self.quick.icon(Some(app), fit.icon()),
                    name: &app.name,
                    detail: app.detail.as_deref(),
                    current: false,
                    selected: false,
                    cursor: Some(index) == self.startup.hit.row(),
                },
            ));
        }
        let body: Element<'_, Message> = if empty {
            container(text("No matching applications").size(14).color(MUTED))
                .center(Fill)
                .into()
        } else {
            chrome::list(RESULTS, rows)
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
            name: id.into(),
            icon: None,
            detail: None,
        }
    }

    fn state(editor: &Editor) -> Vec<(String, bool)> {
        let rows = editor.rows().into_iter();
        rows.map(|row| (row.id.replace(".desktop", ""), row.on))
            .collect()
    }

    #[test]
    fn switch_off_what_packages_bring_and_add_the_rest() {
        let mut editor = Editor::default();
        editor.refresh(
            vec![app("tray")],
            vec![app("chat"), app("mail"), app("tray")],
        );
        editor.reload(Ok(Lists::default()));
        assert!(!editor.dirty());
        editor.toggle("tray.desktop");
        assert!(editor.dirty());
        // Back to how it was, so there is nothing to apply.
        editor.toggle("tray.desktop");
        assert!(!editor.dirty());

        let _ = editor.update(Action::Open);
        let names: Vec<_> = editor.results().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["chat", "mail"], "tray starts already");
        let _ = editor.update(Action::Filter("ma".into()));
        let _ = editor.update(Action::Accept);
        assert_eq!(
            state(&editor),
            [("tray".into(), true), ("mail".into(), true)]
        );
        editor.finish(Ok(editor.draft.clone()));

        // An unchecked application stays in sight until it is applied.
        editor.toggle("mail.desktop");
        assert_eq!(
            state(&editor),
            [("tray".into(), true), ("mail".into(), false)]
        );
        editor.finish(Ok(editor.draft.clone()));
        assert_eq!(state(&editor), [("tray".into(), true)]);
    }

    #[test]
    fn a_changing_list_does_not_move_the_selection_to_another_program() {
        let mut editor = Editor::default();
        editor.refresh(
            vec![app("tray"), app("watch")],
            vec![app("chat"), app("mail")],
        );
        editor.reload(Ok(Lists::default()));
        assert_eq!(editor.cursor.row(), Some(0));
        let _ = editor.key(Named::ArrowDown);
        // Another one appears above it.
        let entries = vec![app("audio"), app("tray"), app("watch")];
        editor.refresh(entries.clone(), vec![app("chat"), app("mail")]);
        let _ = editor.key(Named::Space);
        assert!(!state(&editor)[2].1 && state(&editor)[1].1);

        let _ = editor.key(Named::End);
        let _ = editor.key(Named::Enter);
        let _ = editor.key(Named::ArrowDown);
        editor.refresh(entries.clone(), vec![app("chat")]);
        let _ = editor.key(Named::Enter);
        assert_eq!(state(&editor).len(), 3, "mail was removed, chat not chosen");
        let _ = editor.key(Named::ArrowDown);
        let _ = editor.key(Named::Enter);
        assert_eq!(state(&editor)[3].0, "chat");

        // The row that adds a program stays the last one.
        let _ = editor.key(Named::End);
        editor.refresh(entries[..1].to_vec(), vec![app("chat")]);
        assert!(editor.adds());

        // The selected one goes away. The next key only selects a neighbor.
        let _ = editor.key(Named::Home);
        editor.refresh(vec![app("tray"), app("watch")], vec![app("chat")]);
        let _ = editor.key(Named::Space);
        let same = [("tray", true), ("watch", false), ("chat", true)];
        assert_eq!(state(&editor), same.map(|(id, on)| (id.to_owned(), on)));
        let _ = editor.key(Named::ArrowDown);
        let _ = editor.key(Named::Space);
        assert_eq!(state(&editor)[0], ("tray".into(), false));
        // A click on something that has just gone.
        let _ = editor.update(Action::Toggle("audio.desktop".into()));
        let _ = editor.update(Action::Open);
        let _ = editor.update(Action::Pick("audio.desktop".into()));
        assert_eq!(state(&editor).len(), 3);
    }

    #[test]
    fn an_edit_elsewhere_does_not_change_what_enter_adds() {
        let mut editor = Editor::default();
        editor.refresh(vec![], vec![app("audio"), app("chat"), app("mail")]);
        editor.reload(Ok(Lists::default()));
        let _ = editor.update(Action::Open);
        let _ = editor.key(Named::ArrowDown);
        editor.reload(Ok(Lists {
            apps: Some(vec!["audio.desktop".into()]),
            ..Default::default()
        }));
        let _ = editor.key(Named::Enter);
        assert_eq!(state(&editor)[1], ("chat".into(), true));
    }

    #[test]
    fn a_broken_file_is_never_overwritten() {
        let mut editor = Editor::default();
        editor.refresh(vec![app("tray")], vec![]);
        editor.reload(Err("Invalid startup.toml"));
        let before = state(&editor);
        for key in [Named::Space, Named::Enter, Named::Escape] {
            let _ = editor.key(key);
            assert_eq!(state(&editor), before);
            assert_eq!(editor.error, Some("Invalid startup.toml"));
            assert!(editor.save().is_none());
        }

        editor.reload(Ok(Lists::default()));
        let _ = editor.key(Named::Space);
        assert_ne!(state(&editor), before);
        assert!(editor.dirty());
    }

    #[test]
    fn an_invalid_reload_closes_the_chooser_and_blocks_late_actions() {
        let mut editor = Editor::default();
        editor.refresh(vec![app("tray")], vec![app("mail")]);
        editor.reload(Ok(Lists::default()));
        let _ = editor.update(Action::Open);
        assert!(editor.query.is_some());
        editor.reload(Err("Cannot read settings file"));
        let _ = editor.update(Action::Pick("mail.desktop".to_owned()));
        let _ = editor.update(Action::Toggle("tray.desktop".to_owned()));
        assert!(editor.query.is_none());
        assert_eq!(state(&editor), [("tray".into(), true)]);
        assert_eq!(editor.error, Some("Cannot read settings file"));
    }
}
