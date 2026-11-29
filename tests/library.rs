use std::{
    env, fs, io,
    path::PathBuf,
    process::{self, Command},
    sync::atomic::{AtomicUsize, Ordering},
};

use chrono::DateTime;
use gitedit::{CommitDates, CommitEdit, CommitId, Error, Repository};

static NEXT_REPOSITORY_ID: AtomicUsize = AtomicUsize::new(0);

struct TestRepository(PathBuf);

impl TestRepository {
    fn create() -> Self {
        let repository = loop {
            let id = NEXT_REPOSITORY_ID.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!("gitedit-library-{}-{id}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break Self(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("Could not create test repository: {error}"),
            }
        };
        repository.git(&[
            "init",
            "--initial-branch=main",
            "--object-format=sha1",
            "--template=",
        ]);
        repository.git(&["config", "--local", "core.hooksPath", ".git/no-hooks"]);
        repository.git(&["commit", "--allow-empty", "-m", "initial message"]);
        repository
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(["-c", "commit.gpgSign=false"])
            .args(args)
            .current_dir(&self.0)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env("GIT_AUTHOR_NAME", "Gitedit Test")
            .env("GIT_AUTHOR_EMAIL", "gitedit@example.invalid")
            .env("GIT_COMMITTER_NAME", "Gitedit Test")
            .env("GIT_COMMITTER_EMAIL", "gitedit@example.invalid")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for TestRepository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn previews_without_writes_and_applies_to_the_prepared_repository() {
    let fixture = TestRepository::create();
    fixture.git(&["branch", "second"]);
    let objects = [
        "cat-file",
        "--batch-all-objects",
        "--batch-check=%(objectname)",
    ];
    let before_objects = fixture.git(&objects);
    let before_head = fixture.git(&["rev-parse", "HEAD"]);
    let repository = Repository::open(&fixture.0).unwrap();
    let initial = repository.commits().unwrap().pop().unwrap();
    assert_eq!(initial.id.to_string(), before_head.trim());
    assert_eq!(initial.message.as_deref(), Some("initial message\n"));

    let edit = || CommitEdit {
        id: initial.id,
        message: Some("revised message".into()),
        dates: None,
    };
    let plan = repository.prepare_rewrite([edit()]).unwrap();
    assert_eq!(plan.commit_count(), 1);
    assert_eq!(plan.branch_count(), 2);
    let mut branches: Vec<_> = plan.affected_branches().collect();
    branches.sort();
    assert_eq!(branches, ["main", "second"]);
    assert_eq!(plan.signatures_removed(), 0);
    drop(plan);
    assert_eq!(fixture.git(&objects), before_objects);
    assert_eq!(fixture.git(&["rev-parse", "HEAD"]), before_head);

    repository
        .prepare_rewrite([edit()])
        .unwrap()
        .apply()
        .unwrap();
    let after_head = fixture.git(&["rev-parse", "HEAD"]);
    assert_ne!(after_head, before_head);
    assert_eq!(after_head, fixture.git(&["rev-parse", "refs/heads/second"]));
    assert_eq!(
        repository.commits().unwrap()[0].message.as_deref(),
        Some("revised message\n")
    );
}

#[test]
fn rejects_abbreviated_ids_and_duplicate_or_invalid_edits() {
    assert!(matches!(
        "abc".parse::<CommitId>(),
        Err(Error::InvalidCommitId)
    ));
    let fixture = TestRepository::create();
    let repository = Repository::open(&fixture.0).unwrap();
    let id = repository.commits().unwrap()[0].id;
    let edit = |message: &str| CommitEdit {
        id,
        message: Some(message.into()),
        dates: None,
    };
    assert!(matches!(
        repository.prepare_rewrite([edit("first"), edit("second")]),
        Err(Error::DuplicateEdit(duplicate)) if duplicate == id
    ));
    assert!(matches!(
        repository.prepare_rewrite([edit("invalid\0message")]),
        Err(Error::InvalidEditMessage(invalid)) if invalid == id
    ));
    let timestamp = DateTime::from_timestamp(1_000, 1).unwrap();
    assert!(matches!(
        repository.prepare_rewrite([CommitEdit {
            id,
            message: None,
            dates: Some(CommitDates {
                author: timestamp,
                committer: timestamp,
            }),
        }]),
        Err(Error::InvalidEditTime(invalid)) if invalid == id
    ));
    assert_eq!(repository.commits().unwrap()[0].id, id);
}
