// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use SessionAction::*;
use std::{fs, path::Path};

fn put(root: &Path, id: &str, name: &str) {
    fs::write(
        root.join(format!("{id}.desktop")),
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec=/bin/true %U\n"),
    )
    .unwrap();
}

fn read(root: &Path) -> Arc<Catalog> {
    Arc::new(Catalog::read(std::iter::once(root.to_owned()), None))
}

/// A small desktop: three applications on the taskbar, some everyday ones
/// and a few tools whose names get in the way.
fn desktop() -> Catalog {
    let dir = tempfile::tempdir().unwrap();
    for (id, name, role, categories) in [
        (
            "alacritty",
            "Alacritty",
            "Terminal",
            "System;TerminalEmulator;",
        ),
        ("ark", "Ark", "Archiving Tool", "Utility;Archiving;"),
        ("dolphin", "Dolphin", "File Manager", "System;FileManager;"),
        (
            "filelight",
            "Filelight",
            "Disk Usage Statistics",
            "Utility;",
        ),
        ("firefox", "Firefox", "Web Browser", "Network;WebBrowser;"),
        ("gwenview", "Gwenview", "Image Viewer", "Graphics;Viewer;"),
        (
            "haruna",
            "Haruna",
            "Media Player",
            "AudioVideo;Player;Video;",
        ),
        (
            "kate",
            "Kate",
            "Advanced Text Editor",
            "Development;TextEditor;",
        ),
        (
            "kcalc",
            "KCalc",
            "Scientific Calculator",
            "Utility;Calculator;",
        ),
        ("konsole", "Konsole", "Terminal", "System;TerminalEmulator;"),
        ("kwrite", "KWrite", "Text Editor", "Utility;TextEditor;"),
        ("lstopo", "Hardware Locality lstopo", "", "System;Monitor;"),
        (
            "mixer",
            "Volume Control",
            "Volume Control",
            "AudioVideo;Mixer;",
        ),
        ("monitor", "System Monitor", "System Monitor", "System;"),
        (
            "mpv",
            "mpv Media Player",
            "",
            "AudioVideo;Audio;Video;Player;",
        ),
        (
            "remote",
            "Remote Viewer",
            "Remote desktop viewer",
            "Network;",
        ),
        ("snapper", "Limine-snapper-restore", "", "Utility;"),
    ] {
        put(
            dir.path(),
            id,
            &format!("{name}\nGenericName={role}\nCategories={categories}"),
        );
    }
    let mut catalog = Catalog::read(std::iter::once(dir.path().to_owned()), None);
    catalog.quick_launch = ["dolphin.desktop", "firefox.desktop", "@terminal"]
        .map(String::from)
        .into();
    catalog
}

fn menu() -> Launcher {
    let mut menu = Launcher::new(true);
    let _ = menu.refresh(Arc::new(desktop()));
    menu.open(false, Some(false), Some(Workspace::One), true);
    menu
}

fn chosen(menu: &Launcher) -> Option<String> {
    menu.choice().map(|item| item.label().to_owned())
}

fn press(menu: &mut Launcher, keys: &[Named]) -> Option<String> {
    for &key in keys {
        let _ = menu.navigate(key);
    }
    chosen(menu)
}

fn names(items: &[Entry]) -> Vec<&str> {
    items.iter().map(Entry::label).collect()
}

#[test]
fn whole_rows_fit_every_usable_height() {
    for (width, height, expected) in [
        (1280, 676, (528, 456)),
        // 1080p at 200 percent.
        (960, 496, (528, 456)),
        (960, 468, (528, 456)),
        (960, 467, (528, 420)),
        (640, 316, (528, 276)),
        (500, 316, (488, 276)),
        (640, 288, (528, 276)),
        (640, 287, (528, 240)),
        (640, 256, (528, 240)),
    ] {
        let layout = Layout::new(width, height);
        assert_eq!(
            (layout.width, layout.height()),
            expected,
            "{width}x{height}"
        );
        assert!(layout.height() + 12 <= height);
    }
}

