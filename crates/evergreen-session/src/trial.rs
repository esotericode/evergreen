// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep account data outside the disposable runtime. Never adopt the
//! caller's arbitrary HOME or use it as a cleanup root.
use std::{
    env, fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
};

pub struct Account {
    home: PathBuf,
    shell: String,
    _lease: fs::File,
}

const NAME: &str = "evergreen-trial";

impl Account {
    pub fn open() -> io::Result<Self> {
        let uid = rustix::process::getuid().as_raw();
        let record = Command::new("/usr/bin/getent")
            .args(["passwd", &uid.to_string()])
            .output()?;
        if !record.status.success() {
            return Err(io::Error::other("cannot identify trial account"));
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
            || fields[0] != NAME
            || uid == 0
            || fields[2].parse::<u32>().ok() != Some(uid)
            || !home.is_absolute()
            || home.parent().is_none()
            || home != Path::new(fields[5])
            || home.canonicalize()? != home
            || !Path::new(fields[6]).is_absolute()
        {
            return Err(io::Error::other(
                "requires the dedicated evergreen-trial account and its own home",
            ));
        }
        let lease = fs::File::open(home)?;
        let meta = lease.metadata()?;
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o022 != 0 {
            return Err(io::Error::other("unsafe trial home owner or permissions"));
        }
        lease
            .try_lock()
            .map_err(|_| io::Error::other("trial home already in use or cannot be locked"))?;
        Ok(Self {
            home: home.to_owned(),
            shell: fields[6].to_owned(),
            _lease: lease,
        })
    }

    pub fn apply(&self, command: &mut Command) {
        command
            .current_dir(&self.home)
            .env("PATH", "/usr/local/bin:/usr/bin")
            .env("HOME", &self.home)
            .env("USER", NAME)
            .env("LOGNAME", NAME)
            .env("SHELL", &self.shell)
            .env("XDG_CURRENT_DESKTOP", "Evergreen")
            .env("XDG_SESSION_DESKTOP", "evergreen-trial");
        for (name, default) in [
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_DATA_HOME", ".local/share"),
            ("XDG_STATE_HOME", ".local/state"),
            ("XDG_CACHE_HOME", ".cache"),
        ] {
            let path = env::var_os(name)
                .map(PathBuf::from)
                .filter(|p| {
                    p.is_absolute()
                        && p.starts_with(&self.home)
                        && !p
                            .components()
                            .any(|part| part == std::path::Component::ParentDir)
                })
                .unwrap_or_else(|| self.home.join(default));
            command.env(name, path);
        }
        for name in ["LANG", "XDG_SESSION_ID", "XDG_SEAT", "XDG_VTNR"] {
            if let Some(value) = env::var_os(name) {
                command.env(name, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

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
        assert!(app.arg("Keep").status().unwrap().success());
        drop(account);
        let _second = open().unwrap();
        assert!(home.join("Keep").is_file());
    }

    #[test]
    fn reject_wrong_login_redirected_or_shared_home() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let uid = rustix::process::getuid().as_raw();
        let record = format!("{NAME}:x:{uid}:101::{}:/bin/bash", home.display());
        assert!(Account::validate(0, &record, home).is_err());
        assert!(Account::validate(uid, &record.replace(NAME, "other"), home).is_err());
        assert!(Account::validate(uid, &record, &home.join("child")).is_err());
        assert!(Account::validate(uid + 1, &record, home).is_err());
        symlink(home, home.join("alias")).unwrap();
        let alias = format!("{NAME}:x:{uid}:101::{}/alias:/bin/bash", home.display());
        assert!(Account::validate(uid, &alias, &home.join("alias")).is_err());
        fs::set_permissions(home, fs::Permissions::from_mode(0o770)).unwrap();
        assert!(Account::validate(uid, &record, home).is_err());
    }
}
