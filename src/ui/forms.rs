use std::borrow::Cow;

use chrono::{DateTime, Months, NaiveDateTime, ParseError, TimeDelta, Timelike, Utc};
use crossterm::event::KeyCode;
use regex::{NoExpand, Regex, RegexBuilder};

use crate::git::{CommitDates, CommitDetail, CommitEdit};

#[derive(Debug, thiserror::Error)]
pub(super) enum EditError {
    #[error("Invalid date/time: {0}")]
    InvalidDate(#[from] ParseError),
    #[error("Git timestamps cannot store leap seconds.")]
    LeapSecond,
    #[error("Invalid search pattern: {0}")]
    InvalidPattern(#[from] regex::Error),
    #[error("Date adjustment is out of range.")]
    DateOutOfRange,
}

#[derive(Debug, Default)]
pub(super) struct TextInput {
    text: String,
    cursor: usize,
}

impl TextInput {
    fn new(text: String) -> Self {
        Self {
            cursor: text.chars().count(),
            text,
        }
    }

    pub(super) fn as_str(&self) -> &str {
        &self.text
    }

    fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.text.chars().count()),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.text.chars().count(),
            KeyCode::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor_byte_index());
            }
            KeyCode::Delete => {
                let index = self.cursor_byte_index();
                if index < self.text.len() {
                    self.text.remove(index);
                }
            }
            KeyCode::Char(character) => {
                self.text.insert(self.cursor_byte_index(), character);
                self.cursor += 1;
            }
            _ => {}
        }
    }

    pub(super) fn cursor_byte_index(&self) -> usize {
        self.text
            .char_indices()
            .nth(self.cursor)
            .map_or(self.text.len(), |(index, _)| index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SingleField {
    Message,
    Date,
    Time,
}

#[derive(Debug)]
pub(super) struct SingleCommitForm {
    pub(super) commit: CommitDetail,
    pub(super) focus: SingleField,
    pub(super) message: TextInput,
    pub(super) date: TextInput,
    pub(super) time: TextInput,
}

impl SingleCommitForm {
    pub(super) fn new(commit: CommitDetail) -> Self {
        Self {
            message: TextInput::new(commit.message.as_deref().unwrap_or_default().to_string()),
            date: TextInput::new(commit.committer_date.format("%Y-%m-%d").to_string()),
            time: TextInput::new(commit.committer_date.format("%H:%M:%S").to_string()),
            commit,
            focus: SingleField::Message,
        }
    }

    pub(super) fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up | KeyCode::Down => {
                let fields = [SingleField::Message, SingleField::Date, SingleField::Time];
                self.focus = fields[cycle(self.focus as usize, fields.len(), key == KeyCode::Up)];
            }
            KeyCode::Char(' ') if self.focus != SingleField::Message => {}
            _ => {
                let input = match self.focus {
                    SingleField::Message => &mut self.message,
                    SingleField::Date => &mut self.date,
                    SingleField::Time => &mut self.time,
                };
                input.handle_key(key);
            }
        }
    }

    pub(super) fn prepare_edit(&self) -> Result<Option<CommitEdit>, EditError> {
        let input = format!("{} {}", self.date.text, self.time.text);
        let date = NaiveDateTime::parse_from_str(&input, "%Y-%m-%d %H:%M:%S")?.and_utc();
        if date.nanosecond() >= 1_000_000_000 {
            return Err(EditError::LeapSecond);
        }
        let dates = (date != self.commit.committer_date).then_some(CommitDates {
            author: date,
            committer: date,
        });
        let original = self.commit.message.as_deref().unwrap_or_default();
        let message = (self.message.text != original).then(|| self.message.text.clone());
        Ok(
            (message.is_some() || dates.is_some()).then_some(CommitEdit {
                id: self.commit.id,
                message,
                dates,
            }),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum MessageField {
    #[default]
    UseRegex,
    SearchAll,
    CaseSensitive,
    Before,
    After,
}

#[derive(Debug, Default)]
pub(super) struct MessageForm {
    pub(super) focus: MessageField,
    pub(super) before: TextInput,
    pub(super) after: TextInput,
    pub(super) use_regex: bool,
    pub(super) search_all: bool,
    pub(super) case_sensitive: bool,
}

impl MessageForm {
    pub(super) fn handle_key(&mut self, key: KeyCode) {
        if matches!(key, KeyCode::Up | KeyCode::Down) {
            let fields = [
                MessageField::UseRegex,
                MessageField::SearchAll,
                MessageField::CaseSensitive,
                MessageField::Before,
                MessageField::After,
            ];
            self.focus = fields[cycle(self.focus as usize, fields.len(), key == KeyCode::Up)];
            return;
        }

        match (self.focus, key) {
            (MessageField::UseRegex, KeyCode::Char(' ')) => self.use_regex = !self.use_regex,
            (MessageField::SearchAll, KeyCode::Char(' ')) => self.search_all = !self.search_all,
            (MessageField::CaseSensitive, KeyCode::Char(' ')) => {
                self.case_sensitive = !self.case_sensitive;
            }
            (MessageField::Before, _) => self.before.handle_key(key),
            (MessageField::After, _) => self.after.handle_key(key),
            _ => {}
        }
    }

    pub(super) fn compile_filter(&self) -> Result<Option<MessageFilter<'_>>, EditError> {
        if self.before.text.is_empty() {
            return Ok(None);
        }

        let pattern = if self.use_regex {
            Cow::Borrowed(self.before.text.as_str())
        } else {
            Cow::Owned(regex::escape(&self.before.text))
        };
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(!self.case_sensitive)
            .build()?;
        Ok(Some(MessageFilter {
            regex,
            replacement: self.after.as_str(),
            expand_captures: self.use_regex,
            limit: usize::from(!self.search_all),
        }))
    }
}

pub(super) struct MessageFilter<'a> {
    regex: Regex,
    replacement: &'a str,
    expand_captures: bool,
    limit: usize,
}

impl MessageFilter<'_> {
    pub(super) fn changed_message<'a>(&self, message: Option<&'a str>) -> Option<Cow<'a, str>> {
        let message = message?;
        let replacement = if self.expand_captures {
            self.regex.replacen(message, self.limit, self.replacement)
        } else {
            self.regex
                .replacen(message, self.limit, NoExpand(self.replacement))
        };
        (replacement != message).then_some(replacement)
    }
}

