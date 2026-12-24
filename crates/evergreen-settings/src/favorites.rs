// SPDX-License-Identifier: GPL-3.0-or-later
//! The applications kept in Start. They live beside settings.toml, because an
//! older release rejects that whole file, timers included, over one new key.
use crate::{
    CONFLICT, LIMIT, SYNC_FAILED, WRITE_FAILED, append, desktop_id, lock_directory, publish, quote,
    source, stage_text,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Far above what fits on a screen, and still quick to lay out.
pub const MOST: usize = 32;
const INVALID: &str = "Invalid start.toml";

// Keep keys from a newer release in place instead of refusing the file.
#[derive(Deserialize)]
struct File {
    favorites: Option<toml::Spanned<Vec<String>>>,
}

fn parse(text: &str) -> Result<File, &'static str> {
    let file: File = toml::from_str(text).map_err(|_| INVALID)?;
    if let Some(ids) = &file.favorites {
        let ids = ids.get_ref();
        let repeated = (1..ids.len()).any(|i| ids[..i].contains(&ids[i]));
        if ids.len() > MOST || repeated || ids.iter().any(|id| !desktop_id(id)) {
            return Err(INVALID);
        }
    }
    Ok(file)
}

pub fn path() -> Option<PathBuf> {
    crate::path().map(|path| path.with_file_name("start.toml"))
}

/// `None` means that the user has not chosen any favorites yet, which is
/// different from having removed them all.
pub fn load(path: &Path) -> Result<Option<Vec<String>>, &'static str> {
    let Some(text) = source(path, false)? else {
        return Ok(None);
    };
    Ok(parse(&text)?.favorites.map(toml::Spanned::into_inner))
}

/// Replace the list only if the file still holds the one on screen.
pub fn save(path: &Path, expected: Option<&[String]>, next: &[String]) -> Result<(), &'static str> {
    if next.len() > MOST {
        return Err("Too many favorites");
    }
    let dir = path.parent().ok_or(WRITE_FAILED)?;
    let directory = lock_directory(dir)?;
    let original = source(path, true)?;
    let mut text = original.clone().unwrap_or_default();
    let old = parse(&text)?.favorites;
    if old.as_ref().map(|ids| ids.get_ref().as_slice()) != expected {
        return Err(CONFLICT);
    }
    let list = next.iter().map(|id| quote(id)).collect::<Vec<_>>();
    let list = format!("[{}]", list.join(", "));
    if let Some(old) = old {
        text.replace_range(old.span(), &list);
    } else {
        // A key after a table would belong to that table.
        let mut first = String::new();
        append(&mut first, "favorites", &list, "\n");
        text.insert_str(0, &first);
    }
    let saved = parse(&text)?.favorites;
    if text.len() as u64 > LIMIT || saved.is_none_or(|ids| ids.get_ref() != next) {
        return Err(WRITE_FAILED);
    }
    publish(path, original.as_deref(), stage_text(dir, &text)?)?;
    directory.sync_all().map_err(|_| SYNC_FAILED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| format!("{n}.desktop")).collect()
    }

    #[test]
    fn an_unchosen_list_differs_from_an_empty_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("evergreen/start.toml");
        assert_eq!(load(&path), Ok(None));
        save(&path, None, &ids(&["kate"])).unwrap();
        assert_eq!(load(&path), Ok(Some(ids(&["kate"]))));
        save(&path, Some(&ids(&["kate"])), &[]).unwrap();
        assert_eq!(load(&path), Ok(Some(vec![])));
    }

    #[test]
    fn a_save_keeps_other_text_and_refuses_a_list_it_did_not_see() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("start.toml");
        let text = "# mine\nfavorites = ['a.desktop'] # first\n\n[later]\nkey = 1\n";
        fs::write(&path, text).unwrap();
        assert_eq!(save(&path, None, &ids(&["b"])), Err(CONFLICT));
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        save(&path, Some(&ids(&["a"])), &ids(&["a", "b"])).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text.replace("['a.desktop']", "[\"a.desktop\", \"b.desktop\"]")
        );
        // Without the key, the list must not end up inside the table.
        fs::write(&path, "[later]\nkey = 1\n").unwrap();
        save(&path, None, &ids(&["c"])).unwrap();
        assert_eq!(load(&path), Ok(Some(ids(&["c"]))));
    }

    #[test]
    fn a_broken_list_is_reported_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("start.toml");
        for text in [
            "favorites = 'kate.desktop'",
            "favorites = ['../kate.desktop']",
            "favorites = ['kate.desktop', 'kate.desktop']",
            "favorites = [",
        ] {
            fs::write(&path, text).unwrap();
            assert!(load(&path).is_err(), "{text}");
            assert!(save(&path, None, &ids(&["kate"])).is_err(), "{text}");
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        let many: Vec<_> = (0..=MOST).map(|i| format!("{i}.desktop")).collect();
        fs::remove_file(&path).unwrap();
        assert!(save(&path, None, &many).is_err());
        assert!(!path.exists());
    }
}
