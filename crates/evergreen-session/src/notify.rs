// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional service notifications. Only the launcher receives NOTIFY_SOCKET.
use std::{
    env, io,
    os::{
        linux::net::SocketAddrExt,
        unix::{
            ffi::OsStrExt,
            net::{SocketAddr, UnixDatagram},
        },
    },
};

pub struct Notify(Option<SocketAddr>);

impl Notify {
    pub fn from_env() -> io::Result<Self> {
        let Some(path) = env::var_os("NOTIFY_SOCKET") else {
            return Ok(Self(None));
        };
        let addr = match path.as_bytes() {
            [b'@', name @ ..] if !name.is_empty() => SocketAddr::from_abstract_name(name)?,
            [b'/', ..] => SocketAddr::from_pathname(path)?,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid NOTIFY_SOCKET",
                ));
            }
        };
        Ok(Self(Some(addr)))
    }

    fn send(&self, message: &str) -> io::Result<()> {
        if let Some(addr) = &self.0 {
            let socket = UnixDatagram::unbound()?;
            socket.set_nonblocking(true)?;
            socket.send_to_addr(message.as_bytes(), addr)?;
        }
        Ok(())
    }

    // A service start must fail if the manager cannot observe readiness.
    // Later status messages must never prevent recovery or cleanup.
    pub fn ready(&self, status: &str) -> io::Result<()> {
        self.send(&format!("READY=1\nSTATUS={status}"))
            .map_err(|err| io::Error::new(err.kind(), format!("cannot send readiness: {err}")))
    }

    pub fn status(&self, status: &str) {
        let _ = self.send(&format!("STATUS={status}"));
    }

    pub fn stopping(&self) {
        let _ = self.send("STOPPING=1\nSTATUS=Stopping private session");
    }
}
