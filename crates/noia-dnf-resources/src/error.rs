use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("resource I/O: {0}")]
    Io(#[from] io::Error),
    #[error("invalid resource: {0}")]
    Invalid(String),
    #[error("unsupported resource: {0}")]
    Unsupported(String),
    #[error("missing resource: {0}")]
    Missing(String),
    #[error("ambiguous resource: {0}")]
    Ambiguous(String),
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::Unsupported(message.into())
    }
    pub fn missing(message: impl Into<String>) -> Self {
        Self::Missing(message.into())
    }
}
pub type Result<T> = std::result::Result<T, Error>;
