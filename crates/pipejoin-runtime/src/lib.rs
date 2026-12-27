//! Buffers, line scanning, fused execution, parallel scheduling, and OS-pipe fallback.

mod error;
mod input;
mod output;

pub use error::RuntimeError;
pub use input::{
    Input, Record, STREAM_CHUNK_BYTES, ScanFlow, lines_in_slice, probe_input, scan_slice,
};
pub use output::OutputWriter;

#[cfg(test)]
mod tests;
