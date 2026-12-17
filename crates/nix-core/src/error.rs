use std::fmt;

/// Error type used across `nix-core`. Messages keep the same human-facing
/// wording as the TypeScript implementation so CLI output stays recognizable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NixError(pub String);

impl NixError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for NixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NixError {}

impl From<String> for NixError {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for NixError {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<std::io::Error> for NixError {
    fn from(value: std::io::Error) -> Self {
        Self(value.to_string())
    }
}

impl From<serde_json::Error> for NixError {
    fn from(value: serde_json::Error) -> Self {
        Self(value.to_string())
    }
}

impl From<chrono::ParseError> for NixError {
    fn from(value: chrono::ParseError) -> Self {
        Self(value.to_string())
    }
}

pub type Result<T> = std::result::Result<T, NixError>;

#[macro_export]
macro_rules! bail {
    ($($arg:tt)*) => {
        return Err($crate::error::NixError::new(format!($($arg)*)))
    };
}

#[macro_export]
macro_rules! nix_error {
    ($($arg:tt)*) => {
        $crate::error::NixError::new(format!($($arg)*))
    };
}
