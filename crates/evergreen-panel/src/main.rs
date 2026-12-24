// SPDX-License-Identifier: GPL-3.0-or-later
mod applications;
mod clock;
mod controls;
mod direction;
mod feedback;
mod field;
mod launcher;
mod network;
mod notifications;
mod pointer;
mod prompt;
mod quick;
mod status;
mod tasks;
mod tray;
mod volume;
mod wallpaper;
use applications::{Application, Catalog};
use direction::{Direction, flow};
use evergreen_settings::theme;
use evergreen_state::{SessionAction, TaskAction, TaskRequest};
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
                    notifications::start(endpoint.is_some()),
                    status::start(system),
                    network::start(system),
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
    LaunchExpired(window::Id),
    ClearError(window::Id),
    Escape(window::Id),
    Tick(String),
    Status(status::Update),
    Tasks(tasks::Change),
    Tray(tray::Change),
    TrayMore,
    Feedback(evergreen_state::feedback::Feedback),
    NoticeDone(u64),
    Notifications(notifications::Change),
    NotificationList,
    Network(network::Event),
    VolumeOpen,
    VolumeEdit(window::Id, evergreen_panel::audio::Edit),
    VolumeKey(evergreen_state::VolumePress),
    VolumeRepeat(u64),
    PanelShortcut(evergreen_state::PanelShortcut),
    TaskList(tasks::Start, tasks::Strip),
    TaskOverflow(TaskRequest),
    TaskPointer(window::Id, u64, tasks::Pointer),
    TaskMenuAt(TaskRequest, i32),
    SurfaceSize(window::Id, i32, u32),
    TaskMenu(TaskRequest),
    HoverEntry(window::Id),
    Choose(window::Id, TaskAction),
    MenuKey(window::Id, keyboard::key::Named),
    MenuTab(window::Id, bool),
}

#[derive(Default)]
struct Menu {
    lost_focus: std::cell::Cell<bool>,
    popup: Option<window::Id>,
    show: Option<NewLayerShellSettings>,
    /// The background has said how much room there is.
    measured: bool,
    backgrounds: Vec<window::Id>,
    task: Option<tasks::Menu>,
    tray: Option<tray::Menu>,
    volume: bool,
    network: bool,
    notifications: bool,
    desktop: Option<evergreen_state::View>,
}

impl Menu {
    fn launcher(&self) -> bool {
        self.task.is_none() && !self.status()
    }

