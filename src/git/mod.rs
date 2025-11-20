use chrono::{DateTime, Utc};
use git2::{Commit, Oid, Repository, Signature};
use std::collections::HashMap;
use tokio::sync::Mutex;

use crate::error::Error;

#[derive(Debug, Clone)]
pub struct CommitDetail {
    pub id: String,
    pub date: DateTime<Utc>,
    pub message: String,
}

lazy_static::lazy_static! {
    static ref REPOSITORY: Mutex<Option<Repository>> = Mutex::new(None);
}

pub async fn open_repository(path: &str) -> Result<(), Error> {
    let rep = Repository::open(path).map_err(|e| {
        Error::GitNotOpened(format!("Failed to open Git repository at {}: {}", path, e))
    })?;

    // dbg!(&rep.path());

    let mut repo_lock = REPOSITORY.lock().await;
    *repo_lock = Some(rep);

    Ok(())
}

pub async fn get_commits() -> Result<Vec<CommitDetail>, Error> {
    let repo_lock = REPOSITORY.lock().await;
    let repo = repo_lock
        .as_ref()
        .ok_or_else(|| Error::GitNotOpened("Git repository is not opened".to_string()))?;

    let mut revwalk = repo
        .revwalk()
        .map_err(|e| Error::GitError(format!("Failed to create revwalk: {}", e)))?;
    revwalk
        .set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)
        .map_err(|e| Error::GitError(format!("Failed to set revwalk sorting: {}", e)))?;

    // Get all local branches
    let branches = repo
        .branches(Some(git2::BranchType::Local))
        .map_err(|e| Error::GitError(format!("Failed to list branches: {}", e)))?;

    for branch_res in branches {
        let (branch, _) =
            branch_res.map_err(|e| Error::GitError(format!("Failed to get branch: {}", e)))?;
        if let Some(oid) = branch.get().target() {
            revwalk
                .push(oid)
                .map_err(|e| Error::GitError(format!("Failed to push branch tip: {}", e)))?;
        }
    }

    let mut commits_map: HashMap<Oid, CommitDetail> = HashMap::new();
    for oid_result in revwalk {
        let oid = oid_result
            .map_err(|e| Error::GitError(format!("Failed to get OID from revwalk: {}", e)))?;

        if commits_map.contains_key(&oid) {
            continue; // Remove duplicates
        }

        let commit = repo
            .find_commit(oid)
            .map_err(|e| Error::GitError(format!("Failed to find commit {}: {}", oid, e)))?;

        let seconds = commit.time().seconds();

        commits_map.insert(
            oid,
            CommitDetail {
                id: oid.to_string(),
                date: DateTime::<Utc>::from_timestamp(seconds, 0).ok_or_else(|| {
                    Error::GitError(format!("Invalid timestamp for commit {}", oid))
                })?,
                message: commit
                    .message()
                    .unwrap_or("<no message>")
                    .trim_end_matches('\n')
                    .to_string(),
            },
        );
    }

    // Re-sort commits by date
    let mut commits: Vec<CommitDetail> = commits_map.into_values().collect();
    commits.sort_by_key(|c| c.date);

    Ok(commits)
}

