// SPDX-License-Identifier: GPL-3.0-or-later
//! Direct launcher for private, disposable console and login sessions.
mod automatic_sleep;
mod backlight;
mod brightness;
mod colors;
mod console;
mod cover;
mod dimming;
mod feedback;
mod idle;
mod locker;
mod notify;
mod power;
mod preferences;
mod processes;
mod recovery;
mod screen_off;
mod seat;
mod sleep;
mod trial;

use evergreen_state::{
    SessionAction,
    feedback::{Feedback, Reason},
    layout::Layout,
    trace_line,
};
use processes::{Children, Role};
use recovery::{Checkpoints, Restarts};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs, io,
    os::{
        fd::OwnedFd,
        unix::{
            fs::{FileTypeExt, PermissionsExt},
            net::{UnixDatagram, UnixStream},
        },
    },
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader, Lines},
    process::ChildStdout,
    signal::unix::{SignalKind, signal},
    sync::{mpsc, watch},
    time::sleep,
};

const USAGE: &str = "usage: evergreen-session --private [--systemd-scopes] [--recover-manager] [--smoke | -- PROGRAM [ARG ...]]\n       evergreen-session --private --test-lock [--lock-settings | [--idle-seconds N] [--lock-before-sleep]] --recover-manager -- PROGRAM [ARG ...]\n       evergreen-session --test-console [--test-lock [--lock-settings | [--idle-seconds N] [--lock-before-sleep]]]\n       evergreen-session --trial | --trial-login";

#[derive(Debug, PartialEq)]
enum Mode {
    Interactive,
    Console,
    Trial(console::Login),
    Smoke,
    Client(Vec<OsString>),
}

fn options(args: &[OsString]) -> io::Result<(Mode, bool)> {
    if args == ["--trial"] {
        return Ok((Mode::Trial(console::Login::Text), true));
    }
    if args == ["--trial-login"] {
        return Ok((Mode::Trial(console::Login::Wayland), true));
    }
    if args == ["--test-console"] {
        return Ok((Mode::Console, true));
    }
    if let [flag, rest @ ..] = args
        && flag == "--private"
    {
        let recover = rest.first().is_some_and(|arg| arg == "--recover-manager");
        match &rest[usize::from(recover)..] {
            [] => return Ok((Mode::Interactive, recover)),
            [test] if test == "--smoke" => return Ok((Mode::Smoke, recover)),
            [dash, args @ ..] if dash == "--" && args.first().is_some_and(|p| !p.is_empty()) => {
                return Ok((Mode::Client(args.to_vec()), recover));
            }
            _ => {}
        }
    }
    Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE))
}

struct LockOptions {
    settings: bool,
    idle_ms: Option<u32>,
    before_sleep: bool,
}

struct Session {
    dir: tempfile::TempDir,
    bin: PathBuf,
    console: bool,
    trial: Option<trial::Account>,
    scope_runtime: Option<PathBuf>,
    render: Option<PathBuf>,
    display: Option<PathBuf>,
    launched: bool,
    dimming: Option<dimming::Worker>,
    feedback: feedback::Stream,
    login: Option<zbus::Proxy<'static>>,
    panel_restarts: Restarts<2>,
    notify: notify::Notify,
}

