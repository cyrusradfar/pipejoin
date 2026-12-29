//! Input sources, metadata/NUL probing, and chunk-boundary-safe line scanning.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use pipejoin_ir::{InputProfile, Source};

use crate::RuntimeError;
use crate::error::os_error_text;

/// Default streaming read chunk size.
pub const STREAM_CHUNK_BYTES: usize = 64 * 1024;

/// Result of probing an input source before planning or opening it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputProbe {
    /// Regular, streamed, or multi-file profile used by IR lowering.
    Profile(InputProfile),
    /// Existing non-regular file operand or directory stdin; use host fallback.
    NonRegular,
}

fn open_nonblocking(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
}

fn existing_path_is_non_regular(path: &Path) -> bool {
    matches!(std::fs::metadata(path), Ok(meta) if !meta.is_file())
}

/// One scanned line record (bytes exclude the terminating newline).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    /// Record bytes without the trailing newline.
    pub bytes: &'a [u8],
    /// Whether the source record ended with `\n`.
    pub terminated: bool,
}

/// Whether scanning continues after a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanFlow {
    /// Continue scanning.
    Continue,
    /// Stop early (downstream stopped).
    Stop,
}

/// Internal input storage.
pub enum Input {
    /// Nonempty mmap of one regular input.
    Mapped(memmap2::Mmap),
    /// Empty single regular input.
    Empty,
    /// Ordinary stream preserving original source semantics.
    Stream(StreamInput),
}

/// Multi-file/stdin fallback stream.
pub struct StreamInput {
    stdin_mode: bool,
    stdin_done: bool,
    pending_paths: VecDeque<PathBuf>,
    reader: Option<Box<dyn Read + Send>>,
    status: i32,
}

struct StdinReader;

impl Read for StdinReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        std::io::stdin().lock().read(buf)
    }
}

fn diagnostics_path(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

impl StreamInput {
    fn from_paths(paths: Vec<PathBuf>) -> Self {
        Self {
            stdin_mode: paths.is_empty(),
            stdin_done: false,
            pending_paths: paths.into(),
            reader: None,
            status: 0,
        }
    }

    fn from_reader(reader: Box<dyn Read + Send>) -> Self {
        Self {
            stdin_mode: false,
            stdin_done: false,
            pending_paths: VecDeque::new(),
            reader: Some(reader),
            status: 0,
        }
    }

    fn open_next(&mut self) -> Result<bool, RuntimeError> {
        if self.stdin_mode {
            if self.stdin_done {
                self.reader = None;
                return Ok(false);
            }
            self.stdin_done = true;
            self.reader = Some(Box::new(StdinReader));
            return Ok(true);
        }
        if self.pending_paths.is_empty() {
            self.reader = None;
            return Ok(false);
        }
        while let Some(path) = self.pending_paths.pop_front() {
            match open_nonblocking(&path) {
                Ok(file) => {
                    let meta = file.metadata()?;
                    if !meta.is_file() {
                        self.reader = None;
                        return Err(RuntimeError::NonRegularInput);
                    }
                    self.reader = Some(Box::new(file));
                    return Ok(true);
                }
                Err(error) => {
                    eprintln!(
                        "cat: {}: {}",
                        diagnostics_path(&path),
                        os_error_text(&error)
                    );
                    self.status = 1;
                }
            }
        }
        self.reader = None;
        Ok(false)
    }

    fn read(&mut self, buf: &mut [u8]) -> Result<usize, RuntimeError> {
        loop {
            if self.reader.is_none() && !self.open_next()? {
                return Ok(0);
            }
            let Some(reader) = self.reader.as_mut() else {
                return Ok(0);
            };
            let count = reader.read(buf)?;
            if count > 0 {
                return Ok(count);
            }
            self.reader = None;
        }
    }

    /// Source stage status (1 if any input file could not be opened).
    #[must_use]
    pub fn status(&self) -> i32 {
        self.status
    }
}

fn map_file(file: &File, size: u64) -> Result<Option<memmap2::Mmap>, RuntimeError> {
    if size == 0 {
        return Ok(None);
    }
    // SAFETY: The mapping is read-only, length comes from fstat metadata, and the
    // underlying descriptor stays open for regular files or is stdin (never closed here).
    let map = unsafe { memmap2::MmapOptions::new().map(file)? };
    Ok(Some(map))
}

fn open_stdin_input() -> Result<Input, RuntimeError> {
    use std::os::fd::AsFd;
    let stdin = std::io::stdin();
    let Ok(owned) = stdin.as_fd().try_clone_to_owned() else {
        return Ok(Input::Stream(StreamInput::from_paths(Vec::new())));
    };
    let file = File::from(owned);
    let meta = file.metadata()?;
    if meta.is_dir() {
        return Err(RuntimeError::NonRegularInput);
    }
    if !meta.is_file() {
        return Ok(Input::Stream(StreamInput::from_paths(Vec::new())));
    }
    let size = meta.len();
    let Some(map) = map_file(&file, size)? else {
        return Ok(Input::Empty);
    };
    Ok(Input::Mapped(map))
}

fn open_files(files: &[PathBuf]) -> Result<Input, RuntimeError> {
    if files.iter().any(|path| existing_path_is_non_regular(path)) {
        return Err(RuntimeError::NonRegularInput);
    }
    if files.len() != 1 {
        return Ok(Input::Stream(StreamInput::from_paths(files.to_vec())));
    }
    let path = &files[0];
    match open_nonblocking(path) {
        Ok(file) => {
            let meta = file.metadata()?;
            if !meta.is_file() {
                return Err(RuntimeError::NonRegularInput);
            }
            let size = meta.len();
            match map_file(&file, size)? {
                Some(map) => Ok(Input::Mapped(map)),
                None => Ok(Input::Empty),
            }
        }
        Err(_) => Ok(Input::Stream(StreamInput::from_paths(files.to_vec()))),
    }
}

impl Input {
    /// Open pipeline input for execution, rejecting non-regular sources safely.
    pub fn open(source: &Source) -> Result<Self, RuntimeError> {
        match source {
            Source::Stdin => open_stdin_input(),
            Source::Files(files) => open_files(files),
        }
    }

    /// Build an input backed by an arbitrary pipe/reader stream.
    #[must_use]
    pub fn from_reader(reader: Box<dyn Read + Send>) -> Self {
        Self::Stream(StreamInput::from_reader(reader))
    }

    /// Borrow the mmap bytes of a single regular input, if available.
    #[must_use]
    pub fn regular_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Mapped(map) => Some(map),
            Self::Empty => Some(&[]),
            Self::Stream(_) => None,
        }
    }

    /// Source status (1 when a file could not be opened).
    #[must_use]
    pub fn source_status(&self) -> i32 {
        match self {
            Self::Stream(stream) => stream.status(),
            Self::Mapped(_) | Self::Empty => 0,
        }
    }

    /// Scan all records, invoking `on_record` in order.
    pub fn scan<F>(&mut self, chunk_size: usize, mut on_record: F) -> Result<(), RuntimeError>
    where
        F: FnMut(Record<'_>) -> Result<ScanFlow, RuntimeError>,
    {
        match self {
            Self::Mapped(map) => scan_slice(map, &mut on_record),
            Self::Empty => Ok(()),
            Self::Stream(stream) => scan_input_stream(stream, chunk_size, &mut on_record),
        }
    }
}

