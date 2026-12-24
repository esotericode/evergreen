// SPDX-License-Identifier: GPL-3.0-or-later
//! Order search results in memory. Lower ranks come first.
use crate::applications::Application;

/// `Some(true)` if the text is one or more whole words, `Some(false)` if it
/// only starts a word.
pub fn word(text: &str, query: &str) -> Option<bool> {
    let mut found = None;
    for (at, _) in text.match_indices(query) {
        if text[..at].ends_with(char::is_alphanumeric) {
            continue;
        }
        if !text[at + query.len()..].starts_with(char::is_alphanumeric) {
            return Some(true);
        }
        found = Some(false);
    }
    found
}

/// A match in the middle of a name. Search shows these only without others,
/// or one letter would list nearly every application.
pub const INSIDE: u8 = 6;
/// After every match at the start of a word.
pub const LAST: u8 = 5;

/// `known` marks favorites, quick launch and the configured terminal. The
/// query is trimmed, lowercase and not empty.
pub fn application(app: &Application, query: &str, known: bool) -> Option<u8> {
    if app.lowercase == query {
        return Some(0);
    }
    let what = || std::iter::once(&app.lowercase).chain(&app.roles);
    let found = what().filter_map(|text| word(text, query)).max();
    // Three letters are enough to mean something the user keeps at hand:
    // "fil" is the file manager on the taskbar, not a disk usage tool.
    if known && (found == Some(true) || found.is_some() && query.chars().count() > 2) {
        return Some(1);
    }
    if app.lowercase.starts_with(query) {
        return Some(2);
    }
    if found.is_some() {
        return Some(3);
    }
    let all = |part: &str| {
        what()
            .chain(&app.keywords)
            .any(|text| word(text, part).is_some())
    };
    if query.split_whitespace().all(all) {
        return Some(4);
    }
    app.lowercase.contains(query).then_some(INSIDE)
}

/// Rank a menu command by the name on its row and its other names. Only the
/// first one competes with applications: "t" is not a request to turn off.
pub fn command(names: impl Iterator<Item = String>, query: &str) -> Option<u8> {
    names
        .enumerate()
        .filter_map(|(i, name)| match word(&name, query) {
            _ if name == query => Some(0),
            _ if name.starts_with(query) => Some(if i == 0 { 2 } else { 3 }),
            Some(_) => Some(LAST),
            None => name.contains(query).then_some(INSIDE),
        })
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_start_after_anything_but_a_letter_or_digit() {
        for (text, query, expected) in [
            ("file manager", "file", Some(true)),
            ("filelight", "file", Some(false)),
            ("limine-snapper-restore", "snap", Some(false)),
            ("advanced text editor", "text ed", Some(false)),
            ("advanced text editor", "text editor", Some(true)),
            ("profile file", "file", Some(true)),
            ("profile", "file", None),
            ("éditeur", "é", Some(false)),
        ] {
            assert_eq!(word(text, query), expected, "{text}: {query}");
        }
    }
}
