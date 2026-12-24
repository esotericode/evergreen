// SPDX-License-Identifier: GPL-3.0-or-later
//! Talk to polkit's helper. It runs as root, puts the questions of the login
//! service to us and tells polkit itself if the answers were right.
use crate::network::Secret;
use iced::{
    Task,
    futures::{SinkExt, channel::mpsc::Sender},
};
use std::io;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::mpsc::UnboundedReceiver,
};

const SOCKET: &str = "/run/polkit/agent-helper.socket";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Asked { question: String, hidden: bool },
    Said(String),
    Warned(String),
    Accepted,
    Refused,
    Lost(String),
}

/// The helper writes one message per line and escapes what is inside, like
/// g_strescape does.
fn plain(line: &[u8]) -> String {
    let mut out = Vec::with_capacity(line.len());
    let mut rest = line;
    while let [first, tail @ ..] = rest {
        rest = tail;
        if *first != b'\\' {
            out.push(*first);
            continue;
        }
        let digits = rest
            .iter()
            .take(3)
            .take_while(|byte| (b'0'..=b'7').contains(byte))
            .count();
        if digits > 0 {
            let value = rest[..digits]
                .iter()
                .fold(0_u32, |value, digit| value * 8 + u32::from(digit - b'0'));
            out.push(value as u8);
            rest = &rest[digits..];
        } else if let [escaped, tail @ ..] = rest {
            out.push(match escaped {
                b'n' => b'\n',
                b't' => b'\t',
                b'r' => b'\r',
                b'b' => 8,
                b'f' => 12,
                b'v' => 11,
                other => *other,
            });
            rest = tail;
        }
    }
    String::from_utf8_lossy(&out).trim().to_owned()
}

fn read(line: &[u8]) -> Option<Event> {
    let (kind, value) = line
        .iter()
        .position(|byte| *byte == b' ')
        .map_or((line, &[][..]), |at| (&line[..at], &line[at + 1..]));
    let value = plain(value);
    Some(match kind {
        b"PAM_PROMPT_ECHO_OFF" | b"PAM_PROMPT_ECHO_ON" => Event::Asked {
            question: value.trim_end_matches([':', ' ']).to_owned(),
            hidden: kind == b"PAM_PROMPT_ECHO_OFF",
        },
        b"PAM_TEXT_INFO" => Event::Said(value),
        b"PAM_ERROR_MSG" => Event::Warned(value),
        b"SUCCESS" => Event::Accepted,
        b"FAILURE" => Event::Refused,
        _ => return None,
    })
}

async fn talk(
    user: &str,
    cookie: &str,
    answers: &mut UnboundedReceiver<Secret>,
    output: &mut Sender<Event>,
) -> io::Result<()> {
    let (reader, mut writer) = UnixStream::connect(SOCKET).await?.into_split();
    writer
        .write_all(format!("{user}\n{cookie}\n").as_bytes())
        .await?;
    let mut lines = BufReader::new(reader).split(b'\n');
    while let Some(line) = lines.next_segment().await? {
        let Some(event) = read(&line) else {
            return Err(io::Error::other("unexpected message"));
        };
        let asked = matches!(event, Event::Asked { .. });
        let last = matches!(event, Event::Accepted | Event::Refused);
        if output.send(event).await.is_err() || last {
            return Ok(());
        }
        if asked {
            let Some(Secret(mut answer)) = answers.recv().await else {
                return Ok(());
            };
            answer.push('\n');
            writer.write_all(answer.as_bytes()).await?;
        }
    }
    Err(io::Error::from(io::ErrorKind::UnexpectedEof))
}

pub fn converse(
    user: String,
    cookie: String,
    mut answers: UnboundedReceiver<Secret>,
) -> Task<Event> {
    Task::stream(iced::stream::channel(4, async move |mut output| {
        if let Err(error) = talk(&user, &cookie, &mut answers, &mut output).await {
            let _ = output.send(Event::Lost(error.to_string())).await;
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_of_the_login_service_are_read() {
        let asked = |question: &str, hidden| Event::Asked {
            question: question.into(),
            hidden,
        };
        for (line, event) in [
            (
                &b"PAM_PROMPT_ECHO_OFF Password: "[..],
                asked("Password", true),
            ),
            (b"PAM_PROMPT_ECHO_ON Code:", asked("Code", false)),
            (b"PAM_PROMPT_ECHO_OFF ", asked("", true)),
            (
                b"PAM_TEXT_INFO The account is locked.\\n(9 minutes left)",
                Event::Said("The account is locked.\n(9 minutes left)".into()),
            ),
            (
                b"PAM_ERROR_MSG Passwort f\\303\\274r \\\"ann\\\"",
                Event::Warned("Passwort für \"ann\"".into()),
            ),
            (b"SUCCESS", Event::Accepted),
            (b"FAILURE", Event::Refused),
        ] {
            assert_eq!(read(line), Some(event));
        }
        assert_eq!(read(b"SUCCESSFUL"), None);
        assert_eq!(read(b""), None);
    }

    #[test]
    fn broken_escapes_do_no_harm() {
        assert_eq!(plain(b"end\\"), "end");
        assert_eq!(plain(b"\\777\\12"), "\u{fffd}");
    }
}
