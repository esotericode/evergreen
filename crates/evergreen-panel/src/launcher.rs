// SPDX-License-Identifier: GPL-3.0-or-later
//! Menu filtering and navigation operate only on known entries.
mod search;
use crate::{
    Message,
    applications::{Application, Catalog},
};
use iced::{
    Border, Center, Color, Element, Fill, Task,
    keyboard::key::Named,
    mouse,
    widget::{
        button, column, container, mouse_area, operation, row, rule, scrollable, space, text,
    },
    window,
};
use std::sync::Arc;

const ROW: usize = 32;
const PAGE: usize = 5;
const MUTED: Color = Color::from_rgb8(187, 197, 209);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    App(Arc<Application>),
    All,
    About,
    Dismiss,
    Exit,
}

impl Entry {
    const PANEL: [Self; 3] = [Self::About, Self::Dismiss, Self::Exit];

    fn label(&self) -> &str {
        match self {
            Self::App(app) => &app.name,
            Self::All => "All applications",
            Self::About => "About Evergreen",
            Self::Dismiss => "Close menu",
            Self::Exit => "Exit panel",
        }
    }
}

pub struct Launcher {
    pub catalog: Arc<Catalog>,
    pub query: String,
    pub all: bool,
    pub entries: Vec<Entry>,
    selected: Option<Entry>,
    pub hover: Option<Entry>,
    pub pressed: Option<Entry>,
    list_id: iced::widget::Id,
    offset: f32,
    about: bool,
}

impl Default for Launcher {
    fn default() -> Self {
        let mut entries = vec![Entry::All];
        entries.extend(Entry::PANEL);
        Self {
            catalog: Arc::default(),
            query: String::new(),
            all: false,
            entries,
            selected: None,
            hover: None,
            pressed: None,
            list_id: iced::widget::Id::unique(),
            offset: 0.,
            about: false,
        }
    }
}

impl Launcher {
    fn rebuild(&mut self) {
        self.pressed = None;
        self.hover = None;
        self.entries.clear();
        if !self.all && self.query.is_empty() {
            self.entries
                .extend(self.catalog.terminal.clone().map(Entry::App));
            self.entries.push(Entry::All);
            self.entries.extend(Entry::PANEL);
            return;
        }
        let query = self.query.trim().to_lowercase();
        if !self.query.is_empty() && query.is_empty() {
            return;
        }
        let alias = !query.is_empty() && "terminal".contains(&query);
        for app in &self.catalog.apps {
            if app.lowercase.contains(&query)
                || (alias && self.catalog.terminal.as_ref() == Some(app))
            {
                self.entries.push(Entry::App(app.clone()));
            }
        }
        // Keep name matches and the selected terminal first. Fall back to
        // desktop metadata only on a miss, so "term" remains unambiguous.
        if !query.is_empty() && self.entries.is_empty() {
            self.entries.extend(
                self.catalog
                    .apps
                    .iter()
                    .filter(|app| app.aliases.iter().any(|alias| alias.contains(&query)))
                    .cloned()
                    .map(Entry::App),
            );
        }
        if !query.is_empty() {
            self.entries.extend(
                std::iter::once(Entry::All)
                    .chain(Entry::PANEL)
                    .filter(|entry| entry.label().to_lowercase().contains(&query)),
            );
        }
    }

    pub fn refresh(&mut self, catalog: Arc<Catalog>) -> Task<Message> {
        self.catalog = catalog;
        self.rebuild();
        // A replacement or removal must never arm the remaining match.
        self.selected = self
            .selected
            .take()
            .filter(|item| self.entries.contains(item));
        self.reveal()
    }

    pub fn edit(&mut self, query: String) -> Task<Message> {
        self.query = query;
        self.about = false;
        self.offset = 0.;
        self.rebuild();
        self.selected = if self.query.is_empty() {
            None
        } else if let [only] = &self.entries[..] {
            Some(only.clone())
        } else {
            self.selected
                .take()
                .filter(|item| self.entries.contains(item))
                .or_else(|| match self.query.trim().to_ascii_lowercase().as_str() {
                    "term" | "terminal" => self.catalog.terminal.clone().map(Entry::App),
                    _ => None,
                })
        };
        self.reveal()
    }

    pub fn home(&mut self) {
        self.all = false;
        let _ = self.edit(String::new());
    }