#[test]
fn everyday_words_find_what_people_mean() {
    let mut menu = menu();
    for (query, expected) in [
        ("te", "Alacritty"),
        ("term", "Alacritty"),
        ("fil", "Dolphin"),
        ("files", "Dolphin"),
        ("file manager", "Dolphin"),
        ("filel", "Filelight"),
        ("photo", "Gwenview"),
        ("video", "Haruna"),
        ("video player", "Haruna"),
        ("music", "mpv Media Player"),
        ("sound", "Volume Control"),
        ("web", "Firefox"),
        ("BROWSER", "Firefox"),
        ("calc", "KCalc"),
        ("k", "Kate"),
        ("kw", "KWrite"),
        ("task manager", "System Monitor"),
        ("text editor", "Kate"),
        ("snap", "Limine-snapper-restore"),
        ("desktop", "Show desktop"),
        ("workspace", "Switch to workspace 2"),
        ("power", "Power"),
        ("lo", "Lock screen"),
        ("lock", "Lock screen"),
    ] {
        let _ = menu.edit(query.into());
        assert_eq!(chosen(&menu).as_deref(), Some(expected), "{query}");
    }
    // Letters inside a word count only when nothing else matches.
    let _ = menu.edit("t".into());
    assert!(!names(&menu.entries).contains(&"Firefox"));
    let _ = menu.edit("late".into());
    assert!(menu.entries.is_empty());
    let _ = menu.edit("write".into());
    assert_eq!(chosen(&menu).as_deref(), Some("KWrite"));
}

#[test]
fn part_of_a_session_action_never_arms_it() {
    let mut menu = menu();
    for item in menu.session() {
        for name in item.names() {
            for end in 1..name.len() {
                let part = &name[..end];
                // Forward, and with Backspace from the full name.
                for from in ["", name.as_str()] {
                    let _ = menu.edit(from.into());
                    let _ = menu.edit(part.into());
                    let other = menu.session().iter().any(|e| e.names().any(|n| n == part));
                    assert!(
                        other || !matches!(menu.choice(), Some(Entry::Session(_))),
                        "{part} from {from}"
                    );
                    // Applications come first, whatever they match.
                    let first = menu
                        .entries
                        .iter()
                        .position(|e| matches!(e, Entry::Session(_)));
                    let last = menu
                        .entries
                        .iter()
                        .rposition(|e| matches!(e, Entry::App(_)));
                    assert!(other || first > last, "{part}");
                }
            }
            let _ = menu.edit(format!(" {} ", name.to_uppercase()));
            assert_eq!(menu.choice(), Some(item.clone()), "{name}");
        }
    }
    // On its own it waits for one more key.
    let _ = menu.edit("shut".into());
    assert_eq!(menu.entries, [Entry::Session(ShutDown)]);
    assert_eq!(menu.choice(), None);
    assert_eq!(press(&mut menu, &[Named::ArrowUp]), None);
    assert_eq!(
        press(&mut menu, &[Named::ArrowDown]).as_deref(),
        Some("Shut down")
    );
}

#[test]
fn no_single_key_leads_from_the_best_match_to_a_session_action() {
    let mut menu = menu();
    for query in ["s", "d", "r", "t", "p", "l", "o", "re"] {
        for key in [Named::ArrowUp, Named::PageDown, Named::PageUp, Named::End] {
            let _ = menu.edit(query.into());
            let _ = menu.navigate(key);
            assert!(
                !matches!(menu.choice(), Some(Entry::Session(_))),
                "{query} {key:?}"
            );
        }
        let _ = menu.edit(query.into());
        let _ = menu.tab(true);
        assert!(!matches!(menu.choice(), Some(Entry::Session(_))), "{query}");
    }
}

