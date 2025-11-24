use crate::git::CommitDetail;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Mode {
    ViewCommits,
    EditSingleCommit,
    EditMultipleMessage,
    EditMutipleDate,
}
impl Default for Mode {
    fn default() -> Self {
        Mode::ViewCommits
    }
}
impl Mode {
    pub fn display_name(&self) -> &str {
        match self {
            Mode::ViewCommits => "View",
            Mode::EditSingleCommit => "Edit Single Commit",
            Mode::EditMultipleMessage => "Edit Multiple Message",
            Mode::EditMutipleDate => "Edit Multiple Date",
        }
    }

    pub fn get_key_bindings(&self) -> Vec<(&str, &str)> {
        match self {
            Mode::ViewCommits => vec![
                ("↑ ↓ ← →", "Navigate"),
                ("Space", "Select"),
                ("Enter", "Edit"),
                ("Ctrl+a", "Select All"),
                ("Ctrl+h", "Show keys"),
                ("Esc | Ctrl+C", "Quit"),
            ],
            Mode::EditSingleCommit => vec![
                ("Enter", "Save"),
                ("Ctrl+h", "Show keys"),
                ("Esc | Ctrl+C", "Cancel"),
            ],
            Mode::EditMultipleMessage => vec![
                ("Tab", "Switch area"),
                ("↑ ↓", "Navigate"),
                ("← →", "Move cursor / Navigate"),
                ("Space", "Toggle"),
                ("Enter", "Save"),
                ("Ctrl+h", "Show keys"),
                ("Esc | Ctrl+C", "Cancel"),
            ],
            Mode::EditMutipleDate => vec![
                ("Tab", "Switch area"),
                ("↑ ↓", "Adjust value / Navigate"),
                ("← →", "Move cursor / Navigate"),
                ("Enter", "Save"),
                ("Ctrl+h", "Show keys"),
                ("Esc | Ctrl+C", "Cancel"),
            ],
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum FocusedArea {
    GraphArea,
    ControlArea,
}
impl Default for FocusedArea {
    fn default() -> Self {
        FocusedArea::ControlArea
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum FocusedEditMessageArea {
    UseRegexCheckbox,
    SearchAllMatchesCheckbox,
    CaseSensitiveCheckbox,
    BeforeInput,
    AfterInput,
}
impl Default for FocusedEditMessageArea {
    fn default() -> Self {
        FocusedEditMessageArea::UseRegexCheckbox
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum FocusedEditSingleCommitArea {
    MessageInput,
    DateInput,
    TimeInput,
}
impl Default for FocusedEditSingleCommitArea {
    fn default() -> Self {
        FocusedEditSingleCommitArea::MessageInput
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum FocusedEditDateArea {
    YearInput,
    MonthInput,
    DayInput,
    HourInput,
    MinuteInput,
    SecondInput,
}
impl Default for FocusedEditDateArea {
    fn default() -> Self {
        FocusedEditDateArea::YearInput
    }
}

#[derive(Debug)]
pub struct CommitItem {
    pub selected: bool,
    pub commit: CommitDetail,
}

#[macro_export]
macro_rules! OK_KEY_CODES {
    () => {
        (_, KeyCode::Enter | KeyCode::Char(' '))
    };
}
#[macro_export]
macro_rules! CANCEL_KEY_CODES {
    () => {
        (_, KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q'))
            | (
                KeyModifiers::CONTROL,
                KeyCode::Char('c') | KeyCode::Char('C'),
            )
    };
}
#[macro_export]
macro_rules! HELP_KEY_CODES {
    () => {
        (
            KeyModifiers::CONTROL,
            KeyCode::Char('H') | KeyCode::Char('h'),
        )
    };
}
#[macro_export]
macro_rules! SELECT_ALL_KEY_CODES {
    () => {
        (
            KeyModifiers::CONTROL,
            KeyCode::Char('a') | KeyCode::Char('A'),
        )
    };
}
