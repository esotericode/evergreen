// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::{fs, io::Read, os::unix::fs::symlink};

const BROWSER: &str = "[Desktop Entry]\nName=Browser\nType=Application\nExec=/bin/true %U\n\
    Categories=Network;WebBrowser;\nMimeType=x-scheme-handler/http;x-scheme-handler/https;\n";
const SPLIT: &str = "[Default Applications]\nx-scheme-handler/http=first.desktop;\n\
    x-scheme-handler/https=second.desktop;\n";

struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Self {
        let home = Self(tempfile::tempdir().unwrap());
        fs::create_dir(home.apps()).unwrap();
        for name in ["first", "second"] {
            fs::write(home.apps().join(format!("{name}.desktop")), BROWSER).unwrap();
        }
        home
    }

    fn apps(&self) -> PathBuf {
        self.0.path().join("applications")
    }

    fn config(&self) -> PathBuf {
        self.0.path().join("mimeapps.list")
    }

    fn read(&self) -> WebLinks {
        WebLinks::read_at(self.0.path().into(), "Evergreen:Other".into()).unwrap()
    }

    fn apply(&self, old: &WebLinks, choice: &str) -> Result<WebLinks> {
        old.apply_from(Some(choice), std::iter::once(self.apps()))
    }

    fn text(&self) -> String {
        fs::read_to_string(self.config()).unwrap()
    }
}

#[test]
fn read_never_writes_and_first_save_sets_both_schemes() {
    let home = Home::new();
    assert_eq!(home.read().configured(), [None; 2]);
    assert!(!home.config().exists());
    let first = home.apply(&home.read(), "first.desktop").unwrap();
    assert_eq!(first.configured(), [Some("first.desktop"); 2]);
    assert_eq!(home.text(), SPLIT.replace("second", "first"));

    fs::write(home.config(), SPLIT).unwrap();
    let split = home.read();
    assert_eq!(
        split.configured(),
        [Some("first.desktop"), Some("second.desktop")]
    );
    assert_eq!(home.text(), SPLIT);
    // A reader holding the original inode still sees the entire old pair.
    let mut prior = fs::File::open(home.config()).unwrap();
    home.apply(&split, "second.desktop").unwrap();
    let mut old = String::new();
    prior.read_to_string(&mut old).unwrap();
    assert_eq!(old, SPLIT);
    assert_eq!(home.text(), SPLIT.replace("first", "second"));
}

#[test]
fn preserves_other_sections_comments_line_endings_and_fallbacks() {
    let home = Home::new();
    let original = "# Test 🌲\r\n[Added Associations]\r\nx-scheme-handler/http=old.desktop;\r\n\
        [Default Applications]\r\nx-scheme-handler/https=first.desktop;second.desktop;spare.desktop;\r\n\
        text/html=local.desktop;\r\n# independent lists\r\nx-scheme-handler/http=first.desktop;backup.desktop\r\n\
        [Removed Associations]\r\nx-scheme-handler/https=unused.desktop;";
    fs::write(home.config(), original).unwrap();
    let next = home.apply(&home.read(), "second.desktop").unwrap();
    assert_eq!(
        home.text(),
        original
            .replace("first.desktop;second", "second.desktop;first")
            .replace("first.desktop;backup", "second.desktop;backup")
    );
    home.apply(&next, "first.desktop").unwrap();
    assert_eq!(home.text(), original);
}

#[test]
fn inserts_absent_keys_in_the_correct_group() {
    for input in [
        "# preamble",
        "[Default Applications]",
        "[Added Associations]\nx-scheme-handler/http=elsewhere.desktop;",
        "[Default Applications]\nx-scheme-handler/https=other.desktop\n[Added Associations]\n",
        "[Default Applications]\nx-scheme-handler/http=\n[Removed Associations]\r\n",
    ] {
        let home = Home::new();
        fs::write(home.config(), input).unwrap();
        let new = home.apply(&home.read(), "first.desktop").unwrap();
        assert_eq!(new.configured(), [Some("first.desktop"); 2]);
        assert_eq!(home.text().matches(DEFAULTS).count(), 1);
    }
}

#[test]
fn merges_unrelated_edits_but_rejects_changes_to_either_list() {
    let home = Home::new();
    fs::write(home.config(), SPLIT).unwrap();
    let old = home.read();
    let extra = format!("{SPLIT}text/html=local.desktop;\n");
    fs::write(home.config(), &extra).unwrap();
    home.apply(&old, "second.desktop").unwrap();
    assert_eq!(home.text(), extra.replace("first", "second"));
    for key in ["first", "second"] {
        let changed = SPLIT.replace(
            &format!("{key}.desktop;"),
            &format!("{key}.desktop;other.desktop;"),
        );
        fs::write(home.config(), &changed).unwrap();
        assert_eq!(home.apply(&old, "first.desktop"), Err(CONFLICT));
        assert_eq!(home.text(), changed);
    }
}

