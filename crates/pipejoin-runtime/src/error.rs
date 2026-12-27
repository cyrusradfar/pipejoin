//! Runtime error types.

/// Runtime failure.
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    /// OS I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Operator failure with stage index.
    #[error("operator failure at stage {stage}: {message}")]
    Operator {
        /// 1-based original stage index or plan order.
        stage: usize,
        /// Detail.
        message: String,
    },
    /// Internal runtime failure.
    #[error("runtime failure: {0}")]
    Internal(String),
}

impl RuntimeError {
    /// Whether an I/O error is a broken pipe (normal on early downstream stop).
    #[must_use]
    pub fn is_broken_pipe(&self) -> bool {
        matches!(self, Self::Io(error) if error.kind() == std::io::ErrorKind::BrokenPipe)
    }
}
