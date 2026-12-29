//! Push-model operator traits shared by Tier 1 operators and the runtime engine.

/// One record flowing between operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    /// Record bytes without the trailing newline.
    pub bytes: &'a [u8],
    /// Whether this record ended with a newline.
    pub terminated: bool,
}

/// Flow control returned by an operator push.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Continue accepting records.
    Continue,
    /// Stop upstream pushing (early head stop).
    Stop,
}

/// Downstream emission sink.
pub trait Emit {
    /// Emit one record downstream.
    fn emit(&mut self, record: Record<'_>) -> Result<(), OperatorError>;
}

/// Diagnostic reported by an operator stage for the runtime/CLI to print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorDiagnostic {
    /// Stage status associated with the diagnostic (for example jq rc 5).
    pub status: i32,
    /// Diagnostic message printed once by the runtime/CLI.
    pub message: String,
}

/// Operator failure.
#[derive(Debug, thiserror::Error)]
pub enum OperatorError {
    /// Operator-specific error message.
    #[error("{0}")]
    Message(String),
    /// Error already attributed to a downstream stage (used by the engine).
    #[error("stage {stage}: {message}")]
    Stage {
        /// 1-based stage position.
        stage: usize,
        /// Error detail.
        message: String,
    },
    /// I/O failure at the sink boundary.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Streaming operator contract.
pub trait Operator {
    /// Push one record into the operator, possibly emitting downstream.
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError>;
    /// Flush state at end of input.
    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError>;
    /// Stage status evidence after processing (`0` success, non-zero failure/no-match).
    fn status(&self) -> i32 {
        0
    }
    /// Diagnostics produced by the stage; operators never write to stderr directly.
    fn diagnostics(&self) -> Vec<OperatorDiagnostic> {
        Vec::new()
    }
}
