mod app;
mod components;
mod forms;
mod types;

use git2::Repository;

use crate::error::Error;
use app::App;
use types::{CommitItem, Mode};

pub async fn initialize(repository: &Repository) -> Result<(), Error> {
    let terminal = ratatui::init();
    App::default()
        .run(terminal, repository)
        .await
        .map_err(|error| Error::UiRun(Box::new(error)))?;

    ratatui::restore();
    Ok(())
}
