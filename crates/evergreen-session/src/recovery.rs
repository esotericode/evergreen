// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep just the last complete layout from this session's original manager.
use evergreen_state::layout::{Layout, MAX_SIZE};
use std::{env, io, os::unix::net::UnixDatagram};

pub struct Checkpoints {
    buffer: Vec<u8>,
    latest: Option<Layout>,
    trace: bool,
}

impl Checkpoints {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            latest: None,
            trace: env::var_os("EVERGREEN_TEST_TRACE_STATE").is_some(),
        }
    }

    fn update(&mut self, len: usize) -> io::Result<()> {
        let layout = Layout::decode(&self.buffer[..len])?;
        if self.trace {
            evergreen_state::trace_line(format_args!(
                "checkpoint count={} focused={}",
                layout.windows.len(),
                !layout.recent.is_empty()
            ));
        }
        self.latest = (!layout.windows.is_empty()).then_some(layout);
        Ok(())
    }

    pub async fn collect(&mut self, control: &UnixDatagram) -> io::Result<()> {
        self.buffer.resize(MAX_SIZE + 1, 0);
        let socket = tokio::net::UnixDatagram::from_std(control.try_clone()?)?;
        loop {
            let len = socket.recv(&mut self.buffer).await?;
            self.update(len)?;
        }
    }

    pub fn finish(mut self, control: &UnixDatagram) -> io::Result<Layout> {
        self.buffer.resize(MAX_SIZE + 1, 0);
        // Process exit and the final datagram can become ready together.
        // The old manager has been reaped, so this drain is finite.
        loop {
            match control.recv(&mut self.buffer) {
                Ok(len) => self.update(len)?,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        self.latest
            .ok_or_else(|| io::Error::other("no usable manager checkpoint"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_queued_datagram_wins_including_explicit_invalidation() {
        let mut layout = Layout::default();
        layout.windows.insert("live".into(), [1, 2, 3, 4]);
        for invalidate in [false, true] {
            let (launcher, manager) = UnixDatagram::pair().unwrap();
            launcher.set_nonblocking(true).unwrap();
            manager.send(&layout.encode().unwrap()).unwrap();
            if invalidate {
                manager.send(&Layout::default().encode().unwrap()).unwrap();
            }
            drop(manager);
            let result = Checkpoints::new().finish(&launcher);
            if invalidate {
                assert!(result.is_err());
            } else {
                assert!(result.unwrap() == layout);
            }
        }
    }
}