pub async fn edit_commits_batch(
    edits: Vec<(String, Option<String>, Option<DateTime<Utc>>)>,
) -> Result<(), Error> {
    if edits.is_empty() {
        return Ok(());
    }

    let repo_lock = REPOSITORY.lock().await;
    let repo = repo_lock
        .as_ref()
        .ok_or_else(|| Error::GitNotOpened("Git repository is not opened".to_string()))?;

    // 1. Get original HEAD reference name for later restoration
    let original_head_ref = repo
        .head()
        .map_err(|e| Error::GitError(format!("Failed to get HEAD: {}", e)))?
        .name()
        .ok_or_else(|| Error::GitError("HEAD reference is not valid UTF-8".to_string()))?
        .to_string();

    // 2. Collect all commits from all branches
    let mut revwalk = repo
        .revwalk()
        .map_err(|e| Error::GitError(format!("Failed to create revwalk: {}", e)))?;

    // Push all local branch tips to the revwalk
    let branches = repo
        .branches(Some(git2::BranchType::Local))
        .map_err(|e| Error::GitError(format!("Failed to list branches: {}", e)))?;
    for branch_res in branches {
        let (branch, _) =
            branch_res.map_err(|e| Error::GitError(format!("Failed to get branch: {}", e)))?;
        if let Some(oid) = branch.get().target() {
            revwalk
                .push(oid)
                .map_err(|e| Error::GitError(format!("Failed to push branch tip: {}", e)))?;
        }
    }

    revwalk
        .set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)
        .map_err(|e| Error::GitError(format!("Failed to set revwalk sorting: {}", e)))?;

    // Remove duplicate commits from multiple branches
    let mut commits_map: HashMap<Oid, Commit> = HashMap::new();
    for oid_res in revwalk {
        if let Ok(oid) = oid_res {
            if let Ok(commit) = repo.find_commit(oid) {
                if !commits_map.contains_key(&oid) {
                    commits_map.insert(oid, commit);
                }
            }
        }
    }
    // Re-sort commits by time
    let mut commits: Vec<Commit> = commits_map.into_values().collect();
    commits.sort_by_key(|c| c.time().seconds());

    // 3. Prepare edit map (commit Oid -> (new message, new date))
    let mut edit_map = HashMap::new();
    for (id_str, message, date) in edits {
        let oid = Oid::from_str(&id_str)
            .map_err(|e| Error::GitError(format!("Invalid commit ID {}: {}", id_str, e)))?;
        edit_map.insert(oid, (message, date));
    }

    // 4. Find the starting point for rewrite, find the position of the oldest commit to edit
    let first_edit_pos = commits.iter().position(|c| edit_map.contains_key(&c.id()));

    let first_edit_pos = match first_edit_pos {
        Some(pos) => pos,
        None => {
            return Ok(()); // No commits to edit in history
        }
    };

    // (old_oid -> new_oid) to find new parents
    let mut oid_mapping: HashMap<Oid, Oid> = HashMap::new();

    // 5. Rewrite commit history loop, traverse from first commit to edit to the latest
    for commit in commits.iter().skip(first_edit_pos) {
        let old_oid = commit.id();

        // 5a. Get all parent IDs of the original commit (multiple for merge commits)
        let old_parent_ids: Vec<Oid> = commit.parent_ids().collect();
        let mut new_parents: Vec<Commit> = Vec::with_capacity(commit.parent_count());

        for old_parent_id in old_parent_ids {
            // Find the new parent ID
            // - If the parent has already been rewritten (exists in oid_mapping) -> use new_oid
            // - If the parent has not been rewritten (commit before first_edit_pos) -> use old
            let new_parent_id = *oid_mapping.get(&old_parent_id).unwrap_or(&old_parent_id);

            let parent_commit = repo
                .find_commit(new_parent_id)
                .map_err(|e| Error::GitError(format!("Failed to find new parent commit: {}", e)))?;
            new_parents.push(parent_commit);
        }
        let parent_refs: Vec<&Commit> = new_parents.iter().collect();

        // 5b. Get new metadata
        let (message_opt, date_opt) = edit_map.get(&old_oid).cloned().unwrap_or((None, None));

        let author = commit.author();
        let committer = commit.committer();
        let original_time_offset = author.when().offset_minutes();

        // Create new Author and Committer signatures if new date is provided
        let (new_author, new_committer) = if let Some(date) = date_opt {
            let new_time = git2::Time::new(date.timestamp(), original_time_offset);
            let new_auth = Signature::new(
                author.name().unwrap_or(""),
                author.email().unwrap_or(""),
                &new_time,
            )
            .map_err(|e| {
                Error::GitError(format!("Failed to create new author signature: {}", e))
            })?;

            let new_comm = Signature::new(
                committer.name().unwrap_or(""),
                committer.email().unwrap_or(""),
                &new_time,
            )
            .map_err(|e| {
                Error::GitError(format!("Failed to create new committer signature: {}", e))
            })?;

            (new_auth, new_comm)
        } else {
            (author.to_owned(), committer.to_owned())
        };

        // Create new message if provided
        let new_message = if let Some(msg) = message_opt.as_deref() {
            // Add newline at the end when saving
            if msg.ends_with('\n') {
                msg.to_string()
            } else {
                format!("{}\n", msg)
            }
        } else {
            commit.message().unwrap_or("").to_string()
        };

        // Get original commit tree
        let tree = commit
            .tree()
            .map_err(|e| Error::GitError(format!("Failed to get commit tree: {}", e)))?;

        // 5c. Create new commit
        let new_oid = repo
            .commit(
                None, // Do not update HEAD now
                &new_author,
                &new_committer,
                &new_message,
                &tree,
                &parent_refs, // Retain merge history here
            )
            .map_err(|e| Error::GitError(format!("Failed to create new commit: {}", e)))?;

        // Save the (old OID -> new OID) mapping
        oid_mapping.insert(old_oid, new_oid);
    }

    // 6. Update all branch references
    let branches = repo
        .branches(Some(git2::BranchType::Local))
        .map_err(|e| Error::GitError(format!("Failed to list branches (pass 2): {}", e)))?;

    for branch_res in branches {
        let (branch, _) =
            branch_res.map_err(|e| Error::GitError(format!("Failed to get branch: {}", e)))?;

        if let Some(target_oid) = branch.get().target() {
            // Check if the commit this branch points to (target_oid) has been rewritten
            if let Some(&new_oid) = oid_mapping.get(&target_oid) {
                // Force update branch to point to new_oid if rewritten
                let branch_name = branch
                    .get()
                    .name()
                    .ok_or_else(|| Error::GitError("Branch name is not valid UTF-8".to_string()))?;
                repo.reference(branch_name, new_oid, true, "batch rewrite commits")
                    .map_err(|e| Error::GitError(format!("Failed to update branch: {}", e)))?;
            }
        }
    }

    // 7. Restore original HEAD
    repo.set_head(&original_head_ref)
        .map_err(|e| Error::GitError(format!("Failed to restore HEAD: {}", e)))?;

    Ok(())
}
