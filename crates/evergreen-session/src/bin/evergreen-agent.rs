// SPDX-License-Identifier: GPL-3.0-or-later
//! The polkit agent of this login. When a program wants something that needs
//! an administrator, polkit asks here. Each question gets a prompt process of
//! its own, which talks to polkit's root helper directly. No password ever
//! reaches this program.
use evergreen_state::authentication::Request;
use futures_util::StreamExt;
use std::{
    collections::HashMap,
    env, fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::{io::AsyncWriteExt, process::Command, sync::Notify};
use zbus::{Connection, OwnedVariant, Variant, fdo::DBusProxy, message::Header};

const POLKIT: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY: &str = "/org/freedesktop/PolicyKit1/Authority";
const PATH: &str = "/org/evergreen/AuthenticationAgent";
/// Questions waiting behind the one on screen.
const MOST: usize = 16;

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum Error {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    /// polkit tells the program that the user said no.
    Cancelled(String),
    NotAuthorized(String),
}

#[derive(Default)]
struct State {
    /// The unique bus name of polkit. Nobody else may ask.
    polkit: Option<String>,
    /// Every question polkit still waits for, by its cookie.
    open: HashMap<String, Arc<Notify>>,
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<State>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn check(&self, header: &Header<'_>) -> Result<(), Error> {
        let sender = header.sender().map(|name| name.as_str());
        if sender.is_some() && sender == self.lock().polkit.as_deref() {
            return Ok(());
        }
        Err(Error::NotAuthorized("Only polkit may ask".into()))
    }

    fn open(&self, cookie: &str) -> Result<Question, Error> {
        let mut state = self.lock();
        if state.open.len() >= MOST || state.open.contains_key(cookie) {
            return Err(Error::Failed("Too many questions".into()));
        }
        let stop = Arc::new(Notify::new());
        state.open.insert(cookie.to_owned(), stop.clone());
        Ok(Question {
            shared: self.clone(),
            cookie: cookie.to_owned(),
            stop,
        })
    }

    /// A new polkit knows nothing about the questions of the last one.
    fn replace(&self, polkit: Option<String>) {
        let mut state = self.lock();
        state.polkit = polkit;
        state.open.values().for_each(|stop| stop.notify_one());
    }
}

/// Forgotten as soon as polkit has its answer, whichever way that happens.
struct Question {
    shared: Shared,
    cookie: String,
    stop: Arc<Notify>,
}

impl Drop for Question {
    fn drop(&mut self) {
        self.shared.lock().open.remove(&self.cookie);
    }
}

struct Agent {
    shared: Shared,
    /// One prompt at a time, in the order of the questions.
    turn: tokio::sync::Mutex<()>,
    prompt: PathBuf,
}

/// polkit lists everybody whose password would do.
type Identity = (String, HashMap<String, OwnedVariant>);

fn users(identities: &[Identity]) -> Vec<u32> {
    identities
        .iter()
        .filter(|(kind, _)| kind == "unix-user")
        .filter_map(|(_, details)| u32::try_from(details.get("uid")?).ok())
        .collect()
}

/// Prefer the password that the person at the screen knows, then that of
/// another administrator, then root's.
fn choose(users: &[u32], own: u32) -> Option<u32> {
    let find = |test: &dyn Fn(u32) -> bool| users.iter().copied().find(|&uid| test(uid));
    find(&|uid| uid == own)
        .or_else(|| find(&|uid| uid != 0))
        .or_else(|| find(&|_| true))
}

async fn account(uid: u32) -> io::Result<String> {
    let record = Command::new("/usr/bin/getent")
        .args(["passwd", &uid.to_string()])
        .stdin(Stdio::null())
        .output()
        .await?;
    String::from_utf8_lossy(&record.stdout)
        .split(':')
        .next()
        .filter(|name| record.status.success() && !name.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other("polkit named an unknown account"))
}

/// The file name of the program. Its own idea of its name proves nothing.
fn program(pid: Option<&String>) -> String {
    let Some(pid) = pid.and_then(|pid| pid.parse::<u32>().ok()) else {
        return String::new();
    };
    let process = Path::new("/proc").join(pid.to_string());
    if let Ok(path) = fs::read_link(process.join("exe"))
        && let Some(name) = path.file_name()
    {
        let name = name.to_string_lossy();
        return name.strip_suffix(" (deleted)").unwrap_or(&name).to_owned();
    }
    // The program of another account keeps its path to itself.
    fs::read_to_string(process.join("comm")).unwrap_or_default()
}

/// What pkexec was told to run. polkit names only the program, but `sh` and
/// its script are two different questions. pkexec belongs to root by then, so
/// whoever started it cannot change what is read here.
fn command(pid: Option<&String>, message: &str) -> String {
    let Some(pid) = pid.and_then(|pid| pid.parse::<u32>().ok()) else {
        return String::new();
    };
    let process = Path::new("/proc").join(pid.to_string());
    let root = fs::metadata(&process).is_ok_and(|process| process.uid() == 0);
    let name = fs::read_to_string(process.join("comm")).unwrap_or_default();
    if !root || name.trim_end() != "pkexec" {
        return String::new();
    }
    arguments(
        &fs::read(process.join("cmdline")).unwrap_or_default(),
        message,
    )
}

/// Empty if the message leaves nothing out. pkexec shortens a long command
/// there, and some programs bring a text of their own.
fn arguments(line: &[u8], message: &str) -> String {
    let line = String::from_utf8_lossy(line);
    let line = line.strip_suffix('\0').unwrap_or(&line);
    let words: Vec<_> = line.split('\0').skip(1).collect();
    if words.len() < 2 || message.contains(&words[1..].join(" ")) {
        return String::new();
    }
    let quoted = words.into_iter().map(|word| {
        if word.is_empty() || word.contains(char::is_whitespace) {
            format!("'{word}'")
        } else {
            word.to_owned()
        }
    });
    quoted.collect::<Vec<_>>().join(" ")
}

impl Agent {
    async fn ask(&self, request: &Request) -> Result<(), Error> {
        let failed = |error: io::Error| {
            eprintln!("password prompt failed: {error}");
            Error::Failed("The password prompt failed".into())
        };
        let line = request
            .encode()
            .ok_or_else(|| failed(io::Error::other("unexpected question")))?;
        let mut child = Command::new(&self.prompt)
            .arg("--ask-password")
            .stdin(Stdio::piped())
            // Leave the screen when polkit takes the question back.
            .kill_on_drop(true)
            .spawn()
            .map_err(failed)?;
        // Keep the pipe until the end. The prompt closes with it.
        let mut input = child.stdin.take().expect("piped input");
        // A prompt that is gone already says why with its status.
        let _ = input.write_all(line.as_bytes()).await;
        let status = child.wait().await.map_err(failed)?;
        drop(input);
        match status.code() {
            Some(0) => Ok(()),
            Some(1) => Err(Error::Cancelled("Cancelled".into())),
            _ => Err(failed(io::Error::other(status.to_string()))),
        }
    }
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        #[zbus(header)] header: Header<'_>,
        _action: &str,
        message: &str,
        _icon: &str,
        details: HashMap<String, String>,
        cookie: &str,
        identities: Vec<Identity>,
    ) -> Result<(), Error> {
        self.shared.check(&header)?;
        let question = self.shared.open(cookie)?;
        let own = rustix::process::getuid().as_raw();
        let Some(uid) = choose(&users(&identities), own) else {
            return Err(Error::Failed("No account can answer".into()));
        };
        let program = program(details.get("polkit.subject-pid"));
        let command = command(details.get("polkit.caller-pid"), message);
        let ask = async {
            // Get in line before anything that takes time.
            let _turn = self.turn.lock().await;
            let user = account(uid)
                .await
                .map_err(|error| Error::Failed(error.to_string()))?;
            self.ask(&Request {
                user,
                own: uid == own,
                program,
                message: message.to_owned(),
                command,
                cookie: cookie.to_owned(),
            })
            .await
        };
        tokio::select! {
            biased;
            () = question.stop.notified() => Err(Error::Cancelled("Withdrawn".into())),
            result = ask => result,
        }
    }

    async fn cancel_authentication(
        &self,
        #[zbus(header)] header: Header<'_>,
        cookie: &str,
    ) -> Result<(), Error> {
        self.shared.check(&header)?;
        if let Some(stop) = self.shared.lock().open.get(cookie) {
            stop.notify_one();
        }
        Ok(())
    }
}

