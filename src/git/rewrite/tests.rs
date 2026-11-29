use std::{
    env, fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

use git2::{Commit, RepositoryInitOptions, Signature, Time};

use super::*;

static NEXT_REPO_ID: AtomicUsize = AtomicUsize::new(0);

struct TestRepo {
    repo: Option<Repository>,
    path: PathBuf,
}

impl TestRepo {
    fn new() -> Self {
        let path = loop {
            let id = NEXT_REPO_ID.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!("gitedit-test-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("Could not create test repo: {error}"),
            }
        };
        let repo = Repository::init_opts(&path, RepositoryInitOptions::new().initial_head("main"))
            .unwrap();
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Gitedit Test").unwrap();
        config
            .set_str("user.email", "gitedit@example.invalid")
            .unwrap();
        config.set_str("core.hooksPath", ".git/no-hooks").unwrap();
        drop(config);
        Self {
            repo: Some(repo),
            path,
        }
    }

    fn repo(&self) -> &Repository {
        self.repo.as_ref().unwrap()
    }
}

impl Drop for TestRepo {
    fn drop(&mut self) {
        self.repo.take();
        fs::remove_dir_all(&self.path).unwrap();
    }
}

fn commit(repo: &Repository, message: &str, time: i64, parents: &[Oid]) -> Oid {
    let author = Signature::new(
        "Gitedit Author",
        "author@example.invalid",
        &Time::new(time - 120, -300),
    )
    .unwrap();
    let committer = Signature::new(
        "Gitedit Committer",
        "committer@example.invalid",
        &Time::new(time, 540),
    )
    .unwrap();
    let mut tree = repo.treebuilder(None).unwrap();
    tree.insert("content", repo.blob(message.as_bytes()).unwrap(), 0o100644)
        .unwrap();
    let tree = repo.find_tree(tree.write().unwrap()).unwrap();
    let parents: Vec<_> = parents
        .iter()
        .map(|&parent| repo.find_commit(parent).unwrap())
        .collect();
    let parent_refs: Vec<_> = parents.iter().collect();
    repo.commit(None, &author, &committer, message, &tree, &parent_refs)
        .unwrap()
}

fn branch(repo: &Repository, name: &str, id: Oid) {
    repo.reference(name, id, true, "test setup").unwrap();
}

fn tip<'repo>(repo: &'repo Repository, name: &str) -> Commit<'repo> {
    repo.find_commit(repo.refname_to_id(name).unwrap()).unwrap()
}

fn edit_message(id: Oid, message: &str) -> CommitEdit {
    CommitEdit {
        id,
        message: Some(message.into()),
        dates: None,
    }
}

fn signed(repo: &Repository, id: Oid) -> Oid {
    let odb = repo.odb().unwrap();
    let raw = odb.read(id).unwrap();
    let text = std::str::from_utf8(raw.data()).unwrap();
    repo.commit_signed(
        text,
        "-----BEGIN SSH SIGNATURE-----\nfixture\n-----END SSH SIGNATURE-----",
        None,
    )
    .unwrap()
}

#[test]
fn rewrites_parents_before_children_with_equal_or_reversed_timestamps() {
    for child_timestamp in [1000, 900] {
        let temp = TestRepo::new();
        let repo = temp.repo();
        let parent = commit(repo, "parent\n", 1000, &[]);
        let child = commit(repo, "child\n", child_timestamp, &[parent]);
        branch(repo, "refs/heads/main", child);

        let plan =
            RewritePlan::prepare(repo, vec![edit_message(parent, "updated parent")]).unwrap();
        assert_eq!(tip(repo, "HEAD").id(), child);
        assert!(
            plan.objects
                .iter()
                .all(|(id, _)| !repo.odb().unwrap().exists(*id))
        );
        plan.apply(repo).unwrap();

        let new_child = tip(repo, "HEAD");
        let new_parent = new_child.parent(0).unwrap();
        assert_eq!(new_parent.message(), Some("updated parent\n"));
        assert_eq!(new_child.message(), Some("child\n"));
        assert_eq!(
            new_child.tree_id(),
            repo.find_commit(child).unwrap().tree_id()
        );
        assert_eq!(
            new_parent.tree_id(),
            repo.find_commit(parent).unwrap().tree_id()
        );
    }
}

#[test]
fn preserves_merge_parents_and_unrelated_signed_tip() {
    let temp = TestRepo::new();
    let repo = temp.repo();
    let root = commit(repo, "root\n", 1000, &[]);
    let left = commit(repo, "left\n", 1200, &[root]);
    let right = commit(repo, "right\n", 1500, &[root]);
    let unrelated = signed(repo, commit(repo, "unrelated\n", 1600, &[root]));
    let merge = signed(repo, commit(repo, "merge\n", 1100, &[left, right]));
    branch(repo, "refs/heads/main", merge);
    branch(repo, "refs/heads/left", left);
    branch(repo, "refs/heads/unrelated", unrelated);

    let plan = RewritePlan::prepare(repo, vec![edit_message(left, "edited left")]).unwrap();
    assert_eq!(plan.signatures_removed, 1);
    plan.apply(repo).unwrap();

    let new_merge = tip(repo, "HEAD");
    let new_left = tip(repo, "refs/heads/left");
    assert_eq!(
        new_merge.parent_ids().collect::<Vec<_>>(),
        [new_left.id(), right]
    );
    assert_eq!(
        new_merge.tree_id(),
        repo.find_commit(merge).unwrap().tree_id()
    );
    assert_eq!(new_left.message(), Some("edited left\n"));
    assert!(new_merge.header_field_bytes("gpgsig").is_err());
    assert_eq!(tip(repo, "refs/heads/unrelated").id(), unrelated);
    assert!(
        tip(repo, "refs/heads/unrelated")
            .header_field_bytes("gpgsig")
            .is_ok()
    );
}

