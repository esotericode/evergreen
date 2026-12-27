// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep account data outside the disposable runtime. Never adopt the
//! caller's arbitrary HOME or use it as a cleanup root.
use std::{
    env, fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

pub struct Account {
    name: String,
    home: PathBuf,
    shell: String,
    _lease: fs::File,
}

/// This account exists for Evergreen alone.
const NAME: &str = "evergreen-trial";
/// Any other account has to be prepared first. Choosing Evergreen by mistake
/// could make a browser discard the logins it saved under another desktop.
const ALLOWED: &str = ".config/evergreen/allow-login";

impl Account {
    pub fn open() -> io::Result<Self> {
        let uid = rustix::process::getuid().as_raw();
        let record = Command::new("/usr/bin/getent")
            .args(["passwd", &uid.to_string()])
            .output()?;
        if !record.status.success() {
            return Err(io::Error::other("cannot identify this account"));
        }
        let home = env::var_os("HOME").ok_or_else(|| io::Error::other("missing HOME"))?;
        Self::validate(
            uid,
            &String::from_utf8_lossy(&record.stdout),
            Path::new(&home),
        )
    }

    fn validate(uid: u32, record: &str, home: &Path) -> io::Result<Self> {
        let fields = record.trim_end().split(':').collect::<Vec<_>>();
        if fields.len() != 7
            || fields[0].is_empty()
            || uid == 0
            || fields[2].parse::<u32>().ok() != Some(uid)
            || !home.is_absolute()
            || home.parent().is_none()
            || home != Path::new(fields[5])
            || home.canonicalize()? != home
            || !Path::new(fields[6]).is_absolute()
        {
            return Err(io::Error::other(
                "requires an ordinary account and its own home",
            ));
        }
        let allowed = |path: &Path| {
            path.symlink_metadata()
                .is_ok_and(|file| file.is_file() && file.uid() == uid)
        };
        if fields[0] != NAME && !allowed(&home.join(ALLOWED)) {
            return Err(io::Error::other(format!(
                "this account is not prepared for Evergreen, see docs/OWN-ACCOUNT.md (missing ~/{ALLOWED})"
            )));
        }
        let lease = fs::File::open(home)?;
        let meta = lease.metadata()?;
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o022 != 0 {
            return Err(io::Error::other("unsafe home owner or permissions"));
        }
        lease.try_lock().map_err(|_| {
            io::Error::other("home already in use by Evergreen or cannot be locked")
        })?;
        Ok(Self {
            name: fields[0].to_owned(),
            home: home.to_owned(),
            shell: fields[6].to_owned(),
            _lease: lease,
        })
    }

    pub fn config_home(&self) -> PathBuf {
        self.private("XDG_CONFIG_HOME", ".config")
    }

    /// A folder that the login chose, if it lies in this home.
    fn private(&self, name: &str, default: &str) -> PathBuf {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| {
                p.is_absolute()
                    && p.starts_with(&self.home)
                    && !p
                        .components()
                        .any(|part| part == std::path::Component::ParentDir)
            })
            .unwrap_or_else(|| self.home.join(default))
    }

    /// Plasma keeps the choices of its global theme here.
    pub fn kde_defaults(&self) -> Option<PathBuf> {
        let defaults = self.config_home().join("kdedefaults");
        let listed = !defaults.as_os_str().as_encoded_bytes().contains(&b':');
        (listed && defaults.is_dir()).then_some(defaults)
    }

    pub fn apply(&self, command: &mut Command) {
        // Wayland and the bus stay in the private runtime. The login's
        // audio providers live under the verified account's UID and can
        // appear or restart after the first application has launched.
        let runtime = format!("/run/user/{}", rustix::process::getuid().as_raw());
        command
            .env("PIPEWIRE_RUNTIME_DIR", &runtime)
            .env("PULSE_SERVER", format!("unix:{runtime}/pulse/native"))
            .current_dir(&self.home)
            .env("PATH", "/usr/local/bin:/usr/bin")
            .env("HOME", &self.home)
            .env("USER", &self.name)
            .env("LOGNAME", &self.name)
            .env("SHELL", &self.shell)
            .env("XDG_CURRENT_DESKTOP", "Evergreen")
            .env("XDG_SESSION_DESKTOP", "evergreen-trial");
        // The session does not source Arch's profile.d/flatpak.sh. Supply
        // its standard exports even before the first install. Never split
        // a colon in an account path into additional search directories.
        let data = self.private("XDG_DATA_HOME", ".local/share");
        let system = "/var/lib/flatpak/exports/share:/usr/local/share:/usr/share";
        let mut dirs = std::ffi::OsString::new();
        if !data.as_os_str().as_encoded_bytes().contains(&b':') {
            dirs.push(data.join("flatpak/exports/share"));
            dirs.push(":");
        }
        dirs.push(system);
        command
            .env("XDG_CONFIG_HOME", self.config_home())
            .env("XDG_DATA_HOME", data)
            .env("XDG_DATA_DIRS", dirs)
            .env(
                "XDG_STATE_HOME",
                self.private("XDG_STATE_HOME", ".local/state"),
            )
            .env("XDG_CACHE_HOME", self.private("XDG_CACHE_HOME", ".cache"));
        for name in ["LANG", "XDG_SESSION_ID", "XDG_SEAT", "XDG_VTNR"] {
            if let Some(value) = env::var_os(name) {
                command.env(name, value);
            }
        }
    }
}

