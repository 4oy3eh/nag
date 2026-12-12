//! The error type of the SIML parser.

use std::fmt;

/// A parse error, tied to the line of the SIML file where it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// 1-based line number in the SIML file.
    pub line: usize,
    /// What went wrong, in plain words.
    pub message: String,
}

impl ParseError {
    /// Creates an error for the given 1-based line.
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}