#[test]
fn aborts_all_ref_updates_if_a_branch_moved_after_preparing() {
    let temp = TestRepo::new();
    let repo = temp.repo();
    let root = commit(repo, "root\n", 1000, &[]);
    let side = commit(repo, "side\n", 1100, &[root]);
    let external = commit(repo, "external\n", 1200, &[side]);
    branch(repo, "refs/heads/main", root);
    branch(repo, "refs/heads/side", side);

    let plan = RewritePlan::prepare(repo, vec![edit_message(root, "edited root")]).unwrap();
    branch(repo, "refs/heads/side", external);
    assert!(plan.apply(repo).is_err());
    assert_eq!(tip(repo, "refs/heads/main").id(), root);
    assert_eq!(tip(repo, "refs/heads/side").id(), external);
}

#[test]
fn aborts_all_ref_updates_if_a_branch_is_locked() {
    let temp = TestRepo::new();
    let repo = temp.repo();
    let root = commit(repo, "root\n", 1000, &[]);
    let side = commit(repo, "side\n", 1100, &[root]);
    branch(repo, "refs/heads/main", root);
    branch(repo, "refs/heads/side", side);

    let plan = RewritePlan::prepare(repo, vec![edit_message(root, "edited root")]).unwrap();
    fs::write(repo.path().join("refs/heads/side.lock"), b"").unwrap();
    assert!(plan.apply(repo).is_err());
    assert_eq!(tip(repo, "refs/heads/main").id(), root);
    assert_eq!(tip(repo, "refs/heads/side").id(), side);
}

#[test]
fn keeps_metadata_for_a_message_edit_and_preserves_offsets_for_a_date_edit() {
    let temp = TestRepo::new();
    let repo = temp.repo();
    let old = commit(repo, "original\n", 1000, &[]);
    branch(repo, "refs/heads/main", old);

    RewritePlan::prepare(repo, vec![edit_message(old, "two words")])
        .unwrap()
        .apply(repo)
        .unwrap();
    let old = repo.find_commit(old).unwrap();
    let edited = tip(repo, "HEAD");
    assert_eq!(edited.author().when(), old.author().when());
    assert_eq!(edited.committer().when(), old.committer().when());

    let dates = CommitDates {
        author: DateTime::from_timestamp(1300, 0).unwrap(),
        committer: DateTime::from_timestamp(1800, 0).unwrap(),
    };
    let edit = CommitEdit {
        id: edited.id(),
        message: None,
        dates: Some(dates),
    };
    RewritePlan::prepare(repo, vec![edit])
        .unwrap()
        .apply(repo)
        .unwrap();
    let dated = tip(repo, "HEAD");
    assert_eq!(dated.author().when(), Time::new(1300, -300));
    assert_eq!(dated.committer().when(), Time::new(1800, 540));
    assert_eq!(dated.message_raw_bytes(), b"two words\n");
}

#[test]
fn preserves_original_bytes_in_a_rewritten_descendant() {
    let temp = TestRepo::new();
    let repo = temp.repo();
    let root = commit(repo, "root\n", 1000, &[]);
    let tree = repo.find_commit(root).unwrap().tree_id();
    let mut raw = format!(
        "tree {tree}\nparent {root}\nauthor Test <test@example.invalid> 1000 -0000\n\
         committer Test <test@example.invalid> 1000 +0000\nencoding ISO-8859-1\n\
         custom value\n continuation\n\n"
    )
    .into_bytes();
    raw.extend_from_slice(b"caf\xe9\n\n");
    let odb = repo.odb().unwrap();
    let child = odb.write(ObjectType::Commit, &raw).unwrap();
    branch(repo, "refs/heads/main", child);

    RewritePlan::prepare(repo, vec![edit_message(root, "edited root")])
        .unwrap()
        .apply(repo)
        .unwrap();
    let new_head = tip(repo, "HEAD");
    let new_parent = new_head.parent_id(0).unwrap().to_string();
    let expected_offset = format!("tree {tree}\nparent ").len();
    raw[expected_offset..expected_offset + new_parent.len()].copy_from_slice(new_parent.as_bytes());
    assert_eq!(odb.read(new_head.id()).unwrap().data(), raw);
}

#[test]
fn treats_an_identical_signed_edit_as_a_noop() {
    let temp = TestRepo::new();
    let repo = temp.repo();
    let old = signed(repo, commit(repo, "same\n", 1000, &[]));
    branch(repo, "refs/heads/main", old);

    let plan = RewritePlan::prepare(repo, vec![edit_message(old, "same")]).unwrap();
    assert!(plan.is_empty());
    assert_eq!(plan.signatures_removed, 0);
    assert_eq!(tip(repo, "HEAD").id(), old);
}
