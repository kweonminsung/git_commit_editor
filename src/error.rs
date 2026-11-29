use std::io;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("{0}")]
    PathNotExists(String),

    #[error("Failed to open Git repository at {path}: {source}")]
    GitNotOpened { path: String, source: git2::Error },

    #[error("{0}")]
    Git(String),

    #[error(transparent)]
    GitBackend(#[from] git2::Error),

    #[error("Failed to run UI: {0}")]
    UiRun(#[source] Box<Error>),

    #[error("Failed to draw UI: {0}")]
    UiDraw(#[source] io::Error),
}
