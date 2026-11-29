use std::fs;

use clap::Parser;
use git2::Repository;

use crate::{error::Error, git};

#[derive(Parser)]
#[command(name = "git commit editor", version, about)]
struct Args {
    /// Path to the Git repository
    path: Option<String>,
}

pub fn execute() -> Result<Repository, Error> {
    let args = Args::parse();
    let path = match args.path.as_deref() {
        Some(path) => {
            println!("Opening repository at path: {path}");
            path
        }
        None => {
            println!("Opening repository at current directory.");
            "."
        }
    };

    verify_path(path)?;
    git::open_repository(path)
}

fn verify_path(path: &str) -> Result<(), Error> {
    match fs::exists(path) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Error::PathNotExists(format!(
            "The specified path does not exist: {path}"
        ))),
        Err(error) => Err(Error::PathNotExists(format!(
            "Failed to verify path {path}: {error}"
        ))),
    }
}