#[test]
fn an_application_named_like_a_session_action_goes_first() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "sleep", "Sleep");
    let mut menu = Launcher::new(true);
    let _ = menu.refresh(read(dir.path()));
    menu.open(false, None, None, false);
    let _ = menu.edit("sleep".into());
    assert!(matches!(
        &menu.entries[..],
        [Entry::App(_), Entry::Session(Sleep)]
    ));
    assert!(matches!(menu.choice(), Some(Entry::App(_))));
}

#[test]
fn only_a_supervised_locker_offers_lock() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "clock", "Clock");
    put(dir.path(), "duplicate", "Lock Screen");
    let mut menu = Launcher::default();
    let _ = menu.refresh(read(dir.path()));
    for (standalone, lock) in [(true, false), (true, true), (false, false)] {
        menu.open(standalone, None, None, lock);
        assert!(!menu.offers(&Entry::Lock));
        let _ = menu.edit("lock".into());
        assert!(!menu.entries.contains(&Entry::Lock));
    }
    menu.open(false, None, None, true);
    for query in ["lock", " LOCK screen "] {
        let _ = menu.edit(query.into());
        assert_eq!(menu.choice(), Some(Entry::Lock));
        let count = menu.entries.iter().filter(|e| **e == Entry::Lock).count();
        assert_eq!(count, 1);
        // The namesake stays one row away.
        assert_eq!(
            press(&mut menu, &[Named::ArrowDown]).as_deref(),
            Some("Lock Screen")
        );
    }
}

#[test]
fn power_opens_with_nothing_chosen_and_only_what_works() {
    let mut menu = Launcher::default();
    menu.open(true, None, None, false);
    assert!(menu.offers(&Entry::Exit) && !menu.offers(&Entry::Power));
    let _ = menu.edit("sign out".into());
    assert!(menu.entries.is_empty());
    let all = [Sleep, SignOut, Restart, ShutDown].map(Entry::Session);
    for (power, expected) in [(false, &all[1..2]), (true, &all[..])] {
        menu.power = power;
        menu.open(false, None, None, false);
        assert!(!all.iter().any(|item| menu.offers(item)));
        let _ = menu.navigate(Named::ArrowUp);
        assert_eq!(menu.choice(), Some(Entry::Power));
        menu.toggle_power();
        assert_eq!(menu.session(), expected);
        assert!(expected.iter().all(|item| menu.offers(item)));
        // A second Enter on the way in must not reach an action.
        assert_eq!(menu.choice(), None);
        let _ = menu.navigate(Named::ArrowUp);
        assert_eq!(menu.choice().as_ref(), expected.last());
        let _ = menu.navigate(Named::ArrowDown);
        assert_eq!(menu.choice().as_ref(), expected.last());
        menu.toggle_power();
        assert_eq!(menu.choice(), Some(Entry::Power));
        menu.toggle_power();
        let _ = menu.edit("s".into());
        assert!(!menu.power_open);
    }
}

#[test]
fn the_second_click_of_a_slipped_double_click_reaches_no_action() {
    let mut menu = menu();
    let action = Entry::Session(ShutDown);
    menu.toggle_power();
    menu.press(action.clone());
    assert!(!menu.release(&action));
    menu.opened = Instant::now().checked_sub(DOUBLE_CLICK);
    menu.press(action.clone());
    assert!(menu.release(&action));
    // Sliding off before the button comes up cancels it.
    menu.press(action.clone());
    menu.point(action.clone(), false);
    assert!(!menu.release(&action));
}

