// SPDX-License-Identifier: GPL-3.0-or-later
//! Manager ↔ launcher only. One atomic datagram per layout, no window labels.
use super::{MAX_WINDOWS, Workspace, invalid};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, sync::Arc};

// Version 10 carries the lock state with the last complete layout.
const VERSION: &[u8] = b"EVGL\0\0\0\x0a";
pub const INVALIDATED: &[u8] = b"EVGI\0\0\0\x0a";
// Budget for escaped identifiers, four i32s and a compact placement tag.
pub const MAX_SIZE: usize = 192 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    #[serde(rename = "N")]
    Normal,
    #[serde(rename = "M")]
    Maximized,
    #[serde(rename = "L")]
    Left,
    #[serde(rename = "R")]
    Right,
}

/// River identifier, output-relative rectangle, placement, workspace and
/// index in this packet's output table. Keep the per-window encoding compact.
pub type SavedWindow = (Arc<str>, [i32; 4], Placement, Workspace, usize);

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// Wait for River's session_unlocked event before using this checkpoint.
    pub locked: bool,
    pub workspace: Workspace,
    /// Registry global names valid only in this running compositor.
    pub outputs: Vec<u32>,
    pub windows: Vec<SavedWindow>,
    /// Oldest to newest. Empty if the seat has no stable application focus.
    pub recent: Vec<Arc<str>>,
    pub other_recent: Vec<Arc<str>>,
    pub minimized: Vec<Arc<str>>,
    /// Temporarily hidden identifiers with one-based focus ranks. Zero means never focused.
    pub desktop: BTreeMap<Arc<str>, usize>,
}

