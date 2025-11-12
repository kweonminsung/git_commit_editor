mod help;

use clap::{Parser, Subcommand};
use tokio::fs;

use crate::{error::Error, git};

#[derive(Parser, Debug)]
#[command(name = "git commit editor", version, about)]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,

    /// Path to the Git repository
    path: Option<String>,
}

#[derive(Subcommand, Debug)]
enum Command {}

pub async fn execute() -> Result<(), Error> {
    let args = Args::parse();

    match args.command {
        Some(command) => match command {},
        None => {
            if let Some(path) = args.path {
                println!("Opening repository at path: {}", path);
                verify_path(&path).await
            } else {
                println!("Opening repository at current directory.");
                verify_path(".").await
            }
        }
    }
}

async fn verify_path(path: &str) -> Result<(), Error> {
    match fs::try_exists(path).await {
        Ok(exists) => {
            if exists {
                Ok(())
            } else {
                Err(Error::PathNotExists(format!(
                    "The specified path does not exist: {}",
                    path
                )))
            }
        }
        Err(e) => Err(Error::PathNotExists(format!(
            "Failed to verify path {}: {}",
            path, e
        ))),
    }?;

    git::open_repository(path).await
}