impl Session {
    fn new(mode: &Mode, scopes: bool) -> io::Result<Self> {
        let console = matches!(mode, Mode::Console | Mode::Trial(_));
        let scope_runtime = if scopes {
            let runtime = env::var_os("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .filter(|p| {
                    p.is_absolute()
                        && p.join("systemd/private")
                            .metadata()
                            .is_ok_and(|m| m.file_type().is_socket())
                });
            if console || runtime.is_none() || env::var_os("NOTIFY_SOCKET").is_none() {
                return Err(io::Error::other(
                    "application scopes require the private systemd user service",
                ));
            }
            runtime
        } else {
            None
        };
        let trial = match mode {
            Mode::Trial(login) => {
                if *login == console::Login::Text {
                    console::require_login_shell(
                        rustix::process::getpid(),
                        rustix::termios::tcgetsid(io::stdin())?,
                    )?;
                }
                console::check(*login)?;
                let account = trial::Account::open()?;
                console::require_only_desktop()?;
                Some(account)
            }
            Mode::Console => {
                console::check(console::Login::Text)?;
                None
            }
            _ => None,
        };
        let render = env::var_os("EVERGREEN_TEST_RENDER_NODE").map(PathBuf::from);
        if let Some(path) = &render {
            let number = path
                .to_str()
                .and_then(|s| s.strip_prefix("/dev/dri/renderD"));
            if !number.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                || !path.metadata()?.file_type().is_char_device()
            {
                return Err(io::Error::other("expected a DRM render node"));
            }
        }
        // Keep Unix socket names short and independent of the caller's runtime.
        let dir = tempfile::Builder::new()
            .prefix("evergreen-session-")
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in("/tmp")?;
        eprintln!("session directory {}", dir.path().display());
        if trial.is_none() {
            fs::create_dir(dir.path().join("home"))?;
        }
        for name in ["run", "tmp"] {
            fs::create_dir(dir.path().join(name))?;
        }
        fs::set_permissions(dir.path().join("run"), fs::Permissions::from_mode(0o700))?;
        Ok(Self {
            dir,
            bin: env::current_exe()?.parent().unwrap().to_owned(),
            console,
            trial,
            scope_runtime,
            render,
            display: None,
            launched: false,
            dimming: None,
            feedback: feedback::Stream::default(),
            login: None,
            panel_restarts: Restarts::default(),
            notify: notify::Notify::from_env()?,
        })
    }

    /// Our colors, then what Plasma's global theme chose, then the system.
    fn config_dirs(&self) -> OsString {
        let mut dirs = self.dir.path().join("colors").into_os_string();
        if let Some(defaults) = self.trial.as_ref().and_then(|trial| trial.kde_defaults()) {
            dirs.push(":");
            dirs.push(defaults);
        }
        dirs.push(":/etc/xdg");
        dirs
    }

    /// Where programs of this session keep their settings.
    fn config_home(&self) -> PathBuf {
        match &self.trial {
            Some(trial) => trial.config_home(),
            None => self.dir.path().join("home/.config"),
        }
    }

    fn settings(&self) -> io::Result<PathBuf> {
        let root = if self.console && self.trial.is_none() {
            console_settings_root()?
        } else {
            self.config_home()
        };
        Ok(root.join("evergreen/settings.toml"))
    }

    fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut cmd = Command::new(program);
        let root = self.dir.path();
        cmd.env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("LANG", "C.UTF-8")
            // River can refuse a copy without telling the application. Qt then
            // pastes its own old text until it copies again. Its second
            // clipboard protocol has no such refusals.
            .env("QT_WAYLAND_USE_DATA_CONTROL", "1")
            // Qt loads KDE's colors by itself only under Plasma. It ignores
            // the name if the plugin is not installed.
            .env(
                "QT_QPA_PLATFORMTHEME",
                env::var_os("QT_QPA_PLATFORMTHEME")
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| "kde".into()),
            )
            .env("XDG_CONFIG_DIRS", self.config_dirs())
            .env("TMPDIR", root.join("tmp"))
            .env("XDG_RUNTIME_DIR", root.join("run"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}/run/bus", root.display()),
            );
        if let Some(trial) = &self.trial {
            trial.apply(&mut cmd);
        } else {
            cmd.env("HOME", root.join("home"))
                .env("XDG_DATA_HOME", root.join("home/.local/share"))
                .current_dir(root.join("home"));
        }
        if let Some(display) = &self.display {
            cmd.env("WAYLAND_DISPLAY", display)
                .env("XDG_SESSION_TYPE", "wayland");
            if !self.console && self.render.is_none() {
                // GTK can select Vulkan on a GPU-equipped host even though
                // this private Pixman output cannot present Vulkan surfaces.
                cmd.env("GSK_RENDERER", "cairo")
                    .env("GDK_DISABLE", "vulkan");
            }
        }
        cmd
    }

    async fn start(&mut self, children: &mut Children) -> io::Result<()> {
        let run = self.dir.path().join("run");
        let mut river = self.command("river");
        river.args([
            "-no-xwayland",
            "-log-level",
            if self.console { "info" } else { "warning" },
            "-c",
            "true",
        ]);
        if self.console {
            console::configure(&mut river);
            eprintln!("console supervisor pid {}", std::process::id());
        } else {
            let outputs = env::var_os("EVERGREEN_TEST_OUTPUTS").unwrap_or_else(|| "1".into());
            if outputs != "1" && outputs != "2" {
                return Err(io::Error::other("EVERGREEN_TEST_OUTPUTS must be 1 or 2"));
            }
            river
                .env("WLR_BACKENDS", "headless")
                .env("WLR_HEADLESS_OUTPUTS", outputs);
            if let Some(device) = &self.render {
                river
                    .env("WLR_RENDERER", "gles2")
                    .env("WLR_RENDER_DRM_DEVICE", device);
            } else {
                river.env("WLR_RENDERER", "pixman");
            }
        }
        children.start(Role::River, &mut river)?;
        self.display = Some(
            children
                .during("private Wayland socket", socket(&run, "wayland-"))
                .await?,
        );

        // Start the bus once activated helpers can inherit the private display.
        let bus = run.join("bus");
        let mut daemon = self.command("dbus-daemon");
        if self.trial.is_some() {
            // Only this login's bus and activated services discover our
            // settings provider. Other desktops keep their own portal choices.
            daemon.env(
                "XDG_DATA_DIRS",
                "/usr/lib/evergreen-trial/share:/usr/local/share:/usr/share",
            );
        }
        children.start(
            Role::Bus,
            daemon
                .args(["--session", "--nofork", "--nopidfile"])
                .arg(format!("--address=unix:path={}", bus.display())),
        )?;
        children
            .during("private D-Bus", socket(&run, "bus"))
            .await?;

        Ok(())
    }

    async fn run(
        &mut self,
        children: &mut Children,
        mode: Mode,
        recover: bool,
        lock: Option<LockOptions>,
    ) -> io::Result<SessionAction> {
        self.start(children).await?;
        let root = self.dir.path();
        if let Err(error) = colors::follow(
            root.join("colors"),
            self.config_home(),
            self.settings()?,
            root.join("run/bus"),
        )
        .await
        {
            eprintln!("programs choose their own colors: {error}");
        }
        if matches!(mode, Mode::Trial(console::Login::Wayland))
            && let Some(path) = env::var_os("PAM_KWALLET5_LOGIN")
        {
            // KDE's PAM module may already have started a wallet daemon.
            // Complete its environment handoff once the private bus exists.
            let helper = self.command("/usr/lib/pam_kwallet_init");
            if let Err(error) = trial::initialize_wallet(helper, Path::new(&path)).await {
                eprintln!("optional KWallet initialization failed: {error}");
            }
        }
        if let Some(lock) = lock {
            let program = if self.console {
                "/usr/bin/swaylock"
            } else {
                "swaylock"
            };
            let mut locker = locker::Locker::new(self.command(program), &self.bin);
            if lock.settings {
                let rx = preferences::observe(self.settings()?).await?;
                locker.preferences = Some(rx);
            }
            if lock.settings || lock.idle_ms.is_some() {
                let path = self.display.as_deref().expect("started private display");
                locker.idle = Some(idle::Monitor::connect(path, lock.idle_ms).await?);
            }
            if lock.before_sleep {
                let (sleep, seat) = sleep::Guard::connect(
                    self.console,
                    self.display.clone().expect("private display"),
                )
                .await?;
                self.login = Some(sleep.login.clone());
                locker.sleep = Some(sleep);
                locker.seat = Some(seat);
            }
            if let Some(rx) = &mut locker.preferences {
                let policy = rx.borrow_and_update().lock;
                locker.configure(policy);
            }
            if let (Some(rx), Some(seat), Some(guard)) =
                (&locker.preferences, &locker.seat, &locker.sleep)
            {
                // Private fixtures have a private login1 bus and a synthetic
                // backlight in the disposable home. Never use host devices.
                let root = if self.console {
                    PathBuf::from("/sys/class/backlight")
                } else {
                    self.dir.path().join("home/backlight")
                };
                self.dimming = Some(dimming::Worker::start(
                    self.display.clone().expect("started display"),
                    root,
                    seat,
                    guard,
                    rx.clone(),
                    self.feedback.clone(),
                ));
            }
            children.locker = Some(locker);
        }
        let mut manager_restarts = Restarts::<1>::default();
        let mut restore: Option<Layout> = None;
        loop {
            let (supervisor, control) = UnixDatagram::pair()?;
            supervisor.set_nonblocking(true)?;
            let mut manager = self.command(self.bin.join("evergreen-wm"));
            manager.args(["--private-session", "--panel-state"]);
            let brightness = self.dimming.as_ref().map(|worker| worker.keys.clone());
            if brightness.is_some() {
                manager.arg("--brightness-keys");
            }
            let lock = children.locker.as_mut().map(|locker| {
                manager.arg("--test-lock");
                locker.bind(restore.as_mut())
            });
            if let Some(layout) = &restore {
                supervisor.send(&layout.encode()?)?;
                manager.arg("--restore");
            }
            if recover {
                manager.arg("--checkpoint");
            }
            let reports = children
                .start_with_input(Role::Manager, &mut manager, OwnedFd::from(control).into())?
                .expect("manager stdout is piped");
            drop(manager);
            let reports = BufReader::new(ChildStdout::from_std(reports)?).lines();
            let mut checkpoints = Checkpoints::new();
            // Geometry is current state. It can change indefinitely
            // between panel launches, even with a slow status listener.
            let (tx, rx) = watch::channel(None);
            let (requests, pending) = mpsc::channel(1);
            let feedback = self.feedback.clone();
            let power = power::serve(self.login.clone(), pending, &supervisor, feedback.clone());
            let menu = Menu { requests, feedback };
            let outcome = tokio::select! {
                result = watch_manager(reports, tx, lock, brightness, menu) => result,
                result = checkpoints.collect(&supervisor), if recover => return result.map(|()| SessionAction::SignOut),
                result = self.run_panel(children, &mode, rx, &supervisor) => result.map(|_| End::Finished(SessionAction::SignOut)),
                () = power => unreachable!("menu requests outlive their manager"),
            };
            // Only manager loss after a successful initial launch qualifies.
            // Replacements must keep checkpointing for later failures.
            children.check_core()?;
            match outcome {
                Ok(End::Finished(action)) => return Ok(action),
                Err(error) if children.running(Role::Manager) => return Err(error),
                _ if recover && self.launched && manager_restarts.allow(Instant::now()) => {}
                Err(error) => return Err(error),
                Ok(End::ManagerLost) => return Err(io::Error::other("manager report pipe closed")),
            }
            let stopped = children.stop_shell().await;
            children.check_core()?;
            stopped?;
            restore = Some(checkpoints.finish(&supervisor)?);
            self.before_replacement(children).await?;
            self.notify.status("Replacing window manager and panel");
            eprintln!("manager lost, starting one replacement");
        }
    }

    async fn before_replacement(&self, children: &mut Children) -> io::Result<()> {
        let display = self.display.as_deref().expect("started private display");
        let result = recovery::check_display(display).await;
        // Prefer a specific child exit if it became available during the probe.
        children.check_core()?;
        result
    }

    async fn run_panel(
        &mut self,
        children: &mut Children,
        mode: &Mode,
        mut reports: watch::Receiver<Option<Area>>,
        supervisor: &UnixDatagram,
    ) -> io::Result<()> {
        children
            .during("manager readiness", area(&mut reports, false))
            .await?;
        loop {
            let attempt = self.panel_restarts.total;
            let mut panel = self.command(self.bin.join("evergreen-panel"));
            if self.console || self.render.is_some() {
                panel
                    .env("ICED_BACKEND", "wgpu")
                    .env("WGPU_BACKEND", "vulkan");
            } else {
                panel.env("ICED_BACKEND", "tiny-skia");
            }
            panel.arg("--panel-state");
            if self.trial.is_some() {
                panel.arg("--system-status");
            }
            // Exercise the panel layout independently of installed locales.
            if env::var_os("EVERGREEN_TEST_RTL").as_deref() == Some(OsStr::new("1")) {
                panel.arg("--rtl");
            }
            if self.console && self.trial.is_none() {
                // Only the dedicated login's Evergreen settings persist.
                // Clients still get a fresh home and a private bus.
                panel.arg("--settings-root").arg(console_settings_root()?);
            }
            // Programs for the login start once. A replaced panel finds them.
            let test = env::var_os("EVERGREEN_TEST_STARTUP").is_some();
            if !self.launched && (self.trial.is_some() || test) {
                panel.arg("--startup");
            }
            if let Some(runtime) = &self.scope_runtime {
                panel.arg("--scope-runtime").arg(runtime);
            }
            for key in ["EVERGREEN_TERMINAL_DESKTOP", "EVERGREEN_QUICK_LAUNCH"] {
                if let Some(value) = env::var_os(key) {
                    panel.env(key, value);
                }
            }
            if env::var_os("EVERGREEN_TEST_TRACE_STATE").is_some() {
                panel.arg("--trace-state");
            }
            // A new, unnamed pair for every launch. Drop both local copies
            // before starting a foreground client or waiting for readiness.
            {
                let (peer, endpoint) = UnixStream::pair()?;
                self.feedback.attach(&peer)?;
                panel.arg("--feedback");
                if self.login.is_some() {
                    panel.arg("--power");
                }
                evergreen_state::attach(supervisor, &peer)?;
                children.start_with_input(
                    Role::Panel,
                    &mut panel,
                    OwnedFd::from(endpoint).into(),
                )?;
            }
            drop(panel);
            let reserved = children
                .during("panel reservation", area(&mut reports, true))
                .await?;
            let status = reserved.status(attempt);
            if !self.launched {
                if let Mode::Client(args) = mode {
                    children.start(Role::Client, self.command(&args[0]).args(&args[1..]))?;
                }
                if self.console && self.trial.is_none() {
                    let mut probe = tokio::process::Command::from(self.command("wlr-randr"));
                    let status = tokio::time::timeout(
                        Duration::from_secs(5),
                        probe.kill_on_drop(true).status(),
                    )
                    .await??;
                    if !status.success() {
                        return Err(io::Error::other("could not record console display modes"));
                    }
                }
                if let Some(idle) = children.locker.as_mut().and_then(|l| l.idle.as_mut()) {
                    idle.arm();
                }
                if self.trial.is_some() {
                    let mut agent = self.command(self.bin.join("evergreen-agent"));
                    // For the prompts. Without the GPU the desktop behind
                    // them is black instead of dimmed, but they still work.
                    agent
                        .env("ICED_BACKEND", "wgpu,tiny-skia")
                        .env("WGPU_BACKEND", "vulkan");
                    if let Err(error) = children.start(Role::Agent, &mut agent) {
                        eprintln!("no password prompts: {error}");
                    }
                }
                self.notify.ready(&status)?;
                self.launched = true;
            } else {
                self.notify.status(&status);
            }
            trace_line(format_args!("{status}"));
            if matches!(mode, Mode::Smoke) {
                return Ok(());
            }
            let (role, status) = loop {
                tokio::select! {
                    biased;
                    exit = children.exited() => break exit?,
                    changed = reports.changed() => {
                        changed.map_err(|_| io::Error::other("manager area stream closed"))?;
                        if let Some(current) = *reports.borrow_and_update()
                            && current.reserved()
                        {
                            self.notify.status(&current.status(attempt));
                        }
                    }
                }
            };
            match role {
                Role::Panel | Role::Client if status.success() => return Ok(()),
                Role::Panel if self.panel_restarts.allow(Instant::now()) => {
                    self.before_replacement(children).await?;
                    self.notify.status("Replacing panel");
                    trace_line(format_args!("panel failed ({status}), restarting"));
                    children
                        .during("released panel space", area(&mut reports, false))
                        .await?;
                }
                _ => return Err(io::Error::other(format!("{role:?} exited: {status}"))),
            }
        }
    }
}

