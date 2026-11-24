//! Error types for RegexCraft L1 core.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RegexError {
    #[error("Invalid pattern: {0}")]
    InvalidPattern(String),

    #[error("Invalid pipeline input: {0}")]
    InvalidInput(String),

    #[error("Unknown pipeline step: {0}")]
    UnknownStep(String),

    #[error("Pattern uses features the test generator does not support: {0}")]
    Unsupported(String),

    #[error("Saved session not found: {0}")]
    NotFound(String),

    #[error("SQLite storage error: {0}")]
    Storage(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("LLM error: {0}")]
    Llm(String),
}