    pub fn show_all(&mut self) {
        self.all = true;
        let _ = self.edit(String::new());
    }

    pub fn toggle_about(&mut self) {
        let about = !self.about;
        self.home();
        self.about = about;
    }

    fn visible(&self, index: usize) -> bool {
        let top = (index * ROW) as f32;
        top + ROW as f32 > self.offset && top < self.offset + (PAGE * ROW) as f32
    }

    pub fn choice(&self) -> Option<Entry> {
        // Wheel scrolling must not activate an off-screen row. A redraw
        // between two keyboard scroll operations may report an intermediate
        // offset, so keep the selection itself tied to the application.
        self.index()
            .filter(|&i| self.visible(i))
            .map(|i| self.entries[i].clone())
    }

    pub fn navigate(&mut self, key: Named) -> Task<Message> {
        use Named::*;
        let n = self.entries.len();
        if n == 0 {
            return Task::none();
        }
        let current = self.index();
        let index = match key {
            ArrowDown => current.map_or(0, |i| (i + 1) % n),
            ArrowUp => current.map_or(n - 1, |i| (i + n - 1) % n),
            PageDown => current.map_or(PAGE - 1, |i| i + PAGE).min(n - 1),
            PageUp => current.unwrap_or(n).saturating_sub(PAGE),
            Home if self.all && self.query.is_empty() => 0,
            End if self.all && self.query.is_empty() => n - 1,
            _ => return Task::none(),
        };
        self.selected = Some(self.entries[index].clone());
        self.reveal()
    }

