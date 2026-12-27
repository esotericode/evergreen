// SPDX-License-Identifier: GPL-3.0-or-later
mod applications;
mod battery;
mod bluetooth;
mod clipboard;
mod clock;
mod controls;
mod direction;
mod feedback;
mod field;
mod kept;
mod launcher;
mod media;
mod network;
mod notifications;
mod objects;
mod order;
mod pointer;
mod prompt;
mod quick;
mod screenshot;
mod startup;
mod status;
mod tasks;
mod tray;
mod volume;
mod wallpaper;
use applications::{Application, Catalog};
use direction::{Direction, flow};
use evergreen_settings::theme;
use evergreen_state::{SessionAction, SpecialKey, TaskAction, TaskRequest};
use iced::{
    Alignment, Border, Color, Element, Event, Fill, Font, Subscription, Task, Theme, event,
    keyboard,
    widget::{button, container, image, operation, rule, text},
    window,
};
use iced_exwlshell::reexport::core::input_method;
use iced_exwlshell::{
    daemon,
    reexport::{
        Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption,
    },
    settings::{ExWlSettings, LayerShellSettings, StartMode},
    shell::{self, ShellEvent, ShellReceiver},
    to_exwlshell_message,
};
use launcher::{Entry, Launcher};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const SEMIBOLD: Font = Font {
    weight: iced::font::Weight::Semibold,
    ..Font::DEFAULT
};
const HEIGHT: u32 = 44;
/// Bars narrower than this leave out what the window buttons need more.
const COMPACT: f32 = 840.;

/// The Start button. The hints of the quick launch buttons line up behind it.
fn start_width(compact: bool) -> u32 {
    if compact { 46 } else { 60 }
}
const QUERY: &str = "menu-search";

fn main() -> Result<(), iced_exwlshell::Error> {
    evergreen_state::explain("Shows the taskbar and Start. Started by evergreen-session.");
    // The same program, so that both look alike. A process of its own, so
    // that no administrator's password ever passes through the taskbar.
    if std::env::args().nth(1).as_deref() == Some("--ask-password") {
        return prompt::run();
    }
    let endpoint = tasks::endpoint();
    let notices = endpoint
        .as_ref()
        .filter(|_| std::env::args().any(|arg| arg == "--feedback"))
        .map(|peer| evergreen_state::receive(peer).expect("missing feedback endpoint"));
    let system = endpoint.is_some() && std::env::args().any(|arg| arg == "--system-status");
    let (shell_broadcast, events) = shell::channel();
    daemon(
        move || {
            (
                Panel::new(events.clone(), endpoint.is_none(), system),
                Task::batch([
                    tasks::start(endpoint.as_ref()),
                    feedback::listen(notices.as_ref()),
                    tray::start(endpoint.is_some()),
                    startup::deadline(),
                    notifications::start(endpoint.is_some()),
                    status::start(system),
                    network::start(system),
                    bluetooth::start(system),
                    media::start(endpoint.is_some()),
                ]),
            )
        },
        || "evergreen-panel".to_owned(),
        Panel::update,
        Panel::view,
    )
    .theme(Theme::Dark)
    .style(|_, theme| iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: theme.palette().text,
    })
    .subscription(Panel::subscription)
    .wl_settings(ExWlSettings {
        shell_broadcast,
        layer_settings: LayerShellSettings {
            // Stay alive while outputs disappear, including the last one.
            start_mode: StartMode::Background,
            ..Default::default()
        },
        ..Default::default()
    })
    .run()
}