/// Scan a mmap-style slice with `memchr`, yielding records without copying.
pub fn scan_slice<F>(slice: &[u8], mut on_record: F) -> Result<(), RuntimeError>
where
    F: FnMut(Record<'_>) -> Result<ScanFlow, RuntimeError>,
{
    let mut pos = 0;
    while pos < slice.len() {
        if let Some(offset) = memchr::memchr(b'\n', &slice[pos..]) {
            let end = pos + offset;
            if on_record(Record {
                bytes: &slice[pos..end],
                terminated: true,
            })? == ScanFlow::Stop
            {
                return Ok(());
            }
            pos = end + 1;
        } else {
            let _ = on_record(Record {
                bytes: &slice[pos..],
                terminated: false,
            })?;
            break;
        }
    }
    Ok(())
}

/// Split a slice into records matching the streaming scanner.
#[must_use]
pub fn lines_in_slice(slice: &[u8]) -> Vec<Record<'_>> {
    let mut records = Vec::new();
    let mut pos = 0;
    while pos < slice.len() {
        if let Some(offset) = memchr::memchr(b'\n', &slice[pos..]) {
            let end = pos + offset;
            records.push(Record {
                bytes: &slice[pos..end],
                terminated: true,
            });
            pos = end + 1;
        } else {
            records.push(Record {
                bytes: &slice[pos..],
                terminated: false,
            });
            break;
        }
    }
    records
}

