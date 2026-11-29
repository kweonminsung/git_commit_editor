use chrono::{DateTime, Utc};
use git2::{Oid, Repository, Revwalk, Sort};

use crate::error::Error;

mod commit_object;
mod references;
mod rewrite;

use references::BranchTip;
pub use rewrite::RewritePlan;

pub struct CommitEdit {
    pub id: Oid,
    pub message: Option<String>,
    pub dates: Option<CommitDates>,
}

#[derive(Clone, Copy)]
pub struct CommitDates {
    pub author: DateTime<Utc>,
    pub committer: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CommitDetail {
    pub id: Oid,
    pub branch_names: Vec<String>,
    pub committer_date: DateTime<Utc>,
    pub author_timestamp: i64,
    /// A message available to the UTF-8 editor.
    pub message: Option<String>,
}

pub fn open_repository(path: &str) -> Result<Repository, Error> {
    Repository::open(path).map_err(|source| Error::GitNotOpened {
        path: path.to_string(),
        source,
    })
}

pub fn get_commits(repository: &Repository) -> Result<Vec<CommitDetail>, Error> {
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
        let commit = repository.find_commit(oid)?;
        let committer_date = DateTime::from_timestamp(commit.time().seconds(), 0)
            .ok_or_else(|| Error::Git(format!("Invalid timestamp for commit {oid}")))?;
        let is_utf8 = commit.message_encoding().is_none_or(|encoding| {
            encoding.eq_ignore_ascii_case("UTF-8") || encoding.eq_ignore_ascii_case("UTF8")
        });
        commits.push(CommitDetail {
            id: oid,
            branch_names: branch_names.remove(&oid).unwrap_or_default(),
            committer_date,
            author_timestamp: commit.author().when().seconds(),
            message: is_utf8
                .then(|| commit.message())
                .flatten()
                .map(|message| message.trim_end_matches('\n').to_string()),
        });
    }

    Ok(commits)
}

fn walk_commits<'repository>(
    repository: &'repository Repository,
    branches: &[BranchTip],
) -> Result<Revwalk<'repository>, Error> {
    let mut walk = repository.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::REVERSE)?;
    for branch in branches {
        walk.push(branch.oid)?;
    }
    Ok(walk)
}
use std::collections::HashMap;