#[test]
fn arrows_walk_the_card_and_cross_at_the_same_height() {
    use Named::*;
    let mut menu = menu();
    assert_eq!(
        names(&menu.starred()),
        ["Kate", "Gwenview", "Haruna", "KCalc", "System Monitor"]
    );
    assert_eq!(press(&mut menu, &[ArrowDown]).as_deref(), Some("Kate"));
    assert_eq!(press(&mut menu, &[ArrowUp]).as_deref(), Some("Kate"));
    assert_eq!(press(&mut menu, &[ArrowDown]).as_deref(), Some("Gwenview"));
    assert!(matches!(menu.choice(), Some(Entry::Favorite(_))));
    // The second row on the other side, and back.
    assert_eq!(press(&mut menu, &[ArrowRight]).as_deref(), Some("Ark"));
    assert_eq!(press(&mut menu, &[ArrowLeft]).as_deref(), Some("Gwenview"));
    // The same application in the list is another row.
    let kate = press(&mut menu, &[ArrowRight, Home, ArrowDown]);
    assert_eq!(kate.as_deref(), Some("Ark"));
    // Below the favorites the last of them is the nearest.
    let near = press(
        &mut menu,
        &[ArrowDown, ArrowDown, ArrowDown, ArrowDown, ArrowDown],
    );
    assert_eq!(near.as_deref(), Some("Hardware Locality lstopo"));
    assert_eq!(
        press(&mut menu, &[ArrowLeft]).as_deref(),
        Some("System Monitor")
    );
    menu.close();
    assert_eq!(press(&mut menu, &[ArrowUp]).as_deref(), Some("Power"));
    assert_eq!(
        press(&mut menu, &[ArrowRight]).as_deref(),
        Some("Lock screen")
    );
    assert_eq!(
        press(&mut menu, &[ArrowDown]).as_deref(),
        Some("Lock screen")
    );
    assert_eq!(press(&mut menu, &[ArrowLeft]).as_deref(), Some("Power"));
    assert_eq!(
        press(&mut menu, &[ArrowRight, ArrowRight]).as_deref(),
        Some("KCalc")
    );
    menu.close();
    let _ = menu.tab(false);
    assert_eq!(chosen(&menu).as_deref(), Some("Alacritty"));
    let _ = menu.tab(false);
    assert!(matches!(menu.choice(), Some(Entry::Favorite(_))));
    // Every key does something harmless without favorites or applications.
    let mut empty = Launcher::new(true);
    empty.open(false, None, None, false);
    for key in [
        ArrowDown, ArrowUp, ArrowLeft, ArrowRight, Home, End, PageDown, PageUp,
    ] {
        empty.close();
        let _ = empty.navigate(key);
        assert!(
            matches!(empty.choice(), None | Some(Entry::Power)),
            "{key:?}"
        );
        let _ = empty.tab(false);
    }
}

#[test]
fn text_keeps_the_horizontal_arrows_and_tab_walks_the_results() {
    let mut menu = menu();
    let _ = menu.edit("te".into());
    for key in [Named::ArrowLeft, Named::ArrowRight, Named::Home, Named::End] {
        assert_eq!(press(&mut menu, &[key]).as_deref(), Some("Alacritty"));
    }
    let _ = menu.tab(false);
    assert_eq!(chosen(&menu).as_deref(), Some("Kate"));
    let _ = menu.tab(true);
    assert_eq!(chosen(&menu).as_deref(), Some("Alacritty"));
}

#[test]
fn a_star_adds_at_the_end_and_a_removed_favorite_leaves_at_once() {
    let mut menu = menu();
    let find = |menu: &Launcher, id: &str| {
        let id = format!("{id}.desktop");
        menu.catalog
            .apps
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .unwrap()
    };
    let (ark, gwenview) = (find(&menu, "ark"), find(&menu, "gwenview"));
    let before = names(&menu.starred()).join(",");
    let _ = menu.star(&ark);
    assert_eq!(names(&menu.starred()).join(","), format!("{before},Ark"));
    let _ = menu.star(&gwenview);
    let without = ["Kate", "Haruna", "KCalc", "System Monitor", "Ark"];
    assert_eq!(names(&menu.starred()), without);
    // Its star in the list brings it back to its old place.
    let _ = menu.star(&gwenview);
    assert_eq!(names(&menu.starred())[1], "Gwenview");
    let _ = menu.star(&gwenview);
    menu.close();
    assert_eq!(names(&menu.starred()), without);
    // After closing it is new again.
    let _ = menu.star(&gwenview);
    assert_eq!(names(&menu.starred())[5], "Gwenview");
    // It is still in the list, once.
    assert_eq!(menu.entries.len(), menu.catalog.apps.len());
}

