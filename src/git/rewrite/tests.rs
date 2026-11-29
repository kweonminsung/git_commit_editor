use std::{
    env, fs, io,
    path::PathBuf,
    process, str,
    sync::atomic::{AtomicUsize, Ordering},
};

use chrono::DateTime;
use git2::{Commit, RepositoryInitOptions, Signature, Time};

use super::super::CommitDates;
use super::*;

static NEXT_REPOSITORY_ID: AtomicUsize = AtomicUsize::new(0);

struct TestRepository {
    repository: Option<Repository>,
    path: PathBuf,
}

impl TestRepository {
    fn create() -> Self {
        let path = loop {
            let id = NEXT_REPOSITORY_ID.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!("gitedit-test-{}-{id}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("Could not create test repo: {error}"),
            }
        };
        let repository =
            Repository::init_opts(&path, RepositoryInitOptions::new().initial_head("main"))
                .unwrap();
        let mut config = repository.config().unwrap();
        config.set_str("user.name", "Gitedit Test").unwrap();
        config
            .set_str("user.email", "gitedit@example.invalid")
            .unwrap();
        config.set_str("core.hooksPath", ".git/no-hooks").unwrap();
        drop(config);
        Self {
            repository: Some(repository),
            path,
        }
    }

    fn repository(&self) -> &Repository {
        self.repository.as_ref().unwrap()
    }
}

impl Drop for TestRepository {
    fn drop(&mut self) {
        self.repository.take();
        fs::remove_dir_all(&self.path).unwrap();
    }
}

fn write_commit(repository: &Repository, message: &str, time: i64, parents: &[Oid]) -> Oid {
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
    let mut tree = repository.treebuilder(None).unwrap();
    tree.insert(
        "content",
        repository.blob(message.as_bytes()).unwrap(),
        0o100644,
    )
    .unwrap();
    let tree = repository.find_tree(tree.write().unwrap()).unwrap();
    let parents: Vec<_> = parents
        .iter()
        .map(|&parent| repository.find_commit(parent).unwrap())
        .collect();
    let parent_refs: Vec<_> = parents.iter().collect();
    repository
        .commit(None, &author, &committer, message, &tree, &parent_refs)
        .unwrap()
}

fn set_branch_tip(repository: &Repository, name: &str, id: Oid) {
    repository.reference(name, id, true, "test setup").unwrap();
}

fn read_tip_commit<'repository>(
    repository: &'repository Repository,
    name: &str,
) -> Commit<'repository> {
    repository
        .find_commit(repository.refname_to_id(name).unwrap())
        .unwrap()
}

fn edit_message(id: Oid, message: &str) -> CommitEdit {
    CommitEdit {
        id: CommitId(id),
        message: Some(message.into()),
        dates: None,
    }
}

fn attach_signature_fixture(repository: &Repository, id: Oid) -> Oid {
    let odb = repository.odb().unwrap();
    let raw = odb.read(id).unwrap();
    let text = str::from_utf8(raw.data()).unwrap();
    repository
        .commit_signed(
            text,
            "-----BEGIN SSH SIGNATURE-----\nfixture\n-----END SSH SIGNATURE-----",
            None,
        )
        .unwrap()
}

#[test]
fn rewrites_parents_before_children_with_equal_or_reversed_timestamps() {
    for child_timestamp in [1000, 900] {
        let fixture = TestRepository::create();
        let repository = fixture.repository();
        let parent = write_commit(repository, "parent\n", 1000, &[]);
        let child = write_commit(repository, "child\n", child_timestamp, &[parent]);
        set_branch_tip(repository, "refs/heads/main", child);

        let plan =
            RewritePlan::prepare(repository, vec![edit_message(parent, "updated parent")]).unwrap();
        assert_eq!(read_tip_commit(repository, "HEAD").id(), child);
        assert!(
            plan.objects
                .iter()
                .all(|(id, _)| !repository.odb().unwrap().exists(*id))
        );
        plan.apply().unwrap();

        let new_child = read_tip_commit(repository, "HEAD");
        let new_parent = new_child.parent(0).unwrap();
        assert_eq!(new_parent.message().unwrap(), "updated parent\n");
        assert_eq!(new_child.message().unwrap(), "child\n");
        assert_eq!(
            new_child.tree_id(),
            repository.find_commit(child).unwrap().tree_id()
        );
        assert_eq!(
            new_parent.tree_id(),
            repository.find_commit(parent).unwrap().tree_id()
        );
    }
}

