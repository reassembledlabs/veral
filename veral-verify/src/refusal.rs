//! The one error type of the binder: a refusal, which ends a command with exit code 2 (the command cannot run on this input).

use std::fmt;

/// The exit code of every refusal in this stage (R-132, R-148: "exit with code 2").
pub const EXIT_REFUSED: u8 = 2;

/// A refusal to read an input or to start: the message says which input and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    message: String,
}

impl Refusal {
    /// A refusal with its message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// The message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// The refusal of an invalid run (R-30, R-78): the same exit code, and a message that starts with `invalid run:`.
#[must_use]
pub fn invalid_run(reason: impl fmt::Display) -> Refusal {
    Refusal::new(format!("invalid run: {reason}"))
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Refusal {}
