use chrono::{DateTime, Utc};
use tokio::sync::{Mutex};
use git2::{Repository, Sort};

use crate::error::Error;

#[derive(Debug, Clone)]
pub struct Commit {
    pub date: DateTime<Utc>,
    pub message: String,
}

lazy_static::lazy_static! {
    static ref REPOSITORY: Mutex<Option<Repository>> = Mutex::new(None);
}

pub async fn open_repository(path: &str) -> Result<(), Error> {
    let rep = Repository::open(path)
    .map_err(|e| Error::GitNotOpened(format!("Failed to open Git repository at {}: {}", path, e)))?;

    // dbg!(&rep.path());

    let mut repo_lock = REPOSITORY.lock().await;
    *repo_lock = Some(rep);
    
    Ok(())
}

pub async fn get_commits() -> Result<Vec<Commit>, Error> {
    let repo_lock = REPOSITORY.lock().await;
    let repo = repo_lock.as_ref().ok_or_else(|| Error::GitNotOpened("Git repository is not opened".to_string()))?;

    let mut revwalk = repo.revwalk()
        .map_err(|e| Error::GitError(format!("Failed to create revwalk: {}", e)))?;
    revwalk.set_sorting(Sort::REVERSE)
        .map_err(|e| Error::GitError(format!("Failed to set revwalk sorting: {}", e)))?;

    revwalk.push_head()
        .map_err(|e| Error::GitError(format!("Failed to push HEAD to revwalk: {}", e)))?;

    let mut commits = Vec::new();
    for oid_result in revwalk {
        let oid = oid_result
            .map_err(|e| Error::GitError(format!("Failed to get OID from revwalk: {}", e)))?;
        let commit = repo.find_commit(oid)
            .map_err(|e| Error::GitError(format!("Failed to find commit {}: {}", oid, e)))?;

        let seconds = commit.time().seconds();

        commits.push(
            Commit {
                date: DateTime::<Utc>::from_timestamp(
                    seconds,
                    0,
                )
                .ok_or_else(|| Error::GitError(format!("Invalid timestamp for commit {}", oid)))?,
                message: commit.message().unwrap_or("<no message>").to_string(),
            }
        );
    }
    Ok(commits)
}

// pub async fn get_repository() -> Result<Repository, Error> {
//     let repo_lock = REPOSITORY.lock().await;


// }