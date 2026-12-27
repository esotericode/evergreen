// SPDX-License-Identifier: GPL-3.0-or-later
//! Lists the user makes by pointing at things. They live beside settings.toml,
//! because an older release rejects that whole file, timers included, over one
//! new key.
use crate::{
    CONFLICT, LIMIT, SYNC_FAILED, WRITE_FAILED, append, desktop_id, lock_directory, publish, quote,
    source, stage_text,
};
use std::{
    collections::HashMap,
    ops::Range,
    path::{Path, PathBuf},
};

pub struct List {
    file: &'static str,
    key: &'static str,
    pub most: usize,
    valid: fn(&str) -> bool,
    invalid: &'static str,
}

/// The applications kept in Start. Far above what fits on a screen, and still
/// quick to lay out.
pub static FAVORITES: List = List {
    file: "start.toml",
    key: "favorites",
    most: 32,
    valid: desktop_id,
    invalid: "Invalid start.toml",
};

/// The tray icons that stay behind the arrow, by program and name.
pub static HIDDEN_ICONS: List = List {
    file: "tray.toml",
    key: "hidden",
    most: 64,
    valid: icon_name,
    invalid: "Invalid tray.toml",
};

/// Programs that would start at login, switched off for this desktop only.
/// Hiding them in the autostart folder would switch them off in others too.
pub static STARTUP_OFF: List = List {
    file: "startup.toml",
    key: "off",
    most: 128,
    valid: desktop_id,
    invalid: "Invalid startup.toml",
};

/// Applications that the user wants to start at login.
pub static STARTUP_APPS: List = List {
    file: "startup.toml",
    key: "apps",
    most: 32,
    valid: desktop_id,
    invalid: "Invalid startup.toml",
};

/// Whether a tray icon can be recognized by this name later on.
pub fn icon_name(name: &str) -> bool {
    (1..=256).contains(&name.len()) && !name.chars().any(char::is_control)
}

/// Names, and where they stand in the text.
type Found = Option<(Range<usize>, Vec<String>)>;

impl List {
    pub fn path(&self) -> Option<PathBuf> {
        crate::path().map(|path| path.with_file_name(self.file))
    }

    // Keep keys from a newer release in place instead of refusing the file.
    fn parse(&self, text: &str) -> Result<Found, &'static str> {
        let mut file: HashMap<String, toml::Spanned<toml::Value>> =
            toml::from_str(text).map_err(|_| self.invalid)?;
        let Some(value) = file.remove(self.key) else {
            return Ok(None);
        };
        let place = value.span();
        let names: Vec<String> = value.into_inner().try_into().map_err(|_| self.invalid)?;
        let repeated = (1..names.len()).any(|i| names[..i].contains(&names[i]));
        if names.len() > self.most || repeated || names.iter().any(|name| !(self.valid)(name)) {
            return Err(self.invalid);
        }
        Ok(Some((place, names)))
    }

    /// `None` means that the user has not chosen anything yet, which is
    /// different from having removed it all.
    pub fn load(&self, path: &Path) -> Result<Option<Vec<String>>, &'static str> {
        let Some(text) = source(path, false)? else {
            return Ok(None);
        };
        Ok(self.parse(&text)?.map(|(_, names)| names))
    }

    /// Replace the list only if the file still holds the one on screen.
    pub fn save(
        &self,
        path: &Path,
        expected: Option<&[String]>,
        next: &[String],
    ) -> Result<(), &'static str> {
        update(path, |text| self.replace(text, expected, next))
    }

    fn replace(
        &self,
        text: &mut String,
        expected: Option<&[String]>,
        next: &[String],
    ) -> Result<(), &'static str> {
        let old = self.parse(text)?;
        if old.as_ref().map(|(_, names)| names.as_slice()) != expected {
            return Err(CONFLICT);
        }
        let list = next.iter().map(|name| quote(name)).collect::<Vec<_>>();
        let list = format!("[{}]", list.join(", "));
        if let Some((place, _)) = old {
            text.replace_range(place, &list);
        } else {
            // A key after a table would belong to that table.
            let mut first = String::new();
            append(&mut first, self.key, &list, "\n");
            text.insert_str(0, &first);
        }
        let saved = self.parse(text)?;
        if saved.is_none_or(|(_, names)| names != next) {
            return Err(WRITE_FAILED);
        }
        Ok(())
    }
}

fn update(
    path: &Path,
    edit: impl FnOnce(&mut String) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let dir = path.parent().ok_or(WRITE_FAILED)?;
    let directory = lock_directory(dir)?;
    let original = source(path, true)?;
    let mut text = original.clone().unwrap_or_default();
    edit(&mut text)?;
    if text.len() as u64 > LIMIT {
        return Err(WRITE_FAILED);
    }
    publish(path, original.as_deref(), stage_text(dir, &text)?)?;
    directory.sync_all().map_err(|_| SYNC_FAILED)
}

/// Both startup choices describe one login. Read one version of the file and
/// publish one replacement, even if both lists changed in the same Apply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartupLists {
    pub off: Option<Vec<String>>,
    pub apps: Option<Vec<String>>,
}