#[test]
fn removing_favorites_with_the_keyboard_goes_on_with_the_next_one() {
    let mut menu = menu();
    let _ = press(&mut menu, &[Named::ArrowDown, Named::ArrowDown]);
    for next in ["Haruna", "KCalc", "System Monitor", "Kate"] {
        let _ = menu.star_selected();
        assert_eq!(chosen(&menu).as_deref(), Some(next));
        assert!(matches!(menu.choice(), Some(Entry::Favorite(_))));
    }
    let _ = menu.star_selected();
    assert!(menu.starred().is_empty() && menu.choice().is_none());
}

#[test]
fn a_double_click_on_a_star_removes_one_favorite() {
    let mut menu = menu();
    let [first, second] = [0, 1].map(|i| menu.starred()[i].clone());
    let star = |entry: &Entry| Entry::Star(entry.app().unwrap().clone(), true);
    menu.point(first.clone(), true);
    menu.point(star(&first), true);
    let _ = menu.star(&first.app().unwrap().clone());
    assert_eq!((&menu.hover, &menu.star), (&None, &None));
    // The next row is under the pointer now, with a star of its own.
    for item in [star(&second), second.clone()] {
        menu.point(item.clone(), true);
        menu.press(item.clone());
        assert!(!menu.release(&item));
    }
    menu.removed = Instant::now().checked_sub(DOUBLE_CLICK);
    menu.press(star(&second));
    assert!(menu.release(&star(&second)));
    // The list beside the card does not move, so its stars work right away.
    let _ = menu.star(&second.app().unwrap().clone());
    let listed = Entry::Star(second.app().unwrap().clone(), false);
    menu.press(listed.clone());
    assert!(menu.release(&listed));
}

#[test]
fn saving_a_star_moves_nothing_under_the_pointer() {
    let mut menu = menu();
    let _ = menu.edit("te".into());
    let editor = menu
        .entries
        .iter()
        .find(|item| item.label() == "KWrite")
        .cloned()
        .unwrap();
    let app = editor.app().cloned().unwrap();
    let star = Entry::Star(app.clone(), false);
    let rows = menu.entries.clone();
    menu.point(editor.clone(), true);
    menu.point(star.clone(), true);
    let _ = menu.star(&app);
    let _ = menu.favorites_saved(Ok(()));
    // The file changed, so a new catalog arrives. It ranks favorites higher.
    let old = &menu.catalog;
    let catalog = Catalog {
        apps: old.apps.clone(),
        terminal: old.terminal.clone(),
        quick_launch: old.quick_launch.clone(),
        favorites: Some(menu.favorites.ids().to_vec()),
        ..Catalog::default()
    };
    let _ = menu.refresh(Arc::new(catalog));
    assert_eq!(menu.entries, rows);
    assert_eq!(
        (&menu.hover, &menu.star),
        (&Some(editor), &Some(star.clone()))
    );
    menu.press(star.clone());
    assert!(menu.release(&star));
    let _ = menu.star(&app);
    assert!(!menu.favorites.has(&app.id));
}

#[test]
fn an_edit_that_changes_nothing_does_nothing() {
    let mut menu = menu();
    let _ = press(&mut menu, &[Named::ArrowDown, Named::ArrowDown]);
    let _ = menu.edit(String::new());
    assert_eq!(chosen(&menu).as_deref(), Some("Gwenview"));
    menu.toggle_power();
    let _ = menu.edit(String::new());
    assert!(menu.power_open);
    let _ = menu.edit("te".into());
    let _ = menu.navigate(Named::ArrowDown);
    let second = chosen(&menu);
    let _ = menu.edit("te".into());
    assert_eq!(chosen(&menu), second);
}

