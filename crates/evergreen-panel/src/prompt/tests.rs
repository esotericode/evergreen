// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

fn prompt() -> Prompt {
    let request = Request {
        user: "ann".into(),
        own: true,
        program: "octopi".into(),
        message: "Authentication is required".into(),
        command: String::new(),
        cookie: "1".into(),
    };
    let mut prompt = Prompt::closed(request, window::Id::unique());
    let _ = prompt.update(Message::Entered);
    later(&mut prompt);
    let _ = prompt.ask();
    prompt
}

fn later(prompt: &mut Prompt) {
    prompt.since = prompt.since.map(|since| since - SETTLE);
}

fn typed(prompt: &mut Prompt, password: &str) {
    let _ = prompt.update(Message::Typed(Secret(password.into())));
}

fn asked(prompt: &mut Prompt, question: &str) {
    let question = question.into();
    let _ = prompt.hear(Helper::Asked {
        question,
        hidden: true,
    });
}

#[test]
fn early_keys_belong_to_the_window_below() {
    let mut prompt = prompt();
    prompt.since = Some(Instant::now() - SETTLE / 2);
    typed(&mut prompt, "c");
    // All of it or nothing. The rest of the word is late enough by itself.
    prompt.since = prompt.since.map(|since| since - SETTLE / 2);
    typed(&mut prompt, "h");
    prompt.submit();
    assert!(prompt.password.0.is_empty() && prompt.phase == Phase::Open);
    later(&mut prompt);
    // Coming back to the window does not start this again.
    let _ = prompt.update(Message::Entered);
    typed(&mut prompt, "secret");
    assert_eq!(prompt.password.0, "secret");
    typed(&mut prompt, &"x".repeat(LONGEST + 1));
    assert_eq!(prompt.password.0, "secret");
}

#[test]
fn an_answer_waits_for_its_question() {
    let mut prompt = prompt();
    let (answers, mut received) = unbounded_channel();
    prompt.answers = Some(answers);
    // Without anything typed there is nothing to send.
    prompt.submit();
    assert_eq!(prompt.phase, Phase::Open);
    typed(&mut prompt, "secret");
    prompt.submit();
    assert_eq!(prompt.phase, Phase::Checking);
    assert!(received.try_recv().is_err());
    asked(&mut prompt, "Password");
    assert_eq!(received.try_recv().unwrap().0, "secret");
    // It is gone here, and typing goes nowhere until the verdict.
    assert!(prompt.password.0.is_empty());
    typed(&mut prompt, "more");
    assert!(prompt.password.0.is_empty());
    asked(&mut prompt, "Verification code");
    assert_eq!(prompt.phase, Phase::Open);
    assert_eq!(prompt.label(), "Verification code");
    assert!(received.try_recv().is_err());
}

#[test]
fn a_wrong_password_can_be_corrected() {
    let mut prompt = prompt();
    asked(&mut prompt, "Password");
    typed(&mut prompt, "wrong");
    prompt.submit();
    let _ = prompt.hear(Helper::Refused);
    assert_eq!(prompt.phase, Phase::Open);
    assert_eq!(prompt.focus, Part::Field);
    assert!(prompt.problem.is_some() && prompt.password.0.is_empty());
    // The reason of the login service is worth more than ours.
    asked(&mut prompt, "Password");
    typed(&mut prompt, "wrong");
    prompt.submit();
    let _ = prompt.hear(Helper::Warned("The account is locked".into()));
    let _ = prompt.hear(Helper::Refused);
    assert_eq!(prompt.problem.as_deref(), Some("The account is locked"));
}

#[test]
fn a_locked_account_is_explained() {
    let mut prompt = prompt();
    asked(&mut prompt, "Password");
    typed(&mut prompt, "wrong");
    prompt.submit();
    let _ = prompt.hear(Helper::Refused);
    for line in ["The account is locked", "(10 minutes left to unlock)"] {
        let _ = prompt.hear(Helper::Said(line.into()));
    }
    asked(&mut prompt, "Password");
    // Both stay visible, next to the field.
    assert_eq!(
        prompt.hint.as_deref(),
        Some("The account is locked\n(10 minutes left to unlock)")
    );
    assert!(prompt.problem.is_some());
    // The next conversation tells it again if it is still true.
    let _ = prompt.ask();
    assert_eq!(prompt.hint, None);
}

#[test]
fn a_refusal_without_a_question_ends_it() {
    let mut prompt = prompt();
    let _ = prompt.hear(Helper::Refused);
    assert_eq!((prompt.phase, prompt.focus), (Phase::Over, Part::Cancel));
    assert_eq!(prompt.next(false), Part::Cancel);
}

#[test]
fn tab_reaches_what_can_be_used() {
    let mut prompt = prompt();
    assert_eq!(prompt.next(false), Part::Cancel);
    typed(&mut prompt, "secret");
    let mut seen = Vec::new();
    for _ in 0..3 {
        prompt.focus = prompt.next(false);
        seen.push(prompt.focus);
    }
    assert_eq!(seen, [Part::Cancel, Part::Continue, Part::Field]);
    assert_eq!(prompt.next(true), Part::Continue);
}

#[test]
fn the_label_names_the_account() {
    let mut prompt = prompt();
    asked(&mut prompt, "Password");
    assert_eq!(prompt.label(), "Your password");
    prompt.request.own = false;
    assert_eq!(prompt.label(), "Password for ann");
}
