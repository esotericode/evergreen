// SPDX-License-Identifier: GPL-3.0-or-later
//! Answer BlueZ while a device is being paired. It only gets an answer about a
//! device that was chosen here.
use std::{
    fs::File,
    io::Read,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::{mpsc::UnboundedSender, oneshot};
use zbus::{OwnedObjectPath, message::Header};

pub const PATH: &str = "/org/evergreen/BluetoothAgent";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// Both sides show this number.
    Same(u32),
    /// Type this on the device. It may report how much of it has arrived.
    Type { code: String, typed: u16 },
}

/// Dropping the reply refuses.
#[derive(Debug)]
pub enum Asked {
    Question(OwnedObjectPath, Option<Question>, oneshot::Sender<()>),
    /// BlueZ no longer waits for an answer.
    Withdrawn,
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error")]
enum Refusal {
    #[zbus(error)]
    ZBus(zbus::Error),
    Rejected(String),
}

/// The unique bus name of BlueZ. Nobody else may ask.
#[derive(Clone, Default)]
pub struct Peer(Arc<Mutex<Option<String>>>);
impl Peer {
    pub fn set(&self, name: Option<String>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = name;
    }
    fn is(&self, header: &Header<'_>) -> bool {
        let peer = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        peer.is_some() && peer.as_deref() == header.sender().map(|name| name.as_str())
    }
}

pub struct Agent {
    pub peer: Peer,
    pub asked: UnboundedSender<Asked>,
}

impl Agent {
    async fn ask(
        &self,
        header: &Header<'_>,
        device: OwnedObjectPath,
        question: Option<Question>,
    ) -> Result<(), Refusal> {
        let refused = || Refusal::Rejected("Refused".into());
        if !self.peer.is(header) {
            return Err(refused());
        }
        let (reply, answer) = oneshot::channel();
        self.asked
            .send(Asked::Question(device, question, reply))
            .map_err(|_| refused())?;
        answer.await.map_err(|_| refused())
    }
}

fn code() -> std::io::Result<String> {
    let mut bytes = [0; 8];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(format!("{:06}", u64::from_ne_bytes(bytes) % 1_000_000))
}

#[zbus::interface(name = "org.bluez.Agent1")]
impl Agent {
    fn release(&self) {}

    async fn request_pin_code(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
    ) -> Result<String, Refusal> {
        let code = code().map_err(|error| Refusal::Rejected(error.to_string()))?;
        let question = Question::Type {
            code: code.clone(),
            typed: 0,
        };
        self.ask(&header, device, Some(question)).await?;
        Ok(code)
    }

    async fn display_pin_code(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
        code: String,
    ) -> Result<(), Refusal> {
        let question = Question::Type { code, typed: 0 };
        self.ask(&header, device, Some(question)).await
    }

    /// The device would show a code to type here. This agent says that it
    /// cannot, so BlueZ picks another way.
    fn request_passkey(&self, _device: OwnedObjectPath) -> Result<u32, Refusal> {
        Err(Refusal::Rejected("Not supported".into()))
    }

    async fn display_passkey(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
        passkey: u32,
        entered: u16,
    ) -> Result<(), Refusal> {
        let question = Question::Type {
            code: format!("{passkey:06}"),
            typed: entered,
        };
        self.ask(&header, device, Some(question)).await
    }

    async fn request_confirmation(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
        passkey: u32,
    ) -> Result<(), Refusal> {
        self.ask(&header, device, Some(Question::Same(passkey)))
            .await
    }

    async fn request_authorization(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
    ) -> Result<(), Refusal> {
        self.ask(&header, device, None).await
    }

    async fn authorize_service(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
        _service: String,
    ) -> Result<(), Refusal> {
        self.ask(&header, device, None).await
    }

    fn cancel(&self) {
        let _ = self.asked.send(Asked::Withdrawn);
    }
}
