use std::fmt;

/// `code` is stable (the CLI and the UI branch on it); `message` is for people.
#[derive(Debug, Clone, PartialEq)]
pub struct StudioError {
    pub code: &'static str,
    pub message: String,
}

impl StudioError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

impl fmt::Display for StudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for StudioError {}

pub type Result<T> = std::result::Result<T, StudioError>;
