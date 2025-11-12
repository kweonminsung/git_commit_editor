use tokio::sync::{Mutex};

use git2::Repository;

lazy_static::lazy_static! {
    pub static ref REPOSITORY: Mutex<Option<Repository>> = Mutex::new(None);
}

pub async fn open_git_repo(path: &str) -> Result<(), String> {
    let rep = Repository::open(path)
    .map_err(|e| format!("Failed to open Git repository at {}: {}", path, e))?;

    // dbg!(&rep.path());

    let mut repo_lock = REPOSITORY.lock().await;
    *repo_lock = Some(rep);
    
    Ok(())
}