//! Runtime error types and stage diagnostics.

/// Exit status reported for a broken pipe on pj's own stdout (`128 + SIGPIPE`).
pub const SIGPIPE_EXIT_STATUS: i32 = 141;

/// Suffix appended by Rust's `std::io::Error` display for raw OS errors.
const OS_ERROR_SUFFIX: &str = " (os error ";

/// Diagnostic reported by a pipeline stage for the CLI to print once to stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageDiagnostic {
    /// 1-based stage index in pipeline/plan order.
    pub stage: usize,
    /// Stage status associated with the diagnostic (for example jq rc 5).
    pub status: i32,
    /// Diagnostic message printed once to stderr.
    pub message: String,
}

/// Format an OS I/O error using its OS message text without Rust's `(os error N)` suffix.
pub(crate) fn os_error_text(error: &std::io::Error) -> String {
    let text = error.to_string();
    match text.rfind(OS_ERROR_SUFFIX) {
        Some(index) if text.ends_with(')') => text[..index].to_owned(),
        _ => text,
    }
}

/// Runtime failure.
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    /// OS I/O error.
    #[error("I/O error: {}", os_error_text(.0))]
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