fn console_settings_root() -> io::Result<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("missing test account config directory"))
}

async fn socket(dir: &Path, prefix: &str) -> io::Result<PathBuf> {
    loop {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry
                .file_name()
                .as_encoded_bytes()
                .starts_with(prefix.as_bytes())
                && entry.file_type()?.is_socket()
            {
                return Ok(entry.path());
            }
        }
        sleep(Duration::from_millis(20)).await;
    }
}

type Reports = Lines<BufReader<ChildStdout>>;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    width: u32,
    height: u32,
    work_height: u32,
}

impl Area {
    fn reserved(self) -> bool {
        self.work_height < self.height
    }

    fn status(self, attempt: usize) -> String {
        let Self {
            width,
            height,
            work_height,
        } = self;
        format!(
            "ready {width}x{height} work={width}x{work_height} panel={} restart={attempt}",
            height - work_height
        )
    }
}

enum End {
    Finished(SessionAction),
    ManagerLost,
}

/// Where the manager's menu reports go.
struct Menu {
    requests: mpsc::Sender<SessionAction>,
    feedback: feedback::Stream,
}

async fn watch_manager(
    mut reports: Reports,
    tx: watch::Sender<Option<Area>>,
    lock: Option<locker::Sender>,
    mut brightness: Option<brightness::Keys>,
    menu: Menu,
) -> io::Result<End> {
    let mut bound = false;
    let mut held = None;
    while let Some(line) =
        brightness::Repeat::next_line(&mut held, &mut brightness, &mut reports).await?
    {
        if let Some(lock) = &lock {
            let event = match line.as_str() {
                "lock-v1" => Some(locker::Event::Request),
                "locked-v1" => Some(locker::Event::Locked),
                "unlocked-v1" => Some(locker::Event::Unlocked),
                _ => None,
            };
            if let Some(event) = event {
                lock.send(event)
                    .await
                    .map_err(|_| io::Error::other("locker control closed"))?;
                continue;
            }
        }
        if let Some((report, name)) = line.split_once(' ')
            && let Some(action) = SessionAction::parse(name)
        {
            match report {
                "session-v1" => {
                    let _ = menu.requests.try_send(action);
                    continue;
                }
                "cancel-v2" => {
                    eprintln!("Private session exit cancelled.");
                    let stopped = Feedback::Stopped(action, Reason::WindowOpen);
                    menu.feedback.show(stopped);
                    continue;
                }
                "exit-v2" => {
                    eprintln!("Private session exit confirmed.");
                    return Ok(End::Finished(action));
                }
                _ => {}
            }
        }
        match line.as_str() {
            "confirm-v1" => eprintln!(
                "Press Ctrl+Super+Escape again within 3 seconds to close windows and end this private session."
            ),
            _ if line.starts_with("restored-v1 ") => {
                let fields: Vec<_> = line.split_whitespace().collect();
                if let [_, matched, live, focus] = fields.as_slice()
                    && let (Ok(matched), Ok(live), Ok(focus)) = (
                        matched.parse::<usize>(),
                        live.parse::<usize>(),
                        focus.parse::<bool>(),
                    )
                {
                    trace_line(format_args!(
                        "manager recovery matched={matched} live={live} focus={focus}"
                    ));
                } else {
                    return Err(io::Error::other("invalid recovery report"));
                }
            }
            _ => {
                tx.send_replace(Some(parse_area(&line)?));
                if !bound && let Some(lock) = &lock {
                    bound = true;
                    lock.send(locker::Event::Bound)
                        .await
                        .map_err(|_| io::Error::other("locker control closed"))?;
                }
            }
        }
    }
    Ok(End::ManagerLost)
}