#[to_exwlshell_message]
#[derive(Clone, Debug)]
enum Message {
    OutputAdded(u32, u32),
    OutputHeight(u32, u32),
    OutputRemoved(u32),
    Toggle,
    Trace(&'static str),
    Dismiss(window::Id),
    Focused(window::Id),
    CheckFocus(window::Id),
    Closed(window::Id),
    Search(window::Id, String),
    Submit(window::Id),
    Activate(window::Id, Entry),
    Catalog(Arc<Catalog>),
    QuickHint(window::Id),
    Icons(Vec<(String, Option<iced::widget::image::Handle>)>),
    QuickPointer(window::Id, usize, quick::Pointer),
    Scroll(window::Id, iced::widget::Id, f32),
    Hover(window::Id, Entry, bool),
    PowerClosed(window::Id),
    /// Add or remove the selected application on the favorites card.
    Star(window::Id),
    FavoritesSaved(Result<(), &'static str>),
    Press(window::Id, Entry),
    Release(window::Id, Entry),
    Launched(window::Id, bool),
    Stopped(String),
    LaunchExpired(window::Id),
    ClearError(window::Id),
    Escape(window::Id),
    Tick(String),
    Status(status::Update),
    Tasks(tasks::Change),
    Tray(tray::Change),
    /// The tray had its time to get ready.
    Startup,
    TrayMore,
    TrayMenu(u64),
    TrayMenuAt(u64, i32),
    AppMenu(window::Id, tray::app_menu::Row),
    TraySaved(Result<(), &'static str>),
    Feedback(evergreen_state::feedback::Feedback),
    NoticeDone(u64),
    Notifications(notifications::Change),
    NotificationList,
    Network(network::Event),
    Bluetooth(bluetooth::Event),
    VolumeOpen,
    BatteryOpen,
    VolumeEdit(window::Id, evergreen_panel::audio::Edit),
    SpecialKey(evergreen_state::SpecialPress),
    Media(media::Event),
    Screenshot(screenshot::Event),
    VolumeRepeat(u64),
    PanelShortcut(evergreen_state::PanelShortcut),
    TaskList(tasks::Start, tasks::Strip),
    TaskOverflow(TaskRequest),
    TaskPointer(window::Id, u64, tasks::Pointer),
    TaskMenuAt(TaskRequest, i32),
    SurfaceSize(window::Id, i32),
    TaskMenu(TaskRequest),
    HoverEntry(window::Id),
    Choose(window::Id, TaskAction),
    MenuKey(window::Id, keyboard::key::Named),
    MenuTab(window::Id, bool),
    /// The last change to a window is on its way.
    Sent,
}

#[derive(Default)]
struct Menu {
    lost_focus: std::cell::Cell<bool>,
    popup: Option<window::Id>,
    task: Option<tasks::Menu>,
    tray: Option<tray::Menu>,
    app: Option<tray::app_menu::AppMenu>,
    volume: bool,
    battery: bool,
    network: bool,
    bluetooth: bool,
    notifications: bool,
    desktop: Option<evergreen_state::View>,
}

impl Menu {
    fn launcher(&self) -> bool {
        self.task.is_none() && !self.status()
    }

    /// A popup of the controls beside the clock.
    fn status(&self) -> bool {
        self.tray.is_some() || self.volume || self.battery || self.fitted()
    }

    /// A list that is as tall as its rows.
    fn fitted(&self) -> bool {
        self.network || self.bluetooth || self.notifications || self.app.is_some()
    }
}

#[derive(PartialEq, Eq)]
enum Launch {
    Idle,
    Waiting(window::Id, Duration, Arc<Application>),
    Running,
    Failed(window::Id),
}

struct Panel {
    events: ShellReceiver,
    // Keep the current bar on the first connected output until it goes away.
    outputs: Vec<u32>,
    heights: std::collections::HashMap<u32, u32>,
    bar: Option<window::Id>,
    switcher: Option<window::Id>,
    overlay: feedback::Overlay,
    notifications: notifications::Stack,
    volume_key: volume::Hold,
    media: media::Media,
    clipboard: clipboard::Clipboard,
    screenshot: screenshot::Screenshot,
    bar_width: i32,
    direction: Direction,
    menu: Menu,
    order: order::Order,
    clock: String,
    status: Option<status::Status>,
    network: network::Wifi,
    bluetooth: bluetooth::Bluetooth,
    trace: bool,
    tasks: tasks::Tasks,
    tray: tray::Tray,
    launcher: Launcher,
    standalone: bool,
    background: Option<wallpaper::Background>,
    quick: quick::Shortcuts,
    launch: Launch,
    /// Programs for the login are still to be started.
    startup: bool,
}

impl Panel {
    fn new(events: ShellReceiver, standalone: bool, system: bool) -> Self {
        let clipboard = if standalone {
            clipboard::Clipboard::default()
        } else {
            clipboard::Clipboard::start()
        };
        Self {
            events,
            outputs: Vec::new(),
            heights: std::collections::HashMap::new(),
            bar: None,
            switcher: None,
            overlay: feedback::Overlay::default(),
            notifications: notifications::Stack::default(),
            volume_key: volume::Hold::default(),
            media: media::Media::default(),
            screenshot: screenshot::Screenshot::new(clipboard.clone()),
            clipboard,
            bar_width: 0,
            direction: if std::env::args().any(|arg| arg == "--rtl") {
                Direction::Rtl
            } else {
                Direction::Ltr
            },
            menu: Menu::default(),
            order: order::Order::default(),
            clock: clock::display(),
            status: system.then(status::Status::default),
            network: network::Wifi::default(),
            bluetooth: bluetooth::Bluetooth::default(),
            tasks: tasks::Tasks::default(),
            tray: tray::Tray::new(!standalone, system),
            launcher: Launcher::new(!standalone && std::env::args().any(|arg| arg == "--power")),
            standalone,
            background: None,
            quick: quick::Shortcuts::new(),
            launch: Launch::Idle,
            startup: !standalone && startup::wanted(),
            trace: std::env::args().any(|arg| arg == "--trace"),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(applications::catalogs).map(Message::Catalog),
            Subscription::run(clock::ticks).map(Message::Tick),
            self.events.listen().filter_map(|event| match event {
                ShellEvent::OutputAdded(output) => Some(Message::OutputAdded(
                    output.id,
                    logical_height(output.logical_size),
                )),
                ShellEvent::OutputUpdated(output) => Some(Message::OutputHeight(
                    output.id,
                    logical_height(output.logical_size),
                )),
                ShellEvent::OutputRemoved(output) => Some(Message::OutputRemoved(output.id)),
                _ => None,
            }),
            window::close_events().map(Message::Closed),
            event::listen_with(|event, status, id| match event {
                Event::Window(
                    window::Event::Opened { size, .. } | window::Event::Resized(size),
                ) => Some(Message::SurfaceSize(id, size.width as i32)),
                Event::Window(window::Event::Focused) => Some(Message::Focused(id)),
                Event::Window(window::Event::Unfocused) => Some(Message::Dismiss(id)),
                Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)) => {
                    Some(Message::CheckFocus(id))
                }
                Event::Mouse(iced::mouse::Event::CursorEntered) => {
                    Some(Message::Trace("pointer entered"))
                }
                // Trace only event types. Never put preedit or committed text in the log.
                Event::InputMethod(input_method::Event::Preedit(text, _)) => {
                    Some(Message::Trace(if text.is_empty() {
                        "preedit cleared"
                    } else {
                        "preedit updated"
                    }))
                }
                Event::InputMethod(input_method::Event::Commit(text)) if !text.is_empty() => {
                    Some(Message::Trace("composition committed"))
                }
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    repeat: false,
                    ..
                }) if status == event::Status::Ignored => Some(Message::Escape(id)),
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key),
                    modifiers,
                    repeat,
                    ..
                }) => {
                    use keyboard::key::Named::*;
                    match key {
                        F10 if !repeat && modifiers == keyboard::Modifiers::SHIFT => {
                            Some(Message::MenuKey(id, ContextMenu))
                        }
                        // A text field keeps Tab if it has its own use for it.
                        Tab if status == event::Status::Ignored => {
                            Some(Message::MenuTab(id, modifiers.shift()))
                        }
                        Space if !repeat => Some(Message::MenuKey(id, Space)),
                        ContextMenu | Enter | Delete if !repeat => Some(Message::MenuKey(id, key)),
                        // The search field and the volume slider act on their
                        // own navigation keys.
                        ArrowLeft | ArrowRight | ArrowUp | ArrowDown | Home | End | PageUp
                        | PageDown
                            if status == event::Status::Ignored =>
                        {
                            Some(Message::MenuKey(id, key))
                        }
                        _ => None,
                    }
                }
                _ => None,
            }),
        ])
    }

    fn open_bar(&mut self, output: u32) -> Task<Message> {
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            anchor: Anchor::Left | Anchor::Right | Anchor::Bottom,
            layer: Layer::Top,
            size: LayerSize::fill_width(HEIGHT),
            exclusive_zone: Some(HEIGHT as i32),
            keyboard_interactivity: KeyboardInteractivity::None,
            output_option: OutputOption::GlobalName(output),
            namespace: Some("evergreen-panel".into()),
            ..Default::default()
        });
        self.bar = Some(id);
        task
    }

    fn focus_search(&self) -> Task<Message> {
        let Some(id) = self.menu.popup else {
            return Task::none();
        };
        // Iced requests the input method during redraw. A focus operation
        // alone can land after the popup's last scheduled frame.
        operation::focus(QUERY).chain(Task::done(Message::RedrawWindow(id)))
    }

    fn dismiss(&mut self) -> Task<Message> {
        self.tray.cancel();
        self.tray.forget();
        self.launcher.close();
        let old = std::mem::take(&mut self.menu);
        self.notifications.leave();
        self.network.leave();
        self.bluetooth.leave();
        self.catch_clicks();
        old.popup.map_or_else(Task::none, window::close)
    }

    /// While a menu is open, a click on the empty desktop closes it.
    fn catch_clicks(&mut self) {
        if let Some(background) = &mut self.background {
            background.catch(self.menu.popup);
        }
    }

    /// Start is open and would have another size now.
    fn outgrown(&self) -> bool {
        self.menu.popup.is_some() && self.menu.launcher() && self.launcher.layout != self.room()
    }

    /// How much of the menu fits above the bar.
    fn room(&self) -> launcher::Layout {
        // Start can open from the keyboard before the bar has its size.
        let width = match self.bar_width {
            0 => u32::MAX,
            width => width as u32,
        };
        launcher::Layout::new(width, self.output_height().saturating_sub(HEIGHT))
    }

    fn open_tray(&mut self, keyboard: bool) -> Task<Message> {
        let Some(tray) = tray::Menu::open(&self.tray, self.compact(), keyboard) else {
            return Task::none();
        };
        if self.outputs.is_empty() {
            return Task::none();
        }
        self.menu.tray = Some(tray);
        self.open_menu(None, 6)
    }

    fn open_notifications(&mut self, keyboard: bool) -> Task<Message> {
        if self.outputs.is_empty() || self.standalone {
            return Task::none();
        }
        self.menu.notifications = true;
        self.notifications.open(keyboard);
        self.open_menu(None, 12)
    }

    fn fit_notifications(&mut self, reveal: bool) -> Task<Message> {
        let (size, scroll) = self.notifications.fit(reveal);
        Task::batch([self.resize(size), scroll])
    }

    /// Give the open popup another size.
    fn resize(&mut self, size: Option<LayerSize>) -> Task<Message> {
        let (Some(id), Some(size)) = (self.menu.popup, size) else {
            return Task::none();
        };
        let anchor = self.direction.opposite().anchor();
        let change = Message::LayoutChange { id, anchor, size };
        self.order.send(id, change)
    }

    fn open_network(&mut self) -> Task<Message> {
        if self.outputs.is_empty() {
            return Task::none();
        }
        self.menu.network = true;
        self.network.open(false, self.output_height());
        self.open_menu(None, 12)
    }

    fn output_height(&self) -> u32 {
        let height = self.outputs.first().and_then(|id| self.heights.get(id));
        height.copied().unwrap_or_default()
    }

    fn fit_network(&mut self) -> Task<Message> {
        let Some(id) = self.menu.popup.filter(|_| self.menu.network) else {
            return Task::none();
        };
        let (size, task) = self.network.fit(id);
        Task::batch([self.resize(size), task])
    }

    fn fit_bluetooth(&mut self) -> Task<Message> {
        let Some(id) = self.menu.popup.filter(|_| self.menu.bluetooth) else {
            return Task::none();
        };
        let (size, task) = self.bluetooth.fit(id);
        Task::batch([self.resize(size), task])
    }

    fn bluetooth(&mut self, event: bluetooth::Event) -> Task<Message> {
        use bluetooth::Event;
        let popup = self.menu.popup.filter(|_| self.menu.bluetooth);
        match event {
            Event::Update(update) => {
                self.bluetooth.update(update);
                let present = self.bluetooth.present();
                if std::mem::replace(&mut self.tray.bluetooth, present) != present {
                    let selection = self.refresh_tray();
                    return Task::batch([selection, self.fit_bluetooth()]);
                }
            }
            Event::Open => {
                let available = self.tasks.access() == Some(evergreen_state::TaskAccess::Available);
                if self.menu.popup.is_some() || !available || self.outputs.is_empty() {
                    return Task::none();
                }
                self.menu.bluetooth = true;
                self.bluetooth.open(false, self.output_height());
                return self.open_menu(None, 12);
            }
            Event::Press(id, part) if popup == Some(id) => {
                self.bluetooth.press(part, Instant::now());
            }
            Event::Press(..) => return Task::none(),
        }
        self.fit_bluetooth()
    }

    fn network(&mut self, event: network::Event) -> Task<Message> {
        use network::Event;
        let popup = self.menu.popup.filter(|_| self.menu.network);
        match event {
            Event::Update(update) => self.network.update(update),
            Event::Open => {
                let available = self.tasks.access() == Some(evergreen_state::TaskAccess::Available);
                if self.menu.popup.is_none() && self.status.is_some() && available {
                    return self.open_network();
                }
                return Task::none();
            }
            Event::Press(id, part) if popup == Some(id) => self.network.press(part, Instant::now()),
            Event::Touch(id) if popup == Some(id) => self.network.touch(),
            Event::Edit(id) if popup == Some(id) => self.network.edit(),
            Event::Password(id, password) if popup == Some(id) => self.network.password(password),
            _ => return Task::none(),
        }
        self.fit_network()
    }

    /// The controls beside the clock changed.
    fn refresh_tray(&mut self) -> Task<Message> {
        if let Some(app) = &self.menu.app
            && self.tray.title(app.item).is_none()
        {
            return self.dismiss();
        }
        let compact = self.compact();
        let Some(menu) = &mut self.menu.tray else {
            return Task::none();
        };
        let action = menu.refresh(&self.tray, compact);
        self.tray_action(action)
    }

    fn fit_app_menu(&mut self) -> Task<Message> {
        let (Some(id), Some(app)) = (self.menu.popup, &mut self.menu.app) else {
            return Task::none();
        };
        let (size, task) = app.fit(id);
        Task::batch([self.resize(size), task])
    }

    /// The first answer opens the menu. Later ones change it.
    fn app_menu(&mut self, token: u64, answer: tray::Answer) -> Task<Message> {
        if let Some(app) = &mut self.menu.app {
            if app.token == token {
                app.answer(answer);
                return self.fit_app_menu();
            }
            return Task::none();
        }
        let height = self.output_height();
        let Some(pending) = self.tray.answered(token) else {
            return Task::none();
        };
        // The application may have ended meanwhile.
        let Some(title) = self.tray.title(pending.item) else {
            return Task::none();
        };
        let inset = pending.inset;
        let tucked = self.tray.tucked(pending.item, self.compact());
        let app = tray::app_menu::AppMenu::new(pending, title, tucked, answer, height);
        if self.menu.tray.take().is_some() {
            // The list of icons turns into the menu of one of them.
            let size = app.size();
            self.tray.cancel();
            self.menu.app = Some(app);
            return self.resize(Some(size));
        }
        if self.menu.popup.is_some() || !self.ready() {
            return Task::none();
        }
        self.menu.app = Some(app);
        self.open_menu(None, inset)
    }

    fn ask_tray(&mut self, id: u64, inset: i32, keyboard: bool) -> Task<Message> {
        if self.tray.ask(id, inset, keyboard) {
            Task::none()
        } else {
            self.show_notice(feedback::Notice::TrayFailed)
        }
    }

    fn app_action(&mut self, action: tray::app_menu::Action) -> Task<Message> {
        use tray::app_menu::Action;
        match action {
            Action::Stay => self.fit_app_menu(),
            Action::Close => self.dismiss(),
            Action::Activate(item) if self.tray.activate(item) => self.dismiss(),
            Action::Activate(_) | Action::Failed => Task::batch([
                self.dismiss(),
                self.show_notice(feedback::Notice::TrayFailed),
            ]),
            Action::Tuck(item) => {
                let save = self.tray.tuck(item);
                Task::batch([self.dismiss(), save])
            }
        }
    }

    /// Whether a click on the taskbar may open something.
    fn ready(&self) -> bool {
        self.tasks.access() == Some(evergreen_state::TaskAccess::Available)
            && !self.outputs.is_empty()
    }

    fn tray_action(&mut self, action: tray::Action) -> Task<Message> {
        match action {
            tray::Action::Notifications => {
                self.menu.tray = None;
                self.menu.notifications = true;
                self.notifications.open(true);
                self.resize(Some(self.notifications.size()))
            }
            tray::Action::Network => {
                self.menu.tray = None;
                self.menu.network = true;
                self.network.open(true, self.output_height());
                self.resize(Some(self.network.size()))
                    .chain(self.fit_network())
            }
            tray::Action::Bluetooth => {
                self.menu.tray = None;
                self.menu.bluetooth = true;
                self.bluetooth.open(true, self.output_height());
                self.resize(Some(self.bluetooth.size()))
                    .chain(self.fit_bluetooth())
            }
            tray::Action::Volume => {
                self.menu.tray = None;
                self.menu.volume = true;
                self.resize(Some(volume::SIZE))
            }
            tray::Action::Battery => {
                self.menu.tray = None;
                self.menu.battery = true;
                self.resize(Some(battery::SIZE))
            }
            tray::Action::Stay => Task::none(),
            tray::Action::Close => self.dismiss(),
            tray::Action::Menu(id) => self.ask_tray(id, 12, true),
            tray::Action::Activate(id) if self.tray.menu_only(id) => self.ask_tray(id, 12, true),
            tray::Action::Activate(id) => self.app_action(tray::app_menu::Action::Activate(id)),
            tray::Action::Resize => {
                self.tray.cancel();
                self.resize(self.menu.tray.as_ref().map(tray::Menu::size))
            }
        }
    }

    fn open_menu(&mut self, menu: Option<tasks::Menu>, x: i32) -> Task<Message> {
        if matches!(self.launch, Launch::Waiting(..) | Launch::Failed(_)) {
            self.launch = Launch::Idle;
        }
        let Some(&output) = self.outputs.first() else {
            return Task::none();
        };
        self.tasks.cancel();
        self.tray.cancel();
        self.tray.forget();
        let hide_hint = self.quick.cancel();
        let (size, inset, namespace) = if self.menu.volume {
            (volume::SIZE, 12, "evergreen-volume")
        } else if self.menu.battery {
            (battery::SIZE, 12, "evergreen-battery")
        } else if self.menu.network {
            (self.network.size(), 12, "evergreen-network")
        } else if self.menu.bluetooth {
            (self.bluetooth.size(), 12, "evergreen-bluetooth")
        } else if self.menu.notifications {
            (self.notifications.size(), 12, "evergreen-notification-list")
        } else if let Some(tray) = &self.menu.tray {
            (tray.size(), 12, "evergreen-tray")
        } else if let Some(app) = &self.menu.app {
            // Its outer edge lines up with the icon.
            let max = (self.bar_width - app.width() as i32 - 6).max(6);
            (app.size(), x.clamp(6, max), "evergreen-tray-menu")
        } else if let Some(context) = &menu {
            let max = (self.bar_width - context.width() as i32 - 6).max(6);
            (
                LayerSize::px(context.width(), context.height()),
                x.clamp(6, max),
                "evergreen-task-menu",
            )
        } else {
            self.menu.desktop = self.tasks.desktop_target();
            self.launcher.open(
                self.standalone,
                self.menu
                    .desktop
                    .as_ref()
                    .filter(|v| tasks::desktop_enabled(v))
                    .map(|v| v.state.showing_desktop),
                self.menu.desktop.as_ref().map(|v| v.state.workspace),
                self.tasks.lock_available(),
            );
            self.launcher.layout = self.room();
            (self.launcher.layout.size(), 6, "evergreen-menu")
        };
        let edge = if self.menu.status() {
            self.direction.opposite()
        } else {
            self.direction
        };
        let settings = NewLayerShellSettings {
            size,
            layer: Layer::Top,
            anchor: edge.anchor(),
            margin: Some(edge.margin(inset)),
            exclusive_zone: Some(0),
            keyboard_interactivity: KeyboardInteractivity::OnDemand,
            output_option: OutputOption::GlobalName(output),
            namespace: Some(namespace.into()),
            ..Default::default()
        };
        let id = window::Id::unique();
        self.menu.popup = Some(id);
        self.menu.task = menu;
        self.catch_clicks();
        let show = self.order.send(id, Message::NewLayerShell { settings, id });
        Task::batch([hide_hint, show])
    }

    fn task_key(&mut self, id: window::Id, key: keyboard::key::Named) -> Task<Message> {
        use keyboard::key::Named::*;
        let Some(menu) = self.menu.task.as_mut() else {
            return Task::none();
        };
        if key == Enter {
            if let Some(action) = menu.activation() {
                return self.update(Message::Choose(id, action));
            }
            if !menu.showing_commands() {
                return self.dismiss();
            }
        } else if menu.showing_commands() {
            if matches!(key, ArrowUp | ArrowDown) {
                menu.navigate(key == ArrowDown);
            }
        } else if key == ContextMenu {
            // Keep the same focused layer and window identity throughout.
            menu.show_commands();
            let change = Message::LayoutChange {
                id,
                anchor: self.direction.anchor(),
                size: LayerSize::px(menu.width(), menu.height()),
            };
            return self.order.send(id, change);
        } else {
            let previous = menu.position();
            menu.step(key);
            let x = menu.position();
            if previous == x {
                return Task::none();
            }
            let inset = x.clamp(6, (self.bar_width - menu.width() as i32 - 6).max(6));
            let margin = self.direction.margin(inset);
            return self.order.send(id, Message::MarginChange { id, margin });
        }
        Task::none()
    }

    fn start_application(
        &mut self,
        id: window::Id,
        deadline: Duration,
        app: Arc<Application>,
    ) -> Task<Message> {
        let name = app.name.clone();
        Task::stream(self.watch_start(id, name, app.launch(deadline), None))
    }

    fn watch_start<F>(
        &mut self,
        id: window::Id,
        name: String,
        start: F,
        folder: Option<window::Id>,
    ) -> impl iced::futures::Stream<Item = Message> + use<F>
    where
        F: Future<Output = Option<tokio::process::Child>> + Send + 'static,
    {
        use iced::futures::SinkExt;
        self.launch = Launch::Running;
        let openings = self.tasks.openings();
        iced::stream::channel(1, async move |mut out| {
            let child = start.await;
            let _ = out.send(Message::Launched(id, child.is_some())).await;
            let Some(child) = child else { return };
            if let Some(request) = folder {
                let _ = out
                    .send(Message::Notifications(notifications::Change::FolderOpened(
                        request,
                    )))
                    .await;
            }
            if applications::fails(child, openings).await {
                let _ = out.send(Message::Stopped(name)).await;
            }
        })
    }

    fn open_screenshots(&mut self) -> Task<Message> {
        if matches!(self.launch, Launch::Running | Launch::Waiting(..)) {
            return Task::none();
        }
        let folder = self.screenshot.folder.clone();
        let Some(open) = folder.and_then(|path| self.launcher.catalog.open(path)) else {
            return Task::none();
        };
        let id = window::Id::unique();
        Task::stream(self.watch_start(
            id,
            "File manager".into(),
            open,
            self.notifications.folder_request(),
        ))
    }

    fn quick_launch(&mut self, index: usize, deadline: Duration) -> Task<Message> {
        if self.menu.popup.is_some() || matches!(self.launch, Launch::Running | Launch::Waiting(..))
        {
            return Task::none();
        }
        let Some(app) = self.quick.target(index) else {
            return Task::none();
        };
        // Each attempt has its own error timer. The launch never selects
        // a window or creates a task on the panel's behalf.
        self.start_application(window::Id::unique(), deadline, app)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let refresh = matches!(
            message,
            Message::Tasks(tasks::Change::View(_))
                | Message::OutputAdded(..)
                | Message::OutputRemoved(_)
        );
        let task = self.handle(message);
        // Many paths open or close a menu, so compare the outcome instead.
        let (mode, height) = (self.notification_mode(), self.output_height());
        let task = if self.notifications.place(mode, height, self.bar_width) {
            Task::batch([task, self.show_notifications(Instant::now())])
        } else {
            task
        };
        if refresh {
            let available = self.tasks.access() == Some(evergreen_state::TaskAccess::Available);
            return Task::batch([
                task,
                self.screenshot.follow(self.tasks.unlocked(), available),
                self.tasks
                    .sync_switcher(&mut self.switcher, self.outputs.first().copied()),
            ]);
        }
        task
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Feedback(message) => {
                return self.show_notice(feedback::Notice::Session(message));
            }
            Message::NoticeDone(token) => return self.overlay.done(token),
            Message::Network(event) => return self.network(event),
            Message::Bluetooth(event) => return self.bluetooth(event),
            Message::Notifications(change) => {
                use notifications::Change::{Choose, Clear};
                let now = Instant::now();
                let done = matches!(change, Choose(..) | Clear);
                let ours = matches!(change, Choose(screenshot::CARD, _));
                if self.notifications.update(change, now) {
                    let mut cards = self.show_notifications(now);
                    if ours {
                        cards = Task::batch([cards, self.open_screenshots()]);
                    }
                    if !self.menu.notifications {
                        return cards;
                    }
                    let list = if done {
                        self.dismiss()
                    } else {
                        self.fit_notifications(false)
                    };
                    return Task::batch([cards, list]);
                }
            }
            Message::NotificationList
                if self.menu.popup.is_none()
                    && self.tasks.access() == Some(evergreen_state::TaskAccess::Available) =>
            {
                return self.open_notifications(false);
            }
            Message::OutputHeight(id, height) => {
                let changed = self.heights.insert(id, height) != Some(height);
                // Rows under a pressed pointer must not move.
                let fitted = self.menu.fitted() || self.outgrown();
                if changed && fitted && self.outputs.first() == Some(&id) {
                    return self.dismiss();
                }
            }
            // The displays are frozen already, so the second press may be late.
            Message::SpecialKey(press)
                if press.key == Some(SpecialKey::Screenshot) && self.screenshot.choosing() =>
            {
                return self.screenshot.press();
            }
            Message::SpecialKey(press) if press.current() => {
                let audio = self.status.as_mut().and_then(|s| s.audio.as_mut());
                let next = self.volume_key.press(press.key, audio);
                let notice = match press.key {
                    Some(SpecialKey::Screenshot) => {
                        return Task::batch([next, self.screenshot.press()]);
                    }
                    Some(key) if key.media() => {
                        if self.media.press(key) {
                            return next;
                        }
                        self.show_notice(feedback::Notice::Media("Media controls busy"))
                    }
                    Some(_) if self.status.is_none() => return next,
                    Some(SpecialKey::Microphone) => self.show_notice(feedback::Notice::Microphone),
                    Some(_) => self.show_volume(),
                    None => return next,
                };
                return Task::batch([next, notice]);
            }
            Message::Sent => return self.order.sent(),
            Message::Screenshot(event) => {
                let screens = self.screenshot.update(event, &self.outputs);
                if self.screenshot.choosing() && self.menu.popup.is_some() {
                    return Task::batch([self.dismiss(), screens]);
                }
                return screens;
            }
            Message::Closed(id) | Message::Escape(id) if self.screenshot.owns(id) => {
                return self.screenshot.cancel();
            }
            Message::MenuKey(id, keyboard::key::Named::Enter) if self.screenshot.owns(id) => {
                return self.screenshot.press();
            }
            Message::Media(event) => {
                if let Some(words) = self.media.update(event) {
                    return self.show_notice(feedback::Notice::Media(words));
                }
            }
            Message::VolumeRepeat(token) => {
                let audio = self.status.as_ref().and_then(|s| s.audio.as_ref());
                if let Some(next) = self.volume_key.repeat(token, audio) {
                    return Task::batch([next, self.show_volume()]);
                }
            }
            Message::Catalog(catalog) => {
                let mut outside = Task::none();
                if let Some(background) = &mut self.background {
                    background.show(catalog.wallpaper);
                } else {
                    let picture = (!self.standalone).then_some(catalog.wallpaper);
                    if let Some((background, clicks)) = wallpaper::Background::new(picture) {
                        self.background = Some(background);
                        self.catch_clicks();
                        outside = Task::run(clicks, Message::Dismiss);
                    }
                }
                self.quick.refresh(&catalog);
                self.notifications
                    .file_manager(catalog.folder_opener().is_some());
                self.tray
                    .read(&self.launcher.catalog, &catalog, self.launcher.loaded);
                let selection = self.refresh_tray();
                return Task::batch([outside, selection, self.launcher.refresh(catalog)]);
            }
            Message::VolumeOpen
                if self.menu.popup.is_none()
                    && self.status.is_some()
                    && self.tasks.access() == Some(evergreen_state::TaskAccess::Available)
                    && !self.outputs.is_empty() =>
            {
                self.menu.volume = true;
                return self.open_menu(None, 12);
            }
            Message::BatteryOpen
                if self.menu.popup.is_none()
                    && self.tasks.access() == Some(evergreen_state::TaskAccess::Available)
                    && !self.outputs.is_empty() =>
            {
                self.menu.battery = true;
                return self.open_menu(None, 12);
            }
            Message::VolumeEdit(id, edit) if self.menu.popup == Some(id) && self.menu.volume => {
                if let Some(audio) = self.status.as_mut().and_then(|s| s.audio.as_mut())
                    && let Some(target) = &audio.target
                {
                    // The worker reports whether the service accepted it.
                    audio.failed |= !target.request(edit);
                }
            }
            Message::TrayMore
                if self.menu.popup.is_none()
                    && self.tasks.access() == Some(evergreen_state::TaskAccess::Available) =>
            {
                return self.open_tray(false);
            }
            Message::TrayMenu(id) if self.menu.tray.is_some() => {
                return self.ask_tray(id, 12, false);
            }
            Message::TrayMenu(id) if self.menu.popup.is_none() && self.ready() => {
                return tray::locate(id, self.direction, self.bar_width);
            }
            // The list just closed, and the window does not have its focus back.
            Message::TrayMenu(id)
                if self.menu.popup.is_none()
                    && self.tasks.access() == Some(evergreen_state::TaskAccess::OnDemand) =>
            {
                self.tray.late = Some(id);
            }
            Message::TrayMenuAt(id, inset) if self.menu.popup.is_none() => {
                return self.ask_tray(id, inset, false);
            }
            Message::AppMenu(id, row) if self.menu.popup == Some(id) => {
                if let Some(app) = &mut self.menu.app {
                    let action = app.choose(row);
                    return self.app_action(action);
                }
            }
            Message::TraySaved(result) => {
                let next = self.tray.saved(result.is_ok(), &self.launcher.catalog);
                if result.is_err() {
                    return self.show_notice(feedback::Notice::IconsNotSaved);
                }
                return next;
            }
            Message::Tray(tray::Change::Menu(token, answer)) => {
                return self.app_menu(token, answer);
            }
            Message::Startup => return self.start_programs(),
            Message::Tray(change) => {
                use tray::Change::{Connected, Icons, Unavailable};
                // Icons have a place now, or never will.
                let ready = matches!(change, Connected(_) | Unavailable);
                let refresh = matches!(change, Icons(_) | Unavailable);
                match self.tray.update(change) {
                    tray::Click::Activated if self.menu.tray.is_some() => return self.dismiss(),
                    tray::Click::Menu(id) => return self.handle(Message::TrayMenu(id)),
                    tray::Click::Failed => return self.show_notice(feedback::Notice::TrayFailed),
                    _ => {}
                }
                let programs = if ready {
                    self.start_programs()
                } else {
                    Task::none()
                };
                if refresh {
                    return Task::batch([programs, self.refresh_tray()]);
                }
                return programs;
            }
            Message::QuickHint(token) => {
                if let Some(output) = self.outputs.first() {
                    return self
                        .quick
                        .show_hint(token, *output, self.compact(), self.direction);
                }
            }
            Message::Icons(batch) => return self.launcher.icons.receive(batch),
            Message::QuickPointer(id, index, event) if self.bar == Some(id) => {
                if self.menu.popup.is_some() {
                    if matches!(event, quick::Pointer::Press(_)) {
                        return self.dismiss();
                    }
                } else if self
                    .tasks
                    .access()
                    .is_none_or(|access| access == evergreen_state::TaskAccess::Available)
                {
                    let (activate, hint) = self.quick.pointer(index, event);
                    if activate {
                        return Task::batch([
                            hint,
                            self.quick_launch(
                                index,
                                applications::now() + applications::LAUNCH_TIMEOUT,
                            ),
                        ]);
                    }
                    return hint;
                }
            }
            Message::Scroll(id, list, y) if self.menu.popup == Some(id) => {
                if self.menu.notifications {
                    self.notifications.scrolled(&list, y);
                } else if self.menu.network {
                    self.network.scrolled(&list, y);
                } else if self.menu.bluetooth {
                    self.bluetooth.scrolled(&list, y);
                } else if let Some(app) = &mut self.menu.app {
                    app.scrolled(&list, y);
                } else {
                    self.launcher.scrolled(list, y);
                }
            }
            Message::Hover(id, entry, over) if self.menu.popup == Some(id) => {
                self.launcher.point(entry, over);
            }
            Message::Press(id, entry) if self.menu.popup == Some(id) => {
                self.launcher.press(entry);
            }
            Message::Release(id, entry) if self.menu.popup == Some(id) => {
                if self.launcher.release(&entry) {
                    return self.update(Message::Activate(id, entry));
                }
            }
            Message::PowerClosed(id) if self.menu.popup == Some(id) => {
                if self.launcher.power_open {
                    self.launcher.toggle_power();
                }
            }
            Message::Star(id) if self.menu.popup == Some(id) && self.menu.launcher() => {
                return self.launcher.star_selected();
            }
            // Also after the menu closed, or a second change would be lost.
            Message::FavoritesSaved(result) => return self.launcher.favorites_saved(result),
            Message::Launched(id, success) => {
                if success {
                    self.launch = Launch::Idle;
                } else {
                    self.launch = Launch::Failed(id);
                    return Task::perform(
                        async { tokio::time::sleep(Duration::from_secs(5)).await },
                        move |_| Message::ClearError(id),
                    );
                }
            }
            Message::Stopped(name) => {
                // River may not know which process owns a window.
                let title = format!("{name} stopped with an error");
                let body = String::new();
                let card =
                    notifications::Change::own(notifications::FAILED, &title, body, None, false);
                return self.update(Message::Notifications(card));
            }
            Message::ClearError(id) if self.launch == Launch::Failed(id) => {
                self.launch = Launch::Idle
            }
            Message::LaunchExpired(id) if matches!(self.launch, Launch::Waiting(old, ..) if old == id) =>
            {
                return self.update(Message::Launched(id, false));
            }
            // The keys for Start close any open menu, like its button.
            Message::PanelShortcut(press)
                if self.menu.popup.is_some()
                    && press.target == evergreen_state::PanelTarget::Launcher
                    && self.tasks.accepts(press) =>
            {
                return self.dismiss();
            }
            Message::PanelShortcut(press) if self.menu.popup.is_none() => match press.target {
                evergreen_state::PanelTarget::Tray if self.tasks.accepts(press) => {
                    return self.open_tray(true);
                }
                evergreen_state::PanelTarget::Notifications if self.tasks.accepts(press) => {
                    return self.open_notifications(true);
                }
                // Another program's surface can have the keyboard.
                evergreen_state::PanelTarget::Launcher
                    if self.tasks.accepts(press)
                        && self.tasks.access() == Some(evergreen_state::TaskAccess::Available) =>
                {
                    return self.open_menu(None, 6);
                }
                evergreen_state::PanelTarget::QuickLaunch(slot) if self.tasks.accepts(press) => {
                    return self.quick_launch(slot.into(), press.deadline());
                }
                evergreen_state::PanelTarget::Tasks => {
                    return tasks::locate_strip(
                        tasks::Start::Keys(press),
                        self.direction,
                        self.bar_width,
                    );
                }
                _ => {}
            },
            Message::TaskOverflow(request) if self.menu.popup.is_none() => {
                return tasks::locate_strip(
                    tasks::Start::More(request),
                    self.direction,
                    self.bar_width,
                );
            }
            Message::TaskList(start, strip) if self.menu.popup.is_none() => {
                if let Some(menu) = self.tasks.select(start, strip) {
                    let x = menu.position();
                    return self.open_menu(Some(menu), x);
                }
            }
            Message::TaskPointer(id, handle, event) if self.menu.popup == Some(id) => {
                if let Some(menu) = &mut self.menu.task
                    && menu.pointer(handle, event)
                {
                    return self.task_key(id, keyboard::key::Named::Enter);
                }
            }
            Message::OutputAdded(id, height) if !self.outputs.contains(&id) => {
                self.heights.insert(id, height);
                self.outputs.push(id);
                if self.outputs.len() == 1 {
                    return self.open_bar(id);
                }
            }
            Message::OutputRemoved(id) => {
                let lost_bar = self.outputs.first() == Some(&id);
                self.outputs.retain(|&output| output != id);
                self.heights.remove(&id);
                if lost_bar {
                    self.tasks.cancel();
                    let _ = self.quick.cancel();
                    // River removes the surfaces on this output.
                    self.bar = None;
                    self.switcher = None;
                    self.overlay.surface = None;
                    self.notifications.surface = None;
                    self.menu.popup = None;
                    let cleanup = self.dismiss();
                    if let Some(&next) = self.outputs.first() {
                        return Task::batch([
                            cleanup,
                            self.open_bar(next),
                            self.show_notifications(Instant::now()),
                        ]);
                    }
                    return cleanup;
                }
            }
            Message::Toggle if self.menu.popup.is_some() => {
                // Widget updates run before the asynchronous focus subscription.
                // An outside click may have already dismissed this launcher.
                let reopen = self.menu.lost_focus.get();
                let close = self.dismiss();
                if reopen {
                    return Task::batch([close, self.open_menu(None, 6)]);
                }
                return close;
            }
            Message::Toggle => return self.open_menu(None, 6),
            Message::TaskMenu(request) if self.menu.popup.is_none() => {
                return tasks::locate(request, self.direction, self.bar_width);
            }
            Message::TaskMenuAt(request, x) if self.menu.popup.is_none() => {
                if let Some(menu) = self.tasks.open(request) {
                    return self.open_menu(Some(menu), x);
                }
            }
            Message::MenuKey(id, key) if self.menu.popup == Some(id) => {
                if self.menu.volume {
                    if let Some(snapshot) = self.status.as_ref().and_then(|s| s.audio.as_ref())
                        && let Some(edit) = volume::key(&snapshot.reading, key)
                    {
                        return self.handle(Message::VolumeEdit(id, edit));
                    }
                    return Task::none();
                }
                if self.menu.battery {
                    return Task::none();
                }
                if self.menu.network {
                    self.network.key(self.direction.navigation(key));
                    return self.fit_network();
                }
                if self.menu.bluetooth {
                    let key = self.direction.navigation(key);
                    self.bluetooth.key(key, Instant::now());
                    return self.fit_bluetooth();
                }
                if self.menu.notifications {
                    let key = self.direction.navigation(key);
                    return match self.notifications.key(key) {
                        notifications::Action::Close => self.dismiss(),
                        notifications::Action::Stay => {
                            let cards = self.show_notifications(Instant::now());
                            Task::batch([cards, self.fit_notifications(true)])
                        }
                    };
                }
                if let Some(app) = &mut self.menu.app {
                    let action = app.key(self.direction.navigation(key));
                    return self.app_action(action);
                }
                if key == keyboard::key::Named::Space {
                    return Task::none();
                }
                if let Some(menu) = &mut self.menu.tray {
                    // Resume keyboard selection even if the pointer has
                    // remained over another item since the last key.
                    self.tray.cancel();
                    let action = menu.key(self.direction.navigation(key));
                    return self.tray_action(action);
                }
                if self.menu.task.is_some() {
                    return self.task_key(id, self.direction.navigation(key));
                }
                return self.launcher.navigate(self.direction.navigation(key));
            }
            Message::MenuTab(id, back) if self.menu.popup == Some(id) && self.menu.network => {
                self.network.tab(back);
                return self.fit_network();
            }
            Message::MenuTab(id, back) if self.menu.popup == Some(id) && self.menu.bluetooth => {
                self.bluetooth.tab(back);
                return self.fit_bluetooth();
            }
            Message::MenuTab(id, back) if self.menu.popup == Some(id) && self.menu.launcher() => {
                return self.launcher.tab(back);
            }
            Message::HoverEntry(id) if self.menu.popup == Some(id) => {
                if let Some(menu) = &mut self.menu.task {
                    menu.selected = None;
                }
            }
            Message::Choose(id, action) if self.menu.popup == Some(id) => {
                if let Some(menu) = self.menu.task.take() {
                    self.tasks.choose(menu, action);
                    return self.dismiss();
                }
            }
            // Pressing a row or scrollbar blurs the input even if the click
            // is cancelled. Preserve cursor placement inside the input.
            Message::CheckFocus(id) if Some(id) == self.menu.popup && self.menu.launcher() => {
                return operation::is_focused(QUERY).then(move |focused| {
                    if focused {
                        Task::none()
                    } else {
                        Task::done(Message::Focused(id))
                    }
                });
            }
            // A burst of keys can arrive in the same batch as keyboard
            // enter. Focus on creation and retry on enter in case the
            // initial event preceded the search widget.
            Message::SurfaceSize(id, ..) | Message::Focused(id)
                if Some(id) == self.menu.popup && self.menu.launcher() =>
            {
                return self.focus_search();
            }
            Message::Dismiss(id) if Some(id) == self.menu.popup => return self.dismiss(),
            Message::Closed(id) if Some(id) == self.overlay.surface => self.overlay.surface = None,
            Message::Closed(id) if Some(id) == self.notifications.surface => {
                self.notifications.surface = None;
            }
            Message::Closed(id) if Some(id) == self.switcher => self.switcher = None,
            Message::Closed(id) if Some(id) == self.menu.popup => {
                self.menu.popup = None;
                return self.dismiss();
            }
            Message::Search(id, value) if self.menu.popup == Some(id) && self.menu.launcher() => {
                if self.trace && self.launcher.query.is_empty() && !value.is_empty() {
                    println!("menu input accepted");
                }
                return self.launcher.edit(value);
            }
            // A single input batch can include the last edit and Return.
            // Resolve the selection here, after all preceding edits.
            Message::Submit(id) if self.menu.popup == Some(id) && self.menu.launcher() => {
                if let Some(entry) = self.launcher.choice() {
                    return self.update(Message::Activate(id, entry));
                }
            }
            Message::Activate(id, entry)
                if self.menu.popup == Some(id)
                    && self.menu.launcher()
                    && self.launcher.offers(&entry) =>
            {
                match entry {
                    Entry::Exit => return iced::exit(),
                    Entry::Lock | Entry::Session(_) => {
                        let action = match entry {
                            Entry::Session(action) => action,
                            _ => SessionAction::Lock,
                        };
                        // Keep the menu open if the request could not be queued.
                        if self.tasks.request_session(action) {
                            return self.dismiss();
                        }
                    }
                    Entry::Power => {
                        // The search text and this menu would both want Escape.
                        let _ = self.launcher.edit(String::new());
                        self.launcher.toggle_power();
                        return self.focus_search();
                    }
                    Entry::Star(app, _) => return self.launcher.star(&app),
                    Entry::App(app) | Entry::Favorite(app) | Entry::Settings(app) => {
                        if self.launch == Launch::Running {
                            return Task::none();
                        }
                        let deadline = applications::now() + applications::LAUNCH_TIMEOUT;
                        let close = self.dismiss();
                        if self.tasks.access().is_none() {
                            return close.chain(self.start_application(id, deadline, app));
                        }
                        // A fast application mapping beneath a focused layer
                        // cannot take keyboard focus. Await the manager's reply.
                        self.launch = Launch::Waiting(id, deadline, app);
                        let expiry = Task::perform(
                            async { tokio::time::sleep(applications::LAUNCH_TIMEOUT).await },
                            move |_| Message::LaunchExpired(id),
                        );
                        return Task::batch([close, expiry]);
                    }
                    Entry::Screenshot => {
                        self.screenshot.wait();
                        return self.dismiss();
                    }
                    Entry::Desktop(_) | Entry::Workspaces(_) => {
                        if let Some(origin) = self.menu.desktop.take() {
                            let action = if let Entry::Workspaces(current) = entry {
                                TaskAction::SwitchWorkspace(current.other())
                            } else {
                                TaskAction::ShowDesktop
                            };
                            self.tasks.choose_desktop(origin, action);
                        }
                        return self.dismiss();
                    }
                }
            }
            Message::Escape(id) if self.menu.popup != Some(id) => {}
            Message::Escape(_) if self.menu.network => {
                return if self.network.escape() {
                    self.dismiss()
                } else {
                    self.fit_network()
                };
            }
            Message::Escape(_) if self.menu.bluetooth => {
                return if self.bluetooth.escape() {
                    self.dismiss()
                } else {
                    self.fit_bluetooth()
                };
            }
            Message::Escape(_)
                if self.menu.volume || self.menu.battery || self.menu.notifications =>
            {
                return self.dismiss();
            }
            Message::Escape(id) if self.menu.tray.is_some() || self.menu.app.is_some() => {
                return self.update(Message::MenuKey(id, keyboard::key::Named::Escape));
            }
            Message::Escape(_) if self.launcher.power_open => self.launcher.toggle_power(),
            Message::Escape(_) if !self.launcher.query.is_empty() => {
                let scroll = self.launcher.edit(String::new());
                if self.trace {
                    println!("menu filter cleared");
                }
                return scroll;
            }
            Message::Escape(_) => return self.dismiss(),
            Message::Trace(event) if self.trace => println!("{event}"),
            Message::SurfaceSize(id, width) if Some(id) == self.bar && width != self.bar_width => {
                self.bar_width = width;
                self.tasks.cancel();
                self.tray.cancel();
                let hide_hint = self.quick.cancel();
                if !self.menu.launcher() || self.outgrown() {
                    return Task::batch([hide_hint, self.dismiss()]);
                }
                return hide_hint;
            }
            Message::Tasks(change) => {
                let view_changed = matches!(change, tasks::Change::View(_));
                if self.tasks.closes_window(&change) {
                    self.clipboard.window_closed();
                }
                if self.tasks.update(change, self.menu.task.as_ref()) {
                    return self.dismiss();
                }
                if view_changed
                    && self.ready()
                    && let Some(id) = self.tray.late.take()
                {
                    return self.handle(Message::TrayMenu(id));
                }
                if view_changed && let Launch::Waiting(id, deadline, ref app) = self.launch {
                    match self.tasks.access() {
                        Some(evergreen_state::TaskAccess::Available) => {
                            return self.start_application(id, deadline, app.clone());
                        }
                        Some(evergreen_state::TaskAccess::OnDemand) => {}
                        _ => self.launch = Launch::Idle,
                    }
                }
                if view_changed
                    && self.tasks.access() != Some(evergreen_state::TaskAccess::Available)
                {
                    if self.tasks.access() == Some(evergreen_state::TaskAccess::Blocked)
                        && self.menu.status()
                    {
                        return self.dismiss();
                    }
                    if self.menu.tray.is_none() {
                        self.tray.cancel();
                    }
                    return self.quick.cancel();
                }
            }
            Message::Tick(value) => self.clock = value,
            Message::Status(update) => {
                if let Some(status) = &mut self.status {
                    let changed = self.menu.volume
                        && matches!(&update, status::Update::Audio(new)
                        if status.audio.as_ref().is_some_and(|old| old.target.is_some() && old.target != new.target));
                    let warnings = status.update(update).into_iter();
                    let warnings =
                        Task::batch(warnings.map(|w| Task::done(Message::Notifications(w))));
                    // An in-progress drag or press belongs to the previous
                    // output. Destroy its surface before accepting new input.
                    if changed {
                        return Task::batch([warnings, self.dismiss()]);
                    }
                    let present = status.battery.present();
                    if std::mem::replace(&mut self.tray.battery, present) != present {
                        let tray = if self.menu.battery {
                            self.dismiss()
                        } else {
                            self.refresh_tray()
                        };
                        return Task::batch([warnings, tray]);
                    }
                    return warnings;
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn start_programs(&mut self) -> Task<Message> {
        if !std::mem::take(&mut self.startup) {
            return Task::none();
        }
        Task::perform(startup::run(), |()| Message::Trace("startup programs"))
    }

    fn show_notice(&mut self, notice: feedback::Notice) -> Task<Message> {
        self.overlay.show(notice, self.outputs.first().copied())
    }

    fn show_notifications(&mut self, now: Instant) -> Task<Message> {
        let output = self.outputs.first().copied();
        self.notifications
            .sync(now, output, self.direction, &mut self.order)
    }

    // Tray popups and the cards share a corner, so an open one goes first.
    // Something private should not appear over a presentation either. The
    // picture for a screenshot already has the cards that were there.
    fn notification_mode(&self) -> notifications::Mode {
        use notifications::Mode;
        // Start and a card fit beside each other from this width.
        let narrow = self.bar_width > 0 && self.bar_width < 912;
        let menu = self.menu.popup.is_some() && (!self.menu.launcher() || narrow);
        let covered = menu || self.screenshot.choosing();
        if self.outputs.is_empty() || covered || !self.tasks.unlocked() {
            Mode::Hidden
        } else if self.tasks.fullscreen() {
            Mode::Urgent
        } else {
            Mode::Open
        }
    }

    fn show_volume(&mut self) -> Task<Message> {
        // The open popup already shows the level.
        if self.menu.volume {
            return Task::none();
        }
        self.show_notice(feedback::Notice::Volume)
    }

    fn compact(&self) -> bool {
        self.bar_width > 0 && (self.bar_width as f32) < COMPACT
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        let dir = self.direction;
        if self.overlay.surface == Some(id) {
            let audio = self.status.as_ref().and_then(|s| s.audio.as_ref());
            return self.overlay.view(audio, dir);
        }
        if self.notifications.surface == Some(id) {
            return self.notifications.view(&self.launcher.icons, dir);
        }
        if let Some(screen) = self.screenshot.view(id) {
            return screen;
        }
        if self.switcher == Some(id) {
            return self.tasks.switcher(&self.launcher.icons, dir);
        }
        if let Some(hint) = self.quick.hint(id, dir) {
            return hint;
        }
        if self.menu.popup == Some(id) {
            if self.menu.volume {
                return volume::popup(id, self.status.as_ref().and_then(|s| s.audio.as_ref()), dir);
            }
            if self.menu.battery
                && let Some(status) = &self.status
            {
                return status.battery.popup(dir);
            }
            if self.menu.network {
                return self.network.popup(id, dir);
            }
            if self.menu.bluetooth {
                return self.bluetooth.popup(id, dir);
            }
            if self.menu.notifications {
                return self.notifications.list(id, &self.launcher.icons, dir);
            }
            if let Some(menu) = &self.menu.tray {
                return self.tray.popup(menu, dir);
            }
            if let Some(app) = &self.menu.app {
                return app.popup(id, dir);
            }
            if let Some(menu) = &self.menu.task {
                return self.tasks.menu(id, menu, dir);
            }
            return pointer::ordered(self.launcher.view(
                id,
                self.launch == Launch::Running,
                dir,
                &self.menu.lost_focus,
            ));
        }
        if Some(id) != self.bar {
            return iced::widget::Space::new().into();
        }
        // Use the width of this layout. The recorded one follows a new size a
        // moment later, and until then the old contents could push the buttons
        // at the end of a narrower bar away from the pointer.
        let bar = iced::widget::responsive(move |size| self.bar(id, size.width));
        self.outside(bar.into())
    }

    fn bar(&self, id: window::Id, width: f32) -> Element<'_, Message> {
        let dir = self.direction;
        // Preserve two complete window buttons at 640 logical pixels.
        let compact = width < COMPACT;
        let enabled = self.menu.popup.is_none()
            && self.tasks.access() == Some(evergreen_state::TaskAccess::Available);
        let focused = |test: fn(&tray::Menu) -> bool| self.menu.tray.as_ref().is_some_and(test);
        let launcher = button(
            container(image(theme::START.clone()).width(26).height(26))
                .center_x(start_width(compact))
                .center_y(34),
        )
        .padding(0)
        .on_press(Message::Toggle)
        .style(|_, status| raised(status, self.menu.popup.is_some() && self.menu.launcher()));

        container(
            flow![
                dir,
                launcher,
                self.quick.view(id, &self.launcher.icons, dir),
                self.tasks
                    .buttons(self.menu.task.as_ref(), &self.launcher.icons, dir),
                matches!(self.launch, Launch::Failed(_)).then(|| {
                    text("Could not open application")
                        .size(13)
                        .color(theme::ERROR)
                }),
                self.launcher
                    .catalog
                    .settings_error
                    .map(|error| text(error).size(13).color(theme::ERROR)),
                // A narrow bar needs the room for its window buttons.
                (!compact && !self.standalone)
                    .then(|| self.tasks.workspaces(dir))
                    .flatten(),
                self.tray
                    .view(compact, enabled, self.menu.tray.as_ref(), dir),
                (!self.standalone).then(|| self.notifications.bell(
                    enabled,
                    self.menu.notifications || focused(tray::Menu::bell_selected),
                    compact,
                )),
                self.bluetooth.present().then(|| self.bluetooth.button(
                    enabled,
                    self.menu.bluetooth || focused(tray::Menu::bluetooth_selected),
                    compact,
                )),
                self.status.is_some().then(|| self.network.button(
                    enabled,
                    self.menu.network || focused(tray::Menu::network_selected),
                    compact,
                )),
                self.status.as_ref().map(|s| volume::speaker(
                    s.audio.as_ref(),
                    enabled,
                    self.menu.volume || focused(tray::Menu::volume_selected),
                    compact,
                )),
                self.status.as_ref().and_then(|s| s.battery.button(
                    enabled,
                    self.menu.battery || focused(tray::Menu::battery_selected),
                    compact,
                )),
                container(text(&self.clock).size(14)).padding([0, if compact { 7 } else { 10 }]),
                self.tasks.desktop(dir)
            ]
            .align_y(Alignment::Center),
        )
        .padding(dir.padding(0., 6.))
        .center_y(Fill)
        .width(Fill)
        .style(|_| container::Style::default().background(theme::BAR))
        .into()
    }

    // Children get first refusal so the launcher button still toggles once.
    fn outside<'a>(&self, content: Element<'a, Message>) -> Element<'a, Message> {
        let Some(popup) = self.menu.popup else {
            return content;
        };
        iced::widget::mouse_area(content)
            .on_press(Message::Dismiss(popup))
            .on_middle_press(Message::Dismiss(popup))
            .on_right_press(Message::Dismiss(popup))
            .into()
    }
}

