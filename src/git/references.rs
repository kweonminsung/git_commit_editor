use std::{
    io::{self, Write},
    process::{Command, Stdio},
};

use git2::{BranchType, Oid, Repository};

use super::Error;

#[derive(Debug)]
pub(super) struct BranchTip {
    ref_name: Vec<u8>,
    pub(super) oid: Oid,
}

impl BranchTip {
    pub(super) fn short_name(&self) -> String {
        String::from_utf8_lossy(
            self.ref_name
                .strip_prefix(b"refs/heads/")
                .unwrap_or(&self.ref_name),
        )
        .into_owned()
    }
}

pub(super) fn list_local_branch_tips(repository: &Repository) -> Result<Vec<BranchTip>, Error> {
    let mut tips = Vec::new();
    for branch in repository.branches(Some(BranchType::Local))? {
        let (branch, _) = branch?;
        let reference = branch.get();
        if let Some(oid) = reference.target() {
            tips.push(BranchTip {
                ref_name: reference.name_bytes().to_vec(),
                oid,
            });
        }
    }
    Ok(tips)
}

#[derive(Debug)]
pub(super) struct ReferenceUpdate {
    pub(super) expected_tip: BranchTip,
    pub(super) new_oid: Oid,
}

pub(super) fn update(
    repository: &Repository,
    ref_updates: &[ReferenceUpdate],
) -> Result<(), Error> {
    let mut buffer = b"start\0".to_vec();
    for ReferenceUpdate {
        expected_tip,
        new_oid,
    } in ref_updates
    {
        // Lock the exact branch and compare it with the tip captured before confirmation.
        buffer.extend_from_slice(b"option no-deref\0update ");
        buffer.extend_from_slice(&expected_tip.ref_name);
        write!(&mut buffer, "\0{new_oid}\0{}\0", expected_tip.oid)
            .expect("writing to a Vec cannot fail");
    }
    buffer.extend_from_slice(b"prepare\0commit\0");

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
        .map_err(|source| {
            if source.kind() == io::ErrorKind::NotFound {
                Error::GitExecutableMissing
            } else {
                Error::Io {
                    operation: "Failed to start git update-ref",
                    source,
                }
            }
        })?;
    let mut stdin = child.stdin.take().expect("Git stdin was piped");
    let write_result = stdin.write_all(&buffer);
    drop(stdin);
    let output = child.wait_with_output().map_err(|source| Error::Io {
        operation: "Failed to wait for git update-ref",
        source,
    })?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(Error::UpdateBranches(error.trim().to_owned()));
    }
    write_result.map_err(|source| Error::Io {
        operation: "Failed to send ref updates to Git",
        source,
    })
}