// The distribution helper forwards its environment. Use only a scrubbed
// session command and the standard PAM socket in this login's runtime.
// Never pass the PAM variable through to ordinary applications.
pub async fn initialize_wallet(mut helper: Command, path: &Path) -> io::Result<()> {
    let uid = rustix::process::getuid().as_raw();
    let runtime = PathBuf::from(format!("/run/user/{uid}"));
    check_socket(&runtime, path, uid)?;
    helper
        .env("PATH", "/usr/bin")
        .env("PAM_KWALLET5_LOGIN", path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut process = tokio::process::Command::from(helper);
    let status =
        tokio::time::timeout(Duration::from_secs(2), process.kill_on_drop(true).status()).await??;
    if !status.success() {
        return Err(io::Error::other(format!("helper exited with {status}")));
    }
    Ok(())
}

fn check_socket(runtime: &Path, path: &Path, uid: u32) -> io::Result<()> {
    // Compare the literal argument. The helper passes it on to socat.
    if path.as_os_str() != runtime.join("kwallet5.socket").as_os_str() {
        return Err(io::Error::other("unexpected KWallet socket path"));
    }
    let dir = runtime.symlink_metadata()?;
    let socket = path.symlink_metadata()?;
    if !dir.is_dir()
        || dir.uid() != uid
        || dir.mode() & 0o077 != 0
        || !socket.file_type().is_socket()
        || socket.uid() != uid
    {
        return Err(io::Error::other(
            "expected a private user-owned KWallet socket",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    #[ignore = "requires Bubblewrap, PipeWire, WirePlumber and the PulseAudio tools"]
    fn trial_audio() {
        // Exercise the actual trial environment, without an installed trial
        // account. Bubblewrap replaces both the login runtime and the devices
        // before the first audio command, including all failure paths.
        let uid = rustix::process::getuid().as_raw();
        let temp = tempfile::tempdir_in("/tmp").unwrap();
        let home = temp.path();
        let record = format!("{NAME}:x:{uid}:101::{}:/bin/bash", home.display());
        let account = Account::validate(uid, &record, home).unwrap();
        let mut test = Command::new("/usr/bin/timeout");
        test.env_clear()
            .env("XDG_RUNTIME_DIR", "/tmp/private")
            .env("LC_ALL", "C");
        account.apply(&mut test);
        let monitor = evergreen_test_support::build_example("evergreen-panel", "audio-monitor");
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/tests/audio.py");
        let status = test
            .args(["-k", "3", "60", "/usr/bin/bwrap"])
            .args(["--die-with-parent", "--new-session", "--unshare-all"])
            .args(["--ro-bind", "/usr", "/usr", "--ro-bind", "/etc", "/etc"])
            .args(["--symlink", "usr/bin", "/bin"])
            .args(["--symlink", "usr/lib", "/lib"])
            .args(["--symlink", "usr/lib", "/lib64"])
            .args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/dev/shm"])
            .args(["--tmpfs", "/run", "--tmpfs", "/tmp"])
            .args(["--dir", "/var", "--dir", "/tmp/private"])
            .arg("--dir")
            .arg(home)
            .arg("--chdir")
            .arg(home)
            .arg("--ro-bind")
            .arg(fixture)
            .arg("/check/audio.py")
            .arg("--ro-bind")
            .arg(monitor)
            .arg("/check/observe")
            .args(["--", "dbus-run-session", "--"])
            .args(["python3", "-I", "/check/audio.py"])
            .status()
            .unwrap();
        assert!(status.success(), "audio fixture failed with {status}");
    }

    #[test]
    fn wallet_handoff_accepts_only_the_login_socket() {
        let runtime = tempfile::tempdir().unwrap();
        let dir = runtime.path();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
        let uid = rustix::process::getuid().as_raw();
        let path = dir.join("kwallet5.socket");
        let _listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        assert!(check_socket(dir, &path, uid).is_ok());
        assert!(check_socket(dir, &path, uid + 1).is_err());
        assert!(check_socket(dir, &dir.join("./kwallet5.socket"), uid).is_err());
        assert!(check_socket(dir, &dir.join("kwallet5.socket,option"), uid).is_err());
        fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(check_socket(dir, &path, uid).is_err());
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
        let target = dir.join("other");
        fs::rename(&path, &target).unwrap();
        symlink(target, &path).unwrap();
        assert!(check_socket(dir, &path, uid).is_err());
    }

    #[test]
    fn trial_finds_flatpak_exports_without_importing_login_paths() {
        for name in ["new home", "home:with:separators"] {
            let root = tempfile::tempdir().unwrap();
            let home = root.path().join(name);
            fs::create_dir(&home).unwrap();
            let account = Account {
                name: NAME.into(),
                shell: "/bin/bash".into(),
                _lease: fs::File::open(&home).unwrap(),
                home,
            };
            let mut app = Command::new("unused");
            app.env_clear().env("XDG_DATA_DIRS", "/unrelated");
            account.apply(&mut app);
            let vars: std::collections::HashMap<_, _> = app.get_envs().collect();
            let dirs = vars[std::ffi::OsStr::new("XDG_DATA_DIRS")].unwrap();
            let mut expected = Vec::new();
            if !name.contains(':') {
                expected.push(account.home.join(".local/share/flatpak/exports/share"));
            }
            expected.extend([
                PathBuf::from("/var/lib/flatpak/exports/share"),
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ]);
            assert_eq!(env::split_paths(dirs).collect::<Vec<_>>(), expected);
        }
    }

    #[test]
    fn account_data_outlives_exclusive_session_lease() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        let uid = rustix::process::getuid().as_raw();
        let record = format!("{NAME}:x:{uid}:101::{}:/bin/bash\n", home.display());
        let open = || Account::validate(uid, &record, &home);
        let account = open().unwrap();
        assert!(open().is_err());
        let mut app = Command::new("/usr/bin/touch");
        app.env_clear().env("XDG_RUNTIME_DIR", "/temporary-runtime");
        account.apply(&mut app);
        assert_eq!(app.get_current_dir(), Some(home.as_path()));
        let vars: std::collections::HashMap<_, _> = app.get_envs().collect();
        for (key, path) in [
            ("HOME", ""),
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_DATA_HOME", ".local/share"),
            ("XDG_STATE_HOME", ".local/state"),
            ("XDG_CACHE_HOME", ".cache"),
        ] {
            assert_eq!(
                Path::new(vars[std::ffi::OsStr::new(key)].unwrap()),
                home.join(path)
            );
        }
        assert_eq!(
            vars[std::ffi::OsStr::new("XDG_RUNTIME_DIR")],
            Some(std::ffi::OsStr::new("/temporary-runtime"))
        );
        let runtime = format!("/run/user/{uid}");
        for (key, value) in [
            ("PIPEWIRE_RUNTIME_DIR", runtime.clone()),
            ("PULSE_SERVER", format!("unix:{runtime}/pulse/native")),
        ] {
            assert_eq!(
                vars[std::ffi::OsStr::new(key)],
                Some(std::ffi::OsStr::new(&value))
            );
        }
        assert!(app.arg("Keep").status().unwrap().success());
        drop(account);
        let _second = open().unwrap();
        assert!(home.join("Keep").is_file());
    }

    #[test]
    fn finds_the_global_theme_of_plasma() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        let uid = rustix::process::getuid().as_raw();
        let record = format!("{NAME}:x:{uid}:101::{}:/bin/bash", home.display());
        let account = Account::validate(uid, &record, &home).unwrap();
        assert_eq!(account.kde_defaults(), None);
        let defaults = home.join(".config/kdedefaults");
        fs::create_dir_all(&defaults).unwrap();
        assert_eq!(account.kde_defaults(), Some(defaults));
    }

    #[test]
    fn another_account_has_to_be_prepared() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        let uid = rustix::process::getuid().as_raw();
        let record = format!("ann:x:{uid}:101::{}:/bin/bash", home.display());
        let open = || Account::validate(uid, &record, &home);
        assert!(open().is_err());
        let path = home.join(ALLOWED);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        symlink("/dev/null", &path).unwrap();
        assert!(open().is_err());
        fs::remove_file(&path).unwrap();
        fs::write(&path, "").unwrap();
        let account = open().unwrap();
        let mut app = Command::new("/usr/bin/true");
        account.apply(&mut app);
        for name in ["USER", "LOGNAME"] {
            assert!(
                app.get_envs()
                    .any(|var| var == (name.as_ref(), Some("ann".as_ref())))
            );
        }
    }

    #[test]
    fn reject_wrong_login_redirected_or_shared_home() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let uid = rustix::process::getuid().as_raw();
        let record = format!("{NAME}:x:{uid}:101::{}:/bin/bash", home.display());
        assert!(Account::validate(0, &record, home).is_err());
        assert!(Account::validate(uid, &record, &home.join("child")).is_err());
        assert!(Account::validate(uid + 1, &record, home).is_err());
        symlink(home, home.join("alias")).unwrap();
        let alias = format!("{NAME}:x:{uid}:101::{}/alias:/bin/bash", home.display());
        assert!(Account::validate(uid, &alias, &home.join("alias")).is_err());
        fs::set_permissions(home, fs::Permissions::from_mode(0o770)).unwrap();
        assert!(Account::validate(uid, &record, home).is_err());
    }
}
