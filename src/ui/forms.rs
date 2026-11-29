use std::borrow::Cow;

use chrono::{DateTime, Months, NaiveDateTime, TimeDelta, Timelike, Utc};
use crossterm::event::KeyCode;
use regex::{NoExpand, Regex, RegexBuilder};

use crate::error::Error;
use crate::git::{CommitDates, CommitDetail, CommitEdit};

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

    pub(super) fn display(&self, focused: bool) -> Cow<'_, str> {
        if !focused {
            return Cow::Borrowed(&self.text);
        }
        let mut text = self.text.clone();
        text.insert(self.cursor_byte_index(), '│');
        Cow::Owned(text)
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

    fn cursor_byte_index(&self) -> usize {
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
            message: TextInput::new(commit.message.clone()),
            date: TextInput::new(commit.date.format("%Y-%m-%d").to_string()),
            time: TextInput::new(commit.date.format("%H:%M:%S").to_string()),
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

    pub(super) fn prepare_edit(&self) -> Result<Option<CommitEdit>, Error> {
        let input = format!("{} {}", self.date.text, self.time.text);
        let date = NaiveDateTime::parse_from_str(&input, "%Y-%m-%d %H:%M:%S")
            .map_err(|error| Error::Git(format!("Invalid date/time: {error}")))?
            .and_utc();
        if date.nanosecond() >= 1_000_000_000 {
            return Err(Error::Git(
                "Git timestamps cannot store leap seconds.".into(),
            ));
        }
        let dates = (date != self.commit.date).then_some(CommitDates {
            author: date,
            committer: date,
        });
        let message = (self.message.text != self.commit.message).then(|| self.message.text.clone());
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

    pub(super) fn compile_regex(&self) -> Result<Option<Regex>, Error> {
        if self.before.text.is_empty() {
            return Ok(None);
        }

        let pattern = if self.use_regex {
            Cow::Borrowed(self.before.text.as_str())
        } else {
            Cow::Owned(regex::escape(&self.before.text))
        };
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.case_sensitive)
            .build()
            .map(Some)
            .map_err(|error| Error::Git(format!("Invalid search pattern: {error}")))
    }

    pub(super) fn replace<'a>(&self, regex: &Regex, message: &'a str) -> Cow<'a, str> {
        let limit = usize::from(!self.search_all);
        if self.use_regex {
            regex.replacen(message, limit, self.after.text.as_str())
        } else {
            regex.replacen(message, limit, NoExpand(&self.after.text))
        }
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

    pub(super) fn adjusted_dates(&self, commit: &CommitDetail) -> Result<CommitDates, Error> {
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
        let committer = adjust(commit.date);
        match (author, committer) {
            (Some(author), Some(committer)) => Ok(CommitDates { author, committer }),
            _ => Err(Error::Git("Date adjustment is out of range.".into())),
        }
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
        let regex = form.compile_regex().unwrap().unwrap();
        assert_eq!(form.replace(&regex, "İfix FIX"), "İ$1 FIX");
        form.search_all = true;
        assert_eq!(form.replace(&regex, "İfix FIX"), "İ$1 $1");

        form.use_regex = true;
        form.before = TextInput::new("(fix)".into());
        form.after = TextInput::new("<$1>".into());
        let regex = form.compile_regex().unwrap().unwrap();
        assert_eq!(form.replace(&regex, "İfix FIX"), "İ<fix> <FIX>");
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
                message: String::new(),
                date,
                author_timestamp: date.timestamp(),
            }
        };
        let january = commit("2025-01-15T12:00:00Z");
        let month_end = commit("2024-01-31T12:00:00Z");
        let mut form = DateForm::default();
        form.handle_key(KeyCode::Right);
        form.handle_key(KeyCode::Down);
        assert_eq!(
            form.adjusted_dates(&january).unwrap().committer,
            date("2024-12-15T12:00:00Z")
        );

        form.handle_key(KeyCode::Up);
        form.handle_key(KeyCode::Up);
        assert_eq!(
            form.adjusted_dates(&month_end).unwrap().committer,
            date("2024-02-29T12:00:00Z")
        );
        form.handle_key(KeyCode::Right);
        form.handle_key(KeyCode::Up);
        assert_eq!(
            form.adjusted_dates(&month_end).unwrap().committer,
            date("2024-03-01T12:00:00Z")
        );
        form.adjustments[0] = i32::MAX;
        assert!(form.adjusted_dates(&month_end).is_err());
    }
}
