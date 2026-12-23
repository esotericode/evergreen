// SPDX-License-Identifier: GPL-3.0-or-later
//! One-byte messages from the supervisor to the panel. A slow or missing
//! panel can miss one. Nothing is replayed after a restart.
use crate::SessionAction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feedback {
    /// Percent, or nothing when the level could not be changed.
    Brightness(Option<u8>),
    /// This action did not happen.
    Stopped(SessionAction, Reason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A window stayed open, or a new one appeared.
    WindowOpen,
    /// Another program holds a login1 lock against it.
    Blocked,
    /// It would need an administrator to approve it.
    Denied,
    /// The computer cannot do it, or the request failed.
    Unavailable,
}

const REASONS: [Reason; 4] = [
    Reason::WindowOpen,
    Reason::Blocked,
    Reason::Denied,
    Reason::Unavailable,
];
const STOPPED: u8 = 128;

impl Feedback {
    pub fn byte(self) -> u8 {
        match self {
            Self::Brightness(level) => level.map_or(u8::MAX, |n| n.min(100)),
            Self::Stopped(action, reason) => {
                STOPPED + action as u8 * REASONS.len() as u8 + reason as u8
            }
        }
    }

    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0..=100 => Some(Self::Brightness(Some(byte))),
            u8::MAX => Some(Self::Brightness(None)),
            _ => {
                let code = byte.checked_sub(STOPPED)?;
                let count = REASONS.len() as u8;
                Some(Self::Stopped(
                    SessionAction::from_byte(code / count)?,
                    REASONS[usize::from(code % count)],
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_message_survives_its_byte_and_unknown_bytes_are_ignored() {
        let mut seen = HashSet::new();
        for byte in 0..=u8::MAX {
            if let Some(message) = Feedback::from_byte(byte) {
                assert_eq!(message.byte(), byte);
                seen.insert(byte);
            }
        }
        // 101 levels, one failure and four reasons for each of five actions.
        assert_eq!(seen.len(), 101 + 1 + 20);
        assert_eq!(
            Feedback::from_byte(Feedback::Stopped(SessionAction::Restart, Reason::Blocked).byte()),
            Some(Feedback::Stopped(SessionAction::Restart, Reason::Blocked))
        );
    }
}
