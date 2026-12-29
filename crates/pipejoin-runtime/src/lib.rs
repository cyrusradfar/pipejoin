//! Buffers, line scanning, fused execution, parallel scheduling, and OS-pipe fallback.

mod engine;
mod error;
mod fd;
mod hybrid;
mod input;
mod output;
mod parallel;
mod parallel_sort;
mod tier2;

pub use engine::{FusedChain, RunOutcome, execute_chain};
pub use error::{RuntimeError, SIGPIPE_EXIT_STATUS, StageDiagnostic};
pub use fd::{StdioState, prepare_standard_fds, standard_stdio_state};
pub use hybrid::{HybridOutcome, execute_hybrid, execute_supported_run};
pub use input::{
    Input, InputProbe, Record, STREAM_CHUNK_BYTES, ScanFlow, lines_in_slice, probe_input,
    probe_input_for_plan, scan_slice,
};
pub use output::{OutputWriter, ProcessStdout};
pub use parallel::{PREFIX_BATCH_BYTES, PREFIX_CHANNEL_BATCHES, PipelineOutcome, execute_planned};
pub use tier2::jit_sum_available;

#[cfg(test)]
mod op_tests;
#[cfg(test)]
mod parallel_tests;
#[cfg(test)]
mod tests;
