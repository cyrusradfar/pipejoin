//! Buffered output writer with explicit flush errors.

use std::io::{self, Write};

use crate::RuntimeError;
use crate::fd::standard_stdio_state;

/// Default output buffer size.
pub const OUTPUT_BUFFER_BYTES: usize = 64 * 1024;

/// Process stdout that returns `EBADF` when fd 1 was originally closed.
///
/// Errors surface only when bytes are actually written or flushed, so empty
/// fused output keeps exit status 0 while nonempty output fails like a host tool.
pub struct ProcessStdout;

fn write_stdout_fd(buf: &[u8]) -> io::Result<usize> {
    // SAFETY: `buf` is a readable slice of `buf.len()` bytes and fd 1 is a descriptor.
    let written = unsafe { libc::write(1, buf.as_ptr().cast(), buf.len()) };
    if written < 0 {
        return Err(io::Error::last_os_error());
    }
    usize::try_from(written).map_err(|_| io::Error::other("stdout write size overflow"))
}

impl Write for ProcessStdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if standard_stdio_state().stdout_closed() {
            return Err(io::Error::from_raw_os_error(libc::EBADF));
        }
        write_stdout_fd(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        if standard_stdio_state().stdout_closed() {
            return Err(io::Error::from_raw_os_error(libc::EBADF));
        }
        Ok(())
    }
}

/// Buffered writer with reusable storage.
pub struct OutputWriter<W: Write> {
    inner: W,
    buffer: Vec<u8>,
    capacity: usize,
}

impl<W: Write> OutputWriter<W> {
    /// Create a writer with the default buffer capacity.
    pub fn new(inner: W) -> Self {
        Self::with_capacity(inner, OUTPUT_BUFFER_BYTES)
    }

    /// Create a writer with a chosen buffer capacity (at least one byte).
    pub fn with_capacity(inner: W, capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            inner,
            buffer: Vec::with_capacity(capacity),
            capacity,
        }
    }

    /// Write bytes, flushing when the buffer reaches capacity.
    pub fn write_all(&mut self, mut data: &[u8]) -> Result<(), RuntimeError> {
        while !data.is_empty() {
            let room = self.capacity.saturating_sub(self.buffer.len());
            if room == 0 {
                self.flush()?;
                continue;
            }
            let take = room.min(data.len());
            self.buffer.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.buffer.len() == self.capacity {
                self.flush()?;
            }
        }
        Ok(())
    }

    /// Flush buffered bytes to the underlying writer.
    pub fn flush(&mut self) -> Result<(), RuntimeError> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        self.inner.write_all(&self.buffer)?;
        self.buffer.clear();
        self.inner.flush()?;
        Ok(())
    }

    /// Flush and return the underlying writer.
    pub fn finish(mut self) -> Result<W, RuntimeError> {
        self.flush()?;
        Ok(self.inner)
    }

    /// Current buffered byte count.
    #[must_use]
    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }
}
