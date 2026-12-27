//! Typed JIT errors.

/// Failure while setting up, compiling, finalizing, or calling a JIT kernel.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JitError {
    /// Host target is unsupported by Cranelift.
    #[error("unsupported JIT target: {0}")]
    UnsupportedTarget(String),
    /// JIT initialization or settings failure.
    #[error("JIT initialization failed: {0}")]
    Init(String),
    /// Function declaration, lowering, or code generation failure.
    #[error("JIT compile failed: {0}")]
    Compile(String),
    /// Finalization or symbol lookup failure.
    #[error("JIT finalize failed: {0}")]
    Finalize(String),
    /// Kernel execution precondition failed.
    #[error("JIT execute precondition failed: {0}")]
    Execute(String),
}
