use std::borrow::Cow;

use chrono::{DateTime, Months, TimeDelta, Timelike, Utc};
use crossterm::event::{EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::StreamExt;
use ratatui::DefaultTerminal;
use regex::{NoExpand, Regex, RegexBuilder};

use super::{CommitItem, Mode, components};
use crate::{
    CANCEL_KEY_CODES, HELP_KEY_CODES, OK_KEY_CODES, SELECT_ALL_KEY_CODES,
    error::Error,
    git,
    ui::types::{
        FocusedArea, FocusedEditDateArea, FocusedEditMessageArea, FocusedEditSingleCommitArea,
    },
};

#[derive(Debug, Default)]
pub struct App {
    /// Is the application running?
    pub running: bool,
    /// Current mode.
    pub mode: Mode,
    /// Currently focused area(for Edit modes).
    pub focused_area: FocusedArea,
    /// Currently focused control in control area (for EditMessage mode).
    pub focused_edit_message_area: FocusedEditMessageArea,
    /// Vertical scroll state for the graph area.
    pub graph_area_vertical_scroll_state: ratatui::widgets::ScrollbarState,
    /// Vertical scroll position for the graph area.
    pub graph_area_vertical_scroll: usize,
    /// Horizontal scroll state for the graph area.
    pub graph_area_horizontal_scroll_state: ratatui::widgets::ScrollbarState,
    /// Horizontal scroll position for the graph area.
    pub graph_area_horizontal_scroll: usize,
    /// List of commit items.
    pub commit_items: Vec<CommitItem>,
    /// Total count of commit items.
    pub commit_items_cnt: usize,

    /// Show edit mode select popup.
    pub show_edit_mode_select_popup: bool,
    /// Cursor position in edit mode select popup.
    pub edit_mode_select_popup_cursor: usize,

    /// Cursor position in before input field.
    pub before_input_cursor: usize,
    /// Cursor position in after input field.
    pub after_input_cursor: usize,
    /// Use regex filter in commit message editing.
    pub use_regex_filter: bool,
    /// Search all matches filter in commit message editing.
    pub search_all_matches: bool,
    /// Case sensitive filter in commit message editing.
    pub case_sensitive_filter: bool,
    /// Commit message before filter.
    pub commit_msg_before_input: String,
    /// Commit message after regex filter.
    pub commit_msg_after_input: String,

    /// Show alert popup.
    pub show_alert_popup: bool,
    /// Alert message.
    pub alert_popup_message: String,

    /// Rewrite prepared from the edits shown in the confirmation popup.
    pub pending_rewrite: Option<git::RewritePlan>,
    /// Confirm popup message.
    pub confirm_popup_message: String,

    /// Show help popup.
    pub show_help_popup: bool,

    /// Currently focused area in EditSingleCommit mode.
    pub focused_edit_single_commit_area: FocusedEditSingleCommitArea,
    /// Commit selected when the single-commit editor opened.
    pub single_commit_target: Option<git::CommitDetail>,
    /// Single commit message input.
    pub single_commit_message_input: String,
    /// Cursor position in single commit message input.
    pub single_commit_message_cursor: usize,
    /// Single commit date input (format: YYYY-MM-DD).
    pub single_commit_date_input: String,
    /// Cursor position in single commit date input.
    pub single_commit_date_cursor: usize,
    /// Single commit time input (format: HH:MM:SS).
    pub single_commit_time_input: String,
    /// Cursor position in single commit time input.
    pub single_commit_time_cursor: usize,

    /// Currently focused area in EditMultipleDate mode.
    pub focused_edit_date_area: FocusedEditDateArea,
    /// Date adjustment values.
    pub date_adjustment_year: i32,
    pub date_adjustment_month: i32,
    pub date_adjustment_day: i32,
    pub date_adjustment_hour: i32,
    pub date_adjustment_minute: i32,
    pub date_adjustment_second: i32,
}

impl App {
    pub fn new() -> Self {
        Self::default()
    }

    /// Convert character index to byte index for UTF-8 strings
    fn char_to_byte_index(s: &str, char_idx: usize) -> usize {
        s.char_indices()
            .nth(char_idx)
            .map(|(byte_idx, _)| byte_idx)
            .unwrap_or(s.len())
    }

    /// Get character count of a string
    fn char_count(s: &str) -> usize {
        s.chars().count()
    }

    async fn load_commits(&mut self) -> Result<(), Error> {
        self.commit_items = git::get_commits()
            .await?
            .into_iter()
            .map(|commit| CommitItem {
                selected: false,
                commit,
            })
            .collect();

        self.commit_items_cnt = self.commit_items.len();
        self.graph_area_vertical_scroll = self.commit_items_cnt.saturating_sub(1);
        self.graph_area_horizontal_scroll = 0;
        Ok(())
    }

    pub async fn run(mut self, mut terminal: DefaultTerminal) -> Result<(), Error> {
        self.running = true;

        self.load_commits().await?;
        let mut events = EventStream::new();

        while self.running {
            terminal
                .draw(|frame| components::draw(&mut self, frame))
                .map_err(|e| Error::UIDrawError(format!("Failed to draw UI: {}", e)))?;
            self.handle_crossterm_events(&mut events).await;
        }
        Ok(())
    }

    async fn handle_crossterm_events(&mut self, events: &mut EventStream) {
        if let Some(Ok(crossterm::event::Event::Key(key))) = events.next().await
            && key.kind == KeyEventKind::Press
        {
            self.on_key_event(key).await;
        }
    }

    async fn on_key_event(&mut self, key: KeyEvent) {
        if self.show_help_popup {
            self.clear_help_popup(); // Close on any key
            return;
        }

        if self.show_alert_popup {
            self.clear_alert_popup(); // Close on any key
            return;
        }

        if self.pending_rewrite.is_some() {
            match (key.modifiers, key.code) {
                OK_KEY_CODES!() => {
                    if let Some(plan) = self.pending_rewrite.take() {
                        self.apply_rewrite(plan).await;
                    }
                }
                CANCEL_KEY_CODES!() => {
                    self.pending_rewrite = None;
                }
                _ => {}
            }
            return;
        }

        if self.show_edit_mode_select_popup {
            let selected_commit_cnt = self.count_selected_commits();

            match (key.modifiers, key.code) {
                (_, KeyCode::Up) => {
                    self.edit_mode_select_popup_cursor =
                        match (selected_commit_cnt, self.edit_mode_select_popup_cursor) {
                            (1, 0) => 2,
                            (1, 1) => 0,
                            (1, 2) => 1,
                            (_, 1) => 2, // n >= 1
                            (_, 2) => 1,
                            _ => self.edit_mode_select_popup_cursor,
                        };
                }
                (_, KeyCode::Down) => {
                    self.edit_mode_select_popup_cursor =
                        match (selected_commit_cnt, self.edit_mode_select_popup_cursor) {
                            (1, 0) => 1,
                            (1, 1) => 2,
                            (1, 2) => 0,
                            (_, 1) => 2, // n >= 1
                            (_, 2) => 1,
                            _ => self.edit_mode_select_popup_cursor,
                        };
                }
                OK_KEY_CODES!() => {
                    match self.edit_mode_select_popup_cursor {
                        0 => {
                            let Some(commit) = self
                                .commit_items
                                .iter()
                                .find(|item| item.selected)
                                .map(|item| &item.commit)
                            else {
                                self.clear_edit_mode_select_popup();
                                return;
                            };
                            self.single_commit_target = Some(commit.clone());
                            self.mode = Mode::EditSingleCommit;
                            self.single_commit_message_input = commit.message.clone();
                            self.single_commit_message_cursor =
                                self.single_commit_message_input.chars().count();
                            self.single_commit_date_input =
                                commit.date.format("%Y-%m-%d").to_string();
                            self.single_commit_date_cursor =
                                self.single_commit_date_input.chars().count();
                            self.single_commit_time_input =
                                commit.date.format("%H:%M:%S").to_string();
                            self.single_commit_time_cursor =
                                self.single_commit_time_input.chars().count();
                            self.focused_edit_single_commit_area =
                                FocusedEditSingleCommitArea::default();
                        }
                        1 => self.mode = Mode::EditMultipleMessage,
                        2 => {
                            self.mode = Mode::EditMultipleDate;
                            // Initialize date adjustment values to 0
                            self.date_adjustment_year = 0;
                            self.date_adjustment_month = 0;
                            self.date_adjustment_day = 0;
                            self.date_adjustment_hour = 0;
                            self.date_adjustment_minute = 0;
                            self.date_adjustment_second = 0;
                            self.focused_edit_date_area = FocusedEditDateArea::default();
                        }
                        _ => {}
                    }
                    self.clear_edit_mode_select_popup();
                }
                CANCEL_KEY_CODES!() => {
                    self.clear_edit_mode_select_popup();
                }
                _ => {}
            }
            return;
        }

        match (key.modifiers, key.code) {
            HELP_KEY_CODES!() => {
                self.set_help_popup();
            }
            CANCEL_KEY_CODES!() => {
                if self.mode == Mode::ViewCommits {
                    self.quit();
                } else {
                    self.return_to_commit_list();
                }
            }
            SELECT_ALL_KEY_CODES!() => {
                if self.mode == Mode::ViewCommits {
                    let all_selected = self.count_selected_commits() == self.commit_items_cnt;
                    for item in &mut self.commit_items {
                        item.selected = !all_selected;
                    }
                }
            }
            (_, KeyCode::Tab | KeyCode::BackTab) => {
                if self.mode == Mode::ViewCommits {
                    return;
                }

                // Navigate between areas
                self.focused_area = match self.focused_area {
                    FocusedArea::GraphArea => FocusedArea::ControlArea,
                    FocusedArea::ControlArea => FocusedArea::GraphArea,
                };
            }
            (_, KeyCode::Up) => {
                if self.mode == Mode::EditSingleCommit {
                    // Navigate within EditSingleCommit area
                    self.focused_edit_single_commit_area =
                        match self.focused_edit_single_commit_area {
                            FocusedEditSingleCommitArea::MessageInput => {
                                FocusedEditSingleCommitArea::TimeInput
                            }
                            FocusedEditSingleCommitArea::DateInput => {
                                FocusedEditSingleCommitArea::MessageInput
                            }
                            FocusedEditSingleCommitArea::TimeInput => {
                                FocusedEditSingleCommitArea::DateInput
                            }
                        };
                } else if self.mode == Mode::EditMultipleDate
                    && self.focused_area == FocusedArea::ControlArea
                {
                    // Increase value in EditMultipleDate control area
                    match self.focused_edit_date_area {
                        FocusedEditDateArea::YearInput => self.date_adjustment_year += 1,
                        FocusedEditDateArea::MonthInput => self.date_adjustment_month += 1,
                        FocusedEditDateArea::DayInput => self.date_adjustment_day += 1,
                        FocusedEditDateArea::HourInput => self.date_adjustment_hour += 1,
                        FocusedEditDateArea::MinuteInput => self.date_adjustment_minute += 1,
                        FocusedEditDateArea::SecondInput => self.date_adjustment_second += 1,
                    }
                } else if self.mode == Mode::EditMultipleMessage
                    && self.focused_area == FocusedArea::ControlArea
                {
                    // Navigate within EditMessage control area
                    self.focused_edit_message_area = match self.focused_edit_message_area {
                        FocusedEditMessageArea::UseRegexCheckbox => {
                            FocusedEditMessageArea::AfterInput
                        }
                        FocusedEditMessageArea::SearchAllMatchesCheckbox => {
                            FocusedEditMessageArea::UseRegexCheckbox
                        }
                        FocusedEditMessageArea::CaseSensitiveCheckbox => {
                            FocusedEditMessageArea::SearchAllMatchesCheckbox
                        }
                        FocusedEditMessageArea::BeforeInput => {
                            FocusedEditMessageArea::CaseSensitiveCheckbox
                        }
                        FocusedEditMessageArea::AfterInput => FocusedEditMessageArea::BeforeInput,
                    };
                } else if (self.mode == Mode::ViewCommits
                    || self.focused_area == FocusedArea::GraphArea)
                    && self.graph_area_vertical_scroll > 0
                {
                    self.graph_area_vertical_scroll -= 1;
                    self.graph_area_vertical_scroll_state = self
                        .graph_area_vertical_scroll_state
                        .position(self.graph_area_vertical_scroll);
                }
            }
            (_, KeyCode::Down) => {
                if self.mode == Mode::EditSingleCommit {
                    // Navigate within EditSingleCommit area
                    self.focused_edit_single_commit_area =
                        match self.focused_edit_single_commit_area {
                            FocusedEditSingleCommitArea::MessageInput => {
                                FocusedEditSingleCommitArea::DateInput
                            }
                            FocusedEditSingleCommitArea::DateInput => {
                                FocusedEditSingleCommitArea::TimeInput
                            }
                            FocusedEditSingleCommitArea::TimeInput => {
                                FocusedEditSingleCommitArea::MessageInput
                            }
                        };
                } else if self.mode == Mode::EditMultipleDate
                    && self.focused_area == FocusedArea::ControlArea
                {
                    // Decrease value in EditMultipleDate control area
                    match self.focused_edit_date_area {
                        FocusedEditDateArea::YearInput => self.date_adjustment_year -= 1,
                        FocusedEditDateArea::MonthInput => self.date_adjustment_month -= 1,
                        FocusedEditDateArea::DayInput => self.date_adjustment_day -= 1,
                        FocusedEditDateArea::HourInput => self.date_adjustment_hour -= 1,
                        FocusedEditDateArea::MinuteInput => self.date_adjustment_minute -= 1,
                        FocusedEditDateArea::SecondInput => self.date_adjustment_second -= 1,
                    }
                } else if self.mode == Mode::EditMultipleMessage
                    && self.focused_area == FocusedArea::ControlArea
                {
                    // Navigate within EditMessage control area
                    self.focused_edit_message_area = match self.focused_edit_message_area {
                        FocusedEditMessageArea::UseRegexCheckbox => {
                            FocusedEditMessageArea::SearchAllMatchesCheckbox
                        }
                        FocusedEditMessageArea::SearchAllMatchesCheckbox => {
                            FocusedEditMessageArea::CaseSensitiveCheckbox
                        }
                        FocusedEditMessageArea::CaseSensitiveCheckbox => {
                            FocusedEditMessageArea::BeforeInput
                        }
                        FocusedEditMessageArea::BeforeInput => FocusedEditMessageArea::AfterInput,
                        FocusedEditMessageArea::AfterInput => {
                            FocusedEditMessageArea::UseRegexCheckbox
                        }
                    };
                } else if (self.mode == Mode::ViewCommits
                    || self.focused_area == FocusedArea::GraphArea)
                    && self.graph_area_vertical_scroll + 1 < self.commit_items_cnt
                {
                    self.graph_area_vertical_scroll += 1;
                    self.graph_area_vertical_scroll_state = self
                        .graph_area_vertical_scroll_state
                        .position(self.graph_area_vertical_scroll);
                }
            }
            (_, KeyCode::Left) => {
                if self.graph_area_horizontal_scroll > 0
                    && (self.mode == Mode::ViewCommits
                        || ((self.mode == Mode::EditMultipleMessage
                            || self.mode == Mode::EditMultipleDate)
                            && self.focused_area == FocusedArea::GraphArea))
                {
                    // Horizontal scroll in ViewCommits mode or Edit modes when GraphArea is focused
                    self.graph_area_horizontal_scroll -= 1;
                    self.graph_area_horizontal_scroll_state = self
                        .graph_area_horizontal_scroll_state
                        .position(self.graph_area_horizontal_scroll);
                } else if self.mode == Mode::EditMultipleDate
                    && self.focused_area == FocusedArea::ControlArea
                {
                    // Navigate to previous field in EditMultipleDate
                    self.focused_edit_date_area = match self.focused_edit_date_area {
                        FocusedEditDateArea::YearInput => FocusedEditDateArea::SecondInput,
                        FocusedEditDateArea::MonthInput => FocusedEditDateArea::YearInput,
                        FocusedEditDateArea::DayInput => FocusedEditDateArea::MonthInput,
                        FocusedEditDateArea::HourInput => FocusedEditDateArea::DayInput,
                        FocusedEditDateArea::MinuteInput => FocusedEditDateArea::HourInput,
                        FocusedEditDateArea::SecondInput => FocusedEditDateArea::MinuteInput,
                    };
                } else if self.mode == Mode::EditSingleCommit {
                    match self.focused_edit_single_commit_area {
                        FocusedEditSingleCommitArea::MessageInput => {
                            if self.single_commit_message_cursor > 0 {
                                self.single_commit_message_cursor -= 1;
                            }
                        }
                        FocusedEditSingleCommitArea::DateInput => {
                            if self.single_commit_date_cursor > 0 {
                                self.single_commit_date_cursor -= 1;
                            }
                        }
                        FocusedEditSingleCommitArea::TimeInput => {
                            if self.single_commit_time_cursor > 0 {
                                self.single_commit_time_cursor -= 1;
                            }
                        }
                    }
                } else if self.mode == Mode::EditMultipleMessage
                    && self.focused_area == FocusedArea::ControlArea
                {
                    match self.focused_edit_message_area {
                        FocusedEditMessageArea::BeforeInput => {
                            self.before_input_cursor = self.before_input_cursor.saturating_sub(1);
                        }
                        FocusedEditMessageArea::AfterInput => {
                            self.after_input_cursor = self.after_input_cursor.saturating_sub(1);
                        }
                        _ => {}
                    }
                }
            }
            (_, KeyCode::Right) => {
                if self.mode == Mode::ViewCommits
                    || ((self.mode == Mode::EditMultipleMessage
                        || self.mode == Mode::EditMultipleDate)
                        && self.focused_area == FocusedArea::GraphArea)
                {
                    // Horizontal scroll in ViewCommits mode or Edit modes when GraphArea is focused
                    self.graph_area_horizontal_scroll += 1;
                    self.graph_area_horizontal_scroll_state = self
                        .graph_area_horizontal_scroll_state
                        .position(self.graph_area_horizontal_scroll);
                } else if self.mode == Mode::EditMultipleDate
                    && self.focused_area == FocusedArea::ControlArea
                {
                    // Navigate to next field in EditMultipleDate
                    self.focused_edit_date_area = match self.focused_edit_date_area {
                        FocusedEditDateArea::YearInput => FocusedEditDateArea::MonthInput,
                        FocusedEditDateArea::MonthInput => FocusedEditDateArea::DayInput,
                        FocusedEditDateArea::DayInput => FocusedEditDateArea::HourInput,
                        FocusedEditDateArea::HourInput => FocusedEditDateArea::MinuteInput,
                        FocusedEditDateArea::MinuteInput => FocusedEditDateArea::SecondInput,
                        FocusedEditDateArea::SecondInput => FocusedEditDateArea::YearInput,
                    };
                } else if self.mode == Mode::EditSingleCommit {
                    match self.focused_edit_single_commit_area {
                        FocusedEditSingleCommitArea::MessageInput => {
                            let char_len = Self::char_count(&self.single_commit_message_input);
                            if self.single_commit_message_cursor < char_len {
                                self.single_commit_message_cursor += 1;
                            }
                        }
                        FocusedEditSingleCommitArea::DateInput => {
                            let char_len = Self::char_count(&self.single_commit_date_input);
                            if self.single_commit_date_cursor < char_len {
                                self.single_commit_date_cursor += 1;
                            }
                        }
                        FocusedEditSingleCommitArea::TimeInput => {
                            let char_len = Self::char_count(&self.single_commit_time_input);
                            if self.single_commit_time_cursor < char_len {
                                self.single_commit_time_cursor += 1;
                            }
                        }
                    }
                } else if self.mode == Mode::EditMultipleMessage
                    && self.focused_area == FocusedArea::ControlArea
                {
                    match self.focused_edit_message_area {
                        FocusedEditMessageArea::BeforeInput => {
                            let char_len = Self::char_count(&self.commit_msg_before_input);
                            if self.before_input_cursor < char_len {
                                self.before_input_cursor += 1;
                            }
                        }
                        FocusedEditMessageArea::AfterInput => {
                            let char_len = Self::char_count(&self.commit_msg_after_input);
                            if self.after_input_cursor < char_len {
                                self.after_input_cursor += 1;
                            }
                        }
                        _ => {}
                    }
                }
            }
            (_, KeyCode::Home) => {
                if self.mode == Mode::ViewCommits {
                    self.graph_area_vertical_scroll = 0;
                    self.graph_area_vertical_scroll_state = self
                        .graph_area_vertical_scroll_state
                        .position(self.graph_area_vertical_scroll);
                } else if self.mode == Mode::EditSingleCommit {
                    match self.focused_edit_single_commit_area {
                        FocusedEditSingleCommitArea::MessageInput => {
                            self.single_commit_message_cursor = 0;
                        }
                        FocusedEditSingleCommitArea::DateInput => {
                            self.single_commit_date_cursor = 0;
                        }
                        FocusedEditSingleCommitArea::TimeInput => {
                            self.single_commit_time_cursor = 0;
                        }
                    }
                } else if self.mode == Mode::EditMultipleMessage {
                    if self.focused_area == FocusedArea::ControlArea {
                        match self.focused_edit_message_area {
                            FocusedEditMessageArea::BeforeInput => {
                                self.before_input_cursor = 0;
                            }
                            FocusedEditMessageArea::AfterInput => {
                                self.after_input_cursor = 0;
                            }
                            _ => {}
                        }
                    } else {
                        self.graph_area_vertical_scroll = 0;
                        self.graph_area_vertical_scroll_state = self
                            .graph_area_vertical_scroll_state
                            .position(self.graph_area_vertical_scroll);
                    }
                }
            }
            (_, KeyCode::End) => {
                if self.mode == Mode::ViewCommits {
                    self.graph_area_vertical_scroll = self.commit_items_cnt.saturating_sub(1);
                    self.graph_area_vertical_scroll_state = self
                        .graph_area_vertical_scroll_state
                        .position(self.graph_area_vertical_scroll);
                } else if self.mode == Mode::EditSingleCommit {
                    match self.focused_edit_single_commit_area {
                        FocusedEditSingleCommitArea::MessageInput => {
                            self.single_commit_message_cursor =
                                Self::char_count(&self.single_commit_message_input);
                        }
                        FocusedEditSingleCommitArea::DateInput => {
                            self.single_commit_date_cursor =
                                Self::char_count(&self.single_commit_date_input);
                        }
                        FocusedEditSingleCommitArea::TimeInput => {
                            self.single_commit_time_cursor =
                                Self::char_count(&self.single_commit_time_input);
                        }
                    }
                } else if self.mode == Mode::EditMultipleMessage {
                    if self.focused_area == FocusedArea::ControlArea {
                        match self.focused_edit_message_area {
                            FocusedEditMessageArea::BeforeInput => {
                                self.before_input_cursor =
                                    Self::char_count(&self.commit_msg_before_input);
                            }
                            FocusedEditMessageArea::AfterInput => {
                                self.after_input_cursor =
                                    Self::char_count(&self.commit_msg_after_input);
                            }
                            _ => {}
                        }
                    } else {
                        self.graph_area_vertical_scroll = self.commit_items_cnt.saturating_sub(1);
                        self.graph_area_vertical_scroll_state = self
                            .graph_area_vertical_scroll_state
                            .position(self.graph_area_vertical_scroll);
                    }
                }
            }
            (_, KeyCode::Char(' '))
                if self.mode != Mode::EditSingleCommit
                    || self.focused_edit_single_commit_area
                        != FocusedEditSingleCommitArea::MessageInput =>
            {
                if self.mode == Mode::EditMultipleMessage
                    && self.focused_area == FocusedArea::ControlArea
                {
                    // Toggle checkbox or add space to input
                    match self.focused_edit_message_area {
                        FocusedEditMessageArea::UseRegexCheckbox => {
                            self.use_regex_filter = !self.use_regex_filter;
                        }
                        FocusedEditMessageArea::SearchAllMatchesCheckbox => {
                            self.search_all_matches = !self.search_all_matches;
                        }
                        FocusedEditMessageArea::CaseSensitiveCheckbox => {
                            self.case_sensitive_filter = !self.case_sensitive_filter;
                        }
                        FocusedEditMessageArea::BeforeInput => {
                            let byte_idx = Self::char_to_byte_index(
                                &self.commit_msg_before_input,
                                self.before_input_cursor,
                            );
                            self.commit_msg_before_input.insert(byte_idx, ' ');
                            self.before_input_cursor += 1;
                        }
                        FocusedEditMessageArea::AfterInput => {
                            let byte_idx = Self::char_to_byte_index(
                                &self.commit_msg_after_input,
                                self.after_input_cursor,
                            );
                            self.commit_msg_after_input.insert(byte_idx, ' ');
                            self.after_input_cursor += 1;
                        }
                    }
                } else if self.mode == Mode::ViewCommits
                    && let Some(item) = self.commit_items.get_mut(self.graph_area_vertical_scroll)
                {
                    item.selected = !item.selected;
                }
            }
            (_, KeyCode::Char(c)) => {
                if self.mode == Mode::EditSingleCommit {
                    match self.focused_edit_single_commit_area {
                        FocusedEditSingleCommitArea::MessageInput => {
                            let byte_idx = Self::char_to_byte_index(
                                &self.single_commit_message_input,
                                self.single_commit_message_cursor,
                            );
                            self.single_commit_message_input.insert(byte_idx, c);
                            self.single_commit_message_cursor += 1;
                        }
                        FocusedEditSingleCommitArea::DateInput => {
                            let byte_idx = Self::char_to_byte_index(
                                &self.single_commit_date_input,
                                self.single_commit_date_cursor,
                            );
                            self.single_commit_date_input.insert(byte_idx, c);
                            self.single_commit_date_cursor += 1;
                        }
                        FocusedEditSingleCommitArea::TimeInput => {
                            let byte_idx = Self::char_to_byte_index(
                                &self.single_commit_time_input,
                                self.single_commit_time_cursor,
                            );
                            self.single_commit_time_input.insert(byte_idx, c);
                            self.single_commit_time_cursor += 1;
                        }
                    }
                } else if self.mode == Mode::EditMultipleMessage
                    && self.focused_area == FocusedArea::ControlArea
                {
                    match self.focused_edit_message_area {
                        FocusedEditMessageArea::BeforeInput => {
                            let byte_idx = Self::char_to_byte_index(
                                &self.commit_msg_before_input,
                                self.before_input_cursor,
                            );
                            self.commit_msg_before_input.insert(byte_idx, c);
                            self.before_input_cursor += 1;
                        }
                        FocusedEditMessageArea::AfterInput => {
                            let byte_idx = Self::char_to_byte_index(
                                &self.commit_msg_after_input,
                                self.after_input_cursor,
                            );
                            self.commit_msg_after_input.insert(byte_idx, c);
                            self.after_input_cursor += 1;
                        }
                        _ => {}
                    }
                }
            }
            (_, KeyCode::Backspace) => {
                if self.mode == Mode::EditSingleCommit {
                    match self.focused_edit_single_commit_area {
                        FocusedEditSingleCommitArea::MessageInput => {
                            if self.single_commit_message_cursor > 0 {
                                self.single_commit_message_cursor -= 1;
                                let byte_idx = Self::char_to_byte_index(
                                    &self.single_commit_message_input,
                                    self.single_commit_message_cursor,
                                );
                                self.single_commit_message_input.remove(byte_idx);
                            }
                        }
                        FocusedEditSingleCommitArea::DateInput => {
                            if self.single_commit_date_cursor > 0 {
                                self.single_commit_date_cursor -= 1;
                                let byte_idx = Self::char_to_byte_index(
                                    &self.single_commit_date_input,
                                    self.single_commit_date_cursor,
                                );
                                self.single_commit_date_input.remove(byte_idx);
                            }
                        }
                        FocusedEditSingleCommitArea::TimeInput => {
                            if self.single_commit_time_cursor > 0 {
                                self.single_commit_time_cursor -= 1;
                                let byte_idx = Self::char_to_byte_index(
                                    &self.single_commit_time_input,
                                    self.single_commit_time_cursor,
                                );
                                self.single_commit_time_input.remove(byte_idx);
                            }
                        }
                    }
                } else if self.mode == Mode::EditMultipleMessage
                    && self.focused_area == FocusedArea::ControlArea
                {
                    match self.focused_edit_message_area {
                        FocusedEditMessageArea::BeforeInput if self.before_input_cursor > 0 => {
                            self.before_input_cursor -= 1;
                            let byte_idx = Self::char_to_byte_index(
                                &self.commit_msg_before_input,
                                self.before_input_cursor,
                            );
                            self.commit_msg_before_input.remove(byte_idx);
                        }
                        FocusedEditMessageArea::AfterInput if self.after_input_cursor > 0 => {
                            self.after_input_cursor -= 1;
                            let byte_idx = Self::char_to_byte_index(
                                &self.commit_msg_after_input,
                                self.after_input_cursor,
                            );
                            self.commit_msg_after_input.remove(byte_idx);
                        }
                        _ => {}
                    }
                }
            }
            (_, KeyCode::Delete) => {
                if self.mode == Mode::EditSingleCommit {
                    match self.focused_edit_single_commit_area {
                        FocusedEditSingleCommitArea::MessageInput => {
                            let char_len = Self::char_count(&self.single_commit_message_input);
                            if self.single_commit_message_cursor < char_len {
                                let byte_idx = Self::char_to_byte_index(
                                    &self.single_commit_message_input,
                                    self.single_commit_message_cursor,
                                );
                                self.single_commit_message_input.remove(byte_idx);
                            }
                        }
                        FocusedEditSingleCommitArea::DateInput => {
                            let char_len = Self::char_count(&self.single_commit_date_input);
                            if self.single_commit_date_cursor < char_len {
                                let byte_idx = Self::char_to_byte_index(
                                    &self.single_commit_date_input,
                                    self.single_commit_date_cursor,
                                );
                                self.single_commit_date_input.remove(byte_idx);
                            }
                        }
                        FocusedEditSingleCommitArea::TimeInput => {
                            let char_len = Self::char_count(&self.single_commit_time_input);
                            if self.single_commit_time_cursor < char_len {
                                let byte_idx = Self::char_to_byte_index(
                                    &self.single_commit_time_input,
                                    self.single_commit_time_cursor,
                                );
                                self.single_commit_time_input.remove(byte_idx);
                            }
                        }
                    }
                } else if self.mode == Mode::EditMultipleMessage
                    && self.focused_area == FocusedArea::ControlArea
                {
                    match self.focused_edit_message_area {
                        FocusedEditMessageArea::BeforeInput => {
                            let char_len = Self::char_count(&self.commit_msg_before_input);
                            if self.before_input_cursor < char_len {
                                let byte_idx = Self::char_to_byte_index(
                                    &self.commit_msg_before_input,
                                    self.before_input_cursor,
                                );
                                self.commit_msg_before_input.remove(byte_idx);
                            }
                        }
                        FocusedEditMessageArea::AfterInput => {
                            let char_len = Self::char_count(&self.commit_msg_after_input);
                            if self.after_input_cursor < char_len {
                                let byte_idx = Self::char_to_byte_index(
                                    &self.commit_msg_after_input,
                                    self.after_input_cursor,
                                );
                                self.commit_msg_after_input.remove(byte_idx);
                            }
                        }
                        _ => {}
                    }
                }
            }
            (_, KeyCode::Enter) => {
                if self.mode == Mode::ViewCommits {
                    if self.count_selected_commits() == 0 {
                        self.set_alert_popup("Please select at least one commit to edit.".into());
                    } else {
                        self.set_edit_mode_select_popup();
                    }
                } else if let Err(error) = self.prepare_confirmation().await {
                    self.set_alert_popup(error.to_string());
                }
            }
            _ => {}
        }
    }

    pub fn count_selected_commits(&self) -> usize {
        self.commit_items
            .iter()
            .filter(|item| item.selected)
            .count()
    }

    pub fn message_regex(&self) -> Result<Option<Regex>, Error> {
        if self.commit_msg_before_input.is_empty() {
            return Ok(None);
        }

        let pattern = if self.use_regex_filter {
            Cow::Borrowed(self.commit_msg_before_input.as_str())
        } else {
            Cow::Owned(regex::escape(&self.commit_msg_before_input))
        };
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.case_sensitive_filter)
            .build()
            .map(Some)
            .map_err(|error| Error::GitError(format!("Invalid search pattern: {error}")))
    }

    pub fn apply_message_filter<'a>(&self, regex: &Regex, message: &'a str) -> Cow<'a, str> {
        let limit = usize::from(!self.search_all_matches);
        if self.use_regex_filter {
            regex.replacen(message, limit, self.commit_msg_after_input.as_str())
        } else {
            regex.replacen(message, limit, NoExpand(&self.commit_msg_after_input))
        }
    }

    pub fn adjust_commit_dates(
        &self,
        commit: &git::CommitDetail,
    ) -> Result<git::CommitDates, Error> {
        let months =
            i64::from(self.date_adjustment_year) * 12 + i64::from(self.date_adjustment_month);
        let seconds = i64::from(self.date_adjustment_day) * 86_400
            + i64::from(self.date_adjustment_hour) * 3_600
            + i64::from(self.date_adjustment_minute) * 60
            + i64::from(self.date_adjustment_second);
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
            (Some(author), Some(committer)) => Ok(git::CommitDates { author, committer }),
            _ => Err(Error::GitError("Date adjustment is out of range.".into())),
        }
    }

    fn set_edit_mode_select_popup(&mut self) {
        self.show_edit_mode_select_popup = true;
        self.edit_mode_select_popup_cursor = if self.count_selected_commits() == 1 {
            0
        } else {
            1
        };
    }

    fn clear_edit_mode_select_popup(&mut self) {
        self.show_edit_mode_select_popup = false;
        self.edit_mode_select_popup_cursor = 0;
    }

    fn set_alert_popup(&mut self, message: String) {
        self.alert_popup_message = message;
        self.show_alert_popup = true;
    }

    fn clear_alert_popup(&mut self) {
        self.show_alert_popup = false;
        self.alert_popup_message.clear();
    }

    fn set_help_popup(&mut self) {
        self.show_help_popup = true;
    }

    fn clear_help_popup(&mut self) {
        self.show_help_popup = false;
    }

    fn quit(&mut self) {
        self.running = false;
    }

    fn return_to_commit_list(&mut self) {
        self.mode = Mode::ViewCommits;
        self.focused_area = FocusedArea::ControlArea;
        self.focused_edit_message_area = FocusedEditMessageArea::default();
        self.focused_edit_date_area = FocusedEditDateArea::default();
        self.single_commit_target = None;
    }

    async fn prepare_confirmation(&mut self) -> Result<(), Error> {
        let edits = match self.mode {
            Mode::EditSingleCommit => self.single_commit_edit()?.into_iter().collect(),
            Mode::EditMultipleMessage => self.message_edits()?,
            Mode::EditMultipleDate => self.date_edits()?,
            Mode::ViewCommits => return Ok(()),
        };
        if edits.is_empty() {
            self.set_alert_popup("No changes to apply.".into());
            return Ok(());
        }

        let message = match self.mode {
            Mode::EditSingleCommit => {
                let id = edits[0].id.to_string();
                format!("Apply changes to commit {}?", &id[..8])
            }
            Mode::EditMultipleDate => {
                format!("Apply date adjustment to {} commit(s)?", edits.len())
            }
            _ => format!("Apply changes to {} commit(s)?", edits.len()),
        };
        let plan = git::prepare_rewrite(edits).await?;
        if plan.is_empty() {
            self.set_alert_popup("No changes to apply.".into());
        } else {
            self.confirm_popup_message = message;
            self.pending_rewrite = Some(plan);
        }
        Ok(())
    }

    async fn apply_rewrite(&mut self, plan: git::RewritePlan) {
        if let Err(error) = git::apply_rewrite(plan).await {
            self.set_alert_popup(format!("Failed to apply changes: {error}"));
            return;
        }
        self.return_to_commit_list();
        if let Err(error) = self.load_commits().await {
            self.set_alert_popup(format!("Changes saved. Failed to reload commits: {error}"));
        }
    }

    fn single_commit_edit(&self) -> Result<Option<git::CommitEdit>, Error> {
        let commit = self
            .single_commit_target
            .as_ref()
            .ok_or_else(|| Error::GitError("No commit selected for editing.".into()))?;
        let input = format!(
            "{} {}",
            self.single_commit_date_input, self.single_commit_time_input
        );
        let date = chrono::NaiveDateTime::parse_from_str(&input, "%Y-%m-%d %H:%M:%S")
            .map_err(|error| Error::GitError(format!("Invalid date/time: {error}")))?
            .and_utc();
        if date.nanosecond() >= 1_000_000_000 {
            return Err(Error::GitError(
                "Git timestamps cannot store leap seconds.".into(),
            ));
        }
        let dates = (date != commit.date).then_some(git::CommitDates {
            author: date,
            committer: date,
        });
        let message = (self.single_commit_message_input != commit.message)
            .then(|| self.single_commit_message_input.clone());
        Ok(
            (message.is_some() || dates.is_some()).then_some(git::CommitEdit {
                id: commit.id,
                message,
                dates,
            }),
        )
    }

    fn message_edits(&self) -> Result<Vec<git::CommitEdit>, Error> {
        let Some(regex) = self.message_regex()? else {
            return Ok(Vec::new());
        };
        Ok(self
            .commit_items
            .iter()
            .filter(|item| item.selected)
            .filter_map(|item| {
                let commit = &item.commit;
                let message = self.apply_message_filter(&regex, &commit.message);
                (message != commit.message).then(|| git::CommitEdit {
                    id: commit.id,
                    message: Some(message.into_owned()),
                    dates: None,
                })
            })
            .collect())
    }

    fn date_edits(&self) -> Result<Vec<git::CommitEdit>, Error> {
        let mut edits = Vec::new();
        for item in self.commit_items.iter().filter(|item| item.selected) {
            let dates = self.adjust_commit_dates(&item.commit)?;
            if dates.committer != item.commit.date
                || dates.author.timestamp() != item.commit.author_timestamp
            {
                edits.push(git::CommitEdit {
                    id: item.commit.id,
                    message: None,
                    dates: Some(dates),
                });
            }
        }
        Ok(edits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(input: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(input).unwrap().to_utc()
    }

    fn commit(id: u8, message: &str, date: DateTime<Utc>) -> git::CommitDetail {
        git::CommitDetail {
            id: git2::Oid::from_bytes(&[id; 20]).unwrap(),
            message: message.into(),
            date,
            author_timestamp: date.timestamp(),
        }
    }

    #[tokio::test]
    async fn single_editor_uses_selected_commit_and_accepts_spaces() {
        let date = date("2025-01-15T12:00:00Z");
        let selected = commit(1, "selected", date);
        let mut app = App {
            commit_items: vec![
                CommitItem {
                    selected: false,
                    commit: selected.clone(),
                },
                CommitItem {
                    selected: false,
                    commit: commit(2, "under cursor", date),
                },
            ],
            commit_items_cnt: 2,
            ..App::default()
        };
        for key in [
            KeyCode::Char(' '),
            KeyCode::Down,
            KeyCode::Enter,
            KeyCode::Enter,
        ] {
            app.on_key_event(KeyEvent::new(key, KeyModifiers::NONE))
                .await;
        }
        assert_eq!(app.mode, Mode::EditSingleCommit);
        assert!(app.single_commit_edit().unwrap().is_none());

        for key in [KeyCode::Char(' '), KeyCode::Char('x')] {
            app.on_key_event(KeyEvent::new(key, KeyModifiers::NONE))
                .await;
        }
        let edit = app.single_commit_edit().unwrap().unwrap();
        assert_eq!(edit.id, selected.id);
        assert_eq!(edit.message.as_deref(), Some("selected x"));
        assert!(edit.dates.is_none());
    }

    #[test]
    fn plain_replacement_uses_original_unicode_boundaries_and_literal_text() {
        let mut app = App {
            commit_msg_before_input: "fix".into(),
            commit_msg_after_input: "$1".into(),
            ..App::default()
        };
        let regex = app.message_regex().unwrap().unwrap();
        assert_eq!(app.apply_message_filter(&regex, "İfix FIX"), "İ$1 FIX");
        app.search_all_matches = true;
        assert_eq!(app.apply_message_filter(&regex, "İfix FIX"), "İ$1 $1");

        app.use_regex_filter = true;
        app.commit_msg_before_input = "(fix)".into();
        app.commit_msg_after_input = "<$1>".into();
        let regex = app.message_regex().unwrap().unwrap();
        assert_eq!(app.apply_message_filter(&regex, "İfix FIX"), "İ<fix> <FIX>");
    }

    #[test]
    fn date_adjustment_crosses_years_clamps_months_and_then_adds_days() {
        let january = commit(1, "january", date("2025-01-15T12:00:00Z"));
        let month_end = commit(2, "month end", date("2024-01-31T12:00:00Z"));
        let mut app = App {
            date_adjustment_month: -1,
            ..App::default()
        };
        assert_eq!(
            app.adjust_commit_dates(&january).unwrap().committer,
            date("2024-12-15T12:00:00Z")
        );

        app.date_adjustment_month = 1;
        assert_eq!(
            app.adjust_commit_dates(&month_end).unwrap().committer,
            date("2024-02-29T12:00:00Z")
        );
        app.date_adjustment_day = 1;
        assert_eq!(
            app.adjust_commit_dates(&month_end).unwrap().committer,
            date("2024-03-01T12:00:00Z")
        );
        app.date_adjustment_year = i32::MAX;
        assert!(app.adjust_commit_dates(&month_end).is_err());
    }
}
