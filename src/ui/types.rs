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

#[derive(Debug)]
pub struct CommitItem {
    pub selected: bool,
    pub commit: Commit,
}
