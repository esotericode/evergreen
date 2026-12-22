// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    Message, Preferences, Result, WebLinks,
    chrome::{self, Fit, MUTED},
    config::desktop::App,
};
use iced::{
    Element, Task,
    keyboard::key::Named,
    widget::{column, container, operation, row, text},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Automatic,
    App(String),
}
impl Choice {
    fn id(&self) -> Option<&str> {
        match self {
            Self::App(id) => Some(id),
            Self::Automatic => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Picker {
    pub apps: Vec<App>,
    links: Option<WebLinks>,
    pending: Option<Choice>,
    pub error: Option<&'static str>,
}

impl Picker {
    fn current(&self) -> Option<Choice> {
        let [http, https] = self.links.as_ref()?.configured();
        (http == https).then(|| http.map_or(Choice::Automatic, |id| Choice::App(id.to_owned())))
    }

    fn automatic(&self) -> bool {
        self.links.as_ref().is_some_and(WebLinks::can_reset)
    }

    fn app(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|app| app.id == id)
    }

    pub fn summary(&self) -> &str {
        let Some(links) = &self.links else {
            return "Unavailable";
        };
        let [http, https] = links.configured();
        if http != https {
            return "Different apps";
        }
        http.map_or("Automatic", |id| {
            self.app(id).map_or(id, |app| app.name.as_str())
        })
    }

    /// The saved app when both schemes agree on an installed one.
    pub fn chosen(&self) -> Option<&App> {
        match self.current()? {
            Choice::App(id) => self.app(&id),
            Choice::Automatic => None,
        }
    }

    pub fn dirty(&self) -> bool {
        self.pending.is_some()
    }

    pub fn reload(&mut self, result: Result<WebLinks>) {
        match result {
            Ok(links) if self.links.as_ref() != Some(&links) => {
                self.links = Some(links);
                self.error = match self.pending.take() {
                    Some(id) if self.current().as_ref() != Some(&id) => {
                        Some("Web links changed. Choose again.")
                    }
                    _ => None,
                };
            }
            Err(error) => {
                self.links = None;
                self.pending = None;
                self.error = Some(error);
            }
            _ => (),
        }
    }

    pub fn select(&mut self, id: Choice) {
        if self.links.is_some() {
            self.error = None;
            self.pending = (self.current().as_ref() != Some(&id)).then_some(id);
        }
    }

    fn options(&self) -> impl Iterator<Item = Choice> {
        self.automatic()
            .then_some(Choice::Automatic)
            .into_iter()
            .chain(self.apps.iter().map(|app| Choice::App(app.id.clone())))
    }

    pub fn index(&self) -> Option<usize> {
        let selected = self.pending.clone().or_else(|| self.current())?;
        self.options().position(|option| option == selected)
    }

    fn last(&self) -> usize {
        (self.apps.len() + usize::from(self.automatic())).saturating_sub(1)
    }

    pub fn reveal(&self) -> Task<Message> {
        operation::snap_to(
            "browsers",
            operation::RelativeOffset {
                x: 0.,
                y: self.index().unwrap_or_default() as f32 / self.last().max(1) as f32,
            },
        )
    }

    pub fn key(&mut self, key: Named) -> Task<Message> {
        use Named::*;
        if key == Escape && self.links.is_some() {
            self.pending = None;
            self.error = None;
            return self.reveal();
        }
        let last = self.last();
        let index = match key {
            ArrowUp | ArrowLeft => self.index().map_or(last, |i| i.saturating_sub(1)),
            ArrowDown | ArrowRight => self.index().map_or(0, |i| (i + 1).min(last)),
            Home => 0,
            End => last,
            _ => return Task::none(),
        };
        let next = self.options().nth(index);
        if let Some(option) = next {
            self.select(option);
        }
        self.reveal()
    }

    pub fn ready(&self) -> bool {
        self.links.is_some() && self.pending.is_some() && self.index().is_some()
    }

    pub fn save(&mut self) -> Option<Task<Message>> {
        if !self.ready() {
            return None;
        }
        let next = self.pending.clone()?;
        let links = self.links.clone()?;
        self.error = None;
        Some(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || links.apply(next.id()))
                    .await
                    .unwrap_or(Err("Could not save web links"))
            },
            Message::BrowserSaved,
        ))
    }

    pub fn status(&self, saving: bool) -> (&'static str, bool) {
        if let Some(error) = self.error {
            return (error, true);
        }
        if saving {
            return ("Saving…", false);
        }
        if self.links.is_none() {
            return ("Loading…", false);
        }
        if self.pending.is_some() && !self.ready() {
            return ("Unavailable. Choose another.", true);
        }
        if self.ready() {
            return ("Unsaved change", false);
        }
        if self.apps.is_empty() {
            return ("No compatible browser found", true);
        }
        if !self.automatic() {
            return ("Keeping custom fallbacks", false);
        }
        ("", false)
    }
}

impl Preferences {
    pub(super) fn browsers(&self, fit: Fit) -> Element<'_, Message> {
        let picker = &self.browser;
        let mut rows = column![].spacing(2);
        if let Some(links) = &picker.links {
            let [http, https] = links.configured();
            let name = |id: Option<&str>| {
                id.map_or_else(
                    || "System preference".into(),
                    |id| {
                        picker
                            .app(id)
                            .map_or_else(|| id.to_owned(), |app| app.name.clone())
                    },
                )
            };
            if http != https {
                for (label, id) in [("HTTP", http), ("HTTPS", https)] {
                    rows = rows.push(
                        container(row![
                            text(label).size(13).color(MUTED).width(56),
                            text(name(id)).size(13).color(MUTED),
                        ])
                        .padding([2, 10]),
                    );
                }
            } else if http.is_some_and(|id| picker.app(id).is_none()) {
                let label = format!("Saved choice   {}", name(http));
                rows = rows.push(container(text(label).size(13).color(MUTED)).padding([5, 10]));
            }
            let current = picker.current();
            let selected = picker.pending.as_ref().or(current.as_ref());
            if picker.automatic() {
                rows = rows.push(self.choice(
                    fit,
                    Message::Browser(Choice::Automatic),
                    None,
                    Some("Use the system preference"),
                    current == Some(Choice::Automatic),
                    selected == Some(&Choice::Automatic),
                ));
            }
            for app in &picker.apps {
                let item = Choice::App(app.id.clone());
                rows = rows.push(self.choice(
                    fit,
                    Message::Browser(item.clone()),
                    Some(app),
                    app.detail.as_deref().filter(|detail| *detail == app.id),
                    current.as_ref() == Some(&item),
                    selected == Some(&item),
                ));
            }
        }
        chrome::list("browsers", rows)
    }
}