#[test]
fn suggestions_change_only_while_start_is_closed() {
    let mut menu = menu();
    let before = names(&menu.starred()).join(",");
    let mut fewer = desktop();
    fewer.quick_launch[1] = "kate.desktop".into();
    let _ = menu.refresh(Arc::new(fewer));
    assert_eq!(names(&menu.starred()).join(","), before);
    menu.close();
    assert!(!names(&menu.starred()).contains(&"Kate"));
}

#[test]
fn a_save_that_fails_after_closing_is_reported_next_time() {
    let mut menu = menu();
    let ark = menu.catalog.apps[1].clone();
    let _ = menu.star(&ark);
    menu.close();
    let _ = menu.favorites_saved(Err("Could not save settings"));
    menu.open(false, None, None, false);
    assert!(menu.favorites.error.is_some());
    menu.close();
    menu.open(false, None, None, false);
    assert!(menu.favorites.error.is_none());
}

#[test]
fn settings_keeps_its_one_place() {
    let mut catalog = desktop();
    let id = crate::applications::SETTINGS;
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "evergreen-settings", "Settings");
    let settings = read(dir.path()).apps[0].clone();
    assert_eq!(settings.id, id);
    catalog.apps.push(settings.clone());
    catalog.favorites = Some(vec![id.into(), "kate.desktop".into()]);
    let mut menu = Launcher::new(true);
    let _ = menu.refresh(Arc::new(catalog));
    menu.open(false, None, None, false);
    assert_eq!(names(&menu.starred()), ["Kate"]);
    let _ = menu.star(&settings);
    assert!(menu.favorites.has(id) && menu.starred().len() == 1);
}

#[test]
fn an_old_scan_or_a_failed_save_never_leaves_a_wrong_star() {
    let mut menu = menu();
    let ark = menu.catalog.apps[1].clone();
    let _ = menu.star(&ark);
    let with = |list: Option<Vec<String>>| {
        let mut catalog = desktop();
        catalog.favorites = list;
        Arc::new(catalog)
    };
    // This scan began before the save. It must not take the star away.
    let _ = menu.refresh(with(None));
    assert!(menu.favorites.has(&ark.id));
    let _ = menu.favorites_saved(Ok(()));
    let _ = menu.refresh(with(None));
    assert!(menu.favorites.has(&ark.id));
    // An edit by hand counts.
    let _ = menu.refresh(with(Some(vec!["kate.desktop".into()])));
    assert_eq!(names(&menu.starred()), ["Kate"]);
    let _ = menu.star(&ark);
    let _ = menu.favorites_saved(Err("Could not save settings"));
    assert_eq!(names(&menu.starred()), ["Kate"]);
    assert_eq!(menu.favorites.error, Some("Could not save settings"));
    // A missing application leaves its place in the file alone.
    let _ = menu.refresh(with(Some(vec![
        "gone.desktop".into(),
        "ark.desktop".into(),
    ])));
    assert_eq!(names(&menu.starred()), ["Ark"]);
    assert!(menu.favorites.has("gone.desktop"));
    // An empty list is a choice too.
    let _ = menu.refresh(with(Some(vec![])));
    assert!(menu.starred().is_empty());
    assert_eq!(
        press(&mut menu, &[Named::ArrowDown]).as_deref(),
        Some("Alacritty")
    );
}

#[test]
fn application_subtitles_skip_duplicate_names_and_never_use_search_keywords() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "browser", "Browser\nGenericName=browser");
    put(
        dir.path(),
        "editor",
        "Editor\nGenericName=Text Editor\nKeywords=Files;",
    );
    put(dir.path(), "viewer", "Viewer\nKeywords=Photos;");
    let catalog = read(dir.path());
    let roles: Vec<_> = catalog
        .apps
        .iter()
        .map(|app| app.generic_name.as_deref())
        .collect();
    assert_eq!(roles, [None, Some("Text Editor"), None]);
}

