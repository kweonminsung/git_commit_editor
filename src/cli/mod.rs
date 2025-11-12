mod help;

use clap::{Parser, Subcommand};
use tokio::fs;

use crate::git;

#[derive(Parser, Debug)]
#[command(name = "git commit editor", version, about)]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,

    /// Path to the Git repository
    path: Option<String>,
}

#[derive(Subcommand, Debug)]
enum Command {
}

pub async fn execute() {
    let args = Args::parse();

    if let Err(e) = match args.command {
        Some(command) => match command {
        }
        None => {
            if let Some(path) = args.path {
                print!("Opening repository at path: {}", path);
                verify_path(&path).await
            } else {
                print!("Opening repository at current directory");
                verify_path(".").await
            }
        }
    } {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

async fn verify_path(path: &str) -> Result<(), String> {
    match fs::try_exists(path).await {
        Ok(exists) => {
            if exists {
                Ok(())
            } else {
                Err(format!("Path does not exist: {}", path))
            }
        }
        Err(e) => Err(format!("Failed to verify path {}: {}", path, e)),
    }?;

    git::open_git_repo(path).await   
}