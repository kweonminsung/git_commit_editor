mod app;
mod components;
mod types;

use crate::error::Error;
use app::App;

pub use types::{CommitItem, Mode};

pub async fn initialize() -> Result<(), Error> {
    let terminal = ratatui::init();
    App::new()
        .run(terminal)
        .await
        .map_err(|e| Error::UIInitError(format!("Failed to run UI: {}", e)))?;

    ratatui::restore();
    Ok(())
}
