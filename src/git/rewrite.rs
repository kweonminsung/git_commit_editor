use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    process::{Command, Stdio},
    str,
};

use chrono::{DateTime, Utc};
use git2::{Commit, ObjectType, Odb, Oid, Repository};

use crate::error::Error;
use crate::git::{self, BranchTip};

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
    pub fn prepare(repository: &Repository, edits: Vec<CommitEdit>) -> Result<Self, Error> {
        let mut edits: HashMap<_, _> = edits.into_iter().map(|edit| (edit.id, edit)).collect();
        let branches = git::list_local_branch_tips(repository)?;
        let shallow_roots = read_shallow_roots(repository)?;
        let odb = repository.odb()?;
        let mut replacements = HashMap::new();
        let mut objects = Vec::new();
        let mut signatures_removed = 0;

        for old_oid in git::walk_commits(repository, &branches)? {
            let old_oid = old_oid?;
            let edit = edits.remove(&old_oid);
            if edit.is_none() && replacements.is_empty() {
                continue;
            }

            let commit = repository.find_commit(old_oid)?;
            let Some((bytes, removed_signature)) =
                rewrite_commit(&commit, &odb, edit, &replacements)?
            else {
                continue;
            };
            let new_oid = Oid::hash_object(ObjectType::Commit, &bytes)?;
            if new_oid != old_oid {
                if shallow_roots.contains(&old_oid) {
                    return Err(Error::Git(format!(
                        "Cannot rewrite shallow boundary commit {old_oid}. Fetch its history first."
                    )));
                }
                signatures_removed += usize::from(removed_signature);
                replacements.insert(old_oid, new_oid);
                objects.push((new_oid, bytes));
            }
        }
        if let Some(oid) = edits.keys().next() {
            return Err(Error::Git(format!(
                "Commit {oid} is no longer reachable from a local branch."
            )));
        }

        let references = branches
            .into_iter()
            .filter_map(|tip| replacements.get(&tip.oid).map(|&new_oid| (tip, new_oid)))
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

    pub fn apply(self, repository: &Repository) -> Result<(), Error> {
        if self.is_empty() {
            return Ok(());
        }

        let odb = repository.odb()?;
        for (expected_oid, bytes) in self.objects {
            let written_oid = odb.write(ObjectType::Commit, &bytes)?;
            if written_oid != expected_oid {
                return Err(Error::Git(format!(
                    "Unexpected object ID {written_oid} for rewritten commit {expected_oid}."
                )));
            }
        }

        update_references(repository, &self.references)
    }
}

fn read_shallow_roots(repository: &Repository) -> Result<HashSet<Oid>, Error> {
    if !repository.is_shallow() {
        return Ok(HashSet::new());
    }

    // Replacing one of these IDs would leave the new commit pointing at missing history.
    let roots = fs::read_to_string(repository.commondir().join("shallow"))
        .map_err(|error| Error::Git(format!("Cannot read shallow history: {error}")))?;
    Ok(roots.lines().map(Oid::from_str).collect::<Result<_, _>>()?)
}

