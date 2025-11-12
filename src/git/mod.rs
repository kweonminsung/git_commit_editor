use tokio::sync::{Mutex};

use git2::Repository;

use crate::error::Error;

lazy_static::lazy_static! {
    static ref REPOSITORY: Mutex<Option<Repository>> = Mutex::new(None);
}

pub async fn open_repository(path: &str) -> Result<(), Error> {
    let rep = Repository::open(path)
    .map_err(|e| Error::GitNotOpened(format!("Failed to open Git repository at {}: {}", path, e)))?;

    // dbg!(&rep.path());

    let mut repo_lock = REPOSITORY.lock().await;
    *repo_lock = Some(rep);
    
    Ok(())
}

// pub async fn get_repository() -> Result<Repository, Error> {
//     let repo_lock = REPOSITORY.lock().await;


// }