#[test]
fn rejects_overrides_removals_and_disappearing_browsers() {
    let home = Home::new();
    fs::write(home.config(), SPLIT).unwrap();
    let old = home.read();
    for desktop in ["evergreen", "other"] {
        let scoped = home.0.path().join(format!("{desktop}-mimeapps.list"));
        fs::write(
            &scoped,
            "[Default Applications]\nx-scheme-handler/https=first.desktop;",
        )
        .unwrap();
        assert_eq!(home.apply(&old, "second.desktop"), Err(OVERRIDE));
        assert_eq!(home.text(), SPLIT);
        fs::remove_file(scoped).unwrap();
    }
    let excluded = format!("{SPLIT}[Removed Associations]\nx-scheme-handler/http=second.desktop;");
    fs::write(home.config(), &excluded).unwrap();
    assert!(home.apply(&old, "second.desktop").is_err());
    assert_eq!(home.text(), excluded);
    fs::remove_file(home.apps().join("first.desktop")).unwrap();
    assert_eq!(home.read().configured()[0], Some("first.desktop"));
    assert_eq!(home.apply(&old, "first.desktop"), Err(UNAVAILABLE));
    assert_eq!(home.text(), excluded);
}

#[test]
fn ambiguous_or_unwritable_files_are_left_alone() {
    let home = Home::new();
    let old = home.read();
    for broken in [
        "not a key".into(),
        format!("{SPLIT}{SPLIT}"),
        format!("{SPLIT}x-scheme-handler/http=extra.desktop;"),
        format!("{SPLIT}x-scheme-handler/https = extra.desktop;"),
        format!("{SPLIT}\0"),
        "#".repeat(LIMIT as usize + 1),
    ] {
        fs::write(home.config(), &broken).unwrap();
        assert!(home.apply(&old, "first.desktop").is_err());
        assert_eq!(home.text(), broken);
    }
    fs::remove_file(home.config()).unwrap();
    let target = home.0.path().join("external");
    fs::write(&target, SPLIT).unwrap();
    symlink(&target, home.config()).unwrap();
    assert!(home.apply(&home.read(), "second.desktop").is_err());
    assert!(home.config().is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), SPLIT);
    fs::remove_file(home.config()).unwrap();
    fs::hard_link(&target, home.config()).unwrap();
    assert!(home.apply(&home.read(), "second.desktop").is_err());
    fs::remove_file(target).unwrap();
    let mut mode = fs::metadata(home.config()).unwrap().permissions();
    mode.set_readonly(true);
    fs::set_permissions(home.config(), mode).unwrap();
    assert!(home.apply(&home.read(), "second.desktop").is_err());
    assert_eq!(home.text(), SPLIT);
}

#[test]
fn picker_and_save_agree_on_usable_browsers() {
    let home = Home::new();
    for (name, contents) in [
        ("chat", BROWSER.replace("WebBrowser;", "Chat;")),
        ("partial", BROWSER.replace("x-scheme-handler/http;", "")),
        ("file", BROWSER.replace("%U", "%f")),
        ("alias", format!("{BROWSER}NoDisplay=true\n")),
        ("absent", format!("{BROWSER}TryExec=/nonexistent/browser\n")),
        ("unsafe;other", BROWSER.into()),
    ] {
        let id = format!("{name}.desktop");
        fs::write(home.apps().join(&id), contents).unwrap();
        assert_eq!(home.apply(&home.read(), &id), Err(UNAVAILABLE));
    }
    fs::write(
        home.apps().join("second.desktop"),
        BROWSER.replace("%U", "%u"),
    )
    .unwrap();
    let choices = desktop::choices(std::iter::once(home.apps()), None);
    assert_eq!(
        choices
            .browsers
            .iter()
            .map(|app| app.id.as_str())
            .collect::<Vec<_>>(),
        ["first.desktop", "second.desktop"]
    );
    assert!(!home.config().exists());
}

#[test]
fn automatic_removes_only_the_target_keys_and_preserves_manual_lists() {
    let home = Home::new();
    let keep = "# preserved\r\n[Default Applications]\r\ntext/html=first.desktop;\r\n# end\r\n";
    fs::write(home.config(), keep).unwrap();
    let links = home.apply(&home.read(), "first.desktop").unwrap();
    assert!(links.can_reset());
    let reset = links.apply(None).unwrap();
    assert_eq!(reset.configured(), [None, None]);
    assert_eq!(home.text(), keep);

    let manual = format!("{DEFAULTS}\nx-scheme-handler/https=first.desktop;second.desktop;");
    fs::write(home.config(), &manual).unwrap();
    let links = home.read();
    assert!(!links.can_reset());
    assert!(links.apply(None).is_err());
    assert_eq!(home.text(), manual);
}