impl StartupLists {
    pub fn read() -> Result<Self, &'static str> {
        let path = STARTUP_OFF.path().ok_or("Missing settings directory")?;
        let text = source(&path, false)?.unwrap_or_default();
        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self, &'static str> {
        Ok(Self {
            off: STARTUP_OFF.parse(text)?.map(|(_, names)| names),
            apps: STARTUP_APPS.parse(text)?.map(|(_, names)| names),
        })
    }

    pub fn write(&self, next: &Self) -> Result<(), &'static str> {
        let path = STARTUP_OFF.path().ok_or("Missing settings directory")?;
        self.write_at(&path, next)
    }

    fn write_at(&self, path: &Path, next: &Self) -> Result<(), &'static str> {
        update(path, |text| {
            if Self::parse(text)? != *self {
                return Err(CONFLICT);
            }
            for (list, old, new) in [
                (&STARTUP_OFF, &self.off, &next.off),
                (&STARTUP_APPS, &self.apps, &next.apps),
            ] {
                if new != old {
                    list.replace(text, old.as_deref(), new.as_deref().ok_or(WRITE_FAILED)?)?;
                }
            }
            if Self::parse(text)? != *next {
                return Err(WRITE_FAILED);
            }
            Ok(())
        })
    }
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
        assert_eq!(FAVORITES.load(&path), Ok(None));
        FAVORITES.save(&path, None, &ids(&["kate"])).unwrap();
        assert_eq!(FAVORITES.load(&path), Ok(Some(ids(&["kate"]))));
        FAVORITES.save(&path, Some(&ids(&["kate"])), &[]).unwrap();
        assert_eq!(FAVORITES.load(&path), Ok(Some(vec![])));
    }

    #[test]
    fn a_save_keeps_other_text_and_refuses_a_list_it_did_not_see() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("start.toml");
        let text = "# mine\nfavorites = ['a.desktop'] # first\n\n[later]\nkey = 1\n";
        fs::write(&path, text).unwrap();
        assert_eq!(FAVORITES.save(&path, None, &ids(&["b"])), Err(CONFLICT));
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        FAVORITES
            .save(&path, Some(&ids(&["a"])), &ids(&["a", "b"]))
            .unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text.replace("['a.desktop']", "[\"a.desktop\", \"b.desktop\"]")
        );
        // Without the key, the list must not end up inside the table.
        fs::write(&path, "[later]\nkey = 1\n").unwrap();
        FAVORITES.save(&path, None, &ids(&["c"])).unwrap();
        assert_eq!(FAVORITES.load(&path), Ok(Some(ids(&["c"]))));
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
            assert!(FAVORITES.load(&path).is_err(), "{text}");
            assert!(
                FAVORITES.save(&path, None, &ids(&["kate"])).is_err(),
                "{text}"
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        let many: Vec<_> = (0..=FAVORITES.most)
            .map(|i| format!("{i}.desktop"))
            .collect();
        fs::remove_file(&path).unwrap();
        assert!(FAVORITES.save(&path, None, &many).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn startup_keeps_two_lists_in_one_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("startup.toml");
        STARTUP_OFF.save(&path, None, &ids(&["a"])).unwrap();
        STARTUP_APPS.save(&path, None, &ids(&["b", "c"])).unwrap();
        STARTUP_OFF.save(&path, Some(&ids(&["a"])), &[]).unwrap();
        assert_eq!(STARTUP_OFF.load(&path), Ok(Some(vec![])));
        assert_eq!(STARTUP_APPS.load(&path), Ok(Some(ids(&["b", "c"]))));
    }

    #[test]
    fn icon_names_can_hold_anything_an_application_says() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tray.toml");
        let names = ["Chat App/chrome_status_icon_1", "a\"b\\c/ü", "x"].map(String::from);
        HIDDEN_ICONS.save(&path, None, &names).unwrap();
        assert_eq!(HIDDEN_ICONS.load(&path), Ok(Some(names.to_vec())));
        let bad = [String::from("two\nlines")];
        assert!(HIDDEN_ICONS.save(&path, Some(&names), &bad).is_err());
        assert_eq!(HIDDEN_ICONS.load(&path), Ok(Some(names.to_vec())));
    }

    #[test]
    fn startup_saves_both_choices_or_neither() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("startup.toml");
        let text = "# keep\noff = []\napps = []\n[later]\nextra = true\n";
        std::fs::write(&path, text).unwrap();
        let old = StartupLists {
            off: Some(vec![]),
            apps: Some(vec![]),
        };
        let mut next = StartupLists {
            off: Some(vec!["tray.desktop".into()]),
            apps: Some((0..33).map(|i| format!("{i}.desktop")).collect()),
        };
        assert!(old.write_at(&path, &next).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        next.apps = Some(vec!["mail.desktop".into()]);
        let changed = text.replace("apps = []", "apps = ['other.desktop']");
        std::fs::write(&path, &changed).unwrap();
        assert!(old.write_at(&path, &next).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), changed);
        std::fs::write(&path, text).unwrap();
        old.write_at(&path, &next).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.starts_with("# keep\n") && saved.ends_with("[later]\nextra = true\n"));
        assert_eq!(STARTUP_OFF.load(&path).unwrap(), next.off);
        assert_eq!(STARTUP_APPS.load(&path).unwrap(), next.apps);
    }
}
