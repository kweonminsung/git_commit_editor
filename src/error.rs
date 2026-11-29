use std::io;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("The specified path does not exist: {0}")]
    PathNotExists(String),

    #[error("Failed to verify path {path}: {source}")]
    PathCheck { path: String, source: io::Error },

    #[error("Failed to open Git repository at {path}: {source}")]
    GitNotOpened { path: String, source: git2::Error },

    #[error("{0}")]
    Git(String),

    #[error("{operation}: {source}")]
    GitIo {
        operation: &'static str,
        source: io::Error,
    },

    #[error("{0}")]
    GitBackend(#[from] git2::Error),

    #[error("Failed to run UI: {0}")]
    UiRun(#[source] Box<Error>),

    #[error("Failed to initialize terminal: {0}")]
    UiInit(#[source] io::Error),

    #[error("Failed to draw UI: {0}")]
    UiDraw(#[source] io::Error),

    #[error("Failed to read terminal input: {0}")]
    UiInput(#[source] io::Error),
}