// One outline and radius for every transient shell surface.
fn popup_style(_: &Theme) -> container::Style {
    container::Style {
        border: Border::default()
            .color(theme::EDGE)
            .width(1)
            .rounded(theme::PANEL_RADIUS),
        ..Default::default()
    }
    .background(theme::SURFACE)
}

fn logical_height(size: Option<(i32, i32)>) -> u32 {
    size.map_or(0, |(_, height)| height.max(0) as u32)
}

// The Start button and the count of hidden windows. Both open a menu and
// keep the selection color while it is up.
fn raised(status: button::Status, open: bool) -> button::Style {
    button::Style {
        text_color: Color::WHITE,
        border: Border::default()
            .rounded(theme::RADIUS)
            .width(1)
            .color(theme::EDGE),
        ..Default::default()
    }
    .with_background(match status {
        button::Status::Pressed => theme::PRESSED,
        button::Status::Hovered => theme::RAISED_HOVER,
        _ if open => theme::SELECTED,
        _ => theme::RAISED,
    })
}

// A row in a menu or list. The outline marks where Enter acts.
fn row_style(selected: bool, hovered: bool, pressed: bool) -> container::Style {
    container::Style {
        text_color: Some(Color::WHITE),
        border: theme::ring(selected),
        ..Default::default()
    }
    .background(theme::fill(Color::TRANSPARENT, selected, hovered, pressed))
}

