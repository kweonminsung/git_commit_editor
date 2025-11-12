use crate::git::Commit;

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

#[derive(Debug)]
pub struct CommitItem {
    pub selected: bool,
    pub commit: Commit,
}
