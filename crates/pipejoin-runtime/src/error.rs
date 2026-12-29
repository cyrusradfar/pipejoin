//! Runtime error types.

/// Exit status reported for a broken pipe on pj's own stdout (`128 + SIGPIPE`).
pub const SIGPIPE_EXIT_STATUS: i32 = 141;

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
    /// Input is non-regular (directory, FIFO, device, or socket) and needs host fallback.
    #[error("non-regular input")]
    NonRegularInput,
    /// JIT compilation or cache loading was unavailable.
    #[error("JIT unavailable: {0}")]
    JitUnavailable(String),
    /// Worker thread failure or panic.
    #[error("worker failure: {0}")]
    Worker(String),
    /// Worker channel closed before a chunk completed.
    #[error("worker channel closed before chunk {chunk} completed")]
    ChannelClosed {
        /// Chunk index whose messages were interrupted.
        chunk: usize,
    },
}

impl RuntimeError {
    /// Whether an I/O error is a broken pipe (normal on early downstream stop).
    #[must_use]
    pub fn is_broken_pipe(&self) -> bool {
        matches!(self, Self::Io(error) if error.kind() == std::io::ErrorKind::BrokenPipe)
    }
}
