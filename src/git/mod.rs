use chrono::{DateTime, Utc};
use git2::{BranchType, Oid, Repository, Revwalk, Sort};

use crate::error::Error;

mod rewrite;

pub use rewrite::{CommitDates, CommitEdit, RewritePlan};

#[derive(Debug, Clone)]
pub struct CommitDetail {
    pub id: Oid,
    pub date: DateTime<Utc>,
    pub author_timestamp: i64,
    pub message: String,
}

pub fn open_repository(path: &str) -> Result<Repository, Error> {
    Repository::open(path).map_err(|source| Error::GitNotOpened {
        path: path.to_string(),
        source,
    })
}

pub fn get_commits(repository: &Repository) -> Result<Vec<CommitDetail>, Error> {
    let branches = list_local_branch_tips(repository)?;
    let mut commits = Vec::new();

    for oid in walk_commits(repository, &branches)? {
        let oid = oid?;
        let commit = repository.find_commit(oid)?;
        let date = DateTime::from_timestamp(commit.time().seconds(), 0)
            .ok_or_else(|| Error::Git(format!("Invalid timestamp for commit {oid}")))?;
        commits.push(CommitDetail {
            id: oid,
            date,
            author_timestamp: commit.author().when().seconds(),
            message: commit
                .message()
                .unwrap_or("<no message>")
                .trim_end_matches('\n')
                .to_string(),
        });
    }

    Ok(commits)
}

#[derive(Debug)]
struct BranchTip {
    name: Vec<u8>,
    oid: Oid,
}

fn list_local_branch_tips(repository: &Repository) -> Result<Vec<BranchTip>, Error> {
    let mut tips = Vec::new();
    for branch in repository.branches(Some(BranchType::Local))? {
        let (branch, _) = branch?;
        let reference = branch.get();
        if let Some(oid) = reference.target() {
            tips.push(BranchTip {
                name: reference.name_bytes().to_vec(),
                oid,
            });
        }
    }
    Ok(tips)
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
