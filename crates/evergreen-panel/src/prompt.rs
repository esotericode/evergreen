// SPDX-License-Identifier: GPL-3.0-or-later
//! The password prompt for administrator tasks. The agent starts one process
//! for each question. It ends with 0 once polkit has accepted the answer and
//! with 1 if the user does not want to give one.
mod helper;
use crate::{SEMIBOLD, controls, field, network::Secret, pointer};
use evergreen_settings::theme;
use evergreen_state::authentication::Request;
use helper::Event as Helper;
use iced::{
    Alignment::Center,
    Border, Color, Element, Event, Fill, Font, Task, Theme, event,
    keyboard::{self, key::Named},
    widget::{Id, column, container, image, operation, row, space, text, text_input},
    window,
};
use iced_exwlshell::{
    daemon,
    reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings},
    settings::{ExWlSettings, LayerShellSettings, StartMode},
    to_exwlshell_message,
};
use std::{
    io::{self, Read},
    process::exit,
    sync::LazyLock,
    time::{Duration, Instant},
};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

const PASSWORD: &str = "administrator-password";
/// polkit's helper reads 512 bytes with the line end.
const LONGEST: usize = 500;
/// Keys that were meant for the window below must not end up in the field.
const SETTLE: Duration = Duration::from_millis(400);
const WIDTH: u32 = 400;

static LOCK: LazyLock<image::Handle> = LazyLock::new(|| {
    theme::drawing(
        "M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2zM7 10V7a5 5 0 0 1 10 0v3M12 14v3",
        "#edf1f6",
    )
});

#[to_exwlshell_message]
#[derive(Clone, Debug)]
enum Message {
    Helper(Helper),
    /// The surface has the keyboard now.
    Entered,
    Typed(Secret),
    /// A click put the text cursor into the field.
    Field,
    Key(Named, bool),
    Press(Part),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Field,
    Cancel,
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The answer can be typed already, even if nobody has asked yet.
    Open,
    /// Enter was pressed. It goes out as soon as it is asked for.
    Checking,
    /// Nothing more can be answered here.
    Over,
}

struct Prompt {
    request: Request,
    window: window::Id,
    answers: Option<UnboundedSender<Secret>>,
    /// The question of the login service, once it has one.
    question: Option<(String, bool)>,
    asked: bool,
    password: Secret,
    phase: Phase,
    problem: Option<String>,
    hint: Option<String>,
    focus: Part,
    /// When the keyboard came here, or the last key that was too early.
    since: Option<Instant>,
}

fn read() -> io::Result<Request> {
    // Byte by byte, because the rest of the pipe is watched later.
    let mut line = Vec::new();
    let mut input = io::stdin().lock();
    let mut byte = [0];
    while line.last() != Some(&b'\n') {
        if line.len() > 8192 {
            return Err(io::Error::other("the question is too long"));
        }
        input.read_exact(&mut byte)?;
        line.push(byte[0]);
    }
    std::str::from_utf8(&line)
        .ok()
        .and_then(Request::parse)
        .ok_or_else(|| io::Error::other("the question cannot be read"))
}

pub fn run() -> Result<(), iced_exwlshell::Error> {
    // Neither a debugger of this account nor a crash report gets to see what
    // is typed here.
    if let Err(error) =
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        eprintln!("password prompt is not protected: {error}");
        exit(2);
    }
    let request = match read() {
        Ok(request) => request,
        Err(error) => {
            eprintln!("password prompt: {error}");
            exit(2);
        }
    };
    // The agent keeps the pipe open for as long as polkit waits.
    std::thread::spawn(|| {
        let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
        exit(1);
    });
    daemon(
        move || Prompt::new(request.clone()),
        || "evergreen-password".to_owned(),
        Prompt::update,
        Prompt::view,
    )
    .theme(Theme::Dark)
    .style(|_, theme| iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: theme.palette().text,
    })
    .subscription(|_| {
        event::listen_with(|event, _, _| match event {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(key @ (Named::Escape | Named::Tab | Named::Enter)),
                modifiers,
                ..
            }) => Some(Message::Key(key, modifiers.shift())),
            Event::Window(window::Event::Focused) => Some(Message::Entered),
            _ => None,
        })
    })
    .wl_settings(ExWlSettings {
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            ..Default::default()
        },
        ..Default::default()
    })
    .run()
}

