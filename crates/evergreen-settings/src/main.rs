// SPDX-License-Identifier: GPL-3.0-or-later
//! An ordinary Wayland application. The panel sees the same settings changes
//! regardless of whether the user saved them here or in a text editor.
mod applications;
mod browser;
mod quick;
mod terminal;
use evergreen_settings::{self as config, Settings, Wallpaper, Watch, web::WebLinks};
use iced::{
    Border, Center, Color, ContentFit, Element, Fill, Font, Size, Subscription, Task, Theme,
    futures::{SinkExt, Stream},
    keyboard::{self, key::Named},
    widget::{button, column, container, image, responsive, row, space, text},
    window,
};
use std::{path::PathBuf, sync::Arc, time::Duration};

fn main() -> iced::Result {
    iced::application(Preferences::default, Preferences::update, Preferences::view)
        .title("Evergreen Settings")
        .theme(Theme::Dark)
        .window(window::Settings {
            size: Size::new(756., 480.),
            min_size: Some(Size::new(306., 264.)),
            platform_specific: window::settings::PlatformSpecific {
                application_id: "evergreen-settings".into(),
                ..Default::default()
            },
            exit_on_close_request: false,
            ..Default::default()
        })
        .subscription(|_| {
            Subscription::batch([
                Subscription::run(watch),
                Subscription::run(previews),
                window::close_requests().map(|_| Message::Close),
                iced::event::listen_with(|event, status, _| match event {
                    // The search field consumes Escape to clear keyboard focus.
                    iced::Event::Keyboard(keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(Named::Escape),
                        modifiers,
                        ..
                    }) if status == iced::event::Status::Captured && modifiers.is_empty() => {
                        Some(Message::Key(Named::Escape))
                    }
                    iced::Event::Window(window::Event::FileDropped(path)) => {
                        Some(Message::Browse(Some(path)))
                    }
                    _ => None,
                }),
                keyboard::listen().filter_map(|event| match event {
                    keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(Named::Enter),
                        modifiers,
                        ..
                    } if modifiers.control() => Some(Message::Apply),
                    keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(Named::Tab),
                        modifiers,
                        ..
                    } if modifiers.control() => Some(Message::Cycle(modifiers.shift())),
                    keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(Named::Tab),
                        modifiers,
                        ..
                    } if modifiers.shift() => Some(Message::Key(Named::Tab)),
                    keyboard::Event::KeyPressed {
                        key: keyboard::Key::Character(c),
                        modifiers,
                        ..
                    } if modifiers.control() && c == "o" => Some(Message::Browse(None)),
                    keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(key),
                        modifiers,
                        ..
                    } if modifiers.is_empty() => Some(Message::Key(key)),
                    _ => None,
                }),
            ])
        })
        .run()
}

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Customization,
    Applications,
    Taskbar,
    About,
}

#[derive(Debug, Clone)]
struct Snapshot {
    wallpaper: Wallpaper,
    terminal: Option<String>,
    shortcuts: config::Slots,
}

#[derive(Debug, Clone)]
enum Message {
    Loaded(
        Result<Snapshot>,
        Box<config::desktop::Choices>,
        Result<WebLinks>,
    ),
    WebLinks(bool),
    Browser(browser::Choice),
    BrowserSaved(Result<WebLinks>),
    Quick(quick::Action),
    Icons(config::icons::Loaded),
    QuickSaved(Result<config::Slots>),
    Image(Wallpaper, image::Handle),
    Select(Wallpaper),
    Key(Named),
    Apply,
    Saved(Result<Wallpaper>),
    Page(Page),
    Cycle(bool),
    Terminal(Option<String>),
    TerminalSaved(Result<Option<String>>),
    Browse(Option<PathBuf>),
    Imported(Result<Option<Preview>>),
    Custom(Wallpaper, Result<image::Handle>),
    Close,
}