    fn index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.entries.iter().position(|item| item == selected)
    }

    fn reveal(&mut self) -> Task<Message> {
        if !self.all && self.query.is_empty() {
            return Task::none();
        }
        if let Some(i) = self.index() {
            self.offset = self.offset.clamp(
                ((i + 1).saturating_sub(PAGE) * ROW) as f32,
                (i * ROW) as f32,
            );
        }
        self.offset = self
            .offset
            .min((self.entries.len().saturating_sub(PAGE) * ROW) as f32);
        // Several keys can be delivered together. Iced runs their operations
        // asynchronously, so only the newest one may move the current list.
        self.list_id = iced::widget::Id::unique();
        operation::scroll_to(
            self.list_id.clone(),
            scrollable::AbsoluteOffset {
                x: 0.,
                y: self.offset,
            },
        )
    }

    pub fn scrolled(&mut self, list: iced::widget::Id, y: f32) {
        if list != self.list_id || self.offset == y || !self.all && self.query.is_empty() {
            return;
        }
        self.offset = y;
        self.pressed = None;
    }

    fn item<'a>(&self, id: window::Id, item: &'a Entry, shortcut: bool) -> Element<'a, Message> {
        let active = Some(item) == self.selected.as_ref();
        let hovered = Some(item) == self.hover.as_ref();
        let pressed = Some(item) == self.pressed.as_ref();
        let label = text(item.label())
            .size(14)
            .shaping(text::Shaping::Advanced)
            .wrapping(text::Wrapping::None);
        let mut content = if shortcut {
            row![
                container(
                    column![text("Terminal").size(14), label.size(12).color(MUTED)].spacing(2)
                )
                .width(Fill)
                .clip(true)
            ]
        } else {
            row![container(label).width(Fill).clip(true)]
        };
        if let Entry::App(app) = item
            && !shortcut
            && self.catalog.duplicates.contains(&app.lowercase)
        {
            content = content.push(
                container(
                    text(&app.id)
                        .size(12)
                        .color(MUTED)
                        .wrapping(text::Wrapping::None),
                )
                .max_width(190)
                .clip(true),
            );
        } else if let Entry::App(app) = item
            && !shortcut
            && !self.query.is_empty()
            && self.catalog.terminal.as_ref() == Some(app)
        {
            content = content.push(text("Terminal").size(12).color(MUTED));
        } else if item == &Entry::All {
            content = content.push(text("›").size(19).color(MUTED));
        }
        let surface = container(content.spacing(10).align_y(Center))
            .width(Fill)
            .center_y(if shortcut {
                50
            } else if !self.all && self.query.is_empty() {
                40
            } else {
                ROW as u32
            })
            .padding([0, 8])
            .style(move |_| {
                let color = if pressed && hovered {
                    Color::from_rgb8(64, 75, 86)
                } else if hovered {
                    Color::from_rgb8(57, 57, 57)
                } else if active {
                    Color::from_rgb8(45, 58, 72)
                } else {
                    Color::TRANSPARENT
                };
                container::Style {
                    text_color: Some(Color::WHITE),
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
                .background(color)
            });
        mouse_area(surface)
            .interaction(mouse::Interaction::Pointer)
            .on_enter(Message::Hover(id, item.clone(), true))
            .on_exit(Message::Hover(id, item.clone(), false))
            .on_press(Message::Press(id, item.clone()))
            .on_release(Message::Release(id, item.clone()))
            .into()
    }

    fn list(&self, id: window::Id) -> Element<'_, Message> {
        let count = self.entries.len();
        let title = if self.query.is_empty() {
            "All applications"
        } else {
            "Search results"
        };
        let header = row![
            button(text("‹  Back").size(13))
                .style(button::subtle)
                .on_press(Message::Home(id)),
            text(title).size(14),
            space::horizontal(),
            text(count).size(13).color(MUTED)
        ]
        .spacing(14)
        .align_y(Center)
        .height(32)
        .padding([0, 8]);
        let list: Element<'_, Message> = if count == 0 {
            let empty = if self.query.is_empty() {
                "No applications available"
            } else {
                "No matches"
            };
            container(text(empty).size(14).color(MUTED))
                .center(Fill)
                .into()
        } else {
            // Keep the full scroll range while laying out just the viewport
            // and two extra rows on each side.
            let first = (self.offset as usize / ROW).min(count).saturating_sub(2);
            let end = (first + PAGE + 5).min(count);
            let rows = column![space::vertical().height((first * ROW) as f32)]
                .extend(
                    self.entries[first..end]
                        .iter()
                        .map(|item| self.item(id, item, false)),
                )
                .push(space::vertical().height(((count - end) * ROW) as f32));
            let list_id = self.list_id.clone();
            scrollable(rows)
                .id(list_id.clone())
                .height((PAGE * ROW) as f32)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(6)
                        .scroller_width(6)
                        .spacing(6),
                ))
                .on_scroll(move |v| Message::Scroll(id, list_id.clone(), v.absolute_offset().y))
                .into()
        };
        column![header, list].height(192).into()
    }

    pub fn view(&self, id: window::Id, launching: bool) -> Element<'_, Message> {
        let content = if self.all || !self.query.is_empty() {
            self.list(id)
        } else {
            let mut apps = column![section("APPLICATIONS")].width(Fill);
            if let Some(app @ Entry::App(_)) = self.entries.first() {
                apps = apps.push(self.item(id, app, true));
            } else {
                apps = apps.push(
                    container(text("Terminal unavailable").size(13).color(MUTED))
                        .padding([6, 8])
                        .height(50),
                );
            }
            apps = apps.push(self.item(id, &Entry::All, false));
            let panel = column![section("PANEL")]
                .width(Fill)
                .extend(Entry::PANEL.iter().map(|item| self.item(id, item, false)));
            let mut body = column![
                row![apps, rule::vertical(1), panel].spacing(12).height(152),
                space::vertical()
            ];
            if launching {
                body = body.push(text("Opening application…").size(13));
            } else if self.about {
                body = body.push(text(concat!("Evergreen ", env!("CARGO_PKG_VERSION"))).size(13));
            }
            body.height(192).into()
        };
        let search = search::field(id, &self.query);
        container(column![content, space::vertical(), search])
            .padding(12)
            .width(Fill)
            .height(Fill)
            .style(|_| container::Style::default().background(Color::from_rgb8(35, 35, 35)))
            .into()
    }
}

