// SPDX-License-Identifier: GPL-3.0-or-later
//! Manager ↔ launcher only. One atomic datagram per layout, no window labels.
use super::{MAX_WINDOWS, invalid};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, sync::Arc};

// Version 1 used an empty layout to mean "unusable". A real empty desktop
// now carries a valid layout and invalidation has its own datagram.
const VERSION: &[u8] = b"EVGL\0\0\0\x02";
pub const INVALIDATED: &[u8] = b"EVGI\0\0\0\x02";
// Includes room for UTF-8 JSON escaping of printable ASCII and four i32s.
pub const MAX_SIZE: usize = 192 * 1024;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub windows: BTreeMap<Arc<str>, [i32; 4]>,
    /// Oldest to newest. Empty if the seat has no stable application focus.
    pub recent: Vec<Arc<str>>,
}

impl Layout {
    fn valid(&self) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        self.windows.len() <= MAX_WINDOWS
            && self.windows.iter().all(|(id, [_, _, w, h])| {
                (1..=32).contains(&id.len())
                    && id.bytes().all(|b| (32..=126).contains(&b))
                    && *w > 0
                    && *h > 0
            })
            && self
                .recent
                .iter()
                .all(|id| self.windows.contains_key(id) && seen.insert(id))
    }

    pub fn encode(&self) -> io::Result<Vec<u8>> {
        if !self.valid() {
            return Err(invalid());
        }
        let mut packet = VERSION.to_vec();
        serde_json::to_writer(&mut packet, self).map_err(|_| invalid())?;
        if packet.len() > MAX_SIZE {
            return Err(invalid());
        }
        Ok(packet)
    }

    pub fn decode(packet: &[u8]) -> io::Result<Self> {
        if packet.len() > MAX_SIZE {
            return Err(invalid());
        }
        let body = packet.strip_prefix(VERSION).ok_or_else(invalid)?;
        let parsed: Self = serde_json::from_slice(body).map_err(|_| invalid())?;
        if !parsed.valid() {
            return Err(invalid());
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_complete_layout_fits_and_a_bad_version_or_truncation_fails() {
        let mut layout = Layout::default();
        for i in 0..MAX_WINDOWS {
            let id = format!("{i:0>4}{}", "\"".repeat(28));
            layout
                .windows
                .insert(id.into(), [i32::MIN, i32::MAX, i32::MAX, i32::MAX]);
        }
        layout.recent = layout.windows.keys().cloned().collect();
        let mut bytes = layout.encode().unwrap();
        assert!(Layout::decode(&bytes).unwrap() == layout);
        assert!(Layout::decode(&bytes[..bytes.len() - 1]).is_err());
        bytes[7] += 1;
        assert!(Layout::decode(&bytes).is_err());
        layout.windows.insert("extra".into(), [1; 4]);
        assert!(layout.encode().is_err());
    }

    #[test]
    fn invalid_identity_geometry_and_dangling_focus_are_rejected() {
        for id in ["", "non-ascii-ß", "abc\n", &"x".repeat(33)] {
            let mut layout = Layout::default();
            layout.windows.insert(id.into(), [1; 4]);
            assert!(layout.encode().is_err());
        }
        let mut layout = Layout::default();
        layout.windows.insert("a".into(), [0; 4]);
        assert!(layout.encode().is_err());
        layout.windows.insert("a".into(), [1; 4]);
        layout.recent = vec!["a".into(), "a".into()];
        assert!(layout.encode().is_err());
        layout.recent = vec!["gone".into()];
        assert!(layout.encode().is_err());
    }
}
