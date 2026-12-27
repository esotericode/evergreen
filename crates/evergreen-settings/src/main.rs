// SPDX-License-Identifier: GPL-3.0-or-later
//! An ordinary Wayland application. The panel sees the same settings changes
//! regardless of whether the user saved them here or in a text editor.
mod appearance;
mod applications;
mod browser;
mod chrome;
mod power;
mod quick;
mod screen_lock;
mod shortcuts;
mod startup;
mod tapping;
mod terminal;
use chrome::{Actions, Fit, Symbol, symbol};
use evergreen_settings::{self as config, AppColors, Settings, Wallpaper, Watch, web::WebLinks};
use iced::{
    Border, Center, Color, ContentFit, Element, Fill, Size, Subscription, Task, Theme,
    futures::{SinkExt, Stream},
    keyboard::{self, key::Named},
    widget::{button, column, container, image, responsive, row, space, stack, text},
    window,
};
use std::{path::PathBuf, sync::Arc, time::Duration};

fn main() -> iced::Result {
    evergreen_state::explain(
        "Changes the settings. Usage: evergreen-settings [--page shortcuts|about]",
    );
    let page = Page::requested(std::env::args().skip(1));
    let open = move || Preferences {
        page,
        ..Preferences::default()
    };
    iced::application(open, Preferences::update, Preferences::view)
        .title("Evergreen Settings")
        .theme(Theme::Dark)
        .window(window::Settings {
            size: Size::new(816., 580.),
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
                Subscription::run(tapping::observe),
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
                        key,
                        physical_key,
                        modifiers,
                        ..
                    } if modifiers.control() && key.to_latin(physical_key) == Some('o') => {
                        Some(Message::Browse(None))
                    }
                    keyboard::Event::KeyPressed {
                        key: keyboard::Key::Named(key),
                        modifiers,
                        repeat,
                        ..
                    } if modifiers.is_empty() && (key != Named::Space || !repeat) => {
                        Some(Message::Key(key))
                    }
                    _ => None,
                }),
            ])
        })
        .run()
}

type Result<T> = std::result::Result<T, &'static str>;

/// The package names its release, because most of them share one version.
const VERSION: &str = match option_env!("EVERGREEN_RELEASE") {
    Some(_) => concat!("Version ", env!("CARGO_PKG_VERSION"), " · Release "),
    None => concat!("Version ", env!("CARGO_PKG_VERSION")),
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Customization,
    Applications,
    Startup,
    Taskbar,
    Input,
    Lock,
    Power,
    Shortcuts,
    About,
}

impl Page {
    /// In the order the window lists them.
    const ALL: [Self; 9] = [
        Self::Customization,
        Self::Applications,
        Self::Startup,
        Self::Taskbar,
        Self::Input,
        Self::Lock,
        Self::Power,
        Self::Shortcuts,
        Self::About,
    ];

    /// Start opens some pages directly with `--page`. Anything else gets the
    /// first page, so a newer Start never keeps Settings from opening.
    fn requested(mut args: impl Iterator<Item = String>) -> Self {
        match args
            .find(|arg| arg == "--page")
            .and_then(|_| args.next())
            .as_deref()
        {
            Some("shortcuts") => Self::Shortcuts,
            Some("about") => Self::About,
            _ => Self::default(),
        }
    }