fn watch() -> impl Stream<Item = Message> {
    iced::stream::channel(1, async |mut out| {
        use freedesktop_desktop_entry::default_paths;
        loop {
            let Ok((watch, result)) = tokio::task::spawn_blocking(move || {
                let path = config::path();
                let files = path.clone().into_iter().chain(WebLinks::watch_paths());
                let watch = Watch::with_files(files, default_paths()).ok();
                let defaults = Settings::initial();
                let mut settings = Settings::default();
                let result = settings
                    .reload(path.as_deref(), &Settings::default())
                    .map(|_| Snapshot {
                        wallpaper: settings.picture(),
                        terminal: settings.terminal().map(str::to_owned),
                        shortcuts: settings
                            .shortcuts()
                            .or_else(|| defaults.shortcuts())
                            .unwrap_or_default(),
                    });
                let apps = config::desktop::choices(default_paths(), defaults.terminal());
                (
                    watch,
                    Message::Loaded(result, Box::new(apps), WebLinks::read()),
                )
            })
            .await
            else {
                return;
            };
            if out.send(result).await.is_err() {
                return;
            }
            let changed = match watch {
                Some(watch) => watch.changed().await.is_ok(),
                None => false,
            };
            tokio::time::sleep(if changed {
                Duration::from_millis(100)
            } else {
                Duration::from_secs(5)
            })
            .await;
        }
    })
}

fn previews() -> impl Stream<Item = Message> {
    iced::stream::channel(1, async |mut out| {
        for picture in Wallpaper::ALL {
            // Decode only one full image at a time, away from window input.
            let decoded =
                tokio::task::spawn_blocking(move || Some(thumbnail(picture.decode().ok()?))).await;
            if let Ok(Some(handle)) = decoded
                && out.send(Message::Image(picture, handle)).await.is_err()
            {
                break;
            }
        }
    })
}

fn thumbnail(picture: ::image::DynamicImage) -> image::Handle {
    let pixels = picture.thumbnail(960, 540).into_rgba8();
    image::Handle::from_rgba(pixels.width(), pixels.height(), pixels.into_raw())
}

#[derive(Debug, Clone)]
struct Preview {
    import: Arc<config::Import>,
    handle: image::Handle,
}

async fn browse(path: Option<PathBuf>) -> Result<Option<Preview>> {
    let path = if let Some(path) = path {
        path
    } else {
        // Reuse the native chooser available on the trial. Dropping a file
        // on the window needs no external helper or running portal.
        let output = tokio::process::Command::new("/usr/bin/kdialog")
            .args([
                "--title",
                "Choose wallpaper",
                "--getopenfilename",
                ".",
                "Images (*.png *.jpg *.jpeg *.webp *.PNG *.JPG *.JPEG *.WEBP)",
            ])
            .env_remove(config::TERMINAL)
            .env_remove(config::QUICK_LAUNCH)
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|_| "Drop a picture here or install KDialog.")?;
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        if !output.status.success() {
            return Err("Cannot open the file chooser. Drop a picture here.");
        }
        use std::os::unix::ffi::OsStringExt;
        let mut bytes = output.stdout;
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
        }
        PathBuf::from(std::ffi::OsString::from_vec(bytes))
    };
    if !path.is_absolute() {
        return Err("Choose a local image.");
    }
    tokio::task::spawn_blocking(move || {
        let (import, picture) = config::Import::open(&path)?;
        Ok(Some(Preview {
            import: Arc::new(import),
            handle: thumbnail(picture),
        }))
    })
    .await
    .unwrap_or(Err("Cannot read image"))
}

#[derive(Default)]
struct Preferences {
    page: Page,
    terminal: terminal::Picker,
    web: bool,
    browser: browser::Picker,
    quick: quick::Editor,
    browsing: bool,
    pending: Option<Preview>,
    active: Option<Wallpaper>,
    selected: Wallpaper,
    images: Vec<(Wallpaper, image::Handle)>,
    invalid: Option<&'static str>,
    error: Option<&'static str>,
    saving: bool,
    closing: bool,
}

