use super::forms::{DateForm, SingleCommitForm};
use crate::git::CommitDetail;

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
    pub fn display_name(&self) -> &str {
        match self {
            Self::ViewCommits => "View",
            Self::EditSingleCommit(_) => "Edit Single Commit",
            Self::EditMultipleMessage { .. } => "Edit Multiple Message",
            Self::EditMultipleDate { .. } => "Edit Multiple Date",
        }
    }

    pub(super) fn focused_pane(&self) -> Option<PaneFocus> {
        match self {
            Self::EditMultipleMessage { focus } | Self::EditMultipleDate { focus, .. } => {
                Some(*focus)
            }
            _ => None,
        }
    }

    pub fn key_bindings(&self) -> Vec<(&str, &str)> {
        match self {
            Self::ViewCommits => vec![
                ("↑ ↓ ← →", "Navigate"),
                ("Space", "Select"),
                ("Enter", "Edit"),
                ("Ctrl+a", "Select All"),
                ("Ctrl+h", "Show keys"),
                ("Esc | Ctrl+C", "Quit"),
            ],
            Self::EditSingleCommit(_) => vec![
                ("Enter", "Save"),
                ("Ctrl+h", "Show keys"),
                ("Esc | Ctrl+C", "Cancel"),
            ],
            Self::EditMultipleMessage { .. } => vec![
                ("Tab", "Switch area"),
                ("↑ ↓", "Navigate"),
                ("← →", "Move cursor / Navigate"),
                ("Space", "Toggle"),
                ("Enter", "Save"),
                ("Ctrl+h", "Show keys"),
                ("Esc | Ctrl+C", "Cancel"),
            ],
            Self::EditMultipleDate { .. } => vec![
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PaneFocus {
    List,
    Form,
}

#[derive(Debug)]
pub(super) struct CommitItem {
    pub(super) selected: bool,
    pub(super) commit: CommitDetail,
}
