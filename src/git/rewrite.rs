use std::{
    collections::{HashMap, HashSet},
    fs,
};

use git2::{ObjectType, Oid, Repository};

use super::{CommitEdit, commit_object, references};
use crate::error::Error;
use crate::git;

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct RewritePlan {
    objects: Vec<(Oid, Vec<u8>)>,
    references: Vec<references::ReferenceUpdate>,
    pub signatures_removed: usize,
}

impl RewritePlan {
    pub fn prepare(repository: &Repository, edits: Vec<CommitEdit>) -> Result<Self, Error> {
        let mut edits: HashMap<_, _> = edits.into_iter().map(|edit| (edit.id, edit)).collect();
        let branches = references::list_local_branch_tips(repository)?;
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
                commit_object::rewrite(&commit, &odb, edit, &replacements)?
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
            .filter_map(|tip| {
                replacements
                    .get(&tip.oid)
                    .map(|&new_oid| references::ReferenceUpdate {
                        expected: tip,
                        new_oid,
                    })
            })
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

    pub fn commit_count(&self) -> usize {
        self.objects.len()
    }

    pub fn branch_count(&self) -> usize {
        self.references.len()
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

        references::update(repository, &self.references)
    }
}

fn read_shallow_roots(repository: &Repository) -> Result<HashSet<Oid>, Error> {
    if !repository.is_shallow() {
        return Ok(HashSet::new());
    }

    // Replacing one of these IDs would leave the new commit pointing at missing history.
    let roots = fs::read_to_string(repository.commondir().join("shallow")).map_err(|source| {
        Error::GitIo {
            operation: "Cannot read shallow history",
            source,
        }
    })?;
    Ok(roots.lines().map(Oid::from_str).collect::<Result<_, _>>()?)
}
