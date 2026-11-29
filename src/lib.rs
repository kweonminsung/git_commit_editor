#![doc = include_str!("../docs/lib.md")]

mod git;

pub use git::{CommitDates, CommitDetail, CommitEdit, CommitId, Error, Repository, RewritePlan};
