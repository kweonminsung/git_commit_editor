use crossterm::event::{EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::{FutureExt, StreamExt};
use ratatui::DefaultTerminal;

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
    /// Event stream.
    pub event_stream: EventStream,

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

    /// Show confirm popup.
    pub show_confirm_popup: bool,
    /// Confirm popup message.
    pub confirm_popup_message: String,

    /// Show help popup.
    pub show_help_popup: bool,

    /// Currently focused area in EditSingleCommit mode.
    pub focused_edit_single_commit_area: FocusedEditSingleCommitArea,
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
            .iter()
            .map(|c| CommitItem {
                selected: false,
                commit: c.clone(),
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

        while self.running {
            terminal
                .draw(|frame| components::draw(&mut self, frame))
                .map_err(|e| Error::UIDrawError(format!("Failed to draw UI: {}", e)))?;
            self.handle_crossterm_events().await?;
        }
        Ok(())
    }

    async fn handle_crossterm_events(&mut self) -> Result<(), Error> {
        let event = self.event_stream.next().fuse().await;
        match event {
            Some(Ok(evt)) => match evt {
                crossterm::event::Event::Key(key) if key.kind == KeyEventKind::Press => {
                    self.on_key_event(key).await;
                }
                crossterm::event::Event::Mouse(_) => {}
                crossterm::event::Event::Resize(_, _) => {}
                _ => {}
            },
            _ => {}
        }
        Ok(())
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

        if self.show_confirm_popup {
            match (key.modifiers, key.code) {
                OK_KEY_CODES!() => {
                    self.clear_confirm_popup();

                    match self.mode {
                        Mode::EditSingleCommit => {
                            if let Err(e) = self.apply_single_commit_changes().await {
                                self.set_alert_popup(format!("Failed to apply changes: {}", e));
                            } else {
                                self.mode = Mode::ViewCommits;
                                self.focused_area = FocusedArea::ControlArea;
                            }
                        }
                        Mode::EditMultipleMessage => {
                            if let Err(e) = self.apply_multiple_message_changes().await {
                                self.set_alert_popup(format!("Failed to apply changes: {}", e));
                            } else {
                                self.mode = Mode::ViewCommits;
                                self.focused_area = FocusedArea::ControlArea;
                                self.focused_edit_message_area = FocusedEditMessageArea::default();
                            }
                        }
                        Mode::EditMutipleDate => {
                            if let Err(e) = self.apply_multiple_date_changes().await {
                                self.set_alert_popup(format!("Failed to apply changes: {}", e));
                            } else {
                                self.mode = Mode::ViewCommits;
                                self.focused_area = FocusedArea::ControlArea;
                                self.focused_edit_date_area = FocusedEditDateArea::default();
                            }
                        }
                        _ => {}
                    }
                }
                CANCEL_KEY_CODES!() => {
                    self.clear_confirm_popup();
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
                            self.mode = Mode::EditSingleCommit;
                            // Initialize single commit edit fields with current commit data
                            let commit = &self.commit_items[self.graph_area_vertical_scroll].commit;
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
                            self.mode = Mode::EditMutipleDate;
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
                    self.mode = Mode::ViewCommits;
                    self.focused_area = FocusedArea::ControlArea;
                    self.focused_edit_message_area = FocusedEditMessageArea::default();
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
                } else if self.mode == Mode::EditMutipleDate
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
                } else if self.mode == Mode::EditMutipleDate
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
                            || self.mode == Mode::EditMutipleDate)
                            && self.focused_area == FocusedArea::GraphArea))
                {
                    // Horizontal scroll in ViewCommits mode or Edit modes when GraphArea is focused
                    self.graph_area_horizontal_scroll -= 1;
                    self.graph_area_horizontal_scroll_state = self
                        .graph_area_horizontal_scroll_state
                        .position(self.graph_area_horizontal_scroll);
                } else if self.mode == Mode::EditMutipleDate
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
                            if self.before_input_cursor > 0 {
                                self.before_input_cursor -= 1;
                            }
                        }
                        FocusedEditMessageArea::AfterInput => {
                            if self.after_input_cursor > 0 {
                                self.after_input_cursor -= 1;
                            }
                        }
                        _ => {}
                    }
                }
            }
            (_, KeyCode::Right) => {
                if self.mode == Mode::ViewCommits
                    || ((self.mode == Mode::EditMultipleMessage
                        || self.mode == Mode::EditMutipleDate)
                        && self.focused_area == FocusedArea::GraphArea)
                {
                    // Horizontal scroll in ViewCommits mode or Edit modes when GraphArea is focused
                    self.graph_area_horizontal_scroll += 1;
                    self.graph_area_horizontal_scroll_state = self
                        .graph_area_horizontal_scroll_state
                        .position(self.graph_area_horizontal_scroll);
                } else if self.mode == Mode::EditMutipleDate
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
            (_, KeyCode::Char(' ')) => {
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
                } else if self.mode == Mode::ViewCommits {
                    if let Some(item) = self.commit_items.get_mut(self.graph_area_vertical_scroll) {
                        item.selected = !item.selected;
                    }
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
                        FocusedEditMessageArea::BeforeInput => {
                            if self.before_input_cursor > 0 {
                                self.before_input_cursor -= 1;
                                let byte_idx = Self::char_to_byte_index(
                                    &self.commit_msg_before_input,
                                    self.before_input_cursor,
                                );
                                self.commit_msg_before_input.remove(byte_idx);
                            }
                        }
                        FocusedEditMessageArea::AfterInput => {
                            if self.after_input_cursor > 0 {
                                self.after_input_cursor -= 1;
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
                match self.mode {
                    Mode::ViewCommits => {
                        if self.count_selected_commits() == 0 {
                            self.set_alert_popup(
                                "Please select at least one commit to edit.".to_string(),
                            );
                            return;
                        }
                        self.set_edit_mode_select_popup();
                    }
                    Mode::EditSingleCommit => {
                        // Show confirm popup
                        self.set_confirm_popup("Apply changes to the selected commit?".to_string());
                    }
                    Mode::EditMultipleMessage => {
                        // Show confirm popup
                        let change_count = self.count_commits_with_changes();
                        if change_count == 0 {
                            self.set_alert_popup("No changes to apply.".to_string());
                        } else {
                            self.set_confirm_popup(format!(
                                "Apply changes to {} commit(s)?",
                                change_count
                            ));
                        }
                    }
                    Mode::EditMutipleDate => {
                        // Show confirm popup
                        let selected_count = self.count_selected_commits();
                        if selected_count == 0 {
                            self.set_alert_popup("No commits selected.".to_string());
                        } else {
                            self.set_confirm_popup(format!(
                                "Apply date adjustment to {} commit(s)?",
                                selected_count
                            ));
                        }
                    }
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

    pub fn apply_message_filter(&self, message: &str) -> String {
        if self.commit_msg_before_input.is_empty() {
            return message.to_string();
        }

        if self.use_regex_filter {
            // Use regex
            match regex::Regex::new(&self.commit_msg_before_input) {
                Ok(re) => {
                    if self.case_sensitive_filter {
                        if self.search_all_matches {
                            re.replace_all(message, self.commit_msg_after_input.as_str())
                                .to_string()
                        } else {
                            re.replace(message, self.commit_msg_after_input.as_str())
                                .to_string()
                        }
                    } else {
                        // Case insensitive regex
                        match regex::RegexBuilder::new(&self.commit_msg_before_input)
                            .case_insensitive(true)
                            .build()
                        {
                            Ok(re_ci) => {
                                if self.search_all_matches {
                                    re_ci
                                        .replace_all(message, self.commit_msg_after_input.as_str())
                                        .to_string()
                                } else {
                                    re_ci
                                        .replace(message, self.commit_msg_after_input.as_str())
                                        .to_string()
                                }
                            }
                            Err(_) => message.to_string(),
                        }
                    }
                }
                Err(_) => message.to_string(),
            }
        } else {
            // Plain text replacement
            if self.search_all_matches {
                // Replace all occurrences
                if self.case_sensitive_filter {
                    message.replace(&self.commit_msg_before_input, &self.commit_msg_after_input)
                } else {
                    // Case insensitive plain text replacement (all matches)
                    let lower_message = message.to_lowercase();
                    let lower_pattern = self.commit_msg_before_input.to_lowercase();

                    if lower_message.contains(&lower_pattern) {
                        let mut result = String::new();
                        let mut last_end = 0;
                        let mut search_from = 0;

                        while let Some(match_pos) =
                            message[search_from..].to_lowercase().find(&lower_pattern)
                        {
                            let actual_pos = search_from + match_pos;
                            result.push_str(&message[last_end..actual_pos]);
                            result.push_str(&self.commit_msg_after_input);
                            last_end = actual_pos + self.commit_msg_before_input.len();
                            search_from = last_end;
                        }
                        result.push_str(&message[last_end..]);
                        result
                    } else {
                        message.to_string()
                    }
                }
            } else {
                // Replace only first occurrence
                if self.case_sensitive_filter {
                    if let Some(pos) = message.find(&self.commit_msg_before_input) {
                        let mut result = String::new();
                        result.push_str(&message[..pos]);
                        result.push_str(&self.commit_msg_after_input);
                        result.push_str(&message[pos + self.commit_msg_before_input.len()..]);
                        result
                    } else {
                        message.to_string()
                    }
                } else {
                    // Case insensitive plain text replacement (first match only)
                    let lower_message = message.to_lowercase();
                    let lower_pattern = self.commit_msg_before_input.to_lowercase();

                    if let Some(match_pos) = lower_message.find(&lower_pattern) {
                        let mut result = String::new();
                        result.push_str(&message[..match_pos]);
                        result.push_str(&self.commit_msg_after_input);
                        result.push_str(&message[match_pos + self.commit_msg_before_input.len()..]);
                        result
                    } else {
                        message.to_string()
                    }
                }
            }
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

    fn set_confirm_popup(&mut self, message: String) {
        self.confirm_popup_message = message;
        self.show_confirm_popup = true;
    }

    fn clear_confirm_popup(&mut self) {
        self.show_confirm_popup = false;
        self.confirm_popup_message.clear();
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

    fn count_commits_with_changes(&self) -> usize {
        self.commit_items
            .iter()
            .filter(|item| {
                item.selected
                    && self.apply_message_filter(&item.commit.message) != item.commit.message
            })
            .count()
    }

    /// Apply changes to a single selected commit
    async fn apply_single_commit_changes(&mut self) -> Result<(), Error> {
        // Parse date and time
        let date_str = format!(
            "{} {}",
            self.single_commit_date_input, self.single_commit_time_input
        );
        let parsed_date = chrono::NaiveDateTime::parse_from_str(&date_str, "%Y-%m-%d %H:%M:%S")
            .map_err(|e| Error::GitError(format!("Invalid date/time format: {}", e)))?;
        let date_time =
            chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(parsed_date, chrono::Utc);

        // Get the currently selected commit
        let commit = &self.commit_items[self.graph_area_vertical_scroll].commit;

        // Create edit with new message and date
        let edits = vec![(
            commit.id.clone(),
            Some(self.single_commit_message_input.clone()),
            Some(date_time),
        )];

        git::edit_commits_batch(edits).await?;
        self.load_commits().await?;

        Ok(())
    }

    /// Apply message changes to all selected commits
    async fn apply_multiple_message_changes(&mut self) -> Result<(), Error> {
        // Collect all edits to apply in batch
        let mut edits = Vec::new();

        for item in &self.commit_items {
            if item.selected {
                let new_message = self.apply_message_filter(&item.commit.message);
                if new_message != item.commit.message {
                    edits.push((item.commit.id.clone(), Some(new_message), None));
                }
            }
        }

        if !edits.is_empty() {
            git::edit_commits_batch(edits).await?;
            self.load_commits().await?;
        }

        Ok(())
    }

    /// Apply date adjustments to all selected commits
    async fn apply_multiple_date_changes(&mut self) -> Result<(), Error> {
        use chrono::Datelike;

        // Collect all edits to apply in batch
        let mut edits = Vec::new();

        for item in &self.commit_items {
            if item.selected {
                // Apply date adjustments
                let mut new_date = item.commit.date;

                // Add years
                if self.date_adjustment_year != 0 {
                    new_date = new_date
                        .with_year(new_date.year() + self.date_adjustment_year)
                        .ok_or_else(|| Error::GitError("Invalid year adjustment".to_string()))?;
                }

                // Add months
                if self.date_adjustment_month != 0 {
                    let total_months = new_date.month() as i32 + self.date_adjustment_month;
                    let year_offset = (total_months - 1) / 12;
                    let new_month = ((total_months - 1) % 12 + 1) as u32;

                    new_date = new_date
                        .with_year(new_date.year() + year_offset)
                        .ok_or_else(|| Error::GitError("Invalid year adjustment".to_string()))?
                        .with_month(new_month)
                        .ok_or_else(|| Error::GitError("Invalid month adjustment".to_string()))?;
                }

                // Add days
                if self.date_adjustment_day != 0 {
                    new_date = new_date + chrono::Duration::days(self.date_adjustment_day as i64);
                }

                // Add hours
                if self.date_adjustment_hour != 0 {
                    new_date = new_date + chrono::Duration::hours(self.date_adjustment_hour as i64);
                }

                // Add minutes
                if self.date_adjustment_minute != 0 {
                    new_date =
                        new_date + chrono::Duration::minutes(self.date_adjustment_minute as i64);
                }

                // Add seconds
                if self.date_adjustment_second != 0 {
                    new_date =
                        new_date + chrono::Duration::seconds(self.date_adjustment_second as i64);
                }

                edits.push((item.commit.id.clone(), None, Some(new_date)));
            }
        }

        if !edits.is_empty() {
            git::edit_commits_batch(edits).await?;
            self.load_commits().await?;
        }

        Ok(())
    }
}