impl Prompt {
    fn new(request: Request) -> (Self, Task<Message>) {
        // Above everything, taskbar included, and with the whole keyboard.
        let (window, open) = Message::layershell_open(NewLayerShellSettings {
            anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
            layer: Layer::Overlay,
            size: LayerSize::FILL,
            exclusive_zone: Some(-1),
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            namespace: Some("evergreen-password".into()),
            ..Default::default()
        });
        let mut prompt = Self::closed(request, window);
        let ask = prompt.ask();
        (prompt, Task::batch([open, ask]))
    }

    fn closed(request: Request, window: window::Id) -> Self {
        Self {
            request,
            window,
            answers: None,
            question: None,
            asked: false,
            password: Secret(String::new()),
            phase: Phase::Open,
            problem: None,
            hint: None,
            focus: Part::Field,
            since: None,
        }
    }

    /// Every attempt is a new conversation. polkit's helper ends with a
    /// wrong answer.
    fn ask(&mut self) -> Task<Message> {
        let (answers, received) = unbounded_channel();
        self.answers = Some(answers);
        self.question = None;
        self.asked = false;
        self.hint = None;
        helper::converse(
            self.request.user.clone(),
            self.request.cookie.clone(),
            received,
        )
        .map(Message::Helper)
    }

    fn refocus(&self) -> Task<Message> {
        let focus = if self.focus == Part::Field {
            operation::focus(PASSWORD)
        } else {
            // Nothing has this name, so the field lets go.
            operation::focus(Id::unique())
        };
        focus.chain(Task::done(Message::RedrawWindow(self.window)))
    }

    /// Keys mean this window by now, and not the one below.
    fn settled(&self) -> bool {
        self.since.is_some_and(|since| since.elapsed() >= SETTLE)
    }

    fn ready(&self) -> bool {
        self.phase == Phase::Open && !self.password.0.is_empty()
    }

    /// The answer waits here until somebody asks for it.
    fn hand_over(&mut self) {
        if self.phase == Phase::Checking
            && self.question.is_some()
            && !self.password.0.is_empty()
            && let Some(answers) = &self.answers
        {
            let password = std::mem::replace(&mut self.password, Secret(String::new()));
            let _ = answers.send(password);
        }
    }

    fn submit(&mut self) {
        if self.ready() {
            self.phase = Phase::Checking;
            self.problem = None;
            self.hand_over();
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Helper(event) => return self.hear(event),
            Message::Entered => {
                self.since.get_or_insert_with(Instant::now);
                return self.refocus();
            }
            // Half a password would count as a wrong one. Whoever starts too
            // early is ignored until the next pause.
            Message::Typed(_) if !self.settled() => self.since = Some(Instant::now()),
            Message::Typed(password) => {
                if self.phase == Phase::Open && password.0.len() <= LONGEST {
                    self.password = password;
                }
            }
            Message::Field => self.focus = Part::Field,
            Message::Key(Named::Escape, _) | Message::Press(Part::Cancel) => exit(1),
            Message::Key(Named::Tab, back) => {
                self.focus = self.next(back);
                return self.refocus();
            }
            Message::Key(Named::Enter, _) if self.focus == Part::Cancel => {
                if self.settled() {
                    exit(1);
                }
            }
            Message::Key(Named::Enter, _) | Message::Press(Part::Continue) => self.submit(),
            _ => {}
        }
        Task::none()
    }

    fn next(&self, back: bool) -> Part {
        let order: &[Part] = match (self.phase, self.ready()) {
            (Phase::Open, true) => &[Part::Field, Part::Cancel, Part::Continue],
            (Phase::Open, false) => &[Part::Field, Part::Cancel],
            _ => &[Part::Cancel],
        };
        let at = order.iter().position(|part| *part == self.focus);
        let step = if back { order.len() - 1 } else { 1 };
        at.map_or(order[0], |at| order[(at + step) % order.len()])
    }