fn rewrite_commit(
    commit: &Commit<'_>,
    odb: &Odb<'_>,
    mut edit: Option<CommitEdit>,
    replacements: &HashMap<Oid, Oid>,
) -> Result<Option<(Vec<u8>, bool)>, Error> {
    let parent_changed = commit.parent_ids().any(|id| replacements.contains_key(&id));
    if edit.is_none() && !parent_changed {
        return Ok(None);
    }
    if let Some(edit) = &mut edit
        && edit.dates.is_some_and(|dates| {
            dates.author.timestamp() == commit.author().when().seconds()
                && dates.committer.timestamp() == commit.time().seconds()
        })
    {
        edit.dates = None;
    }

    let object = odb.read(commit.id())?;
    let original = object.data();
    let separator = original
        .windows(2)
        .position(|bytes| bytes == b"\n\n")
        .ok_or_else(|| Error::Git("Commit headers are missing a message separator.".into()))?;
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

    // Copy untouched headers and messages byte for byte, including legacy encodings.
    let mut headers = headers.split_inclusive(|&byte| byte == b'\n').peekable();
    while let Some(line) = headers.next() {
        if line.starts_with(b"gpgsig ")
            || line.starts_with(b"gpgsig-sha256 ")
            || find_replacement_parent(line, b"mergetag object ", replacements)?.is_some()
        {
            signature_removed = true;
            while headers.next_if(|line| line.starts_with(b" ")).is_some() {}
            continue;
        }

        if let Some(parent_oid) = find_replacement_parent(line, b"parent ", replacements)? {
            writeln!(&mut rewritten, "parent {parent_oid}").expect("writing to a Vec cannot fail");
        } else if let Some(dates) = dates
            && (line.starts_with(b"author ") || line.starts_with(b"committer "))
        {
            let date = if line.starts_with(b"author ") {
                dates.author
            } else {
                dates.committer
            };
            write_identity_date(&mut rewritten, line, date)?;
        } else if !(line.starts_with(b"encoding ") && message_changed) {
            rewritten.extend_from_slice(line);
        }
    }

    rewritten.extend_from_slice(message);
    Ok(Some((rewritten, signature_removed)))
}

fn find_replacement_parent(
    line: &[u8],
    prefix: &[u8],
    replacements: &HashMap<Oid, Oid>,
) -> Result<Option<Oid>, Error> {
    let Some(parent_bytes) = line.strip_prefix(prefix) else {
        return Ok(None);
    };
    let parent_text = str::from_utf8(parent_bytes.trim_ascii_end())
        .map_err(|error| Error::Git(format!("Invalid parent ID: {error}")))?;
    let parent_oid = Oid::from_str(parent_text)?;
    Ok(replacements.get(&parent_oid).copied())
}

fn write_identity_date(
    output: &mut Vec<u8>,
    line: &[u8],
    date: DateTime<Utc>,
) -> Result<(), Error> {
    let mut spaces = line
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(index, &byte)| (byte == b' ').then_some(index));
    let (offset_start, timestamp_separator) = spaces
        .next()
        .zip(spaces.next())
        .ok_or_else(|| Error::Git("Invalid author or committer timestamp.".into()))?;
    output.extend_from_slice(&line[..=timestamp_separator]);
    output.extend_from_slice(date.timestamp().to_string().as_bytes());
    output.extend_from_slice(&line[offset_start..]);
    Ok(())
}

fn update_references(
    repository: &Repository,
    references: &[(BranchTip, Oid)],
) -> Result<(), Error> {
    let mut input = b"start\0".to_vec();
    for (tip, new_oid) in references {
        // Lock the exact branch and compare it with the tip captured before confirmation.
        input.extend_from_slice(b"option no-deref\0update ");
        input.extend_from_slice(&tip.name);
        write!(&mut input, "\0{new_oid}\0{}\0", tip.oid).expect("writing to a Vec cannot fail");
    }
    input.extend_from_slice(b"prepare\0commit\0");

    let mut child = Command::new("git")
        .arg("--git-dir")
        .arg(repository.path())
        .args([
            "update-ref",
            "-m",
            "gitedit: rewrite commits",
            "--stdin",
            "-z",
        ])
        .current_dir(repository.workdir().unwrap_or(repository.path()))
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
                Error::Git("Saving requires Git (git must be on PATH).".into())
            } else {
                Error::Git(format!("Failed to start git update-ref: {error}"))
            }
        })?;
    let mut stdin = child.stdin.take().expect("Git stdin was piped");
    let write_result = stdin.write_all(&input);
    drop(stdin);
    let output = child
        .wait_with_output()
        .map_err(|error| Error::Git(format!("Failed to wait for git update-ref: {error}")))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(Error::Git(format!(
            "Could not update branches: {}",
            error.trim()
        )));
    }
    write_result.map_err(|error| Error::Git(format!("Failed to send ref updates to Git: {error}")))
}
