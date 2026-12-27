// SPDX-License-Identifier: GPL-3.0-or-later
//! Short messages and level meters on one input-transparent surface.
use crate::{
    Direction, Message, SEMIBOLD, flow,
    launcher::symbols::{Symbol, icon},
    volume,
};
use evergreen_panel::audio::{Reading, Snapshot};
use evergreen_settings::theme;
use evergreen_state::{
    SessionAction,
    feedback::{Feedback, Reason},
};
use iced::{
    Alignment::Center,
    Border, Color, Element, Fill, Task,
    futures::SinkExt,
    widget::{container, image, progress_bar, text},
    window,
};
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings, OutputOption,
};
use std::{os::unix::net::UnixStream, sync::LazyLock, time::Duration};
use tokio::io::AsyncReadExt;

pub fn listen(stream: Option<&UnixStream>) -> Task<Message> {
    let Some(stream) = stream else {
        return Task::none();
    };
    let Ok(socket) = stream.try_clone() else {
        return Task::none();
    };
    Task::run(
        iced::stream::channel(1, async move |mut output| {
            if socket.set_nonblocking(true).is_err() {
                return;
            }
            let Ok(mut reader) = tokio::net::UnixStream::from_std(socket) else {
                return;
            };
            while let Ok(byte) = reader.read_u8().await {
                if let Some(message) = Feedback::from_byte(byte)
                    && output.send(Message::Feedback(message)).await.is_err()
                {
                    return;
                }
            }
        }),
        |message| message,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Session(Feedback),
    /// Draws the live reading, so it only ever shows a confirmed level.
    Volume,
    /// The same for whether the microphone is on.
    Microphone,
    /// A media key without a player.
    NoPlayer,
    /// The choice of hidden tray icons did not reach its file.
    IconsNotSaved,
    TrayFailed,
}

impl Notice {
    fn duration(self) -> Duration {
        match self {
            // Time to read a sentence, as for a failed launch.
            Self::Session(Feedback::Stopped(..)) => Duration::from_secs(5),
            _ => Duration::from_millis(1250),
        }
    }

    fn width(self) -> u32 {
        match self {
            Self::Session(Feedback::Stopped(..)) => 440,
            _ => 252,
        }
    }
}

fn microphone(muted: bool) -> image::Handle {
    static ICONS: LazyLock<[image::Handle; 2]> = LazyLock::new(|| {
        let shape = "M9 6a3 3 0 0 1 6 0v5a3 3 0 0 1 -6 0z M5.5 11a6.5 6.5 0 0 0 13 0 M12 17.5v4 M8.5 21.5h7";
        [
            theme::drawing(shape, "#edf1f6"),
            theme::drawing(&format!("{shape} M3.5 3L20.5 21"), "#edf1f6"),
        ]
    });
    ICONS[usize::from(muted)].clone()
}

fn explain(action: SessionAction, reason: Reason) -> String {
    let (name, noun) = match action {
        SessionAction::Lock => ("Lock", "lock"),
        SessionAction::Sleep => ("Sleep", "sleep"),
        SessionAction::SignOut => ("Sign-out", "sign-out"),
        SessionAction::Restart => ("Restart", "restart"),
        SessionAction::ShutDown => ("Shutdown", "shutdown"),
    };
    match reason {
        Reason::WindowOpen => format!("{name} cancelled. A window is still open."),
        Reason::Blocked => format!("Another app is blocking {noun}."),
        Reason::Denied => format!("{name} needs an administrator."),
        Reason::Unavailable => format!("{name} is not available."),
    }
}

#[derive(Default)]
pub struct Overlay {
    pub surface: Option<window::Id>,
    notice: Option<Notice>,
    token: u64,
}

impl Overlay {
    /// The latest notice wins and starts its own time.
    pub fn show(&mut self, notice: Notice, output: Option<u32>) -> Task<Message> {
        let Some(output) = output else {
            return self.close();
        };
        self.token += 1;
        let token = self.token;
        let time = notice.duration();
        let expire = Task::perform(async move { tokio::time::sleep(time).await }, move |()| {
            Message::NoticeDone(token)
        });
        let last = self.notice.replace(notice);
        let mut close = Task::none();
        if let Some(id) = self.surface {
            if last.is_some_and(|last| last.width() == notice.width()) {
                return expire;
            }
            close = window::close(id);
        }
        let (id, open) = Message::layershell_open(NewLayerShellSettings {
            size: LayerSize::px(notice.width(), 52),
            anchor: Anchor::Bottom,
            margin: Some(Margin {
                bottom: 86,
                ..Default::default()
            }),
            layer: Layer::Overlay,
            exclusive_zone: Some(-1),
            keyboard_interactivity: KeyboardInteractivity::None,
            events_transparent: true,
            output_option: OutputOption::GlobalName(output),
            namespace: Some("evergreen-feedback".into()),
            ..Default::default()
        });
        self.surface = Some(id);
        Task::batch([close, open, expire])
    }

    pub fn done(&mut self, token: u64) -> Task<Message> {
        if token == self.token {
            self.close()
        } else {
            Task::none()
        }
    }

    fn close(&mut self) -> Task<Message> {
        self.surface.take().map_or_else(Task::none, window::close)
    }

    pub fn view(&self, audio: Option<&Snapshot>, dir: Direction) -> Element<'_, Message> {
        static SUN: LazyLock<image::Handle> = LazyLock::new(|| {
            theme::drawing(
                "M17 12a5 5 0 1 1-10 0a5 5 0 1 1 10 0 M12 1.5v2 M12 20.5v2 M1.5 12h2 M20.5 12h2 M4.6 4.6l1.4 1.4 M18 18l1.4 1.4 M4.6 19.4L6 18 M18 6l1.4-1.4",
                "#f5f6f7",
            )
        });
        let sun = || image(SUN.clone()).width(22).height(22);
        let line = |content: String| text(content).size(15).wrapping(text::Wrapping::None);
        let meter = |symbol, level: u32, color: Color| {
            let bar = progress_bar(0.0..=100.0, level.min(100) as f32)
                .girth(6)
                .length(Fill)
                .style(move |_| progress_bar::Style {
                    background: theme::TRACK.into(),
                    bar: color.into(),
                    border: Border::default().rounded(3),
                });
            let number = text(format!("{level}%"))
                .font(SEMIBOLD)
                .size(15)
                .width(43)
                .align_x(dir.opposite().start());
            flow![dir, symbol, bar, number]
        };
        let content = match self.notice {
            Some(Notice::Session(Feedback::Brightness(Some(level)))) => {
                meter(sun(), level.into(), theme::ACCENT)
            }
            Some(Notice::Session(Feedback::Stopped(action, reason))) => {
                let symbol = match action {
                    SessionAction::Lock => Symbol::Lock,
                    SessionAction::Sleep => Symbol::Sleep,
                    SessionAction::SignOut => Symbol::Exit,
                    SessionAction::Restart => Symbol::Restart,
                    SessionAction::ShutDown => Symbol::Power,
                };
                flow![dir, icon(symbol, 22), line(explain(action, reason))]
            }
            Some(Notice::Volume) => {
                let reading = audio.map(|a| &a.reading);
                let speaker = image(volume::glyph(reading)).width(22).height(22);
                match reading {
                    Some(_) if audio.is_some_and(|a| a.failed) => {
                        flow![dir, speaker, line("Volume not changed".into())]
                    }
                    Some(r @ Reading::Output { muted, .. }) => {
                        let color = if *muted { theme::MUTED } else { theme::ACCENT };
                        meter(speaker, r.percent().unwrap_or_default(), color)
                    }
                    Some(Reading::NoOutput) => flow![dir, speaker, line("No audio output".into())],
                    _ => flow![dir, speaker, line("Audio unavailable".into())],
                }
            }
            Some(Notice::Microphone) => {
                let input = audio.map(|a| &a.microphone);
                let muted = input.is_none_or(|input| input.muted || input.target.is_none());
                let words = match input {
                    Some(input) if input.target.is_none() => "No microphone",
                    Some(input) if input.failed => "Microphone not changed",
                    Some(input) if input.muted => "Microphone off",
                    Some(_) => "Microphone on",
                    None => "Audio unavailable",
                };
                let symbol = image(microphone(muted)).width(22).height(22);
                flow![dir, symbol, line(words.into())]
            }
            Some(Notice::TrayFailed) => {
                flow![dir, line("App did not confirm action".into())]
            }
            Some(Notice::IconsNotSaved) => {
                flow![dir, line("Could not save the hidden icons".into())]
            }
            Some(Notice::NoPlayer) => {
                flow![dir, icon(Symbol::Play, 22), line("Nothing to play".into())]
            }
            Some(Notice::Session(Feedback::Brightness(None))) | None => {
                flow![dir, sun(), line("Brightness unavailable".into())]
            }
        };
        container(content.spacing(12).align_y(Center))
            .padding([0, 16])
            .center(Fill)
            .style(crate::popup_style)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_the_action_and_the_cause() {
        for (action, reason, expected) in [
            (
                SessionAction::ShutDown,
                Reason::WindowOpen,
                "Shutdown cancelled. A window is still open.",
            ),
            (
                SessionAction::Sleep,
                Reason::Blocked,
                "Another app is blocking sleep.",
            ),
            (
                SessionAction::Restart,
                Reason::Denied,
                "Restart needs an administrator.",
            ),
        ] {
            assert_eq!(explain(action, reason), expected);
        }
    }

    #[test]
    fn a_notice_replaces_the_meter_but_a_new_level_reuses_it() {
        let mut overlay = Overlay::default();
        let brightness = |level| Notice::Session(Feedback::Brightness(Some(level)));
        let _ = overlay.show(brightness(40), Some(1));
        let meter = overlay.surface;
        let _ = overlay.show(brightness(45), Some(1));
        let _ = overlay.show(Notice::Volume, Some(1));
        assert_eq!(overlay.surface, meter);
        let refused = Feedback::Stopped(SessionAction::Restart, Reason::Blocked);
        let _ = overlay.show(Notice::Session(refused), Some(1));
        assert!(overlay.surface.is_some() && overlay.surface != meter);
        // Only the newest notice may close the surface.
        let _ = overlay.done(3);
        assert!(overlay.surface.is_some());
        let _ = overlay.done(4);
        assert_eq!(overlay.surface, None);
        let _ = overlay.show(Notice::Volume, Some(1));
        let _ = overlay.show(Notice::Volume, None);
        assert_eq!(overlay.surface, None);
    }
}
