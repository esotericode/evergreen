// SPDX-License-Identifier: GPL-3.0-or-later
//! Direct launcher for a disposable, single-output River session.
mod processes;

use processes::{Children, Role};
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
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader, Lines},
    process::ChildStdout,
    signal::unix::{SignalKind, signal},
    sync::mpsc,
    time::sleep,
};

const USAGE: &str = "usage: evergreen-session --private [--smoke | -- PROGRAM [ARG ...]]";
const MAX_PANEL_RESTARTS: usize = 2;

#[derive(Debug, PartialEq)]
enum Mode {
    Interactive,
    Smoke,
    Client(Vec<OsString>),
}

fn options(args: &[OsString]) -> io::Result<Mode> {
    if let [flag, rest @ ..] = args
        && flag == "--private"
    {
        match rest {
            [] => return Ok(Mode::Interactive),
            [test] if test == "--smoke" => return Ok(Mode::Smoke),
            [dash, program, ..] if dash == "--" && !program.is_empty() => {
                return Ok(Mode::Client(rest[1..].to_vec()));
            }
            _ => {}
        }
    }
    Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE))
}

struct Session {
    dir: tempfile::TempDir,
    bin: PathBuf,
    render: Option<PathBuf>,
    display: Option<PathBuf>,
}

impl Session {
    fn new() -> io::Result<Self> {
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
        for name in ["home", "run", "tmp"] {
            fs::create_dir(dir.path().join(name))?;
        }
        fs::set_permissions(dir.path().join("run"), fs::Permissions::from_mode(0o700))?;
        Ok(Self {
            dir,
            bin: env::current_exe()?.parent().unwrap().to_owned(),
            render,
            display: None,
        })
    }

    fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut cmd = Command::new(program);
        let root = self.dir.path();
        cmd.env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("LANG", "C.UTF-8")
            .env("HOME", root.join("home"))
            .env("XDG_DATA_HOME", root.join("home/.local/share"))
            .env("TMPDIR", root.join("tmp"))
            .env("XDG_RUNTIME_DIR", root.join("run"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}/run/bus", root.display()),
            )
            .current_dir(root.join("home"));
        if let Some(display) = &self.display {
            cmd.env("WAYLAND_DISPLAY", display)
                .env("XDG_SESSION_TYPE", "wayland");
            if self.render.is_none() {
                // GTK can select Vulkan on a GPU-equipped host even though
                // this private Pixman output cannot present Vulkan surfaces.
                cmd.env("GSK_RENDERER", "cairo")
                    .env("GDK_DISABLE", "vulkan");
            }
        }
        cmd
    }

    async fn start(
        &mut self,
        children: &mut Children,
        control: UnixDatagram,
    ) -> io::Result<Reports> {
        let run = self.dir.path().join("run");
        let mut river = self.command("river");
        river
            .env("WLR_BACKENDS", "headless")
            .env("WLR_HEADLESS_OUTPUTS", "1")
            .args(["-no-xwayland", "-log-level", "warning", "-c", "true"]);
        if let Some(device) = &self.render {
            river
                .env("WLR_RENDERER", "gles2")
                .env("WLR_RENDER_DRM_DEVICE", device);
        } else {
            river.env("WLR_RENDERER", "pixman");
        }
        children.start(Role::River, &mut river)?;
        self.display = Some(
            children
                .during("private Wayland socket", socket(&run, "wayland-"))
                .await?,
        );

        // The headless compositor needs no session services. Start D-Bus
        // once its activated helpers can inherit the private Wayland socket.
        let bus = run.join("bus");
        children.start(
            Role::Bus,
            self.command("dbus-daemon")
                .args(["--session", "--nofork", "--nopidfile"])
                .arg(format!("--address=unix:path={}", bus.display())),
        )?;
        children
            .during("private D-Bus", socket(&run, "bus"))
            .await?;

        let reports = children
            .start_with_input(
                Role::Manager,
                self.command(self.bin.join("evergreen-wm"))
                    .args(["--private-session", "--panel-state"]),
                OwnedFd::from(control).into(),
            )?
            .expect("manager stdout is piped");
        Ok(BufReader::new(ChildStdout::from_std(reports)?).lines())
    }

    async fn run(&mut self, children: &mut Children, mode: Mode) -> io::Result<()> {
        let (supervisor, control) = UnixDatagram::pair()?;
        let reports = self.start(children, control).await?;
        // Keep reading while a child is running or the panel is restarting.
        // Only the manager has the write end of this pipe.
        let (tx, rx) = mpsc::channel(8);
        tokio::select! {
            result = watch_manager(reports, tx) => result,
            result = self.run_panel(children, mode, rx, supervisor) => result,
        }
    }

    async fn run_panel(
        &self,
        children: &mut Children,
        mode: Mode,
        mut reports: mpsc::Receiver<Area>,
        supervisor: UnixDatagram,
    ) -> io::Result<()> {
        let full = children
            .during("manager readiness", area(&mut reports))
            .await?;
        for attempt in 0..=MAX_PANEL_RESTARTS {
            let mut panel = self.command(self.bin.join("evergreen-panel"));
            if self.render.is_some() {
                panel
                    .env("ICED_BACKEND", "wgpu")
                    .env("WGPU_BACKEND", "vulkan");
            } else {
                panel.env("ICED_BACKEND", "tiny-skia");
            }
            panel.arg("--panel-state");
            if env::var_os("EVERGREEN_TEST_TRACE_STATE").is_some() {
                panel.arg("--trace-state");
            }
            // A new, unnamed pair for every launch. Drop both local copies
            // before starting a foreground client or waiting for readiness.
            {
                let (peer, endpoint) = UnixStream::pair()?;
                evergreen_state::attach(&supervisor, &peer)?;
                children.start_with_input(
                    Role::Panel,
                    &mut panel,
                    OwnedFd::from(endpoint).into(),
                )?;
            }
            drop(panel);
            let work = children
                .during("panel reservation", area(&mut reports))
                .await?;
            if work.0 != full.0 || work.1 >= full.1 {
                return Err(io::Error::other("invalid panel reservation"));
            }
            eprintln!(
                "ready {}x{} work={}x{} panel={} restart={attempt}",
                full.0,
                full.1,
                work.0,
                work.1,
                full.1 - work.1
            );
            if attempt == 0 {
                match &mode {
                    Mode::Interactive => {}
                    Mode::Smoke => return Ok(()),
                    Mode::Client(args) => {
                        children.start(Role::Client, self.command(&args[0]).args(&args[1..]))?;
                    }
                }
            }
            let (role, status) = children.exited().await?;
            match role {
                Role::Panel | Role::Client if status.success() => return Ok(()),
                Role::Panel if attempt < MAX_PANEL_RESTARTS => {
                    eprintln!("panel failed ({status}), restarting");
                    if children
                        .during("released panel space", area(&mut reports))
                        .await?
                        != full
                    {
                        return Err(io::Error::other("panel space was not released"));
                    }
                }
                _ => return Err(io::Error::other(format!("{role:?} exited: {status}"))),
            }
        }
        unreachable!()
    }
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
type Area = (u32, u32);

