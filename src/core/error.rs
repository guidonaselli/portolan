use std::fmt;

/// `code` is stable (the CLI and the UI branch on it); `message` is for people.
#[derive(Debug, Clone, PartialEq)]
pub struct PortolanError {
    pub code: &'static str,
    pub message: String,
}

impl PortolanError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

impl fmt::Display for PortolanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PortolanError {}

pub type Result<T> = std::result::Result<T, PortolanError>;