#[test]
fn preserves_merge_parents_and_unrelated_signed_tip() {
    let fixture = TestRepository::create();
    let repository = fixture.repository();
    let root = write_commit(repository, "root\n", 1000, &[]);
    let left = write_commit(repository, "left\n", 1200, &[root]);
    let right = write_commit(repository, "right\n", 1500, &[root]);
    let unrelated = attach_signature_fixture(
        repository,
        write_commit(repository, "unrelated\n", 1600, &[root]),
    );
    let merge = attach_signature_fixture(
        repository,
        write_commit(repository, "merge\n", 1100, &[left, right]),
    );
    set_branch_tip(repository, "refs/heads/main", merge);
    set_branch_tip(repository, "refs/heads/left", left);
    set_branch_tip(repository, "refs/heads/unrelated", unrelated);

    let plan = RewritePlan::prepare(repository, vec![edit_message(left, "edited left")]).unwrap();
    assert_eq!(plan.signatures_removed(), 1);
    plan.apply().unwrap();

    let new_merge = read_tip_commit(repository, "HEAD");
    let new_left = read_tip_commit(repository, "refs/heads/left");
    assert_eq!(
        new_merge.parent_ids().collect::<Vec<_>>(),
        [new_left.id(), right]
    );
    assert_eq!(
        new_merge.tree_id(),
        repository.find_commit(merge).unwrap().tree_id()
    );
    assert_eq!(new_left.message().unwrap(), "edited left\n");
    assert!(new_merge.header_field_bytes("gpgsig").is_err());
    assert_eq!(
        read_tip_commit(repository, "refs/heads/unrelated").id(),
        unrelated
    );
    assert!(
        read_tip_commit(repository, "refs/heads/unrelated")
            .header_field_bytes("gpgsig")
            .is_ok()
    );
}

#[test]
fn aborts_all_ref_updates_if_a_branch_moved_after_preparing() {
    let fixture = TestRepository::create();
    let repository = fixture.repository();
    let root = write_commit(repository, "root\n", 1000, &[]);
    let side = write_commit(repository, "side\n", 1100, &[root]);
    let external = write_commit(repository, "external\n", 1200, &[side]);
    set_branch_tip(repository, "refs/heads/main", root);
    set_branch_tip(repository, "refs/heads/side", side);

    let plan = RewritePlan::prepare(repository, vec![edit_message(root, "edited root")]).unwrap();
    set_branch_tip(repository, "refs/heads/side", external);
    assert!(matches!(plan.apply(), Err(Error::UpdateBranches(_))));
    assert_eq!(read_tip_commit(repository, "refs/heads/main").id(), root);
    assert_eq!(
        read_tip_commit(repository, "refs/heads/side").id(),
        external
    );
}

#[test]
fn aborts_all_ref_updates_if_a_branch_is_locked() {
    let fixture = TestRepository::create();
    let repository = fixture.repository();
    let root = write_commit(repository, "root\n", 1000, &[]);
    let side = write_commit(repository, "side\n", 1100, &[root]);
    set_branch_tip(repository, "refs/heads/main", root);
    set_branch_tip(repository, "refs/heads/side", side);

    let plan = RewritePlan::prepare(repository, vec![edit_message(root, "edited root")]).unwrap();
    fs::write(repository.path().join("refs/heads/side.lock"), b"").unwrap();
    assert!(matches!(plan.apply(), Err(Error::UpdateBranches(_))));
    assert_eq!(read_tip_commit(repository, "refs/heads/main").id(), root);
    assert_eq!(read_tip_commit(repository, "refs/heads/side").id(), side);
}