    /// A popup of the controls beside the clock.
    fn status(&self) -> bool {
        self.tray.is_some() || self.volume || self.network || self.notifications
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
    /// The output that the layout of Start fits, until its size changes.
    fitted: Option<u32>,
    bar: Option<window::Id>,
    switcher: Option<window::Id>,
    overlay: feedback::Overlay,
    notifications: notifications::Stack,
    volume_key: volume::Hold,
    bar_width: i32,
    direction: Direction,
    menu: Menu,
    clock: String,
    status: Option<status::Status>,
    network: network::Wifi,
    trace: bool,
    tasks: tasks::Tasks,
    tray: tray::Tray,
    launcher: Launcher,
    standalone: bool,
    background: Option<wallpaper::Background>,
    quick: quick::Shortcuts,
    launch: Launch,
}

impl Panel {
    fn new(events: ShellReceiver, standalone: bool, system: bool) -> Self {
        Self {
            events,
            outputs: Vec::new(),
            heights: std::collections::HashMap::new(),
            fitted: None,
            bar: None,
            switcher: None,
            overlay: feedback::Overlay::default(),
            notifications: notifications::Stack::default(),
            volume_key: volume::Hold::default(),
            bar_width: 0,
            direction: if std::env::args().any(|arg| arg == "--rtl") {
                Direction::Rtl
            } else {
                Direction::Ltr
            },
            menu: Menu::default(),
            clock: clock::display(),
            status: system.then(status::Status::default),
            network: network::Wifi::default(),
            tasks: tasks::Tasks::default(),
            tray: tray::Tray::new(!standalone, system),
            launcher: Launcher::new(!standalone && std::env::args().any(|arg| arg == "--power")),
            standalone,
            background: None,
            quick: quick::Shortcuts::new(),
            launch: Launch::Idle,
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
                ) => Some(Message::SurfaceSize(
                    id,
                    size.width as i32,
                    size.height as u32,
                )),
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

    // Empty desktop space has no client to take focus on click. Catch
    // presses underneath the input-transparent wallpaper while a menu is open.
    fn open_background(&mut self, output: u32) -> Task<Message> {
        let (id, task) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::FILL,
            layer: Layer::Background,
            anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
            exclusive_zone: Some(0),
            keyboard_interactivity: KeyboardInteractivity::None,
            output_option: OutputOption::GlobalName(output),
            namespace: Some("evergreen-menu-background".into()),
            ..Default::default()
        });
        self.menu.backgrounds.push(id);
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
        self.launcher.close();
        let old = std::mem::take(&mut self.menu);
        self.notifications.leave();
        self.network.leave();
        Task::batch(
            old.popup
                .filter(|_| old.show.is_none())
                .into_iter()
                .chain(old.backgrounds)
                .map(window::close),
        )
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
        let (Some(id), Some(size)) = (self.menu.popup, size) else {
            return scroll;
        };
        // The surface may still be waiting for the background.
        if let Some(settings) = &mut self.menu.show {
            settings.size = size;
            return scroll;
        }
        let resize = Message::LayoutChange {
            id,
            anchor: self.direction.opposite().anchor(),
            size,
        };
        Task::batch([Task::done(resize), scroll])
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
        let Some(size) = size else {
            return task;
        };
        // The surface may still be waiting for the background.
        if let Some(settings) = &mut self.menu.show {
            settings.size = size;
            return task;
        }
        let resize = Message::LayoutChange {
            id,
            anchor: self.direction.opposite().anchor(),
            size,
        };
        Task::batch([Task::done(resize), task])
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