impl Layout {
    fn valid(&self) -> bool {
        let mut ids = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut ranks = std::collections::BTreeSet::new();
        let mut outputs = std::collections::BTreeSet::new();
        self.outputs.len() <= MAX_WINDOWS
            && self
                .outputs
                .iter()
                .all(|&name| name != 0 && outputs.insert(name))
            && self.windows.len() <= MAX_WINDOWS
            && self
                .windows
                .iter()
                .all(|(id, [_, _, w, h], _, workspace, output)| {
                    *output < self.outputs.len()
                        && (1..=32).contains(&id.len())
                        && id.bytes().all(|b| (32..=126).contains(&b))
                        && ids.insert(id, *workspace).is_none()
                        && *w > 0
                        && *h > 0
                })
            && self
                .recent
                .iter()
                .all(|id| ids.get(id) == Some(&self.workspace) && seen.insert(id))
            && self
                .other_recent
                .iter()
                .all(|id| ids.get(id) == Some(&self.workspace.other()) && seen.insert(id))
            && self
                .minimized
                .iter()
                .chain(self.desktop.keys())
                .all(|id| ids.contains_key(id) && seen.insert(id))
            && self.desktop.iter().all(|(id, &rank)| {
                rank == 0
                    || (rank <= MAX_WINDOWS && ranks.insert((ids[id] == self.workspace, rank)))
            })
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
    fn output_table_must_be_unambiguous_and_every_window_must_resolve() {
        let mut layout = two_outputs();
        layout.windows.push((
            "live".into(),
            [0, 0, 300, 200],
            Placement::Left,
            Workspace::Two,
            1,
        ));
        layout.locked = true;
        let mut packet = layout.encode().unwrap();
        assert!(Layout::decode(&packet).unwrap() == layout);
        packet[7] = 9;
        assert!(Layout::decode(&packet).is_err());
        for outputs in [vec![4, 4], vec![4], vec![4, 0], vec![]] {
            layout.outputs = outputs;
            assert!(layout.encode().is_err());
        }
    }

    fn two_outputs() -> Layout {
        Layout {
            outputs: vec![u32::MAX, 42],
            ..Layout::default()
        }
    }

    #[test]
    fn a_complete_layout_fits_and_a_bad_version_or_truncation_fails() {
        let mut layout = two_outputs();
        for i in 0..MAX_WINDOWS {
            let id = format!("{i:0>4}{}", "\"".repeat(28));
            layout.windows.push((
                id.into(),
                [i32::MIN, i32::MAX, i32::MAX, i32::MAX],
                Placement::Right,
                Workspace::One,
                i % 2,
            ));
        }
        layout.recent = layout.windows.iter().map(|(id, ..)| id.clone()).collect();
        let mut bytes = layout.encode().unwrap();
        assert!(Layout::decode(&bytes).unwrap() == layout);
        assert!(Layout::decode(&bytes[..bytes.len() - 1]).is_err());
        bytes[7] += 1;
        assert!(Layout::decode(&bytes).is_err());
        layout.desktop = layout.recent.drain(..).zip(1..).collect();
        assert!(Layout::decode(&layout.encode().unwrap()).unwrap() == layout);
        layout
            .windows
            .push(("extra".into(), [1; 4], Placement::Normal, Workspace::One, 0));
        assert!(layout.encode().is_err());
    }

    #[test]
    fn minimized_windows_must_exist_and_cannot_receive_focus() {
        let mut layout = two_outputs();
        layout.minimized.push("a".into());
        assert!(layout.encode().is_err());
        layout
            .windows
            .push(("a".into(), [1; 4], Placement::Normal, Workspace::One, 0));
        assert!(Layout::decode(&layout.encode().unwrap()).unwrap() == layout);
        layout.recent.push("a".into());
        assert!(layout.encode().is_err());
    }

    #[test]
    fn desktop_ranks_are_bounded_unique_and_separate_from_minimization() {
        let mut layout = two_outputs();
        for id in ["a", "b"] {
            layout
                .windows
                .push((id.into(), [1; 4], Placement::Normal, Workspace::One, 0));
            layout.desktop.insert(id.into(), 0);
        }
        assert!(Layout::decode(&layout.encode().unwrap()).unwrap() == layout);
        layout.desktop.insert("a".into(), 2);
        layout.desktop.insert("b".into(), 2);
        assert!(layout.encode().is_err());
        layout.desktop.insert("b".into(), MAX_WINDOWS + 1);
        assert!(layout.encode().is_err());
        layout.desktop.insert("b".into(), 1);
        assert!(layout.encode().is_ok());
        layout.minimized.push("b".into());
        assert!(layout.encode().is_err());
    }

    #[test]
    fn workspaces_validate_independent_histories_and_desktop_ranks() {
        let mut layout = two_outputs();
        for (id, workspace) in [("a", Workspace::One), ("b", Workspace::Two)] {
            layout
                .windows
                .push((id.into(), [1; 4], Placement::Normal, workspace, 0));
            layout.desktop.insert(id.into(), 1);
        }
        assert!(Layout::decode(&layout.encode().unwrap()).unwrap() == layout);
        layout.other_recent.push("b".into());
        assert!(layout.encode().is_err());
        layout.desktop.clear();
        layout.recent.push("a".into());
        assert!(layout.encode().is_ok());
        layout.workspace = Workspace::Two;
        assert!(layout.encode().is_err());
    }

    #[test]
    fn invalid_identity_geometry_and_dangling_focus_are_rejected() {
        for id in ["", "non-ascii-ß", "abc\n", &"x".repeat(33)] {
            let mut layout = two_outputs();
            layout
                .windows
                .push((id.into(), [1; 4], Placement::Normal, Workspace::One, 0));
            assert!(layout.encode().is_err());
        }
        let mut layout = two_outputs();
        layout
            .windows
            .push(("a".into(), [0; 4], Placement::Normal, Workspace::One, 0));
        assert!(layout.encode().is_err());
        layout.windows[0].1 = [1; 4];
        layout
            .windows
            .push(("a".into(), [1; 4], Placement::Normal, Workspace::One, 0));
        assert!(layout.encode().is_err());
        layout.windows.pop();
        layout.recent = vec!["a".into(), "a".into()];
        assert!(layout.encode().is_err());
        layout.recent = vec!["gone".into()];
        assert!(layout.encode().is_err());
    }
}