async fn register(bus: &Connection, session: &str) -> zbus::Result<()> {
    let subject = (
        "unix-session",
        HashMap::from([("session-id", Variant::from(session))]),
    );
    let locale = env::var("LANG").unwrap_or_else(|_| "C.UTF-8".into());
    bus.call_method(
        Some(POLKIT),
        AUTHORITY,
        Some("org.freedesktop.PolicyKit1.Authority"),
        "RegisterAuthenticationAgent",
        &(subject, locale, PATH),
    )
    .await?;
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    evergreen_state::explain(
        "Asks for the password when a program needs an administrator. Started by evergreen-session.",
    );
    let session = env::var("XDG_SESSION_ID").map_err(|_| "this process has no login session")?;
    let shared = Shared::default();
    let agent = Agent {
        shared: shared.clone(),
        turn: tokio::sync::Mutex::default(),
        prompt: env::current_exe()?.with_file_name("evergreen-panel"),
    };
    let bus = zbus::connection::Builder::system()
        .serve_at(PATH, agent)
        .build()
        .await?;
    let names = DBusProxy::new(&bus).await?;
    let mut owners = names
        .receive_name_owner_changed_with_args(&[(0, POLKIT)])
        .await?;
    // polkit starts on demand and may not have been needed yet.
    let mut polkit = names.get_name_owner(POLKIT.try_into()?).await;
    if polkit.is_err() {
        names.start_service_by_name(POLKIT.try_into()?, 0).await?;
        polkit = names.get_name_owner(POLKIT.try_into()?).await;
    }
    shared.lock().polkit = Some(polkit?.to_string());
    register(&bus, &session).await?;
    eprintln!("password prompts ready");
    loop {
        tokio::select! {
            _ = bus.closed() => return Err("the system bus closed".into()),
            Some(change) = owners.next() => {
                let owner = change
                    .args()?
                    .new_owner()
                    .as_ref()
                    .map(|name| name.to_string());
                if owner == shared.lock().polkit {
                    continue;
                }
                let back = owner.is_some();
                shared.replace(owner);
                if back && let Err(error) = register(&bus, &session).await {
                    eprintln!("password prompts stopped: {error}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_own_password_comes_first() {
        assert_eq!(choose(&[0, 1001, 1000], 1000), Some(1000));
        assert_eq!(choose(&[0, 1001], 1000), Some(1001));
        assert_eq!(choose(&[0], 1000), Some(0));
        assert_eq!(choose(&[], 1000), None);
    }

    #[test]
    fn only_users_can_answer() {
        let id = |kind: &str, key: &str, id: u32| {
            let details = HashMap::from([(key.to_owned(), OwnedVariant::from(id))]);
            (kind.to_owned(), details)
        };
        let list = [
            id("unix-group", "gid", 998),
            id("unix-user", "uid", 1000),
            id("unix-user", "gid", 5),
        ];
        assert_eq!(users(&list), [1000]);
    }

    #[test]
    fn commands_are_shown_with_their_arguments() {
        assert_eq!(arguments(b"pkexec\0/usr/bin/id\0", "Run a tool"), "");
        assert_eq!(arguments(b"pkexec\0", ""), "");
        assert_eq!(arguments(b"", ""), "");
        let line = b"pkexec\0sh\0-c\0echo hello\0\0";
        let full = "sh -c 'echo hello' ''";
        assert_eq!(arguments(line, "Run a tool"), full);
        assert_eq!(arguments(line, "Run `/usr/bin/sh -c echo ... '"), full);
        assert_eq!(arguments(line, "Run `/usr/bin/sh -c echo hello '"), "");
        // Only pkexec, and only when it belongs to root.
        assert_eq!(command(Some(&std::process::id().to_string()), ""), "");
        assert_eq!(command(None, ""), "");
    }

    #[test]
    fn programs_are_named_by_their_file() {
        let own = std::process::id().to_string();
        assert!(program(Some(&own)).starts_with("evergreen_agent"));
        assert_eq!(program(Some(&"../1".into())), "");
        assert_eq!(program(None), "");
    }

    #[test]
    fn a_question_is_open_once_and_ends_with_its_answer() {
        let shared = Shared::default();
        let first = shared.open("1").unwrap();
        assert!(shared.open("1").is_err());
        drop(first);
        let many: Vec<_> = (0..MOST).map(|i| shared.open(&i.to_string())).collect();
        assert!(many.iter().all(Result::is_ok));
        assert!(shared.open("more").is_err());
    }
}