#[test]
fn wallpaper_search_hands_off_to_an_application() {
    // A keyword can lead to Settings. Start owns neither the preference
    // nor a fallback editor when the application is unavailable.
    let mut panel = crate::Panel::new(crate::shell::channel().1, false, false);
    let _ = panel.launcher.refresh(Arc::default());
    let _ = panel.update(Message::OutputAdded(1, 720));
    let _ = panel.update(Message::Toggle);
    let id = panel.menu.popup.unwrap();
    let _ = panel.update(Message::Search(id, "wallpaper".into()));
    assert!(panel.launcher.entries.is_empty());
    let _ = panel.update(Message::Submit(id));
    assert_eq!(panel.menu.popup, Some(id));

    let dir = tempfile::tempdir().unwrap();
    put(
        dir.path(),
        "evergreen-settings",
        "Evergreen Settings\nKeywords=wallpaper;background;",
    );
    let catalog = read(dir.path());
    let settings = Entry::App(catalog.apps[0].clone());
    let _ = panel.launcher.refresh(catalog);
    // Installing an app must not arm a previous miss.
    assert_eq!(panel.launcher.choice(), None);
    let _ = panel.update(Message::Search(id, "background".into()));
    assert_eq!(panel.launcher.choice().as_ref(), Some(&settings));
    let _ = panel.update(Message::Search(id, "wallpaper".into()));
    assert_eq!(panel.launcher.entries, [settings]);
    // Leave the launch task unpolled. No external program runs here.
    let _launch = panel.update(Message::Submit(id));
    assert!(matches!(panel.launch, crate::Launch::Running));
    assert!(panel.menu.popup.is_none());
}

#[test]
fn escape_closes_power_then_the_search_then_start() {
    let mut panel = crate::Panel::new(crate::shell::channel().1, false, false);
    let _ = panel.update(Message::OutputAdded(1, 720));
    let _ = panel.update(Message::Toggle);
    let id = panel.menu.popup.unwrap();
    let _ = panel.update(Message::Search(id, "zzz".into()));
    // The pointer still reaches Power while a search is up.
    let _ = panel.update(Message::Activate(id, Entry::Power));
    assert!(panel.launcher.power_open && panel.launcher.query.is_empty());
    let _ = panel.update(Message::Submit(id));
    assert!(panel.launcher.power_open);
    let _ = panel.update(Message::Escape(id));
    assert!(!panel.launcher.power_open);
    let _ = panel.update(Message::Search(id, "zzz".into()));
    let _ = panel.update(Message::Escape(id));
    assert!(panel.launcher.query.is_empty() && panel.menu.popup == Some(id));
    let _ = panel.update(Message::Escape(id));
    assert!(panel.menu.popup.is_none());
}

#[test]
fn search_while_icons_are_pending() {
    let dir = tempfile::tempdir().unwrap();
    put(
        dir.path(),
        "garden",
        "Garden\nKeywords=Orchard;\nIcon=garden",
    );
    let catalog = read(dir.path());
    let app = catalog.apps[0].clone();
    let mut panel = crate::Panel::new(crate::shell::channel().1, true, false);
    let _ = panel.update(Message::OutputAdded(1, 720));
    // Leave the icon worker task pending until after the edits.
    let _pending = panel.update(Message::Catalog(catalog));
    let _ = panel.update(Message::Toggle);
    let id = panel.menu.popup.unwrap();
    dir.close().unwrap();

    // scripts/check-search traces this synchronous part of a menu edit.
    eprintln!("B12_FILTER_BEGIN");
    for query in ["ga", "garden", "orchard"] {
        let _ = panel.update(Message::Search(id, query.into()));
        assert_eq!(panel.launcher.choice(), Some(Entry::App(app.clone())));
        assert!(panel.launcher.icons.get(&app).is_none());
    }
    for query in ["garden.txt", "https://garden.invalid", "   "] {
        let _ = panel.update(Message::Search(id, query.into()));
        assert!(panel.launcher.entries.is_empty());
        assert_eq!(panel.launcher.choice(), None);
        let _ = panel.update(Message::Submit(id));
        assert_eq!(panel.menu.popup, Some(id));
    }
    let _ = panel.update(Message::Escape(id));
    assert!(panel.launcher.query.is_empty());
    let _ = panel.update(Message::Search(id, "garden".into()));
    eprintln!("B12_FILTER_END");

    let icon = iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]);
    let _ = panel.update(Message::Icons(vec![("garden".to_owned(), Some(icon))]));
    assert!(panel.launcher.icons.get(&app).is_some());
    assert_eq!(panel.launcher.choice(), Some(Entry::App(app)));
}

