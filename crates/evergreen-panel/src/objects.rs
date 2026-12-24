// SPDX-License-Identifier: GPL-3.0-or-later
//! What system services keep on the bus: objects with interfaces, and those
//! with named values.
use std::collections::HashMap;
use zbus::{OwnedObjectPath, OwnedVariant, Variant};

pub type Properties = HashMap<String, OwnedVariant>;
pub type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

pub fn get<'a, T: TryFrom<&'a Variant<'a>>>(properties: &'a Properties, key: &str) -> Option<T> {
    properties
        .get(key)
        .and_then(|value| T::try_from(value).ok())
}

/// Networks and devices choose their own names. Keep each on one line, in the
/// direction of the row it is in.
pub fn line(name: &str) -> String {
    name.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
}