    fn beside(self, back: bool) -> Self {
        let step = if back { Self::ALL.len() - 1 } else { 1 };
        Self::ALL[(self as usize + step) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone)]
struct Snapshot {
    wallpaper: Wallpaper,
    colors: AppColors,
    terminal: Option<String>,
    shortcuts: config::Slots,
    tapping: Option<bool>,
    lock: config::ScreenLock,
    power: config::Power,
    dim_state: config::PowerState,
    off_state: config::PowerState,
    sleep_state: config::PowerState,
}

#[derive(Debug, Clone)]
enum Message {
    Loaded(
        Result<Snapshot>,
        Box<config::desktop::Choices>,
        Result<WebLinks>,
        Result<startup::Lists>,
    ),
    Startup(startup::Action),
    StartupSaved(Result<startup::Lists>),
    WebLinks(bool),
    Browser(browser::Choice),
    BrowserSaved(Result<WebLinks>),
    Quick(quick::Action),
    Icons(config::icons::Loaded),
    QuickSaved(Result<config::Slots>),
    Input(config::touchpad::Status),
    TapSaved(Result<bool>),
    Timeout(u8),
    TimeoutMenu(bool),
    LockSaved(Result<config::ScreenLock>),
    Delay(power::Field, u16),
    DelayMenu(Option<power::Field>),
    PowerSaved(Result<config::Power>),
    TestClick(tapping::Click),
    ClearTest(std::time::Instant),
    ShowColors(bool),
    Color(AppColors),
    ColorsSaved(Result<AppColors>),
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
                let dim = config::PowerState::path(config::PowerState::FILE);
                let off = config::PowerState::path(config::PowerState::OFF_FILE);
                let sleep = config::PowerState::path(config::PowerState::SLEEP_FILE);
                let files = path
                    .clone()
                    .into_iter()
                    .chain(WebLinks::watch_paths())
                    .chain(dim.clone())
                    .chain(off.clone())
                    .chain(sleep.clone())
                    .chain(config::lists::STARTUP_OFF.path());
                let folders = config::desktop::startup_paths().into_iter();
                let watch = Watch::with_files(files, default_paths().chain(folders)).ok();
                let defaults = Settings::initial();
                let mut settings = Settings::default();
                let result = settings
                    .reload(path.as_deref(), &Settings::default())
                    .map(|_| Snapshot {
                        wallpaper: settings.picture(),
                        colors: settings.app_colors(),
                        tapping: settings.tapping(),
                        lock: settings.screen_lock(),
                        power: settings.power(),
                        dim_state: config::PowerState::read(dim.as_deref()),
                        off_state: config::PowerState::read(off.as_deref()),
                        sleep_state: config::PowerState::read(sleep.as_deref()),
                        terminal: settings.terminal().map(str::to_owned),
                        shortcuts: settings
                            .shortcuts()
                            .or_else(|| defaults.shortcuts())
                            .unwrap_or_default(),
                    });
                let apps = config::desktop::choices(default_paths(), defaults.terminal());
                (
                    watch,
                    Message::Loaded(
                        result,
                        Box::new(apps),
                        WebLinks::read(),
                        startup::Lists::read(),
                    ),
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
        // Winit 0.30 on Wayland does not deliver file drops. The picker
        // needs to explain how to recover on its own.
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
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => "Install KDialog to browse.",
                _ => "Couldn’t open KDialog.",
            })?;
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        if !output.status.success() {
            return Err("Couldn’t open KDialog.");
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
    colors: appearance::Editor,
    show_colors: bool,
    terminal: terminal::Picker,
    web: bool,
    browser: browser::Picker,
    quick: quick::Editor,
    startup: startup::Editor,
    tapping: tapping::Editor,
    lock: screen_lock::Editor,
    power: power::Editor,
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
            Message::Loaded(result, apps, links, startup) => {
                let before = self.terminal.index();
                let link_before = self.browser.index();
                self.browser.apps = apps.browsers;
                self.browser.reload(links);
                let terminal_id = match &result {
                    Ok(snapshot) => snapshot.terminal.as_ref(),
                    Err(_) => self.terminal.active_id(),
                }
                .or(apps.terminals.automatic_id.as_ref());
                let find = |id| apps.terminals.items.iter().find(|app| Some(&app.id) == id);
                let terminal =
                    find(terminal_id).or_else(|| find(apps.terminals.automatic_id.as_ref()));
                self.startup.refresh(apps.startup, apps.apps.clone());
                self.startup.reload(startup);
                self.quick.refresh(apps.apps, terminal);
                self.terminal.apps = apps.terminals;
                let Snapshot {
                    wallpaper: active,
                    colors,
                    terminal: id,
                    shortcuts,
                    tapping,
                    lock,
                    power,
                    dim_state,
                    off_state,
                    sleep_state,
                } = match result {
                    Ok(values) => values,
                    Err(error) => {
                        self.invalid = Some(error);
                        return Task::none();
                    }
                };
                self.colors.reload(colors);
                self.terminal.reload(id);
                self.quick.reload(shortcuts);
                self.tapping.reload(tapping);
                self.lock.reload(lock);
                self.power.dim = dim_state;
                self.power.off = off_state;
                self.power.sleep = sleep_state;
                self.power.reload(power);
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
                } else {
                    Task::none()
                };
                let reveal = Task::batch([reveal, self.load_icons()]);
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
            Message::ColorsSaved(result) => {
                self.saving = false;
                match result {
                    Ok(_) if self.closing => return iced::exit(),
                    Ok(colors) => self.colors.reload(colors),
                    Err(error) => {
                        self.colors.error = Some(error);
                        self.closing = false;
                    }
                }
            }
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
            Message::Input(status) => self.tapping.update(status),
            Message::PowerSaved(result) => {
                self.saving = false;
                match result {
                    Ok(_) if self.closing => return iced::exit(),
                    Ok(power) => self.power.reload(power),
                    Err(error) => {
                        self.power.error = Some(error);
                        self.closing = false;
                    }
                }
            }
            Message::LockSaved(result) => {
                self.saving = false;
                match result {
                    Ok(_) if self.closing => return iced::exit(),
                    Ok(lock) => self.lock.reload(lock),
                    Err(error) => {
                        self.lock.error = Some(error);
                        self.closing = false;
                    }
                }
            }
            Message::TapSaved(result) => {
                self.saving = false;
                match result {
                    Ok(_) if self.closing => return iced::exit(),
                    Ok(enabled) => self.tapping.saved(enabled),
                    Err(error) => {
                        self.tapping.error = Some(error);
                        self.closing = false;
                    }
                }
            }
            Message::StartupSaved(result) => {
                self.saving = false;
                if result.is_ok() && self.closing {
                    return iced::exit();
                }
                self.closing = false;
                self.startup.finish(result);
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
                self.startup.back();
                self.power.dismiss();
                self.page = page;
                self.tapping.click = None;
                let icons = self.load_icons();
                if page == Page::Applications {
                    return Task::batch([self.reveal_application(), icons]);
                }
                return icons;
            }
            Message::Cycle(reverse) => {
                return self.update(Message::Page(self.page.beside(reverse)));
            }
            Message::TestClick(click) => {
                let now = std::time::Instant::now();
                self.tapping.click = Some((click, now));
                return Task::perform(
                    async { tokio::time::sleep(Duration::from_millis(1400)).await },
                    move |_| Message::ClearTest(now),
                );
            }
            Message::ClearTest(time) => {
                if self
                    .tapping
                    .click
                    .is_some_and(|(_, started)| time == started)
                {
                    self.tapping.click = None;
                }
            }
            Message::Delay(field, seconds) => {
                if self.page == Page::Power && self.power_editable() {
                    self.power.choose(field, seconds);
                }
            }
            Message::DelayMenu(field) => self.power.menu(field),
            Message::Key(key) if self.page == Page::Power => {
                if self.power.dismiss() && matches!(key, Named::Escape | Named::Enter) {
                    return Task::none();
                }
                if key == Named::Enter {
                    return self.update(Message::Apply);
                }
                if key == Named::Escape || self.power_editable() {
                    self.power.key(key);
                }
            }
            Message::Apply if self.page == Page::Power => {
                if self.power_editable()
                    && let Some(save) = self.power.save()
                {
                    self.saving = true;
                    return save;
                }
            }
            Message::Timeout(minutes) if self.page == Page::Lock => self.lock.timeout(minutes),
            Message::Timeout(_) => (),
            Message::TimeoutMenu(open) => self.lock.menu.set(open),
            Message::Key(key) if self.page == Page::Lock => {
                if self.lock.menu.dismiss() && matches!(key, Named::Escape | Named::Enter) {
                    return Task::none();
                }
                if key == Named::Enter {
                    return self.update(Message::Apply);
                }
                self.lock.key(key);
            }
            Message::Apply if self.page == Page::Lock => {
                if self.invalid.is_none()
                    && self.active.is_some()
                    && let Some(save) = self.lock.save()
                {
                    self.saving = true;
                    return save;
                }
            }
            Message::Key(key) if self.page == Page::Shortcuts => return shortcuts::key(key),
            Message::Key(key) if self.page == Page::Input => {
                if key == Named::Enter {
                    return self.update(Message::Apply);
                }
                self.tapping.key(key);
            }
            Message::Apply if self.page == Page::Input => {
                if self.invalid.is_none()
                    && let Some(save) = self.tapping.save()
                {
                    self.saving = true;
                    return save;
                }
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
            Message::Startup(action) if self.page == Page::Startup => {
                return self.startup.update(action);
            }
            Message::Startup(_) => (),
            Message::Key(key) if self.page == Page::Startup => return self.startup.key(key),
            Message::Apply if self.page == Page::Startup => {
                if self.invalid.is_none()
                    && let Some(save) = self.startup.save()
                {
                    self.saving = true;
                    return save;
                }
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
            Message::ShowColors(show) => self.show_colors = show,
            Message::Key(Named::Tab) => self.show_colors = !self.show_colors,
            Message::Color(next) => self.colors.choose(next),
            Message::Key(key) if self.show_colors => self.colors.key(key),
            Message::Apply if self.show_colors => {
                if self.invalid.is_none()
                    && let Some(save) = self.colors.save()
                {
                    self.saving = true;
                    return save;
                }
            }
            Message::Browse(path) => {
                self.show_colors = false;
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

    /// Only the pages that show application icons ask for them. The rows
    /// visible first go to the front of the queue.
    fn load_icons(&mut self) -> Task<Message> {
        match self.page {
            Page::Applications => {
                let first = self.browser.apps.iter().chain(&self.terminal.apps.items);
                self.quick.load_icons(first)
            }
            Page::Startup => self.quick.load_icons(self.startup.icons()),
            Page::Taskbar => self.quick.load_icons(std::iter::empty()),
            Page::Customization
            | Page::Input
            | Page::Lock
            | Page::Power
            | Page::Shortcuts
            | Page::About => Task::none(),
        }
    }

    fn picture(&self, handle: Option<&image::Handle>, size: Size) -> Element<'_, Message> {
        if let Some(handle) = handle {
            image(handle.clone())
                .width(size.width)
                .height(size.height)
                .content_fit(ContentFit::Cover)
                .border_radius(5)
                .into()
        } else {
            container(space())
                .width(size.width)
                .height(size.height)
                .style(|_| {
                    container::Style::default()
                        .background(chrome::CARD)
                        .border(Border::default().rounded(chrome::RADIUS))
                })
                .into()
        }
    }

    fn image(&self, picture: Wallpaper) -> Option<&image::Handle> {
        self.images
            .iter()
            .find(|(p, _)| *p == picture)
            .map(|(_, handle)| handle)
    }

    /// The selected picture as a small desktop, bar included. The bar covers
    /// the same share of the picture as it does on a 720 pixel high display.
    fn desktop(&self, width: f32) -> Element<'_, Message> {
        let size = Size::new(width, (width * 9. / 16.).round());
        let handle = match &self.pending {
            Some(preview) => Some(&preview.handle),
            None => self.image(self.selected),
        };
        let bar = (size.height * 44. / 720.).round();
        if handle.is_none() || bar < 9. {
            return self.picture(handle, size);
        }
        // End the picture under the bar, or it shows through the smoothed edge.
        let picture = container(self.picture(handle, Size::new(size.width, size.height - 1.)))
            .height(size.height);
        let mark = |width: f32, height: f32, tone: u8| {
            container(space())
                .width((width * bar).round())
                .height((height * bar).round())
                .style(move |_| {
                    container::Style::default()
                        .background(Color::from_rgb8(tone, tone, tone))
                        .border(Border::default().rounded(2))
                })
        };
        let bar = container(
            row![
                mark(2.4, 0.66, 66),
                mark(0.5, 0.5, 96),
                mark(0.5, 0.5, 96),
                mark(0.5, 0.5, 96),
                space::horizontal(),
                mark(0.9, 0.22, 150)
            ]
            .spacing((bar * 0.28).round())
            .align_y(Center),
        )
        .padding([0., (bar * 0.2).round()])
        .center_y(bar)
        .style(|_| {
            container::Style::default()
                .background(config::theme::BAR)
                .border(Border::default().rounded(iced::border::bottom(5)))
        });
        stack![picture, container(bar).align_bottom(size.height)].into()
    }

    /// Where the pages are listed. Narrow windows move the list to the top.
    fn navigation(&self, tabs: Option<bool>) -> Element<'_, Message> {
        let item = |name: &'static str, icon: Symbol, page: Page| {
            let active = self.page == page;
            let label = text(name).size(if tabs == Some(false) { 13 } else { 14 });
            let content: Element<'_, Message> = if tabs == Some(true) {
                container(symbol(icon, 18)).center_x(Fill).into()
            } else if tabs.is_some() {
                label.into()
            } else {
                row![symbol(icon, 18), label]
                    .spacing(11)
                    .align_y(Center)
                    .width(Fill)
                    .into()
            };
            let tab = button(content)
                .padding(match tabs {
                    Some(true) => [6, 5],
                    Some(false) => [6, 7],
                    None => [9, 11],
                })
                .on_press_maybe((!active).then_some(Message::Page(page)))
                .style(move |theme, status| {
                    if active {
                        chrome::row_style(true, button::Status::Active)
                    } else {
                        chrome::plain(theme, status)
                    }
                });
            if tabs == Some(true) {
                iced::widget::tooltip(
                    tab.width(Fill),
                    text(name).size(13),
                    iced::widget::tooltip::Position::Bottom,
                )
                .style(|_| container::Style::default().background(config::theme::CARD))
                .into()
            } else {
                Element::from(tab)
            }
        };
        let items = [
            item("Customization", Symbol::Picture, Page::Customization),
            item("Applications", Symbol::Grid, Page::Applications),
            item("Startup", Symbol::Startup, Page::Startup),
            item("Taskbar", Symbol::Taskbar, Page::Taskbar),
            item("Mouse & Touchpad", Symbol::Touchpad, Page::Input),
            item("Screen Lock", Symbol::Lock, Page::Lock),
            item("Power", Symbol::Power, Page::Power),
            // The full title wraps here in a wider font.
            item("Shortcuts", Symbol::Keys, Page::Shortcuts),
            item("About", Symbol::About, Page::About),
        ];
        let bar = if tabs.is_some() {
            container(row(items).spacing(2))
                .width(Fill)
                .center_y(40)
                .padding([0, 7])
        } else {
            container(column(items).spacing(2))
                .width(204)
                .height(Fill)
                .padding([10, 8])
        };
        bar.style(|_| container::Style::default().background(config::theme::BAR))
            .into()
    }

    fn view(&self) -> Element<'_, Message> {
        container(responsive(|window| {
            let page = responsive(|size| {
                let fit = Fit::new(size);
                match self.page {
                    Page::Customization => self.customization(fit),
                    Page::Applications => self.applications(fit),
                    Page::Startup => self.startup(fit),
                    Page::Taskbar => self.taskbar(fit),
                    Page::Input => self.touchpad(fit),
                    Page::Lock => self.screen_lock(fit),
                    Page::Power => self.power(fit),
                    Page::Shortcuts => shortcuts::view(fit),
                    Page::About => self.about(fit),
                }
            });
            // The names need more room than the list of pages beside a window.
            if window.width < 660. || window.height < 328. {
                column![self.navigation(Some(window.width < 800.)), page].into()
            } else {
                row![self.navigation(None), page].into()
            }
        }))
        .style(|_| container::Style::default().background(chrome::SURFACE))
        .into()
    }

    fn about(&self, fit: Fit) -> Element<'_, Message> {
        let name = row![
            container(image(config::theme::START.clone()).width(if fit.compact { 26 } else { 44 }))
                .center(if fit.compact { 36 } else { 60 })
                .style(|_| {
                    container::Style::default()
                        .background(chrome::CARD)
                        .border(Border::default().rounded(chrome::PANEL_RADIUS))
                }),
            column![
                text("Evergreen Desktop")
                    .size(if fit.compact { 16 } else { 20 })
                    .font(chrome::SEMIBOLD),
                text(format!(
                    "{VERSION}{}",
                    option_env!("EVERGREEN_RELEASE").unwrap_or_default()
                ))
                .size(13)
                .color(chrome::MUTED)
            ]
            .spacing(4)
        ]
        .spacing(16)
        .align_y(Center);
        let fact = |name: &'static str, value: &'static str| {
            container(row![
                text(name).size(14).color(chrome::MUTED).width(116),
                text(value).size(14).width(Fill)
            ])
            .padding([if fit.compact { 5 } else { 9 }, 10])
        };
        let facts = chrome::card(column![
            fact("Window system", "Wayland"),
            fact("Compositor", "River"),
            fact(
                "License",
                if fit.narrow {
                    "GNU GPL v3 or later"
                } else {
                    "GNU General Public License v3 or later"
                }
            )
        ]);
        chrome::page(fit, chrome::WIDTH, name.into(), facts, None)
    }

    fn customization(&self, fit: Fit) -> Element<'_, Message> {
        // Size the page so the preview, the strip and the heading share both
        // edges. Take the fixed parts of the frame and the captions from the
        // height, then split the rest between the preview and the strip.
        let width = if fit.compact || fit.narrow {
            chrome::WIDTH
        } else {
            let n = self.choices().len() as f32;
            let rest = fit.size.height - 142. - 44. + (10. * (n - 1.) / n + 6.) * 9. / 16.;
            (rest * 16. / 9. / (1. + 1. / n)).clamp(440., 1000.).floor()
        };
        if self.show_colors {
            let header = appearance::header(fit, width, true, None);
            return self
                .colors
                .view(fit, width, header, self.invalid, self.saving);
        }
        let open = button(
            text(if fit.narrow {
                "Choose…"
            } else {
                "Choose image…"
            })
            .size(13),
        )
        .padding([6, 12])
        .on_press_maybe((!self.browsing && !self.saving).then_some(Message::Browse(None)))
        .style(chrome::quiet);
        let header = appearance::header(fit, width, false, Some(open.into()));
        let body = responsive(|room| self.gallery(room));
        let dirty =
            self.pending.is_some() || self.active.is_some_and(|picture| picture != self.selected);
        let mut actions = Actions::new(
            self.invalid.or(self.error),
            self.saving,
            self.active.is_some(),
            self.can_apply(),
            dirty && !self.browsing,
            // Thumbnails lose their captions first, so name the picture here.
            if fit.compact || fit.narrow {
                self.selected.label()
            } else {
                ""
            },
        );
        if self.browsing && !actions.error {
            actions.status = "Opening…".into();
        } else if actions.dirty && !actions.error && !fit.narrow {
            // One picture covers every display. Say so before Apply.
            actions.status += " · All displays";
        }
        chrome::page(fit, width, header, body.into(), Some(actions))
    }

    /// One preview above every choice, at any size. Both edges line up with
    /// the preview until a wide window leaves room to spare.
    fn gallery(&self, room: Size) -> Element<'_, Message> {
        let choices = self.choices();
        let count = choices.len() as f32;
        let captions = room.width >= 440. && room.height >= 260.;
        let gap = if captions { 10. } else { 4. };
        let tile = (room.width - (count - 1.) * gap) / count;
        let tile = if captions {
            tile
        } else {
            tile.min(room.height * 0.4)
        }
        .floor();
        // Leave a ring around the picture for the selection.
        let thumb = Size::new(tile - 6., ((tile - 6.) * 9. / 16.).round());
        let strip = thumb.height + 6. + if captions { 24. } else { 0. };
        let space = if captions { 14. } else { 6. };
        let width = ((room.height - strip - space).max(1.) * 16. / 9.)
            .min(room.width)
            .floor();
        let mut row = row![].spacing(gap);
        for picture in choices {
            let selected = self.pending.is_none() && self.selected == picture;
            let current = self.active == Some(picture);
            let thumb = button(self.picture(self.image(picture), thumb))
                .padding(3)
                .on_press(Message::Select(picture))
                .style(move |_, status| button::Style {
                    border: Border::default()
                        .rounded(chrome::PANEL_RADIUS)
                        .width(2)
                        .color(match (selected, status) {
                            (true, _) => chrome::ACCENT,
                            (_, button::Status::Hovered | button::Status::Pressed) => {
                                Color::from_rgb8(120, 120, 120)
                            }
                            // Without a caption the saved picture still needs a mark.
                            _ if current && !captions => chrome::LINE,
                            _ => Color::TRANSPARENT,
                        }),
                    ..Default::default()
                });
            let caption = captions.then(|| {
                container(
                    row![
                        text(picture.label())
                            .size(13)
                            .color(if selected {
                                Color::WHITE
                            } else {
                                chrome::MUTED
                            })
                            .wrapping(text::Wrapping::None)
                    ]
                    .push(current.then(|| symbol(Symbol::Check, 14)))
                    .spacing(5)
                    .align_y(Center),
                )
                .center_x(tile)
                .height(20)
                .clip(true)
            });
            row = row.push(column![thumb].push(caption).spacing(4));
        }
        column![self.desktop(width), row]
            .spacing(space)
            .width(Fill)
            .align_x(Center)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn pages_cycle_in_the_order_they_are_listed() {
        for (i, &page) in Page::ALL.iter().enumerate() {
            assert_eq!(page as usize, i);
            assert_eq!(page.beside(false).beside(true), page);
        }
        assert_eq!(Page::Customization.beside(true), Page::About);
        assert_eq!(Page::About.beside(false), Page::Customization);
    }

    #[test]
    fn an_unknown_page_still_opens_settings() {
        let open = |args: &[&str]| Page::requested(args.iter().map(|&arg| arg.into()));
        assert_eq!(open(&["--page", "shortcuts"]), Page::Shortcuts);
        assert_eq!(open(&["--page", "about"]), Page::About);
        for args in [&[][..], &["--page"], &["--page", "later"], &["about"]] {
            assert_eq!(open(args), Page::Customization);
        }
    }
}
