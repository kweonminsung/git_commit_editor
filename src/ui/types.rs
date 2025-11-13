use crate::git::CommitDetail;

#[derive(Debug, PartialEq)]
pub enum Mode {
    ViewCommits,
    EditMessage,
    EditSingleDate,
    EditMutipleDate,
}
impl Default for Mode {
    fn default() -> Self {
        Mode::ViewCommits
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
    CaseSensitiveCheckbox,
    BeforeInput,
    AfterInput,
}
impl Default for FocusedEditMessageArea {
    fn default() -> Self {
        FocusedEditMessageArea::UseRegexCheckbox
    }
}

#[derive(Debug)]
pub struct CommitItem {
    pub selected: bool,
    pub commit: CommitDetail,
}
