//! Buffers, line scanning, fused execution, parallel scheduling, and OS-pipe fallback.

mod engine;
mod error;
mod input;
mod output;

pub use engine::{FusedChain, RunOutcome, execute_chain};
pub use error::RuntimeError;
pub use input::{
    Input, Record, STREAM_CHUNK_BYTES, ScanFlow, lines_in_slice, probe_input, scan_slice,
};
pub use output::OutputWriter;

#[cfg(test)]
mod op_tests;
#[cfg(test)]
mod tests;
