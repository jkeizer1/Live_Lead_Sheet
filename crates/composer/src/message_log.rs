//! The last messages the program said to the musician, newest first, each
//! with where the program was and any hints of the cause, so a message can
//! be copied word for word later (Ctrl+? opens the list). The log is held
//! apart from the screens that show messages: every part of the program
//! that says something hands it on as a [`SaidMessage`], the app adds when
//! and where, and the message list dialog only reads the log.

use std::collections::VecDeque;

use crate::session::MessageKind;

/// How many messages the log keeps; the oldest goes when a new one comes.
pub const MESSAGES_KEPT: usize = 10;

const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3600;
const SECONDS_PER_DAY: u64 = 86_400;

/// What a part of the program said, with the hints of its cause that only
/// that part knows (each a line of plain text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaidMessage {
    pub kind: MessageKind,
    pub text: String,
    pub hints: Vec<String>,
}

impl SaidMessage {
    #[must_use]
    pub fn new(kind: MessageKind, text: String) -> SaidMessage {
        SaidMessage {
            kind,
            text,
            hints: Vec::new(),
        }
    }
}

/// A time of day in UTC, to the second. The standard library has no time
/// zones; the time only orders the messages and matches them with the
/// terminal's output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeOfDay {
    seconds_since_midnight_utc: u64,
}

impl TimeOfDay {
    #[must_use]
    pub fn from_seconds_since_epoch(seconds_since_epoch: u64) -> TimeOfDay {
        TimeOfDay {
            seconds_since_midnight_utc: seconds_since_epoch % SECONDS_PER_DAY,
        }
    }

    /// `14:03:27 UTC`.
    #[must_use]
    pub fn words(self) -> String {
        let seconds: u64 = self.seconds_since_midnight_utc;
        // s ÷ (s/h) = h; the remainders the same way down to seconds.
        format!(
            "{:02}:{:02}:{:02} UTC",
            seconds / SECONDS_PER_HOUR,
            seconds % SECONDS_PER_HOUR / SECONDS_PER_MINUTE,
            seconds % SECONDS_PER_MINUTE
        )
    }
}

/// One message as the log keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedMessage {
    /// `None` when the computer's clock reads before 1970.
    pub said_at: Option<TimeOfDay>,
    pub kind: MessageKind,
    pub text: String,
    /// Where the program was when it was said: the screen, the song, what
    /// was selected.
    pub context: Vec<String>,
    /// What the part that said it knew of the cause.
    pub hints: Vec<String>,
}

impl LoggedMessage {
    /// The first line: the time, the kind and the message, verbatim.
    #[must_use]
    pub fn headline(&self) -> String {
        let kind: &str = match self.kind {
            MessageKind::Problem => "Problem",
            MessageKind::Done => "Done",
        };
        let time: String = self
            .said_at
            .map_or_else(|| String::from("(clock not set)"), TimeOfDay::words);
        format!("{time}  {kind}: {}", self.text)
    }

    /// The message as it is copied: the headline, then the context and the
    /// hints, one to a line, indented under it.
    #[must_use]
    pub fn as_text(&self) -> String {
        let mut text: String = self.headline();
        for line in self.context.iter().chain(&self.hints) {
            text.push_str("\n    ");
            text.push_str(line);
        }
        text
    }
}

/// The last [`MESSAGES_KEPT`] messages, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MessageLog {
    newest_first: VecDeque<LoggedMessage>,
}

impl MessageLog {
    #[must_use]
    pub fn new() -> MessageLog {
        MessageLog::default()
    }

    /// Puts `said` at the top; past [`MESSAGES_KEPT`] the oldest goes.
    pub fn add(&mut self, said: SaidMessage, said_at: Option<TimeOfDay>, context: Vec<String>) {
        self.newest_first.push_front(LoggedMessage {
            said_at,
            kind: said.kind,
            text: said.text,
            context,
            hints: said.hints,
        });
        self.newest_first.truncate(MESSAGES_KEPT);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.newest_first.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.newest_first.is_empty()
    }

    /// The message `index` places from the top (0 the newest).
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&LoggedMessage> {
        self.newest_first.get(index)
    }

    pub fn messages(&self) -> impl Iterator<Item = &LoggedMessage> {
        self.newest_first.iter()
    }

    /// Every message as copied, newest first, a blank line between them.
    #[must_use]
    pub fn all_as_text(&self) -> String {
        self.newest_first
            .iter()
            .map(LoggedMessage::as_text)
            .collect::<Vec<String>>()
            .join("\n\n")
    }
}

/// The message list dialog: which message the keys are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MessageList {
    selected: usize,
}

impl MessageList {
    /// Opens on the newest message.
    #[must_use]
    pub fn new() -> MessageList {
        MessageList::default()
    }

    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    /// One down, staying on the last of `message_count` messages.
    pub fn down(&mut self, message_count: usize) {
        self.select(self.selected + 1, message_count);
    }

    /// Message `index`, or the last of `message_count` when it is past the
    /// end.
    pub fn select(&mut self, index: usize, message_count: usize) {
        self.selected = index.min(message_count.saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> SaidMessage {
        SaidMessage::new(MessageKind::Problem, text.to_string())
    }

    #[test]
    fn the_log_keeps_the_last_ten_newest_first() {
        let mut log: MessageLog = MessageLog::new();
        for number in 1..=12 {
            log.add(
                said(&format!("message {number}")),
                Some(TimeOfDay::from_seconds_since_epoch(number)),
                Vec::new(),
            );
        }
        assert_eq!(log.len(), MESSAGES_KEPT);
        assert_eq!(log.get(0).unwrap().text, "message 12");
        assert_eq!(log.get(9).unwrap().text, "message 3");
    }

    #[test]
    fn a_message_is_copied_with_its_context_and_hints() {
        let mut log: MessageLog = MessageLog::new();
        let mut message: SaidMessage = said("Bars written out.");
        message
            .hints
            .push(String::from("\"Keys\" plays its bars as 1 2 1 2"));
        // 1 day, 14 h, 3 min and 27 s after the epoch: the day drops out.
        let seconds_since_epoch: u64 = 86_400 + 14 * 3600 + 3 * 60 + 27;
        log.add(
            message,
            Some(TimeOfDay::from_seconds_since_epoch(seconds_since_epoch)),
            vec![String::from("Screen: F3 Section Editor")],
        );
        assert_eq!(
            log.get(0).unwrap().as_text(),
            "14:03:27 UTC  Problem: Bars written out.\n    Screen: F3 Section Editor\n    \
             \"Keys\" plays its bars as 1 2 1 2"
        );
    }

    #[test]
    fn the_selection_stays_inside_the_list() {
        let mut list: MessageList = MessageList::new();
        list.up();
        assert_eq!(list.selected(), 0);
        list.down(3);
        list.down(3);
        list.down(3);
        assert_eq!(list.selected(), 2);
        list.select(7, 3);
        assert_eq!(list.selected(), 2);
    }
}
