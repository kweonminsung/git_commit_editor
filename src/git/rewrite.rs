use std::{
    collections::{HashMap, HashSet},
    fmt, fs,
};

use git2::{ObjectType, Oid, Repository};

use super::{CommitEdit, CommitId, Error, commit_object, references};

#[cfg(test)]
mod tests;

/// A prepared rewrite bound to the repository it was prepared against.
pub struct RewritePlan<'repository> {
    repository: &'repository Repository,
    objects: Vec<(Oid, Vec<u8>)>,
    ref_updates: Vec<references::ReferenceUpdate>,
    signatures_removed: usize,
}

impl<'repository> RewritePlan<'repository> {
    pub(super) fn prepare(
        repository: &'repository Repository,
        edits: impl IntoIterator<Item = CommitEdit>,
    ) -> Result<Self, Error> {
        let mut edits_by_oid = HashMap::new();
        for edit in edits {
            let id = edit.id;
            if edit
                .message
                .as_deref()
                .is_some_and(|message| message.contains('\0'))
            {
                return Err(Error::InvalidEditMessage(id));
            }
            if edit.dates.is_some_and(|dates| {
                dates.author.timestamp_subsec_nanos() != 0
                    || dates.committer.timestamp_subsec_nanos() != 0
            }) {
                return Err(Error::InvalidEditTime(id));
            }
            if edits_by_oid.insert(id.0, edit).is_some() {
                return Err(Error::DuplicateEdit(id));
            }
        }
        let branches = references::list_local_branch_tips(repository)?;
        let shallow_roots = read_shallow_roots(repository)?;
        let odb = repository.odb()?;
        let mut replacements = HashMap::new();
        let mut objects = Vec::new();
        let mut signatures_removed = 0;

        for old_oid in super::walk_commits(repository, &branches)? {
            let old_oid = old_oid?;
            let edit = edits_by_oid.remove(&old_oid);
            if edit.is_none() && replacements.is_empty() {
                continue;
            }

            let commit = repository.find_commit(old_oid)?;
            let Some(rewritten) = commit_object::rewrite(&commit, &odb, edit, &replacements)?
            else {
                continue;
            };
            let new_oid = Oid::hash_object(ObjectType::Commit, &rewritten.bytes)?;
            if new_oid == old_oid {
                continue;
            }
            if shallow_roots.contains(&old_oid) {
                return Err(Error::ShallowBoundary(CommitId(old_oid)));
            }
            signatures_removed += usize::from(rewritten.signature_removed);
            replacements.insert(old_oid, new_oid);
            objects.push((new_oid, rewritten.bytes));
        }
        if let Some(&oid) = edits_by_oid.keys().next() {
            return Err(Error::UnreachableCommit(CommitId(oid)));
        }

        let ref_updates = branches
            .into_iter()
            .filter_map(|tip| {
                replacements
                    .get(&tip.oid)
                    .map(|&new_oid| references::ReferenceUpdate {
                        expected_tip: tip,
                        new_oid,
                    })
            })
            .collect();

        Ok(Self {
            repository,
            objects,
            ref_updates,
            signatures_removed,
        })
    }

    /// Whether applying the plan would leave all branches unchanged.
    pub fn is_empty(&self) -> bool {
        self.ref_updates.is_empty()
    }

    /// Number of objects to write, including rewritten descendants.
    pub fn commit_count(&self) -> usize {
        self.objects.len()
    }

    /// Number of local branches to update.
    pub fn branch_count(&self) -> usize {
        self.ref_updates.len()
    }

    /// Names of the local branches to update, with invalid UTF-8 displayed lossily.
    pub fn affected_branches(&self) -> impl Iterator<Item = String> + '_ {
        self.ref_updates
            .iter()
            .map(|update| update.expected_tip.short_name())
    }

    /// Number of rewritten commits that will lose signature data.
    pub fn signatures_removed(&self) -> usize {
        self.signatures_removed
    }

    /// Writes the prepared objects, then updates the affected branches in one ref transaction.
    ///
    /// Applying a nonempty plan requires `git` on PATH. If a branch tip has
    /// changed or a ref cannot be locked, the ref transaction fails. Previously
    /// written objects may remain unreachable if updating the refs fails.
    pub fn apply(self) -> Result<(), Error> {
        if self.is_empty() {
            return Ok(());
        }

        let odb = self.repository.odb()?;
        for (expected_oid, bytes) in self.objects {
            let written_oid = odb.write(ObjectType::Commit, &bytes)?;
            if written_oid != expected_oid {
                return Err(Error::ObjectIdMismatch {
                    expected: CommitId(expected_oid),
                    actual: CommitId(written_oid),
                });
            }
        }

        references::update(self.repository, &self.ref_updates)
    }
}

impl fmt::Debug for RewritePlan<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RewritePlan")
            .field("commit_count", &self.commit_count())
            .field("branch_count", &self.branch_count())
            .field("signatures_removed", &self.signatures_removed())
            .finish()
    }
}

fn read_shallow_roots(repository: &Repository) -> Result<HashSet<Oid>, Error> {
    if !repository.is_shallow() {
        return Ok(HashSet::new());
    }

    // Replacing one of these IDs would leave the new commit pointing at missing history.
    let roots =
        fs::read_to_string(repository.commondir().join("shallow")).map_err(|source| Error::Io {
            operation: "Cannot read shallow history",
            source,
        })?;
    Ok(roots.lines().map(Oid::from_str).collect::<Result<_, _>>()?)
}
