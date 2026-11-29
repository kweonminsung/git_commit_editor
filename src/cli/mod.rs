use std::fs;

use clap::Parser;
use gitedit::Repository;

use crate::error::Error;

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Path to the Git repository
    path: Option<String>,
}

pub(super) fn open_repository() -> Result<Repository, Error> {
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
    Repository::open(path).map_err(Error::from)
}

fn verify_path(path: &str) -> Result<(), Error> {
    let exists = fs::exists(path).map_err(|source| Error::PathCheck {
        path: path.to_owned(),
        source,
    })?;
    if !exists {
        return Err(Error::PathNotExists(path.to_owned()));
    }
    Ok(())
}
