use gitedit::CommitDetail;

use super::forms::{DateForm, SingleCommitForm};

#[derive(Debug, Default)]
pub(super) enum Mode {
    #[default]
    ViewCommits,
    EditSingleCommit(SingleCommitForm),
    EditMultipleMessage {
        focus: PaneFocus,
    },
    EditMultipleDate {
        form: DateForm,
        focus: PaneFocus,
    },
}

impl Mode {
    pub(super) fn focused_pane(&self) -> Option<PaneFocus> {
        match self {
            Self::EditMultipleMessage { focus, .. } | Self::EditMultipleDate { focus, .. } => {
                Some(*focus)
            }
            _ => None,
        }
    }

    pub(super) fn key_bindings(&self) -> &'static [&'static str] {
        match self {
            Self::ViewCommits => &[
                "↑/↓  Move between commits",
                "←/→  Scroll long rows",
                "Home/End  First or last commit",
                "Space  Toggle selection",
                "Ctrl+A  Select or clear all",
                "Enter  Choose an edit mode",
                "Esc / Ctrl+C  Quit",
                "Yellow cursor · Blue selection",
            ],
            Self::EditSingleCommit(_) => &[
                "↑/↓  Move between lines",
                "←/→  Move the cursor",
                "Tab / Shift+Tab  Change field",
                "Ctrl+J  Insert a message line",
                "Home/End  Start or end of line",
                "Enter  Review changes",
                "Esc / Ctrl+C  Cancel editing",
                "Date and time are entered in UTC.",
            ],
            Self::EditMultipleMessage { .. } => &[
                "Tab  Switch preview and inputs",
                "↑/↓  Move between fields or commits",
                "←/→  Move cursor or scroll rows",
                "Space  Toggle the focused option",
                "All  Replace every match per commit",
                "Case  Match case",
                "Enter  Review changes",
                "Esc / Ctrl+C  Cancel editing",
                "Yellow cursor · Blue selection",
                "Green changed row",
            ],
            Self::EditMultipleDate { .. } => &[
                "Tab  Switch preview and inputs",
                "←/→  Change unit or scroll rows",
                "↑/↓  Adjust value or move between commits",
                "Enter  Review changes",
                "Esc / Ctrl+C  Cancel editing",
                "Yellow cursor · Blue selection",
                "Green changed row",
                "Adjustments are calculated in UTC.",
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PaneFocus {
    List,
    Form,
}

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Previous,
    Next,
}

impl Direction {
    pub(super) fn cycle(self, index: usize, count: usize) -> usize {
        let step = match self {
            Self::Previous => count - 1,
            Self::Next => 1,
        };
        (index + step) % count
    }
}

#[derive(Debug)]
pub(super) struct CommitItem {
    pub(super) selected: bool,
    pub(super) commit: CommitDetail,
}
