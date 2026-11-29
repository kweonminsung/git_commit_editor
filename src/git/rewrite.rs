use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    process::{Command, Stdio},
};

use chrono::{DateTime, Utc};
use git2::{ObjectType, Oid, Repository};

use super::{BranchTip, git_error, local_branch_tips, walk_commits};
use crate::error::Error;

#[cfg(test)]
mod tests;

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

#[derive(Debug)]
pub struct RewritePlan {
    objects: Vec<(Oid, Vec<u8>)>,
    references: Vec<(BranchTip, Oid)>,
    pub signatures_removed: usize,
}

impl RewritePlan {
    pub(super) fn prepare(repo: &Repository, edits: Vec<CommitEdit>) -> Result<Self, Error> {
        let mut edits: HashMap<_, _> = edits.into_iter().map(|edit| (edit.id, edit)).collect();
        let branches = local_branch_tips(repo)?;
        let shallow_roots = shallow_roots(repo)?;
        let odb = repo.odb().map_err(git_error)?;
        let mut replacements = HashMap::new();
        let mut objects = Vec::new();
        let mut signatures_removed = 0;

        for oid in walk_commits(repo, &branches)? {
            let oid = oid.map_err(git_error)?;
            let edit = edits.remove(&oid);
            if edit.is_none() && replacements.is_empty() {
                continue;
            }

            let commit = repo.find_commit(oid).map_err(git_error)?;
            let parent_changed = commit.parent_ids().any(|id| replacements.contains_key(&id));
            if edit.is_none() && !parent_changed {
                continue;
            }

            let mut edit = edit;
            if let Some(edit) = &mut edit
                && edit.dates.is_some_and(|dates| {
                    dates.author.timestamp() == commit.author().when().seconds()
                        && dates.committer.timestamp() == commit.time().seconds()
                })
            {
                edit.dates = None;
            }
            let object = odb.read(oid).map_err(git_error)?;
            let Some((bytes, removed_signature)) =
                rewrite_commit(object.data(), edit, &replacements, parent_changed)?
            else {
                continue;
            };
            let new_oid = Oid::hash_object(ObjectType::Commit, &bytes).map_err(git_error)?;
            if new_oid != oid {
                if shallow_roots.contains(&oid) {
                    return Err(Error::GitError(format!(
                        "Cannot rewrite shallow boundary commit {oid}. Fetch its history first."
                    )));
                }
                signatures_removed += usize::from(removed_signature);
                replacements.insert(oid, new_oid);
                objects.push((new_oid, bytes));
            }
        }
        if let Some(oid) = edits.keys().next() {
            return Err(Error::GitError(format!(
                "Commit {oid} is no longer reachable from a local branch."
            )));
        }

        let references = branches
            .into_iter()
            .filter_map(|tip| replacements.get(&tip.oid).map(|&new_id| (tip, new_id)))
            .collect();

        Ok(Self {
            objects,
            references,
            signatures_removed,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.references.is_empty()
    }

    pub(super) fn apply(self, repo: &Repository) -> Result<(), Error> {
        if self.is_empty() {
            return Ok(());
        }

        let odb = repo.odb().map_err(git_error)?;
        for (expected_oid, bytes) in self.objects {
            let oid = odb.write(ObjectType::Commit, &bytes).map_err(git_error)?;
            if oid != expected_oid {
                return Err(Error::GitError(format!(
                    "Unexpected object ID {oid} for rewritten commit {expected_oid}."
                )));
            }
        }

        update_references(repo, &self.references)
    }
}

fn shallow_roots(repo: &Repository) -> Result<HashSet<Oid>, Error> {
    if !repo.is_shallow() {
        return Ok(HashSet::new());
    }

    // Replacing one of these IDs would leave the new commit pointing at missing history.
    let roots = fs::read_to_string(repo.commondir().join("shallow"))
        .map_err(|error| Error::GitError(format!("Cannot read shallow history: {error}")))?;
    roots
        .lines()
        .map(|line| Oid::from_str(line).map_err(git_error))
        .collect()
}

fn rewrite_commit(
    original: &[u8],
    edit: Option<CommitEdit>,
    replacements: &HashMap<Oid, Oid>,
    parent_changed: bool,
) -> Result<Option<(Vec<u8>, bool)>, Error> {
    let separator = original
        .windows(2)
        .position(|bytes| bytes == b"\n\n")
        .ok_or_else(|| Error::GitError("Commit headers are missing a message separator.".into()))?;
    let (headers, original_message) = original.split_at(separator + 2);
    let (mut message, dates) = edit.map_or((None, None), |edit| (edit.message, edit.dates));
    if let Some(message) = &mut message
        && !message.ends_with('\n')
    {
        message.push('\n');
    }
    let message = message.as_deref().map_or(original_message, str::as_bytes);
    let message_changed = message != original_message;
    if !parent_changed && !message_changed && dates.is_none() {
        return Ok(None);
    }
    let mut rewritten = Vec::with_capacity(original.len());
    let mut signature_removed = false;
    let mut skip_continuation = false;

    // Copy untouched headers and messages byte for byte, including legacy encodings.
    for line in headers.split_inclusive(|&byte| byte == b'\n') {
        if line.starts_with(b" ") {
            if !skip_continuation {
                rewritten.extend_from_slice(line);
            }
            continue;
        }

        skip_continuation = line.starts_with(b"gpgsig ")
            || line.starts_with(b"gpgsig-sha256 ")
            || replaced_parent(line, b"mergetag object ", replacements)?.is_some();
        if skip_continuation {
            signature_removed = true;
            continue;
        }

        if let Some(parent) = replaced_parent(line, b"parent ", replacements)? {
            writeln!(&mut rewritten, "parent {parent}").expect("writing to a Vec cannot fail");
        } else if let Some(dates) = dates
            && (line.starts_with(b"author ") || line.starts_with(b"committer "))
        {
            let date = if line.starts_with(b"author ") {
                dates.author
            } else {
                dates.committer
            };
            write_date(&mut rewritten, line, date)?;
        } else if !(line.starts_with(b"encoding ") && message_changed) {
            rewritten.extend_from_slice(line);
        }
    }

    rewritten.extend_from_slice(message);
    Ok(Some((rewritten, signature_removed)))
}

fn replaced_parent(
    line: &[u8],
    prefix: &[u8],
    replacements: &HashMap<Oid, Oid>,
) -> Result<Option<Oid>, Error> {
    let Some(id) = line.strip_prefix(prefix) else {
        return Ok(None);
    };
    let id = std::str::from_utf8(id.trim_ascii_end())
        .map_err(|err| Error::GitError(format!("Invalid parent ID: {err}")))?;
    let id = Oid::from_str(id).map_err(git_error)?;
    Ok(replacements.get(&id).copied())
}

fn write_date(output: &mut Vec<u8>, line: &[u8], date: DateTime<Utc>) -> Result<(), Error> {
    let mut spaces = line
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(index, &byte)| (byte == b' ').then_some(index));
    let (offset_start, timestamp_separator) = spaces
        .next()
        .zip(spaces.next())
        .ok_or_else(|| Error::GitError("Invalid author or committer timestamp.".into()))?;
    output.extend_from_slice(&line[..=timestamp_separator]);
    output.extend_from_slice(date.timestamp().to_string().as_bytes());
    output.extend_from_slice(&line[offset_start..]);
    Ok(())
}

fn update_references(repo: &Repository, references: &[(BranchTip, Oid)]) -> Result<(), Error> {
    let mut input = b"start\0".to_vec();
    for (tip, new_id) in references {
        // Lock the exact branch and compare it with the tip captured before confirmation.
        input.extend_from_slice(b"option no-deref\0update ");
        input.extend_from_slice(&tip.name);
        write!(&mut input, "\0{new_id}\0{}\0", tip.oid).expect("writing to a Vec cannot fail");
    }
    input.extend_from_slice(b"prepare\0commit\0");

    let mut child = Command::new("git")
        .arg("--git-dir")
        .arg(repo.path())
        .args([
            "update-ref",
            "-m",
            "gitedit: rewrite commits",
            "--stdin",
            "-z",
        ])
        .current_dir(repo.workdir().unwrap_or(repo.path()))
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_NAMESPACE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env_remove("GIT_WORK_TREE")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                Error::GitError("Saving requires Git (git must be on PATH).".into())
            } else {
                Error::GitError(format!("Failed to start git update-ref: {error}"))
            }
        })?;
    let mut stdin = child.stdin.take().expect("Git stdin was piped");
    let written = stdin.write_all(&input);
    drop(stdin);
    let output = child
        .wait_with_output()
        .map_err(|error| Error::GitError(format!("Failed to wait for git update-ref: {error}")))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(Error::GitError(format!(
            "Could not update branches: {}",
            error.trim()
        )));
    }
    written.map_err(|error| Error::GitError(format!("Failed to send ref updates to Git: {error}")))
}
