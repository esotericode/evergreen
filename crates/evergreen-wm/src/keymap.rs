// SPDX-License-Identifier: GPL-3.0-or-later
//! Only the positions of desktop shortcuts matter. Never follow key presses
//! or change the layout used for text input.
use std::{
    fs::File,
    os::{fd::OwnedFd, unix::fs::FileExt},
};
use xkbcommon::xkb;
use xkeysym::key;

// Key names from the XKB keycodes section, not Linux input numbers.
const KEYS: [(u32, &str); 8] = [
    (key::t, "AD05"),
    (key::b, "AB05"),
    (key::n, "AB06"),
    (key::_1, "AE01"),
    (key::_2, "AE02"),
    (key::_3, "AE03"),
    (key::d, "AC03"),
    (key::l, "AC09"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map(pub [(u32, Option<u32>); 8]);

impl Default for Map {
    fn default() -> Self {
        Self(KEYS.map(|(symbol, _)| (symbol, None)))
    }
}

impl Map {
    pub fn read(fd: OwnedFd, size: u32) -> Option<Self> {
        if !(2..=4 * 1024 * 1024).contains(&size) {
            return None;
        }
        let mut bytes = vec![0; size as usize];
        File::from(fd).read_exact_at(&mut bytes, 0).ok()?;
        let text = std::ffi::CStr::from_bytes_with_nul(&bytes)
            .ok()?
            .to_str()
            .ok()?;
        let context =
            xkb::Context::new(xkb::CONTEXT_NO_DEFAULT_INCLUDES | xkb::CONTEXT_NO_ENVIRONMENT_NAMES);
        let map = xkb::Keymap::new_from_string(
            &context,
            text.to_owned(),
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )?;
        Some(Self::resolve(&map))
    }

    fn resolve(map: &xkb::Keymap) -> Self {
        let groups = map.num_layouts();
        let mut found = [0_u32; KEYS.len()];
        map.key_for_each(|map, code| {
            for group in 0..groups.min(32) {
                if let [sym] = map.key_get_syms_by_level(code, group, 0)
                    && let Some(index) = KEYS.iter().position(|&(k, _)| k == sym.raw())
                {
                    found[index] |= 1 << group;
                }
            }
        });
        Self(std::array::from_fn(|i| {
            let (symbol, position) = KEYS[i];
            // Leave normal typing layouts alone, including Dvorak. If only
            // some groups have the letter, River can use one of those even
            // when the active group has no Latin letters (e.g. us,ru).
            if found[i].count_ones() == groups {
                return (symbol, None);
            }
            if found[i] != 0 {
                return (symbol, Some(found[i].trailing_zeros()));
            }
            // A single non-Latin layout, or unshifted French number row.
            // For multiple such groups pick one consistent set of positions.
            if let Some(code) = map.key_by_name(position)
                && let [sym] = map.key_get_syms_by_level(code, 0, 0)
                && xkb::keysym_to_utf32(*sym) >= 32
                && !KEYS.iter().any(|&(k, _)| k == sym.raw())
            {
                return (sym.raw(), (groups > 1).then_some(0));
            }
            (symbol, None)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(layout: &str, variant: &str) -> Map {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let map = xkb::Keymap::new_from_names(
            &context,
            "",
            "",
            layout,
            variant,
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .unwrap();
        Map::resolve(&map)
    }

    #[test]
    fn latin_shortcuts_follow_the_letters_even_when_they_move() {
        assert_eq!(resolve("us", "dvorak"), Map::default());
        assert_eq!(resolve("us,us", ",dvorak"), Map::default());
    }

    #[test]
    fn missing_letters_use_a_group_that_has_them_or_the_named_key() {
        assert_eq!(resolve("ru,us", "").0[0], (key::t, Some(1)));
        assert_eq!(resolve("us,ru", "").0[0], (key::t, Some(0)));
        assert_eq!(resolve("rs", "").0[0], (key::Cyrillic_te, None));
        assert_eq!(resolve("ru", "").0[2], (key::Cyrillic_te, None));
        assert_eq!(resolve("fr", "").0[3], (key::ampersand, None));
        assert_eq!(resolve("cz", "").0[3], (key::plus, None));
    }
}