async fn area(reports: &mut watch::Receiver<Option<Area>>, reserved: bool) -> io::Result<Area> {
    let latest = reports
        .wait_for(|area| area.is_some_and(|a| a.reserved() == reserved))
        .await
        .map_err(|_| io::Error::other("manager area stream closed"))?;
    Ok(latest.expect("matched a reported area"))
}

fn parse_area(line: &str) -> io::Result<Area> {
    let mut fields = line.split_whitespace();
    let version = fields.next();
    let mut dimension = || {
        fields
            .next()?
            .parse::<u32>()
            .ok()
            .filter(|&value| value > 0)
    };
    if let (Some("area-v2"), Some(width), Some(height), Some(work_width), Some(work_height), None) = (
        version,
        dimension(),
        dimension(),
        dimension(),
        dimension(),
        fields.next(),
    ) && work_width == width
        && work_height <= height
    {
        return Ok(Area {
            width,
            height,
            work_height,
        });
    }
    Err(io::Error::other("invalid manager area report"))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let mut args: Vec<_> = env::args_os().skip(1).collect();
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let scopes = args.starts_with(&["--private".into(), "--systemd-scopes".into()]);
    if scopes {
        args.remove(1);
    }
    let test_lock = args.get(1).is_some_and(|flag| flag == "--test-lock");
    if test_lock {
        args.remove(1);
    }
    let idle_ms = if test_lock && args.get(1).is_some_and(|flag| flag == "--idle-seconds") {
        let ms = idle::milliseconds(args.get(2))?;
        args.drain(1..=2);
        Some(ms)
    } else {
        None
    };
    let before_sleep = test_lock
        && args
            .get(1)
            .is_some_and(|flag| flag == "--lock-before-sleep");
    if before_sleep {
        args.remove(1);
    }
    let settings = test_lock
        && idle_ms.is_none()
        && !before_sleep
        && args.get(1).is_some_and(|flag| flag == "--lock-settings");
    if settings {
        args.remove(1);
    }
    let lock = test_lock.then_some(LockOptions {
        settings,
        idle_ms,
        before_sleep: before_sleep || settings,
    });
    let (mode, recover) = options(&args)?;
    if test_lock && (scopes || !recover || !matches!(mode, Mode::Console | Mode::Client(_))) {
        return Err(io::Error::other(
            "lock tests require a dedicated console or a private recovery client",
        ));
    }
    // A local login can carry CAP_WAKE_ALARM. Passing it through exec
    // breaks bubblewrap, including GTK's sandboxed icon loader in Firefox.
    // Clear the ambient set before starting any session component.
    rustix::thread::clear_ambient_capability_set()?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut hangup = signal(SignalKind::hangup())?;
    let lock = if matches!(mode, Mode::Trial(_)) {
        Some(LockOptions {
            settings: true,
            idle_ms: None,
            before_sleep: true,
        })
    } else {
        lock
    };
    let mut session = Session::new(&mode, scopes)?;
    let mut children = Children::new()?;
    let result = tokio::select! {
        _ = interrupt.recv() => Ok(SessionAction::SignOut),
        _ = terminate.recv() => Ok(SessionAction::SignOut),
        _ = hangup.recv() => Ok(SessionAction::SignOut),
        result = session.run(&mut children, mode, recover, lock) => result,
    };
    if session.launched {
        session.notify.stopping();
    }
    if let Some(worker) = session.dimming.take() {
        worker.stop().await;
    }
    let stopped = children.shutdown().await;
    // A child that will not stop must not keep the computer running.
    let requested = match &result {
        Ok(action) => power::finish(session.login.as_ref(), *action).await,
        Err(_) => Ok(()),
    };
    stopped?;
    session.dir.close()?;
    result?;
    requested
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_login_never_accepts_a_private_command_or_test_options() {
        for (flag, login) in [
            ("--trial", console::Login::Text),
            ("--trial-login", console::Login::Wayland),
        ] {
            assert_eq!(options(&[flag.into()]).unwrap(), (Mode::Trial(login), true));
            for arg in [
                "--private",
                "--recover-manager",
                "--smoke",
                "--test-lock",
                "--",
                "other",
            ] {
                assert!(options(&[flag.into(), arg.into()]).is_err());
            }
        }
    }

    #[test]
    fn area_reports_require_consistent_positive_dimensions() {
        for invalid in [
            "area-v1 1280 720",
            "area-v2 0 720 0 676",
            "area-v2 1280 720 1280 0",
            "area-v2 1280 720 1024 676",
            "area-v2 1280 720 1280 721",
            "area-v2 1 2 1 2 3",
        ] {
            assert!(parse_area(invalid).is_err(), "{invalid}");
        }
        assert!(!parse_area("area-v2 800 600 800 600").unwrap().reserved());
        assert!(parse_area("area-v2 800 600 800 556").unwrap().reserved());
    }

    #[test]
    fn requires_an_explicit_mode() {
        assert_eq!(
            options(&["--test-console".into()]).unwrap(),
            (Mode::Console, true)
        );
        for args in [
            vec![],
            vec!["--smoke"],
            vec!["--test-console", "--", "true"],
            vec!["--private", "--test-console"],
            vec!["--private", "--"],
            vec!["--private", "true"],
        ] {
            assert!(options(&args.into_iter().map(OsString::from).collect::<Vec<_>>()).is_err());
        }
    }

    #[test]
    fn keeps_program_arguments_separate() {
        let args = ["--private", "--", "client", "--smoke", "two words"].map(OsString::from);
        assert_eq!(
            options(&args).unwrap(),
            (Mode::Client(args[2..].to_vec()), false)
        );
        let args = ["--private", "--recover-manager", "--", "true"].map(OsString::from);
        assert_eq!(
            options(&args).unwrap(),
            (Mode::Client(args[3..].to_vec()), true)
        );
    }
}
