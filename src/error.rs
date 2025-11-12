use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("{0}")]
    PathNotExists(String),

    #[error("{0}")]
    GitNotOpened(String),

    #[error("{0}")]
    GitError(String),

    #[error("{0}")]
    UIInitError(String),

    #[error("{0}")]
    UIDrawError(String),
}