#[test]
fn filter_stays_within_menu_entries() {
    let mut menu = menu();
    for miss in ["notes.txt", "https://example.org", "; exit", "   "] {
        let _ = menu.edit(miss.into());
        let _ = menu.navigate(Named::ArrowDown);
        assert!(menu.entries.is_empty(), "{miss}");
        assert_eq!(menu.choice(), None);
    }
}

#[test]
fn typing_before_the_first_list_still_selects_the_match() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "app", "Calendar");
    let mut menu = Launcher::default();
    let _ = menu.edit("calendar".into());
    assert_eq!(menu.choice(), None);
    let _ = menu.refresh(read(dir.path()));
    assert_eq!(menu.choice().unwrap().label(), "Calendar");
    // A later list must not select anything on its own.
    let _ = menu.edit("notes".into());
    put(dir.path(), "notes", "Notes");
    let _ = menu.refresh(read(dir.path()));
    assert_eq!(menu.entries.len(), 1);
    assert_eq!(menu.choice(), None);
}

#[test]
fn replacing_command_under_the_same_name_and_id_cancels_selection() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "app", "Calendar");
    let mut menu = Launcher::default();
    let _ = menu.refresh(read(dir.path()));
    let _ = menu.edit("calendar".into());
    menu.pressed = menu.choice();
    assert!(menu.pressed.is_some());
    fs::write(
        dir.path().join("app.desktop"),
        "[Desktop Entry]\nType=Application\nName=Calendar\nExec=/bin/false\n",
    )
    .unwrap();
    let _ = menu.refresh(read(dir.path()));
    assert!(menu.pressed.is_none());
    assert_eq!(menu.choice(), None);
    assert_eq!(menu.entries.len(), 1);
}

fn editors(count: usize) -> Launcher {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..count {
        put(dir.path(), &i.to_string(), &format!("Editor {i:02}"));
    }
    let mut menu = Launcher::default();
    let _ = menu.refresh(read(dir.path()));
    menu
}

#[test]
fn a_late_scroll_report_cannot_undo_a_second_page_down() {
    let mut menu = editors(24);
    let _ = menu.navigate(Named::PageDown);
    let earlier = menu.list.id.clone();
    let _ = menu.navigate(Named::PageDown);
    assert_eq!(chosen(&menu).as_deref(), Some("Editor 18"));
    let offset = menu.list.offset;
    assert_eq!(offset, (9 * ROW) as f32);
    menu.scrolled(earlier, 0.);
    assert_eq!(menu.list.offset, offset);
    assert_eq!(chosen(&menu).as_deref(), Some("Editor 18"));
}

#[test]
fn a_row_out_of_sight_is_not_opened() {
    let mut menu = editors(32);
    let _ = menu.navigate(Named::End);
    assert_eq!(chosen(&menu).as_deref(), Some("Editor 31"));
    assert_eq!(menu.list.offset, (22 * ROW) as f32);
    menu.scrolled(menu.list.id.clone(), 0.);
    assert_eq!(menu.choice(), None);
    let _ = menu.navigate(Named::Home);
    assert_eq!(chosen(&menu).as_deref(), Some("Editor 00"));
    let _ = menu.edit("31".into());
    assert_eq!(chosen(&menu).as_deref(), Some("Editor 31"));
    assert_eq!(menu.list.offset, 0.);
}