    fn tray_action(&mut self, action: tray::Action) -> Task<Message> {
        match action {
            tray::Action::Notifications => {
                let Some(id) = self.menu.popup else {
                    return Task::none();
                };
                self.menu.tray = None;
                self.menu.notifications = true;
                self.notifications.open(true);
                Task::done(Message::LayoutChange {
                    id,
                    anchor: self.direction.opposite().anchor(),
                    size: self.notifications.size(),
                })
            }
            tray::Action::Network => {
                let Some(id) = self.menu.popup else {
                    return Task::none();
                };
                self.menu.tray = None;
                self.menu.network = true;
                self.network.open(true, self.output_height());
                let resize = Message::LayoutChange {
                    id,
                    anchor: self.direction.opposite().anchor(),
                    size: self.network.size(),
                };
                Task::done(resize).chain(self.fit_network())
            }
            tray::Action::Volume => {
                let Some(id) = self.menu.popup else {
                    return Task::none();
                };
                self.menu.tray = None;
                self.menu.volume = true;
                Task::done(Message::LayoutChange {
                    id,
                    anchor: self.direction.opposite().anchor(),
                    size: volume::SIZE,
                })
            }
            tray::Action::Stay => Task::none(),
            tray::Action::Close => self.dismiss(),
            tray::Action::Activate(id) => {
                self.tray.activate(id);
                self.dismiss()
            }
            tray::Action::Resize => {
                self.tray.cancel();
                let (Some(id), Some(menu)) = (self.menu.popup, &self.menu.tray) else {
                    return Task::none();
                };
                Task::done(Message::LayoutChange {
                    id,
                    anchor: self.direction.opposite().anchor(),
                    size: menu.size(),
                })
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
        let hide_hint = self.quick.cancel();
        let (size, inset, namespace) = if self.menu.volume {
            (volume::SIZE, 12, "evergreen-volume")
        } else if self.menu.network {
            (self.network.size(), 12, "evergreen-network")
        } else if self.menu.notifications {
            (self.notifications.size(), 12, "evergreen-notification-list")
        } else if let Some(tray) = &self.menu.tray {
            (tray.size(), 12, "evergreen-tray")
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
            (LayerSize::FILL, 6, "evergreen-menu")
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
        self.menu.popup = Some(window::Id::unique());
        self.menu.task = menu;
        // A background covers the whole output and takes about as long to
        // create as Start itself. Start goes first and they follow once it
        // can be typed in. Only the first time on an output it has to wait
        // and hear from them how much room there is.
        if self.menu.launcher() && self.fitted == Some(output) {
            return Task::batch([hide_hint, self.show_menu(settings)]);
        }
        // The others can change their size before they appear.
        self.menu.show = Some(settings);
        Task::batch([hide_hint, self.open_backgrounds()])
    }

    fn open_backgrounds(&mut self) -> Task<Message> {
        let outputs = self.outputs.clone();
        let open = outputs
            .into_iter()
            .map(|output| self.open_background(output));
        Task::batch(open)
    }

    fn show_menu(&self, mut settings: NewLayerShellSettings) -> Task<Message> {
        let Some(id) = self.menu.popup else {
            return Task::none();
        };
        if self.menu.launcher() {
            settings.size = self.launcher.layout.size();
        }
        Task::done(Message::NewLayerShell { settings, id })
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
            return Task::done(Message::LayoutChange {
                id,
                anchor: self.direction.anchor(),
                size: LayerSize::px(menu.width(), menu.height()),
            });
        } else {
            let previous = menu.position();
            menu.step(key);
            let x = menu.position();
            if previous == x {
                return Task::none();
            }
            let inset = x.clamp(6, (self.bar_width - menu.width() as i32 - 6).max(6));
            return Task::done(Message::MarginChange {
                id,
                margin: self.direction.margin(inset),
            });
        }
        Task::none()
    }

    fn start_application(
        &mut self,
        id: window::Id,
        deadline: Duration,
        app: Arc<Application>,
    ) -> Task<Message> {
        self.launch = Launch::Running;
        Task::perform(app.launch(deadline), move |ok| Message::Launched(id, ok))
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
        let task = if self.notifications.place(mode, height) {
            Task::batch([task, self.show_notifications(Instant::now())])
        } else {
            task
        };
        if refresh {
            return Task::batch([
                task,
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
            Message::Notifications(change) => {
                use notifications::Change::{Choose, Clear};
                let now = Instant::now();
                let done = matches!(change, Choose(..) | Clear);
                if self.notifications.update(change, now) {
                    let cards = self.show_notifications(now);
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
                if changed {
                    self.fitted = None;
                }
                // Rows under a pressed pointer must not move.
                let fitted = self.menu.notifications || self.menu.network;
                if changed && fitted && self.outputs.first() == Some(&id) {
                    return self.dismiss();
                }
            }
            Message::VolumeKey(press) if self.status.is_some() && press.current() => {
                let audio = self.status.as_mut().and_then(|s| s.audio.as_mut());
                let next = self.volume_key.press(press.key, audio);
                return match press.key {
                    Some(_) => Task::batch([next, self.show_volume()]),
                    None => next,
                };
            }
            Message::VolumeRepeat(token) => {
                let audio = self.status.as_ref().and_then(|s| s.audio.as_ref());
                if let Some(next) = self.volume_key.repeat(token, audio) {
                    return Task::batch([next, self.show_volume()]);
                }
            }
            Message::Catalog(catalog) => {
                if !self.standalone {
                    if let Some(background) = &mut self.background {
                        background.show(catalog.wallpaper);
                    } else {
                        self.background = wallpaper::Background::new(catalog.wallpaper);
                    }
                }
                self.quick.refresh(&catalog);
                return self.launcher.refresh(catalog);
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
            Message::Tray(change) => {
                let refresh = matches!(change, tray::Change::Icons(_) | tray::Change::Unavailable);
                let activated = self.tray.update(change);
                let compact = self.compact();
                if let Some(menu) = &mut self.menu.tray {
                    if activated {
                        return self.dismiss();
                    }
                    if refresh {
                        let action = menu.refresh(&self.tray, compact);
                        return self.tray_action(action);
                    }
                }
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
            Message::ClearError(id) if self.launch == Launch::Failed(id) => {
                self.launch = Launch::Idle
            }
            Message::LaunchExpired(id) if matches!(self.launch, Launch::Waiting(old, ..) if old == id) =>
            {
                return self.update(Message::Launched(id, false));
            }
            Message::PanelShortcut(press) if self.menu.popup.is_none() => match press.target {
                evergreen_state::PanelTarget::Tray if self.tasks.accepts(press) => {
                    return self.open_tray(true);
                }
                evergreen_state::PanelTarget::Notifications if self.tasks.accepts(press) => {
                    return self.open_notifications(true);
                }
                evergreen_state::PanelTarget::Launcher if self.tasks.accepts(press) => {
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
                // Without any yet, the menu is about to open them all.
                if self.menu.popup.is_some() && !self.menu.backgrounds.is_empty() {
                    return self.open_background(id);
                }
            }
            Message::OutputRemoved(id) => {
                let lost_bar = self.outputs.first() == Some(&id);
                self.outputs.retain(|&output| output != id);
                self.heights.remove(&id);
                if lost_bar {
                    self.tasks.cancel();
                    let _ = self.quick.cancel();
                    // River removes surfaces on this output. Close the other backgrounds too.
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
                if self.menu.network {
                    self.network.key(self.direction.navigation(key));
                    return self.fit_network();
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
                let focus = self.focus_search();
                if self.menu.backgrounds.is_empty() {
                    return focus.chain(self.open_backgrounds());
                }
                return focus;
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
            Message::Closed(id) => self.menu.backgrounds.retain(|&bg| bg != id),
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
            Message::Escape(_) if self.menu.volume || self.menu.notifications => {
                return self.dismiss();
            }
            Message::Escape(id) if self.menu.tray.is_some() => {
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
            Message::SurfaceSize(bg, width, height)
                if self.menu.backgrounds.first() == Some(&bg) =>
            {
                let Some(id) = self.menu.popup else {
                    return Task::none();
                };
                let show = self.menu.show.take();
                if !self.menu.launcher() {
                    return show.map_or_else(Task::none, |settings| self.show_menu(settings));
                }
                let layout = launcher::Layout::new(width.max(0) as u32, height);
                let known = std::mem::replace(&mut self.menu.measured, true);
                self.fitted = self.outputs.first().copied();
                if let Some(settings) = show {
                    self.launcher.layout = layout;
                    return self.show_menu(settings);
                }
                if layout == self.launcher.layout {
                    return Task::none();
                }
                if known {
                    // Dismiss before the rows under a pressed pointer can move.
                    return self.dismiss();
                }
                // The room has changed since the last time.
                self.launcher.layout = layout;
                return Task::done(Message::LayoutChange {
                    id,
                    anchor: self.direction.anchor(),
                    size: layout.size(),
                });
            }
            Message::SurfaceSize(id, width, _)
                if Some(id) == self.bar && width != self.bar_width =>
            {
                self.bar_width = width;
                self.fitted = None;
                self.tasks.cancel();
                self.tray.cancel();
                let hide_hint = self.quick.cancel();
                if !self.menu.launcher() {
                    return Task::batch([hide_hint, self.dismiss()]);
                }
                return hide_hint;
            }
            Message::Tasks(change) => {
                let view_changed = matches!(change, tasks::Change::View(_));
                if self.tasks.update(change, self.menu.task.as_ref()) {
                    return self.dismiss();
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
                    status.update(update);
                    // An in-progress drag or press belongs to the previous
                    // output. Destroy its surface before accepting new input.
                    if changed {
                        return self.dismiss();
                    }
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn show_notice(&mut self, notice: feedback::Notice) -> Task<Message> {
        self.overlay.show(notice, self.outputs.first().copied())
    }

    fn show_notifications(&mut self, now: Instant) -> Task<Message> {
        let output = self.outputs.first().copied();
        self.notifications.sync(now, output, self.direction)
    }

    // Tray popups and the cards share a corner, so an open one goes first.
    // Something private should not appear over a presentation either.
    fn notification_mode(&self) -> notifications::Mode {
        use notifications::Mode;
        // Start and a card fit beside each other from this width.
        let narrow = self.bar_width > 0 && self.bar_width < 912;
        let menu = self.menu.popup.is_some() && (!self.menu.launcher() || narrow);
        if self.outputs.is_empty() || menu || !self.tasks.unlocked() {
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
            if self.menu.network {
                return self.network.popup(id, dir);
            }
            if self.menu.notifications {
                return self.notifications.list(id, &self.launcher.icons, dir);
            }
            if let Some(menu) = &self.menu.tray {
                return self.tray.popup(menu, dir);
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
            return self.outside(iced::widget::Space::new().width(Fill).height(Fill).into());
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
                self.status.as_ref().and_then(|s| s.view(width < 1000.)),
                (!self.standalone).then(|| self.notifications.bell(
                    enabled,
                    self.menu.notifications || focused(tray::Menu::bell_selected),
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

    #[test]
    fn launcher_fits_the_bar_output_and_cancels_before_a_layout_change() {
        let mut panel = Panel::new(shell::channel().1, false, false);
        let _ = panel.update(Message::OutputAdded(7, 720));
        let _ = panel.update(Message::OutputAdded(9, 720));
        let _ = panel.update(Message::Toggle);
        let primary = panel.menu.backgrounds[0];
        let other = panel.menu.backgrounds[1];
        let _ = panel.update(Message::SurfaceSize(other, 1920, 1036));
        assert!(panel.menu.show.is_some());
        let _ = panel.update(Message::SurfaceSize(primary, 640, 316));
        assert!(panel.menu.show.is_none());
        assert_eq!(panel.launcher.layout.height(), 276);
        let popup = panel.menu.popup.unwrap();
        let _ = panel.update(Message::Press(popup, Entry::Power));
        let _ = panel.update(Message::SurfaceSize(primary, 640, 320));
        assert_eq!(panel.menu.popup, Some(popup));
        let _ = panel.update(Message::SurfaceSize(primary, 1280, 676));
        assert!(panel.menu.popup.is_none() && !panel.launcher.release(&Entry::Power));
        // The next time it opens at once. The backgrounds follow, and tell
        // that there is more room now.
        let _ = panel.update(Message::Toggle);
        let popup = panel.menu.popup.unwrap();
        assert!(panel.menu.show.is_none() && panel.menu.backgrounds.is_empty());
        assert_eq!(panel.launcher.layout.height(), 276);
        let _ = panel.update(Message::SurfaceSize(popup, 528, 276));
        let _ = panel.update(Message::Focused(popup));
        assert_eq!(panel.menu.backgrounds.len(), 2);
        let new = panel.menu.backgrounds[0];
        let _ = panel.update(Message::SurfaceSize(new, 1280, 676));
        assert_eq!(panel.launcher.layout.height(), 456);
        assert!(panel.menu.popup.is_some());
        // After a change of the scale it is measured first, and on another
        // output too.
        let _ = panel.update(Message::Toggle);
        let bar = panel.bar.unwrap();
        let _ = panel.update(Message::SurfaceSize(bar, 640, 44));
        let _ = panel.update(Message::Toggle);
        let new = panel.menu.backgrounds[0];
        let _ = panel.update(Message::SurfaceSize(new, 640, 316));
        assert_eq!(panel.launcher.layout.height(), 276);
        let _ = panel.update(Message::Toggle);
        let _ = panel.update(Message::OutputRemoved(7));
        let _ = panel.update(Message::Toggle);
        assert!(panel.menu.show.is_some());
        let popup = panel.menu.popup.unwrap();
        let new = panel.menu.backgrounds[0];
        let _ = panel.update(Message::SurfaceSize(new, 1280, 676));
        assert!(panel.menu.show.is_none());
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