#[derive(Debug, Default)]
pub(super) struct DateForm {
    adjustments: [i32; 6],
    focus: usize,
}

impl DateForm {
    pub(super) fn handle_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Left | KeyCode::Right => {
                self.focus = cycle(self.focus, self.adjustments.len(), key == KeyCode::Left);
            }
            KeyCode::Up => self.adjustments[self.focus] += 1,
            KeyCode::Down => self.adjustments[self.focus] -= 1,
            _ => {}
        }
    }

    pub(super) fn fields(&self) -> impl Iterator<Item = (&'static str, i32, bool)> {
        ["Year", "Month", "Day", "Hour", "Minute", "Second"]
            .into_iter()
            .zip(self.adjustments)
            .enumerate()
            .map(|(index, (label, value))| (label, value, index == self.focus))
    }

    pub(super) fn changed_dates(
        &self,
        commit: &CommitDetail,
    ) -> Result<Option<CommitDates>, EditError> {
        let [years, months, days, hours, minutes, seconds] = self.adjustments.map(i64::from);
        let months = years * 12 + months;
        let seconds = days * 86_400 + hours * 3_600 + minutes * 60 + seconds;
        let adjust = |date: DateTime<Utc>| {
            let count = u32::try_from(months.unsigned_abs()).ok()?;
            let date = if months < 0 {
                date.checked_sub_months(Months::new(count))?
            } else {
                date.checked_add_months(Months::new(count))?
            };
            date.checked_add_signed(TimeDelta::seconds(seconds))
        };

        let author = DateTime::from_timestamp(commit.author_timestamp, 0).and_then(adjust);
        let committer = adjust(commit.committer_date);
        let (Some(author), Some(committer)) = (author, committer) else {
            return Err(EditError::DateOutOfRange);
        };
        let changed =
            author.timestamp() != commit.author_timestamp || committer != commit.committer_date;
        Ok(changed.then_some(CommitDates { author, committer }))
    }
}

fn cycle(index: usize, len: usize, backwards: bool) -> usize {
    let step = if backwards { len - 1 } else { 1 };
    (index + step) % len
}

#[cfg(test)]
mod tests {
    use git2::Oid;

    use super::*;