fn flush_pending<F>(pending: &mut Vec<u8>, on_record: &mut F) -> Result<ScanFlow, RuntimeError>
where
    F: FnMut(Record<'_>) -> Result<ScanFlow, RuntimeError>,
{
    if pending.is_empty() {
        return Ok(ScanFlow::Continue);
    }
    let flow = on_record(Record {
        bytes: pending,
        terminated: false,
    })?;
    pending.clear();
    Ok(flow)
}

fn handle_chunk<F>(
    chunk: &[u8],
    pending: &mut Vec<u8>,
    on_record: &mut F,
) -> Result<ScanFlow, RuntimeError>
where
    F: FnMut(Record<'_>) -> Result<ScanFlow, RuntimeError>,
{
    let mut pos = 0;
    while let Some(offset) = memchr::memchr(b'\n', &chunk[pos..]) {
        let end = pos + offset;
        let flow = if pending.is_empty() {
            on_record(Record {
                bytes: &chunk[pos..end],
                terminated: true,
            })?
        } else {
            pending.extend_from_slice(&chunk[pos..end]);
            let result = on_record(Record {
                bytes: pending,
                terminated: true,
            })?;
            pending.clear();
            result
        };
        if flow == ScanFlow::Stop {
            return Ok(flow);
        }
        pos = end + 1;
    }
    pending.extend_from_slice(&chunk[pos..]);
    Ok(ScanFlow::Continue)
}

fn scan_input_stream(
    stream: &mut StreamInput,
    chunk_size: usize,
    on_record: &mut impl FnMut(Record<'_>) -> Result<ScanFlow, RuntimeError>,
) -> Result<(), RuntimeError> {
    let capacity = chunk_size.max(1);
    let mut buf = vec![0_u8; capacity];
    let mut pending = Vec::new();
    loop {
        let count = stream.read(&mut buf)?;
        if count == 0 {
            let _ = flush_pending(&mut pending, on_record)?;
            return Ok(());
        }
        if handle_chunk(&buf[..count], &mut pending, on_record)? == ScanFlow::Stop {
            return Ok(());
        }
    }
}

fn scan_bytes_nul_free(file: &File, size: u64) -> Result<bool, RuntimeError> {
    let Some(map) = map_file(file, size)? else {
        return Ok(true);
    };
    Ok(memchr::memchr(0, &map).is_none())
}

fn probe_stdin(scan_nul: bool) -> InputProbe {
    use std::os::fd::AsFd;
    let Ok(owned) = std::io::stdin().as_fd().try_clone_to_owned() else {
        return InputProbe::Profile(InputProfile::Streamed);
    };
    let file = File::from(owned);
    let Ok(meta) = file.metadata() else {
        return InputProbe::Profile(InputProfile::Streamed);
    };
    if meta.is_dir() {
        return InputProbe::NonRegular;
    }
    if !meta.is_file() {
        return InputProbe::Profile(InputProfile::Streamed);
    }
    let size = meta.len();
    let nul_free = if size == 0 {
        true
    } else if scan_nul {
        scan_bytes_nul_free(&file, size).unwrap_or(false)
    } else {
        false
    };
    InputProbe::Profile(InputProfile::SingleRegular {
        size_bytes: size,
        nul_free,
    })
}

fn probe_regular_with_nul(path: &Path) -> InputProbe {
    let Ok(file) = open_nonblocking(path) else {
        return InputProbe::Profile(InputProfile::Streamed);
    };
    let Ok(meta) = file.metadata() else {
        return InputProbe::Profile(InputProfile::Streamed);
    };
    if !meta.is_file() {
        return InputProbe::NonRegular;
    }
    let size = meta.len();
    let nul_free = size == 0 || scan_bytes_nul_free(&file, size).unwrap_or(false);
    InputProbe::Profile(InputProfile::SingleRegular {
        size_bytes: size,
        nul_free,
    })
}

fn probe_single_file(path: &Path, scan_nul: bool) -> InputProbe {
    let Ok(meta) = std::fs::metadata(path) else {
        return InputProbe::Profile(InputProfile::Streamed);
    };
    if !meta.is_file() {
        return InputProbe::NonRegular;
    }
    let size = meta.len();
    if scan_nul && size > 0 {
        return probe_regular_with_nul(path);
    }
    InputProbe::Profile(InputProfile::SingleRegular {
        size_bytes: size,
        nul_free: size == 0,
    })
}

fn probe_files(files: &[PathBuf], scan_nul: bool) -> InputProbe {
    if files.iter().any(|path| existing_path_is_non_regular(path)) {
        return InputProbe::NonRegular;
    }
    match files {
        [] => InputProbe::Profile(InputProfile::Streamed),
        [path] => probe_single_file(path, scan_nul),
        _ => InputProbe::Profile(InputProfile::MultipleFiles),
    }
}

/// Probe input for an explain/execution plan, scanning for NUL only when required.
#[must_use]
pub fn probe_input_for_plan(
    source: &Source,
    scan_nul_required: bool,
    prefix_min_bytes: u64,
) -> InputProbe {
    let base = probe_input(source, false);
    match base {
        InputProbe::Profile(InputProfile::SingleRegular { size_bytes, .. })
            if scan_nul_required || size_bytes >= prefix_min_bytes =>
        {
            probe_input(source, true)
        }
        other => other,
    }
}

/// Probe input metadata and optionally NUL-scan a regular input.
#[must_use]
pub fn probe_input(source: &Source, scan_nul: bool) -> InputProbe {
    match source {
        Source::Stdin => probe_stdin(scan_nul),
        Source::Files(files) => probe_files(files, scan_nul),
    }
}