async fn watch_manager(mut reports: Reports, tx: mpsc::Sender<Area>) -> io::Result<()> {
    while let Some(line) = reports.next_line().await? {
        match line.as_str() {
            "confirm-v1" => eprintln!(
                "Press Ctrl+Super+Escape again within 3 seconds to close windows and end this private session."
            ),
            "cancel-v1" => eprintln!("Private session exit cancelled."),
            "exit-v1" => {
                eprintln!("Private session exit confirmed.");
                return Ok(());
            }
            _ => tx
                .try_send(parse_area(&line)?)
                .map_err(|_| io::Error::other("too many manager area reports"))?,
        }
    }
    Err(io::Error::other("manager report pipe closed"))
}

async fn area(reports: &mut mpsc::Receiver<Area>) -> io::Result<Area> {
    reports
        .recv()
        .await
        .ok_or_else(|| io::Error::other("manager area stream closed"))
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
    if let (Some("area-v1"), Some(width), Some(height), None) =
        (version, dimension(), dimension(), fields.next())
    {
        return Ok((width, height));
    }
    Err(io::Error::other("invalid manager area report"))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let mode = options(&args)?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut hangup = signal(SignalKind::hangup())?;
    let mut session = Session::new()?;
    let mut children = Children::new()?;
    let result = tokio::select! {
        _ = interrupt.recv() => Ok(()),
        _ = terminate.recv() => Ok(()),
        _ = hangup.recv() => Ok(()),
        result = session.run(&mut children, mode) => result,
    };
    children.shutdown().await?;
    session.dir.close()?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_an_explicit_private_mode() {
        for args in [
            vec![],
            vec!["--smoke"],
            vec!["--private", "--"],
            vec!["--private", "true"],
        ] {
            assert!(options(&args.into_iter().map(OsString::from).collect::<Vec<_>>()).is_err());
        }
    }

    #[test]
    fn keeps_program_arguments_separate() {
        let args = ["--private", "--", "client", "--smoke", "two words"].map(OsString::from);
        assert_eq!(options(&args).unwrap(), Mode::Client(args[2..].to_vec()));
    }
}