    #[test]
    fn plain_replacement_uses_original_unicode_boundaries_and_literal_text() {
        let mut form = MessageForm {
            before: TextInput::new("fix".into()),
            after: TextInput::new("$1".into()),
            ..MessageForm::default()
        };
        let filter = form.compile_filter().unwrap().unwrap();
        assert_eq!(filter.changed_message(Some("İfix FIX")).unwrap(), "İ$1 FIX");
        form.search_all = true;
        let filter = form.compile_filter().unwrap().unwrap();
        assert_eq!(filter.changed_message(Some("İfix FIX")).unwrap(), "İ$1 $1");

        form.use_regex = true;
        form.before = TextInput::new("(fix)".into());
        form.after = TextInput::new("<$1>".into());
        let filter = form.compile_filter().unwrap().unwrap();
        assert_eq!(
            filter.changed_message(Some("İfix FIX")).unwrap(),
            "İ<fix> <FIX>"
        );
    }

    #[test]
    fn message_filter_only_matches_available_commit_text() {
        let form = MessageForm {
            before: TextInput::new("message".into()),
            after: TextInput::new("changed".into()),
            ..MessageForm::default()
        };
        let filter = form.compile_filter().unwrap().unwrap();
        assert!(filter.changed_message(None).is_none());
        assert_eq!(
            filter.changed_message(Some("actual message")).as_deref(),
            Some("actual changed")
        );
    }

    #[test]
    fn single_commit_requires_input_to_replace_an_unavailable_message() {
        let date = DateTime::from_timestamp(1_000_000_000, 0).unwrap();
        let commit = CommitDetail {
            id: Oid::zero(),
            committer_date: date,
            author_timestamp: date.timestamp(),
            message: None,
        };
        let mut form = SingleCommitForm::new(commit);
        assert!(form.prepare_edit().unwrap().is_none());
        form.handle_key(KeyCode::Char('x'));
        let edit = form.prepare_edit().unwrap().unwrap();
        assert_eq!(edit.message.as_deref(), Some("x"));
        assert!(edit.dates.is_none());
    }

    #[test]
    fn date_adjustment_reports_changes_to_the_author_alone() {
        let author = DateTime::parse_from_rfc3339("2024-01-15T12:00:00Z").unwrap();
        let committer = DateTime::parse_from_rfc3339("2024-01-31T12:00:00Z")
            .unwrap()
            .to_utc();
        let commit = CommitDetail {
            id: Oid::zero(),
            committer_date: committer,
            author_timestamp: author.timestamp(),
            message: Some("preview date".into()),
        };
        assert!(
            DateForm::default()
                .changed_dates(&commit)
                .unwrap()
                .is_none()
        );
        let form = DateForm {
            adjustments: [0, 1, -29, 0, 0, 0],
            ..DateForm::default()
        };
        let dates = form.changed_dates(&commit).unwrap().unwrap();
        assert_eq!(dates.committer, committer);
        assert_eq!(dates.author.timestamp(), author.timestamp() + 172_800);
    }

    #[test]
    fn date_adjustment_crosses_years_clamps_months_and_then_adds_days() {
        fn date(input: &str) -> DateTime<Utc> {
            DateTime::parse_from_rfc3339(input).unwrap().to_utc()
        }
        let commit = |input| {
            let date = date(input);
            CommitDetail {
                id: Oid::zero(),
                message: Some(String::new()),
                committer_date: date,
                author_timestamp: date.timestamp(),
            }
        };
        let january = commit("2025-01-15T12:00:00Z");
        let month_end = commit("2024-01-31T12:00:00Z");
        let mut form = DateForm::default();
        form.handle_key(KeyCode::Right);
        form.handle_key(KeyCode::Down);
        assert_eq!(
            form.changed_dates(&january).unwrap().unwrap().committer,
            date("2024-12-15T12:00:00Z")
        );

        form.handle_key(KeyCode::Up);
        form.handle_key(KeyCode::Up);
        assert_eq!(
            form.changed_dates(&month_end).unwrap().unwrap().committer,
            date("2024-02-29T12:00:00Z")
        );
        form.handle_key(KeyCode::Right);
        form.handle_key(KeyCode::Up);
        assert_eq!(
            form.changed_dates(&month_end).unwrap().unwrap().committer,
            date("2024-03-01T12:00:00Z")
        );
        form.adjustments[0] = i32::MAX;
        assert!(form.changed_dates(&month_end).is_err());
    }
}