impl Preferences {
    fn can_apply(&self) -> bool {
        self.active
            .is_some_and(|p| p != self.selected || self.pending.is_some())
            && self.invalid.is_none()
            && !self.saving
            && !self.browsing
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(result, apps, links) => {
                let before = self.terminal.index();
                let link_before = self.browser.index();
                self.browser.apps = apps.browsers;
                self.browser.reload(links);
                let terminal_id = match &result {
                    Ok(snapshot) => snapshot.terminal.as_ref(),
                    Err(_) => self.terminal.active_id(),
                }
                .or(apps.terminals.automatic_id.as_ref());
                let terminal = apps
                    .terminals
                    .items
                    .iter()
                    .find(|app| Some(&app.id) == terminal_id);
                self.quick.refresh(apps.apps, terminal);
                self.terminal.apps = apps.terminals;
                let Snapshot {
                    wallpaper: active,
                    terminal: id,
                    shortcuts,
                } = match result {
                    Ok(values) => values,
                    Err(error) => {
                        self.invalid = Some(error);
                        return Task::none();
                    }
                };
                self.terminal.reload(id);
                self.quick.reload(shortcuts);
                if self.active.is_none_or(|previous| previous == self.selected) {
                    self.selected = active;
                }
                self.invalid = None;
                let reveal = if self.page == Page::Applications
                    && self.web
                    && link_before != self.browser.index()
                {
                    self.browser.reveal()
                } else if self.page == Page::Applications
                    && !self.web
                    && self.terminal.index() != before
                {
                    self.terminal.reveal()
                } else if self.page == Page::Taskbar {
                    self.quick.load_icons()
                } else {
                    Task::none()
                };
                if self.active.replace(active) != Some(active)
                    && matches!(active, Wallpaper::Custom(_))
                {
                    let preview = Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || active.decode().map(thumbnail))
                                .await
                                .unwrap_or(Err("Cannot read image"))
                        },
                        move |result| Message::Custom(active, result),
                    );
                    return Task::batch([reveal, preview]);
                }
                return reveal;
            }
            Message::Icons(batch) => return self.quick.icons.receive(batch).map(Message::Icons),
            Message::QuickSaved(result) => {
                self.saving = false;
                match result {
                    Ok(_) if self.closing => return iced::exit(),
                    Ok(slots) => self.quick.reload(slots),
                    Err(error) => {
                        self.quick.error = Some(error);
                        self.closing = false;
                    }
                }
            }
            Message::BrowserSaved(result) => {
                self.saving = false;
                match result {
                    Ok(_) if self.closing => return iced::exit(),
                    Ok(saved) => self.browser.reload(Ok(saved)),
                    Err(error) => {
                        self.browser.error = Some(error);
                        self.closing = false;
                    }
                }
            }
            Message::TerminalSaved(result) => {
                self.saving = false;
                match result {
                    Ok(_) if self.closing => return iced::exit(),
                    Ok(id) => self.terminal.reload(id),
                    Err(error) => {
                        self.terminal.error = Some(error);
                        self.closing = false;
                    }
                }
            }
            Message::Image(picture, handle) => self.images.push((picture, handle)),
            Message::Custom(picture, result) => {
                if self.active == Some(picture) {
                    match result {
                        Ok(handle) => self.show_custom(picture, handle),
                        Err(error) => self.error = Some(error),
                    }
                }
            }
            Message::Saved(result) => {
                self.saving = false;
                match result {
                    Err(error) => {
                        self.error = Some(error);
                        self.closing = false;
                    }
                    Ok(picture) => {
                        if self.closing {
                            return iced::exit();
                        }
                        if let Some(preview) = self.pending.take() {
                            self.show_custom(picture, preview.handle);
                        }
                        self.selected = picture;
                        self.active = Some(picture);
                    }
                }
            }
            Message::Close if self.saving => self.closing = true,
            Message::Close => return iced::exit(),
            Message::Imported(result) => {
                self.browsing = false;
                match result {
                    Ok(Some(preview)) => self.pending = Some(preview),
                    Ok(None) => (),
                    Err(error) => self.error = Some(error),
                }
            }
            _ if self.saving || self.browsing => (),
            Message::Page(page) => {
                self.quick.back();
                self.page = page;
                if page == Page::Taskbar {
                    return self.quick.load_icons();
                }
                if page == Page::Applications {
                    return self.reveal_application();
                }
            }
            Message::Cycle(reverse) => {
                use Page::*;
                let page = match (self.page, reverse) {
                    (Customization, false) | (Taskbar, true) => Applications,
                    (Applications, false) | (About, true) => Taskbar,
                    (Taskbar, false) | (Customization, true) => About,
                    (About, false) | (Applications, true) => Customization,
                };
                return self.update(Message::Page(page));
            }
            Message::Quick(action) if self.page == Page::Taskbar => {
                return self.quick.update(action);
            }
            Message::Quick(_) => (),
            Message::Key(key) if self.page == Page::Taskbar => return self.quick.key(key),
            Message::Apply if self.page == Page::Taskbar && self.quick_ready() => {
                self.saving = true;
                return self.quick.save();
            }
            Message::WebLinks(web) => {
                self.web = web;
                return self.reveal_application();
            }
            Message::Key(Named::Tab) if self.page == Page::Applications => {
                return self.update(Message::WebLinks(!self.web));
            }
            Message::Browser(id) => self.browser.select(id),
            Message::Terminal(id) => self.terminal.select(id),
            Message::Key(Named::Enter | Named::Space) => return self.update(Message::Apply),
            Message::Key(key) if self.page == Page::Applications && self.web => {
                return self.browser.key(key);
            }
            Message::Apply if self.page == Page::Applications && self.web => {
                if let Some(save) = self.browser.save() {
                    self.saving = true;
                    return save;
                }
            }
            Message::Key(key) if self.page == Page::Applications => return self.terminal.key(key),
            Message::Apply if self.page == Page::Applications && self.terminal_ready() => {
                self.saving = true;
                return self.terminal.save();
            }
            _ if self.page != Page::Customization => (),
            Message::Browse(path) => {
                self.browsing = true;
                self.error = None;
                return Task::perform(browse(path), Message::Imported);
            }
            Message::Key(key) => {
                use Named::*;
                let choices = self.choices();
                let index = choices
                    .iter()
                    .position(|p| *p == self.selected)
                    .unwrap_or(0);
                let last = choices.len() - 1;
                let next = match key {
                    ArrowUp | ArrowLeft => choices[index.saturating_sub(1)],
                    ArrowDown | ArrowRight => choices[(index + 1).min(last)],
                    Home => choices[0],
                    End => choices[last],
                    Escape => self.active.unwrap_or_default(),
                    _ => return Task::none(),
                };
                return self.update(Message::Select(next));
            }
            Message::Select(picture) => {
                self.pending = None;
                self.selected = picture;
                self.error = None;
            }
            Message::Apply if self.can_apply() => {
                let expected = self.active.unwrap();
                let next = self.selected;
                let import = self.pending.as_ref().map(|preview| preview.import.clone());
                self.saving = true;
                self.error = None;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || match import {
                            Some(import) => import.save(expected),
                            None => config::save_wallpaper(expected, next).map(|_| next),
                        })
                        .await
                        .unwrap_or(Err("Could not save settings"))
                    },
                    Message::Saved,
                );
            }
            Message::Apply => (),
        }
        Task::none()
    }

    fn choices(&self) -> Vec<Wallpaper> {
        let mut choices = Wallpaper::ALL.to_vec();
        if let Some(custom @ Wallpaper::Custom(_)) = self.active {
            choices.push(custom);
        }
        choices
    }

    fn show_custom(&mut self, picture: Wallpaper, handle: image::Handle) {
        self.images
            .retain(|(p, _)| !matches!(p, Wallpaper::Custom(_)));
        self.images.push((picture, handle));
    }

    fn preview(
        &self,
        picture: Wallpaper,
        width: u32,
        height: u32,
        large: bool,
    ) -> Element<'_, Message> {
        let handle = self
            .pending
            .as_ref()
            .filter(|_| large)
            .map(|p| &p.handle)
            .or_else(|| {
                self.images
                    .iter()
                    .find(|(p, _)| *p == picture)
                    .map(|(_, h)| h)
            });
        if let Some(handle) = handle {
            image(handle.clone())
                .width(width)
                .height(height)
                .content_fit(ContentFit::Cover)
                .border_radius(5)
                .into()
        } else {
            container(space())
                .width(width)
                .height(height)
                .style(|_| container::Style::default().background(rgb(49, 49, 49)))
                .into()
        }
    }

    fn tabs(&self, compact: bool) -> Element<'_, Message> {
        let tab = |name: &'static str, page: Page| {
            let active = self.page == page;
            button(text(name).size(if compact { 12 } else { 14 }))
                .padding([7, if compact { 4 } else { 7 }])
                .on_press_maybe((!active).then_some(Message::Page(page)))
                .style(move |_, status| button::Style {
                    text_color: if active { ACCENT } else { Color::WHITE },
                    background: Some(
                        if active {
                            rgb(42, 55, 68)
                        } else if status == button::Status::Hovered {
                            rgb(52, 52, 52)
                        } else {
                            Color::TRANSPARENT
                        }
                        .into(),
                    ),
                    border: Border::default().rounded(6),
                    ..Default::default()
                })
        };
        container(
            row![
                tab("Customization", Page::Customization),
                tab("Applications", Page::Applications),
                tab("Taskbar", Page::Taskbar),
                tab("About", Page::About)
            ]
            .spacing(if compact { 2 } else { 6 }),
        )
        .width(Fill)
        .center_y(Fill)
        .padding([6, if compact { 4 } else { 12 }])
        .style(|_| container::Style::default().background(rgb(25, 25, 25)))
        .into()
    }

    fn view(&self) -> Element<'_, Message> {
        let bar = container(responsive(|size| self.tabs(size.width < 376.)))
            .height(44)
            .width(Fill);
        let page: Element<'_, Message> = match self.page {
            Page::Customization => responsive(|size| self.wallpaper(size)).into(),
            Page::Applications => responsive(|size| self.applications(size)).into(),
            Page::Taskbar => responsive(|size| self.taskbar(size)).into(),
            Page::About => container(
                column![
                    text("Evergreen Desktop").size(23),
                    text(concat!("Version ", env!("CARGO_PKG_VERSION")))
                        .size(15)
                        .color(MUTED),
                    text("Wayland  ·  River").size(14),
                    text("GNU General Public License v3 or later")
                        .size(13)
                        .color(MUTED)
                ]
                .spacing(10)
                .align_x(Center),
            )
            .center(Fill)
            .into(),
        };
        container(column![bar, page])
            .center(Fill)
            .style(|_| container::Style::default().background(rgb(32, 32, 32)))
            .into()
    }

    fn wallpaper(&self, size: Size) -> Element<'_, Message> {
        let compact = size.height < 368.;
        let narrow = size.width < 508.;
        let padding = if compact {
            6
        } else if narrow {
            12
        } else {
            24
        };
        let gap = if compact || narrow { 8 } else { 20 };
        let choices = self.choices();
        let count = choices.len() as u32;
        let height = ((size.height as u32)
            .saturating_sub(2 * padding + if compact { 82 } else { 120 })
            / count)
            .clamp(24, if compact { 31 } else { 56 });
        let list_width = if compact || narrow { 168 } else { 206 };
        let mut list = column![].spacing(2).width(list_width);
        let mut strip = row![].spacing(4).align_y(Center);
        let width = (size.width as u32).saturating_sub(2 * padding);
        for picture in choices {
            let selected = self.pending.is_none() && self.selected == picture;
            if narrow {
                let w = (width / count).saturating_sub(12).clamp(20, 78);
                let marker = if selected {
                    ACCENT
                } else if self.active == Some(picture) {
                    MUTED
                } else {
                    Color::TRANSPARENT
                };
                strip = strip.push(
                    button(self.preview(picture, w, w * 9 / 16, false))
                        .on_press(Message::Select(picture))
                        .padding(4)
                        .style(move |_, status| button::Style {
                            border: Border::default().rounded(8).width(2).color(marker),
                            background: Some(
                                if status == button::Status::Hovered {
                                    rgb(85, 85, 85)
                                } else {
                                    Color::TRANSPARENT
                                }
                                .into(),
                            ),
                            ..Default::default()
                        }),
                );
                continue;
            }
            let thumb = height - if compact { 4 } else { 10 };
            let mut line = row![
                self.preview(picture, thumb * 16 / 9, thumb, false),
                text(picture.label()).size(14).width(Fill)
            ]
            .align_y(Center)
            .spacing(10);
            if self.active == Some(picture) {
                line = line.push(text("✓").color(ACCENT).size(16));
            }
            list = list.push(
                button(line)
                    .width(Fill)
                    .padding([if compact { 2 } else { 5 }, 8])
                    .on_press(Message::Select(picture))
                    .style(move |_, status| {
                        let color = match (selected, status) {
                            (_, button::Status::Pressed) => rgb(43, 65, 84),
                            (true, _) => rgb(45, 58, 72),
                            (false, button::Status::Hovered) => rgb(52, 52, 52),
                            _ => Color::TRANSPARENT,
                        };
                        button::Style {
                            background: Some(color.into()),
                            text_color: Color::WHITE,
                            border: Border::default().rounded(7),
                            ..Default::default()
                        }
                    }),
            );
        }
        let body: Element<'_, Message> = if narrow {
            // When snapped on a small display, keep a real preview above a
            // strip of swatches. A custom picture must be visible before Apply.
            let room =
                (size.height as u32).saturating_sub(2 * padding + if compact { 152 } else { 184 });
            let w = (room * 16 / 9).min(width).max(1);
            column![
                self.preview(self.selected, w, (w * 9 / 16).max(1), true),
                strip
            ]
            .spacing(6)
            .width(Fill)
            .align_x(Center)
            .into()
        } else {
            let w = (size.width.min(1000.) as u32 - 2 * padding - gap - list_width)
                .min((height * count + 8) * 16 / 9);
            row![
                list,
                container(self.preview(self.selected, w, w * 9 / 16, true)).center_x(Fill)
            ]
            .spacing(gap)
            .align_y(Center)
            .into()
        };
        let error = self.invalid.or(self.error);
        let status = if let Some(error) = error {
            error
        } else if self.saving {
            "Saving…"
        } else if self.active.is_none() {
            "Loading…"
        } else if self.browsing {
            "Opening…"
        } else if self.pending.is_some() {
            if narrow {
                "Custom preview"
            } else {
                "Custom preview · All displays"
            }
        } else if self.active == Some(self.selected) {
            if narrow {
                "Current"
            } else {
                "Current wallpaper · All displays"
            }
        } else if narrow {
            "Preview"
        } else {
            "Preview · All displays"
        };
        let status = if narrow
            && error.is_none()
            && self.pending.is_none()
            && !self.saving
            && !self.browsing
            && self.active.is_some()
        {
            format!("{} · {status}", self.selected.label())
        } else {
            status.to_owned()
        };
        let footer = footer(status, error.is_some(), self.can_apply());
        let header = row![heading("Wallpaper", compact)]
            .align_y(Center)
            .push(space::horizontal())
            .push(
                button(text("Choose image…").size(13))
                    .padding([6, 12])
                    .on_press_maybe(
                        (!self.browsing && !self.saving).then_some(Message::Browse(None)),
                    )
                    .style(|_, status| button::Style {
                        text_color: Color::WHITE,
                        background: Some(
                            if status == button::Status::Hovered {
                                rgb(77, 77, 77)
                            } else {
                                rgb(57, 57, 57)
                            }
                            .into(),
                        ),
                        border: Border::default().rounded(6),
                        ..Default::default()
                    }),
            );
        container(column![header, body, footer].spacing(if compact { 4 } else { 16 }))
            .max_width(1000)
            .padding(padding as u16)
            .center(Fill)
            .into()
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}
const ACCENT: Color = rgb(139, 196, 248);
const MUTED: Color = rgb(187, 187, 187);

fn heading(title: &'static str, compact: bool) -> Element<'static, Message> {
    text(title)
        .font(Font {
            weight: iced::font::Weight::Semibold,
            ..Font::DEFAULT
        })
        .size(if compact { 18 } else { 23 })
        .into()
}

fn footer(status: String, error: bool, enabled: bool) -> Element<'static, Message> {
    row![
        text(status)
            .size(13)
            .width(Fill)
            .color(if error { rgb(255, 170, 144) } else { MUTED }),
        button(container(text("Apply").size(14)).center_x(76))
            .padding([7, 10])
            .on_press_maybe(enabled.then_some(Message::Apply))
            .style(|_, status| {
                let (bg, fg) = match status {
                    button::Status::Disabled => (rgb(56, 56, 56), rgb(168, 168, 168)),
                    button::Status::Pressed => (rgb(106, 171, 229), rgb(20, 20, 20)),
                    button::Status::Hovered => (rgb(166, 209, 252), rgb(20, 20, 20)),
                    _ => (ACCENT, rgb(20, 20, 20)),
                };
                button::Style {
                    background: Some(bg.into()),
                    text_color: fg,
                    border: Border::default().rounded(6),
                    ..Default::default()
                }
            })
    ]
    .align_y(Center)
    .into()
}