fn divider(_: &iced::Theme) -> rule::Style {
    rule::Style {
        color: theme::LINE,
        radius: 0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

fn key_cap(key: &'static str) -> iced::widget::Container<'static, Message> {
    container(
        text(key)
            .size(12)
            .color(Color::WHITE)
            .wrapping(text::Wrapping::None),
    )
    .padding([2, 5])
    .style(|_| container::Style {
        background: Some(Color::from_rgb8(62, 62, 62).into()),
        border: Border::default().rounded(theme::MARK_RADIUS),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_screenshot_card_does_not_wait_for_the_file_manager_to_quit() {
        use iced::futures::StreamExt;
        let mut panel = Panel::new(shell::channel().1, true, false);
        let request = window::Id::unique();
        for success in [false, true] {
            let open = async move {
                success.then(|| {
                    tokio::process::Command::new("sleep")
                        .arg("5")
                        .kill_on_drop(true)
                        .spawn()
                        .unwrap()
                })
            };
            let events =
                panel.watch_start(window::Id::unique(), "Files".into(), open, Some(request));
            let mut events = std::pin::pin!(events);
            assert!(matches!(events.next().await, Some(Message::Launched(_, ok)) if ok == success));
            let next = tokio::time::timeout(Duration::from_secs(1), events.next())
                .await
                .unwrap();
            if success {
                assert!(
                    matches!(next, Some(Message::Notifications(notifications::Change::FolderOpened(id))) if id == request)
                );
            } else {
                assert!(next.is_none());
            }
        }
    }

    #[test]
    fn launcher_fits_the_bar_output_and_cancels_before_a_layout_change() {
        let mut panel = Panel::new(shell::channel().1, false, false);
        let _ = panel.update(Message::OutputAdded(7, 360));
        let _ = panel.update(Message::OutputAdded(9, 1080));
        // The keyboard can open it before the bar has a size.
        let _ = panel.update(Message::Toggle);
        assert_eq!(panel.launcher.layout.size(), LayerSize::px(528, 276));
        let bar = panel.bar.unwrap();
        let _ = panel.update(Message::SurfaceSize(bar, 640));
        let popup = panel.menu.popup.unwrap();
        // Neither the other output nor a little more room matter.
        let _ = panel.update(Message::Press(popup, Entry::Power));
        let _ = panel.update(Message::OutputHeight(9, 1200));
        let _ = panel.update(Message::OutputHeight(7, 364));
        assert_eq!(panel.menu.popup, Some(popup));
        let _ = panel.update(Message::OutputHeight(7, 720));
        assert!(panel.menu.popup.is_none() && !panel.launcher.release(&Entry::Power));
        let _ = panel.update(Message::Toggle);
        assert_eq!(panel.launcher.layout.size(), LayerSize::px(528, 456));
        // A narrow bar leaves less width.
        let _ = panel.update(Message::SurfaceSize(bar, 480));
        assert!(panel.menu.popup.is_none());
        let _ = panel.update(Message::Toggle);
        assert_eq!(panel.launcher.layout.size(), LayerSize::px(468, 456));
        let popup = panel.menu.popup.unwrap();
        // The menu goes with its output and fits the next one.
        let _ = panel.update(Message::OutputRemoved(7));
        assert!(panel.menu.popup.is_none());
        let _ = panel.update(Message::Toggle);
        assert_eq!(panel.launcher.layout.height(), 456);
        let _ = panel.update(Message::Release(popup, Entry::Power));
        assert!(!panel.launcher.power_open);
    }

    #[test]
    fn output_changes_keep_one_bar_and_discard_a_lost_menu() {
        let mut panel = Panel::new(shell::channel().1, true, false);
        let _ = panel.update(Message::OutputAdded(7, 720));
        let _ = panel.update(Message::Toggle);
        let _ = panel.update(Message::Search(panel.menu.popup.unwrap(), "close".into()));
        for id in [9, 7, 9] {
            let _ = panel.update(Message::OutputAdded(id, 720));
        }
        assert_eq!(panel.outputs, [7, 9]);
        let _ = panel.update(Message::OutputRemoved(9));
        assert_eq!(panel.launcher.query, "close");
        let _ = panel.update(Message::OutputRemoved(7));
        assert!(panel.menu.popup.is_none() && panel.launcher.query.is_empty());
        let _ = panel.update(Message::Toggle);
        assert!(panel.menu.popup.is_none());
        let _ = panel.update(Message::OutputAdded(11, 720));
        let _ = panel.update(Message::Toggle);
        assert_eq!(panel.outputs, [11]);
        assert!(panel.menu.popup.is_some());
    }

    #[test]
    fn escape_clears_before_closing() {
        let mut panel = Panel::new(shell::channel().1, true, false);
        let _ = panel.update(Message::OutputAdded(1, 720));
        let _ = panel.update(Message::Toggle);
        let _ = panel.update(Message::Search(panel.menu.popup.unwrap(), "close".into()));
        let popup = panel.menu.popup.unwrap();
        let _ = panel.update(Message::Escape(window::Id::unique()));
        assert_eq!(panel.launcher.query, "close");
        let _ = panel.update(Message::Escape(popup));
        assert!(panel.launcher.query.is_empty());
        assert!(panel.menu.popup.is_some());
        let _ = panel.update(Message::Escape(popup));
        assert!(panel.menu.popup.is_none());
    }
}