    fn hear(&mut self, event: Helper) -> Task<Message> {
        match event {
            Helper::Asked { question, hidden } => {
                // A second question in one conversation, such as a code
                // after the password, needs an answer of its own.
                if self.asked {
                    self.phase = Phase::Open;
                }
                self.asked = true;
                self.question = Some((question, hidden));
                self.hand_over();
                self.focus = Part::Field;
                return self.refocus();
            }
            // A locked account is told in two parts, and then the service
            // asks for the password all the same.
            Helper::Said(text) => {
                self.hint = Some(match self.hint.take() {
                    Some(before) => format!("{before}\n{text}"),
                    None => text,
                });
            }
            Helper::Warned(text) => self.problem = Some(text),
            Helper::Accepted => exit(0),
            Helper::Refused => {
                self.password = Secret(String::new());
                if self.problem.is_none() {
                    self.problem = Some(if self.asked {
                        "That was not the right password. Try again.".into()
                    } else {
                        "This account cannot confirm it right now.".into()
                    });
                }
                if !self.asked {
                    // Trying again by itself would never end.
                    return self.stop();
                }
                self.phase = Phase::Open;
                self.focus = Part::Field;
                let ask = self.ask();
                return Task::batch([ask, self.refocus()]);
            }
            Helper::Lost(error) => {
                eprintln!("password prompt: {error}");
                self.problem = Some("The password service does not answer.".into());
                return self.stop();
            }
        }
        Task::none()
    }

    fn stop(&mut self) -> Task<Message> {
        self.password = Secret(String::new());
        self.phase = Phase::Over;
        self.focus = Part::Cancel;
        self.refocus()
    }

    fn label(&self) -> String {
        match &self.question {
            // Something else than the usual question, such as a code.
            Some((question, _))
                if !question.is_empty() && !question.to_lowercase().starts_with("password") =>
            {
                question.clone()
            }
            _ if self.request.own => "Your password".into(),
            _ => format!("Password for {}", self.request.user),
        }
    }

    fn view(&self, _: window::Id) -> Element<'_, Message> {
        let small = |value: String, color| text(value).size(13).color(color);
        let who = (!self.request.program.is_empty())
            .then(|| small(format!("Asked by {}", self.request.program), theme::MUTED));
        let head = row![
            image(LOCK.clone()).width(28).height(28),
            column![text("Password needed").size(17).font(SEMIBOLD), who].spacing(2)
        ]
        .spacing(14)
        .align_y(Center);
        let command = (!self.request.command.is_empty()).then(|| {
            container(
                text(&self.request.command)
                    .size(13)
                    .font(Font::MONOSPACE)
                    .wrapping(text::Wrapping::WordOrGlyph),
            )
            .padding([8, 10])
            .width(Fill)
            .style(|_| {
                container::Style {
                    border: Border::default().rounded(theme::RADIUS),
                    ..Default::default()
                }
                .background(theme::CARD)
            })
        });
        let wrong = self.problem.is_some();
        let mut input = text_input("", &self.password.0)
            .id(PASSWORD)
            .secure(self.question.as_ref().is_none_or(|(_, hidden)| *hidden))
            .size(14)
            .line_height(iced::Pixels(18.))
            .padding([8, 10])
            .style(move |theme, status| {
                let mut style = theme::field(theme, status);
                if wrong {
                    style.border = style.border.color(theme::ERROR).width(1.5);
                }
                style
            });
        if self.phase == Phase::Open {
            input = input.on_input(|value| Message::Typed(Secret(value)));
        }
        let answer = (self.phase != Phase::Over).then(|| {
            column![
                small(self.label(), theme::MUTED),
                field::watch(Message::Field, input)
            ]
            .spacing(6)
        });
        let problem = self
            .problem
            .as_ref()
            .map(|problem| small(problem.clone(), theme::ERROR));
        let note = match (self.phase, &self.hint) {
            (Phase::Checking, _) => Some(small("Checking…".into(), theme::MUTED)),
            (_, Some(hint)) => Some(small(hint.clone(), theme::MUTED)),
            _ => None,
        };
        let over = self.phase == Phase::Over;
        let cancel = controls::action(
            if over { "Close" } else { "Cancel" },
            96,
            Some(Message::Press(Part::Cancel)),
            (self.focus == Part::Cancel, false),
        );
        let go = (!over).then(|| {
            controls::action(
                "Continue",
                96,
                self.ready().then_some(Message::Press(Part::Continue)),
                (self.focus == Part::Continue, true),
            )
        });
        let card = container(
            column![
                head,
                text(&self.request.message).size(14),
                command,
                answer,
                problem,
                note,
                row![space().width(Fill), cancel, go].spacing(8)
            ]
            .spacing(16),
        )
        .padding(20)
        .width(WIDTH)
        .style(crate::popup_style);
        pointer::ordered(
            container(card)
                .center(Fill)
                .style(|_| container::Style::default().background(Color::from_rgba8(0, 0, 0, 0.5)))
                .into(),
        )
    }
}

#[cfg(test)]
mod tests;
