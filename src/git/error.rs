use std::{io, path::PathBuf, str::Utf8Error};

use super::CommitId;

/// A failure while reading or rewriting Git history.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("Failed to open Git repository at {}: {source}", path.display())]
    OpenRepository {
        path: PathBuf,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("Invalid commit ID. Expected a full 40-digit hexadecimal ID.")]
    InvalidCommitId,
    #[error("Invalid timestamp for commit {0}")]
    InvalidCommitTime(CommitId),
    #[error("Edited timestamps must be whole seconds for commit {0}.")]
    InvalidEditTime(CommitId),
    #[error("Commit message for {0} contains a NUL byte.")]
    InvalidEditMessage(CommitId),
    #[error("More than one edit was supplied for commit {0}.")]
    DuplicateEdit(CommitId),
    #[error("Commit {0} is no longer reachable from a local branch.")]
    UnreachableCommit(CommitId),
    #[error("Cannot rewrite shallow boundary commit {0}. Fetch its history first.")]
    ShallowBoundary(CommitId),
    #[error("{0}")]
    MalformedCommit(&'static str),
    #[error("Invalid parent ID: {0}")]
    InvalidParentId(#[source] Utf8Error),
    #[error("Unexpected object ID {actual} for rewritten commit {expected}.")]
    ObjectIdMismatch {
        expected: CommitId,
        actual: CommitId,
    },
    #[error("Saving requires Git (git must be on PATH).")]
    GitExecutableMissing,
    #[error("Could not update branches: {0}")]
    UpdateBranches(String),
    #[error("{operation}: {source}")]
    Io {
        operation: &'static str,
        source: io::Error,
    },
    #[error("{0}")]
    Backend(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl From<git2::Error> for Error {
    fn from(source: git2::Error) -> Self {
        Self::Backend(Box::new(source))
    }
}