fn section(label: &'static str) -> Element<'static, Message> {
    container(text(label).size(12).color(MUTED))
        .center_y(32)
        .padding([0, 8])
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn put(root: &Path, id: &str, name: &str) {
        fs::write(
            root.join(format!("{id}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec=/bin/true %U\n"),
        )
        .unwrap();
    }

    fn read(root: &Path) -> Arc<Catalog> {
        Arc::new(Catalog::read(std::iter::once(root.to_owned()), None))
    }

    #[test]
    fn search_uses_cached_desktop_metadata_after_names() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "browser", "Browser");
        put(
            dir.path(),
            "edit",
            "Editor\nGenericName=Text Editor\nKeywords=Files;Browser;",
        );
        let mut menu = Launcher::default();
        let _ = menu.refresh(read(dir.path()));
        drop(dir);
        for (query, expected) in [
            ("browser", "Browser"),
            ("FILES", "Editor"),
            ("Text Editor", "Editor"),
        ] {
            let _ = menu.edit(query.into());
            assert_eq!(menu.choice().unwrap().label(), expected);
        }
    }

    #[test]
    fn filter_stays_within_menu_entries() {
        let mut menu = Launcher::default();
        let _ = menu.edit("EVER".into());
        assert_eq!(menu.choice(), Some(Entry::About));
        for miss in ["notes.txt", "https://example.org", "; exit", "   "] {
            let _ = menu.edit(miss.into());
            let _ = menu.navigate(Named::ArrowDown);
            assert!(menu.entries.is_empty());
            assert_eq!(menu.choice(), None);
        }
    }

    #[test]
    fn enter_requires_a_unique_or_chosen_entry() {
        let mut menu = Launcher::default();
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::ArrowDown);
        assert_eq!(menu.choice(), Some(Entry::All));
        let _ = menu.edit("e".into());
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::ArrowUp);
        assert_eq!(menu.choice(), Some(Entry::Exit));
        let _ = menu.edit("close".into());
        assert_eq!(menu.choice(), Some(Entry::Dismiss));
        let _ = menu.edit("term".into());
        assert_eq!(menu.choice(), None);
    }

    #[test]
    fn edits_preserve_an_explicit_duplicate_and_use_only_cached_names() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "b", "Éditeur");
        put(dir.path(), "a", "ÉDITEUR");
        let catalog = read(dir.path());
        assert!(catalog.duplicates.contains("éditeur"));
        assert_eq!(catalog.apps[0].id, "a.desktop");
        let second = Entry::App(catalog.apps[1].clone());
        let mut menu = Launcher::default();
        let _ = menu.refresh(catalog);
        dir.close().unwrap();
        let _ = menu.edit("édi".into());
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::ArrowUp);
        let _ = menu.edit("Éditeur".into());
        assert_eq!(menu.choice(), Some(second));
    }

    #[test]
    fn replacing_command_under_the_same_name_and_id_cancels_selection() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "app", "Calendar");
        let mut menu = Launcher::default();
        let _ = menu.refresh(read(dir.path()));
        let _ = menu.edit("calendar".into());
        menu.pressed = menu.choice();
        assert!(menu.pressed.is_some());
        fs::write(
            dir.path().join("app.desktop"),
            "[Desktop Entry]\nType=Application\nName=Calendar\nExec=/bin/false\n",
        )
        .unwrap();
        let _ = menu.refresh(read(dir.path()));
        assert!(menu.pressed.is_none());
        assert_eq!(menu.choice(), None);
        assert_eq!(menu.entries.len(), 1);
    }

    #[test]
    fn a_late_scroll_report_cannot_undo_a_second_page_down() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..14 {
            put(dir.path(), &i.to_string(), &format!("Editor {i:02}"));
        }
        let mut menu = Launcher::default();
        let _ = menu.refresh(read(dir.path()));
        menu.show_all();
        let _ = menu.navigate(Named::Home);
        let _ = menu.navigate(Named::PageDown);
        let earlier = menu.list_id.clone();
        let old_offset = menu.offset;
        let _ = menu.navigate(Named::PageDown);
        menu.scrolled(earlier, old_offset);
        assert_eq!(menu.choice().unwrap().label(), "Editor 10");
        assert_eq!(menu.offset, (6 * ROW) as f32);
    }

    #[test]
    fn scrolling_and_filtering_keep_the_selected_target_visible() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..32 {
            put(dir.path(), &i.to_string(), &format!("Editor {i:02}"));
        }
        let mut menu = Launcher::default();
        let _ = menu.refresh(read(dir.path()));
        menu.show_all();
        let _ = menu.navigate(Named::End);
        assert_eq!(menu.choice().unwrap().label(), "Editor 31");
        assert_eq!(menu.offset, (27 * ROW) as f32);
        menu.scrolled(menu.list_id.clone(), 0.);
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::Home);
        assert_eq!(menu.choice().unwrap().label(), "Editor 00");
        let _ = menu.navigate(Named::ArrowUp);
        let _ = menu.edit("31".into());
        assert_eq!(menu.choice().unwrap().label(), "Editor 31");
        assert_eq!(menu.offset, 0.);
    }
}
