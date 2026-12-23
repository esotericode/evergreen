// SPDX-License-Identifier: GPL-3.0-or-later
//! The supervisor's one-way stream to the current panel.
use evergreen_state::feedback::Feedback;
use std::{
    io::{self, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    sync::{Arc, Mutex},
};

#[derive(Clone, Default)]
pub struct Stream(Arc<Mutex<Option<UnixStream>>>);

impl Stream {
    pub fn attach(&self, peer: &UnixStream) -> io::Result<()> {
        // Queue the descriptor before the manager gets its copy of the
        // stream. The panel can only read these one-byte messages.
        let (sender, receiver) = UnixStream::pair()?;
        sender.shutdown(Shutdown::Read)?;
        sender.set_nonblocking(true)?;
        receiver.shutdown(Shutdown::Write)?;
        evergreen_state::attach(peer, &receiver)?;
        *self.0.lock().unwrap() = Some(sender);
        Ok(())
    }

    pub fn show(&self, message: Feedback) {
        if let Some(stream) = self.0.lock().unwrap().as_mut() {
            let _ = stream.write(&[message.byte()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Read, time::Duration};

    #[test]
    fn replacing_the_panel_replaces_only_its_read_only_feedback_stream() {
        let stream = Stream::default();
        let connect = || {
            let (mut manager, mut panel) = UnixStream::pair().unwrap();
            stream.attach(&manager).unwrap();
            // The manager may have emitted its handshake before the panel
            // starts. The descriptor must not eat any of those bytes.
            manager.write_all(b"hello").unwrap();
            let mut meter = evergreen_state::receive(&panel).unwrap();
            let mut bytes = [0; 5];
            panel.read_exact(&mut bytes).unwrap();
            assert_eq!(&bytes, b"hello");
            assert!(meter.write_all(b"no").is_err());
            meter
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            meter
        };
        let mut first = connect();
        stream.show(Feedback::Brightness(Some(47)));
        let mut level = [0];
        first.read_exact(&mut level).unwrap();
        assert_eq!(level, [47]);
        let mut next = connect();
        assert_eq!(first.read(&mut level).unwrap(), 0);
        stream.show(Feedback::Brightness(None));
        next.read_exact(&mut level).unwrap();
        assert_eq!(level, [u8::MAX]);
    }
}
