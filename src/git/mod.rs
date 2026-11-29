use chrono::{DateTime, Utc};
use git2::{BranchType, Oid, Repository, Sort};
use tokio::sync::Mutex;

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

lazy_static::lazy_static! {
    static ref REPOSITORY: Mutex<Option<Repository>> = Mutex::new(None);
}

pub async fn open_repository(path: &str) -> Result<(), Error> {
    let rep = Repository::open(path).map_err(|e| {
        Error::GitNotOpened(format!("Failed to open Git repository at {}: {}", path, e))
    })?;

    let mut repo_lock = REPOSITORY.lock().await;
    *repo_lock = Some(rep);

    Ok(())
}

pub async fn get_commits() -> Result<Vec<CommitDetail>, Error> {
    let repo_lock = REPOSITORY.lock().await;
    let repo = repo_lock
        .as_ref()
        .ok_or_else(|| Error::GitNotOpened("Git repository is not opened".to_string()))?;

    let branches = local_branch_tips(repo)?;
    let mut commits = Vec::new();

    for oid in walk_commits(repo, &branches)? {
        let oid = oid.map_err(git_error)?;
        let commit = repo.find_commit(oid).map_err(git_error)?;
        let date = DateTime::from_timestamp(commit.time().seconds(), 0)
            .ok_or_else(|| Error::GitError(format!("Invalid timestamp for commit {oid}")))?;
        let detail = CommitDetail {
            id: oid,
            date,
            author_timestamp: commit.author().when().seconds(),
            message: commit
                .message()
                .unwrap_or("<no message>")
                .trim_end_matches('\n')
                .to_string(),
        };
        commits.push(detail);
    }

    Ok(commits)
}

pub async fn prepare_rewrite(edits: Vec<CommitEdit>) -> Result<RewritePlan, Error> {
    let repo_lock = REPOSITORY.lock().await;
    let repo = repo_lock
        .as_ref()
        .ok_or_else(|| Error::GitNotOpened("Git repository is not opened".to_string()))?;

    RewritePlan::prepare(repo, edits)
}

pub async fn apply_rewrite(plan: RewritePlan) -> Result<(), Error> {
    let repo_lock = REPOSITORY.lock().await;
    let repo = repo_lock
        .as_ref()
        .ok_or_else(|| Error::GitNotOpened("Git repository is not opened".to_string()))?;

    plan.apply(repo)
}

#[derive(Debug)]
struct BranchTip {
    name: Vec<u8>,
    oid: Oid,
}

fn local_branch_tips(repo: &Repository) -> Result<Vec<BranchTip>, Error> {
    let mut tips = Vec::new();
    for branch in repo.branches(Some(BranchType::Local)).map_err(git_error)? {
        let (branch, _) = branch.map_err(git_error)?;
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

fn walk_commits<'repo>(
    repo: &'repo Repository,
    branches: &[BranchTip],
) -> Result<git2::Revwalk<'repo>, Error> {
    let mut walk = repo.revwalk().map_err(git_error)?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::REVERSE)
        .map_err(git_error)?;
    for branch in branches {
        walk.push(branch.oid).map_err(git_error)?;
    }
    Ok(walk)
}

fn git_error(error: git2::Error) -> Error {
    Error::GitError(error.to_string())
}