#[test]
fn keeps_metadata_for_a_message_edit_and_preserves_offsets_for_a_date_edit() {
    let fixture = TestRepository::create();
    let repository = fixture.repository();
    let original_oid = write_commit(repository, "original\n", 1000, &[]);
    set_branch_tip(repository, "refs/heads/main", original_oid);

    RewritePlan::prepare(repository, vec![edit_message(original_oid, "two words")])
        .unwrap()
        .apply()
        .unwrap();
    let original_commit = repository.find_commit(original_oid).unwrap();
    let edited = read_tip_commit(repository, "HEAD");
    assert_eq!(edited.author().when(), original_commit.author().when());
    assert_eq!(
        edited.committer().when(),
        original_commit.committer().when()
    );

    let dates = CommitDates {
        author: DateTime::from_timestamp(1300, 0).unwrap(),
        committer: DateTime::from_timestamp(1800, 0).unwrap(),
    };
    let edit = CommitEdit {
        id: CommitId(edited.id()),
        message: None,
        dates: Some(dates),
    };
    RewritePlan::prepare(repository, vec![edit])
        .unwrap()
        .apply()
        .unwrap();
    let dated = read_tip_commit(repository, "HEAD");
    assert_eq!(dated.author().when(), Time::new(1300, -300));
    assert_eq!(dated.committer().when(), Time::new(1800, 540));
    assert_eq!(dated.message_raw_bytes(), b"two words\n");
}

#[test]
fn preserves_original_bytes_in_a_rewritten_descendant() {
    let fixture = TestRepository::create();
    let repository = fixture.repository();
    let root = write_commit(repository, "root\n", 1000, &[]);
    let tree = repository.find_commit(root).unwrap().tree_id();
    let mut raw = format!(
        "tree {tree}\nparent {root}\nauthor Test <test@example.invalid> 1000 -0000\n\
         committer Test <test@example.invalid> 1000 +0000\nencoding ISO-8859-1\n\
         custom value\n continuation\n\n"
    )
    .into_bytes();
    raw.extend_from_slice(b"caf\xe9\n\n");
    let odb = repository.odb().unwrap();
    let child = odb.write(ObjectType::Commit, &raw).unwrap();
    set_branch_tip(repository, "refs/heads/main", child);

    let commits = crate::Repository::open(&fixture.path)
        .unwrap()
        .commits()
        .unwrap();
    assert_eq!(commits.last().unwrap().id, CommitId(child));
    assert_eq!(commits.last().unwrap().message, None);

    RewritePlan::prepare(repository, vec![edit_message(root, "edited root")])
        .unwrap()
        .apply()
        .unwrap();
    let new_head = read_tip_commit(repository, "HEAD");
    let new_parent = new_head.parent_id(0).unwrap().to_string();
    let expected_offset = format!("tree {tree}\nparent ").len();
    raw[expected_offset..expected_offset + new_parent.len()].copy_from_slice(new_parent.as_bytes());
    assert_eq!(odb.read(new_head.id()).unwrap().data(), raw);
}

#[test]
fn treats_an_identical_signed_edit_as_a_noop() {
    let fixture = TestRepository::create();
    let repository = fixture.repository();
    let old = attach_signature_fixture(repository, write_commit(repository, "same\n", 1000, &[]));
    set_branch_tip(repository, "refs/heads/main", old);

    let plan = RewritePlan::prepare(repository, vec![edit_message(old, "same")]).unwrap();
    assert!(plan.is_empty());
    assert_eq!(plan.signatures_removed(), 0);
    assert_eq!(read_tip_commit(repository, "HEAD").id(), old);
}
