use std::{collections::HashMap, fmt, path::Path, str::FromStr};

use chrono::{DateTime, Utc};
use git2::{Oid, Revwalk, Sort};

mod commit_object;
mod error;
mod references;
mod rewrite;

pub use error::Error;
use references::BranchTip;
pub use rewrite::RewritePlan;

/// The full SHA-1 object ID of a commit.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CommitId(Oid);

impl fmt::Display for CommitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl FromStr for CommitId {
    type Err = Error;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        if input.len() != 40 {
            return Err(Error::InvalidCommitId);
        }
        Oid::from_str(input)
            .map(Self)
            .map_err(|_| Error::InvalidCommitId)
    }
}

/// Changes to a commit reachable from a local branch.
#[derive(Debug)]
pub struct CommitEdit {
    /// Original ID of the commit to edit.
    pub id: CommitId,
    /// Replacement UTF-8 message. A final newline is added if missing.
    pub message: Option<String>,
    /// Replacement author and committer timestamps.
    pub dates: Option<CommitDates>,
}

/// Replacement times in UTC at whole-second precision.
///
/// The timezone offsets stored in the original commit remain in the rewritten object.
#[derive(Debug, Clone, Copy)]
pub struct CommitDates {
    pub author: DateTime<Utc>,
    pub committer: DateTime<Utc>,
}

/// A commit reachable from one or more local branches.
#[derive(Debug, Clone)]
pub struct CommitDetail {
    pub id: CommitId,
    /// Local branches whose tips point directly at this commit.
    pub branch_names: Vec<String>,
    pub committer_date: DateTime<Utc>,
    /// Author time in seconds since the Unix epoch.
    pub author_timestamp: i64,
    /// Original message, including newlines, when its encoding is UTF-8.
    pub message: Option<String>,
}

/// An open local Git repository.
pub struct Repository {
    inner: git2::Repository,
}

impl Repository {
    /// Opens a repository at the given path.
    ///
    /// The current editor supports SHA-1 repositories.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let inner = git2::Repository::open(path).map_err(|source| Error::OpenRepository {
            path: path.to_owned(),
            source: Box::new(source),
        })?;
        Ok(Self { inner })
    }

    /// Reads commits reachable from local branches, with parents before their children.
    pub fn commits(&self) -> Result<Vec<CommitDetail>, Error> {
        let repository = &self.inner;
        let branches = references::list_local_branch_tips(repository)?;
        let mut branch_names: HashMap<Oid, Vec<String>> = HashMap::new();
        for tip in &branches {
            branch_names
                .entry(tip.oid)
                .or_default()
                .push(tip.short_name());
        }
        let mut commits = Vec::new();

        for oid in walk_commits(repository, &branches)? {
            let oid = oid?;
            let id = CommitId(oid);
            let commit = repository.find_commit(oid)?;
            let committer_date = DateTime::from_timestamp(commit.time().seconds(), 0)
                .ok_or(Error::InvalidCommitTime(id))?;
            // Treat an unreadable encoding label like an absent one.
            let is_utf8 = commit
                .message_encoding()
                .unwrap_or_default()
                .is_none_or(|encoding| {
                    encoding.eq_ignore_ascii_case("UTF-8") || encoding.eq_ignore_ascii_case("UTF8")
                });
            commits.push(CommitDetail {
                id,
                branch_names: branch_names.remove(&oid).unwrap_or_default(),
                committer_date,
                author_timestamp: commit.author().when().seconds(),
                message: if is_utf8 {
                    commit.message_raw().ok().map(str::to_owned)
                } else {
                    None
                },
            });
        }

        Ok(commits)
    }

    /// Prepares a rewrite without writing objects or changing references.
    ///
    /// Supply at most one edit per commit ID. The plan borrows this repository
    /// until it is applied or dropped.
    pub fn prepare_rewrite(
        &self,
        edits: impl IntoIterator<Item = CommitEdit>,
    ) -> Result<RewritePlan<'_>, Error> {
        RewritePlan::prepare(&self.inner, edits)
    }
}

fn walk_commits<'repository>(
    repository: &'repository git2::Repository,
    branches: &[BranchTip],
) -> Result<Revwalk<'repository>, Error> {
    let mut walk = repository.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::REVERSE)?;
    for branch in branches {
        walk.push(branch.oid)?;
    }
    Ok(walk)
}
