// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

fn command(id: i32, label: &str) -> Entry {
    Entry::Command {
        id,
        label: label.into(),
        enabled: true,
        submenu: false,
        mark: Mark::None,
    }
}

fn change(entry: Entry, edit: impl FnOnce(&mut bool, &mut bool)) -> Entry {
    let Entry::Command {
        id,
        label,
        mut enabled,
        mut submenu,
        mark,
    } = entry
    else {
        unreachable!()
    };
    edit(&mut enabled, &mut submenu);
    Entry::Command {
        id,
        label,
        enabled,
        submenu,
        mark,
    }
}

fn root() -> Answer {
    Answer::Entries(
        0,
        vec![
            change(command(1, "Signed in"), |enabled, _| *enabled = false),
            command(2, "Open"),
            Entry::Separator,
            change(command(3, "Status"), |_, submenu| *submenu = true),
            command(4, "Quit"),
        ],
    )
}

fn below() -> Answer {
    Answer::Entries(3, vec![command(5, "Online"), command(6, "Away")])
}

fn open(keyboard: bool, answer: Answer) -> (AppMenu, mpsc::Receiver<Request>) {
    let (requests, receiver) = mpsc::channel(4);
    let pending = Pending {
        item: 9,
        token: 1,
        inset: 0,
        keyboard,
        requests,
    };
    (
        AppMenu::new(pending, "Messages", None, answer, 720),
        receiver,
    )
}

#[test]
fn keys_skip_what_cannot_be_chosen_and_wrap() {
    let (mut menu, mut requests) = open(true, root());
    assert_eq!(menu.selected, Some(Row::Entry(2)));
    menu.key(Named::ArrowUp);
    assert_eq!(menu.selected, Some(Row::Entry(4)));
    menu.key(Named::ArrowDown);
    menu.key(Named::ArrowRight);
    assert_eq!(menu.selected, Some(Row::Entry(2)));
    assert!(requests.try_recv().is_err());
    assert_eq!(menu.key(Named::Enter), Action::Close);
    assert_eq!(requests.try_recv(), Ok(Request::Choose(2)));
}

#[test]
fn a_submenu_opens_in_place_and_leads_back() {
    let (mut menu, mut requests) = open(true, root());
    menu.key(Named::ArrowDown);
    assert_eq!(menu.key(Named::ArrowRight), Action::Stay);
    assert_eq!(requests.try_recv(), Ok(Request::Show(3)));
    // Nothing changes before the application answers. A late change to the
    // menu above does not either.
    menu.answer(root());
    assert_eq!(menu.rows()[0], Row::Entry(2));
    menu.answer(below());
    assert_eq!(menu.rows(), [Row::Back, Row::Entry(5), Row::Entry(6)]);
    assert_eq!(menu.selected, Some(Row::Entry(5)));
    assert_eq!(menu.key(Named::Escape), Action::Stay);
    assert_eq!(requests.try_recv(), Ok(Request::Show(0)));
    menu.answer(root());
    assert_eq!(menu.selected, Some(Row::Entry(3)));
    assert_eq!(menu.key(Named::ArrowLeft), Action::Stay);
    assert_eq!(menu.key(Named::Escape), Action::Close);
}

#[test]
fn a_changed_menu_never_takes_an_old_choice() {
    let (mut menu, mut requests) = open(false, root());
    assert_eq!(menu.selected, None);
    menu.answer(Answer::Entries(0, vec![command(7, "Quit")]));
    assert_eq!(menu.choose(Row::Entry(4)), Action::Stay);
    // A disabled entry has no answer either.
    let quiet = change(command(7, "Quit"), |enabled, _| *enabled = false);
    menu.answer(Answer::Entries(0, vec![quiet]));
    assert_eq!(menu.choose(Row::Entry(7)), Action::Stay);
    assert!(requests.try_recv().is_err());
}

#[test]
fn a_submenu_that_goes_away_leads_to_the_menu() {
    let (mut menu, _requests) = open(false, root());
    menu.choose(Row::Entry(3));
    menu.answer(below());
    menu.answer(Answer::Gone);
    menu.answer(root());
    assert_eq!(menu.rows()[0], Row::Entry(2));
    assert_eq!(menu.selected, None);
}

#[test]
fn an_icon_without_a_menu_can_still_be_opened() {
    let (mut menu, _requests) = open(true, Answer::NoMenu);
    assert_eq!(menu.key(Named::Enter), Action::Activate(9));
    let (mut menu, _requests) = open(true, Answer::Silent);
    assert_eq!(menu.selected, None);
    assert_eq!(menu.key(Named::ArrowDown), Action::Stay);
    assert_eq!(menu.key(Named::Enter), Action::Stay);
}

#[test]
fn a_long_menu_stays_on_the_screen_and_follows_the_selection() {
    let entries = (1..=60).map(|id| command(id, "Channel")).collect();
    let (mut menu, _requests) = open(true, Answer::Entries(0, entries));
    assert_eq!(menu.size.1, 720 - AROUND);
    let id = window::Id::unique();
    menu.key(Named::End);
    let (size, _) = menu.fit(id);
    assert!(size.is_none());
    // The title and sixty rows, without the part in sight.
    let room = 720 - AROUND - 2 * EDGE;
    assert_eq!(menu.offset, (61 * ROW - room) as f32);
    menu.key(Named::Home);
    let _ = menu.fit(id);
    assert_eq!(menu.offset, ROW as f32);
}

#[test]
fn hiding_an_icon_belongs_to_the_menu_itself() {
    let (mut menu, _requests) = open(true, root());
    assert!(!menu.rows().contains(&Row::Tuck));
    menu.tucked = Some(false);
    menu.key(Named::End);
    assert_eq!(menu.key(Named::Enter), Action::Tuck(9));
    menu.choose(Row::Entry(3));
    menu.answer(below());
    assert!(!menu.rows().contains(&Row::Tuck));
    // An application that hangs can still be put away.
    menu.answer(Answer::Silent);
    assert_eq!(menu.rows(), [Row::Tuck]);
}

#[test]
fn a_full_or_disconnected_menu_queue_cannot_report_success() {
    let (mut menu, receiver) = open(true, root());
    for _ in 0..4 {
        menu.requests.try_send(Request::Show(0)).unwrap();
    }
    assert_eq!(menu.key(Named::Enter), Action::Failed);
    drop(receiver);
    assert_eq!(menu.choose(Row::Entry(3)), Action::Failed);
}
