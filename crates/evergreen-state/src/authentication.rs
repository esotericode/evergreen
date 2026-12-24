// SPDX-License-Identifier: GPL-3.0-or-later
//! What the polkit agent hands to the password prompt: one line on its
//! standard input. The pipe stays open, so the prompt closes with the agent.

/// The cookie proves which question an answer belongs to. It is a secret of
/// this login, so it never appears among the arguments of a process.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// Whose password is asked for.
    pub user: String,
    /// It is the account that is signed in.
    pub own: bool,
    /// The program that caused the question, if known.
    pub program: String,
    /// polkit's own words for what is about to happen.
    pub message: String,
    /// The full command, for `pkexec`.
    pub command: String,
    pub cookie: String,
}

const SEPARATOR: char = '\0';

/// Text from other programs. Keep it on one line and at a size that fits.
fn clean(text: &str, most: usize) -> String {
    let words = text
        .split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|word| !word.is_empty());
    let mut line = String::new();
    for word in words {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if line.chars().count() > most {
        line = line.chars().take(most.saturating_sub(1)).collect();
        line.push('…');
    }
    line
}

impl Request {
    /// None if the name or the cookie could not be passed on unchanged.
    pub fn encode(&self) -> Option<String> {
        let exact = |text: &str| !text.is_empty() && !text.contains(char::is_control);
        if !exact(&self.user) || !exact(&self.cookie) {
            return None;
        }
        let fields: [&str; 6] = [
            &self.user,
            if self.own { "own" } else { "other" },
            &clean(&self.program, 40),
            &clean(&self.message, 300),
            &clean(&self.command, 240),
            &self.cookie,
        ];
        let mut line = fields.join(&SEPARATOR.to_string());
        line.push('\n');
        Some(line)
    }

    pub fn parse(line: &str) -> Option<Self> {
        let mut fields = line.strip_suffix('\n')?.split(SEPARATOR);
        let mut next = || fields.next().map(str::to_owned);
        let request = Self {
            user: next()?,
            own: match next()?.as_str() {
                "own" => true,
                "other" => false,
                _ => return None,
            },
            program: next()?,
            message: next()?,
            command: next()?,
            cookie: next()?,
        };
        (fields.next().is_none() && !request.user.is_empty() && !request.cookie.is_empty())
            .then_some(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Request {
        Request {
            user: "ann".into(),
            own: true,
            program: "octopi".into(),
            message: "Authentication is required to install software".into(),
            command: String::new(),
            cookie: "1-5a0c-1-77".into(),
        }
    }

    #[test]
    fn requests_survive_the_pipe() {
        let line = request().encode().unwrap();
        assert!(Request::parse(&line).unwrap() == request());
        // Half a line is not a question.
        assert!(Request::parse(line.trim_end()).is_none());
        assert!(Request::parse("ann\0own\0\0\0\n").is_none());
        assert!(Request::parse(&line.replace("own", "maybe")).is_none());
    }

    #[test]
    fn foreign_text_cannot_add_fields_or_lines() {
        let mut odd = request();
        odd.message = "  first\nsecond\0third\t ".into();
        odd.program = "x".repeat(200);
        let parsed = Request::parse(&odd.encode().unwrap()).unwrap();
        assert_eq!(parsed.message, "first second third");
        assert_eq!(parsed.program.chars().count(), 40);
        assert!(parsed.program.ends_with('…'));
        for bad in ["", "ann\nroot", "ann\0"] {
            assert!(
                Request {
                    user: bad.into(),
                    ..request()
                }
                .encode()
                .is_none()
            );
            assert!(
                Request {
                    cookie: bad.into(),
                    ..request()
                }
                .encode()
                .is_none()
            );
        }
    }
}
