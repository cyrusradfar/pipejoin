//! Tier 2 `awk` numeric-sum operator backed by the Cranelift running-sum kernel.

use pipejoin_ir::{AggregateSpec, StageOp};
use pipejoin_jit::SumKernel;
use pipejoin_ops::{Emit, Flow, Operator, OperatorError, Record};

use crate::RuntimeError;

/// Values collected per JIT call; the running accumulator carries across batches.
pub const AWK_SUM_BATCH_VALUES: usize = 4096;
const AWK_SUM_FORMAT_BYTES: usize = 512;

fn is_blank(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

fn field_slice(bytes: &[u8], wanted: usize) -> &[u8] {
    let mut index = 0;
    let mut current = 0;
    while index < bytes.len() {
        while index < bytes.len() && is_blank(bytes[index]) {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let start = index;
        while index < bytes.len() && !is_blank(bytes[index]) {
            index += 1;
        }
        current += 1;
        if current == wanted {
            return &bytes[start..index];
        }
    }
    &[]
}

fn format_awk_number(value: f64) -> Result<String, OperatorError> {
    let integral = value.is_finite() && value.fract() == 0.0;
    // Host-pinned awk formatting: BSD awk prints exact integral doubles with 30
    // significant digits; GNU awk expands them as fixed integers (`%.0f`).
    // Fractional values use OFMT (default `%.6g`) on both hosts.
    let integral_format: &[u8] = if cfg!(target_os = "macos") {
        b"%.30g\0"
    } else {
        b"%.0f\0"
    };
    let format: &[u8] = if integral { integral_format } else { b"%.6g\0" };
    let mut buffer = [0_u8; AWK_SUM_FORMAT_BYTES];
    // SAFETY: `format` is a valid NUL-terminated C format string and `buffer` is valid
    // for `buffer.len()` bytes; snprintf writes at most that many bytes including NUL.
    let written = unsafe {
        libc::snprintf(
            buffer.as_mut_ptr().cast::<libc::c_char>(),
            buffer.len(),
            format.as_ptr().cast::<libc::c_char>(),
            value,
        )
    };
    let Ok(length) = usize::try_from(written) else {
        return Err(OperatorError::Message(
            "awk sum formatting failed".to_owned(),
        ));
    };
    if written < 0 || length >= buffer.len() {
        return Err(OperatorError::Message(
            "awk sum formatting overflow".to_owned(),
        ));
    }
    String::from_utf8(buffer[..length].to_vec())
        .map_err(|_| OperatorError::Message("awk sum formatting is not UTF-8".to_owned()))
}

/// Streaming Tier 2 sum operator for `awk '{VAR += $N} END {print VAR}'`.
pub(crate) struct AwkSumOp {
    field: usize,
    kernel: SumKernel,
    accumulator: f64,
    batch: Vec<f64>,
    cstr: Vec<u8>,
    saw_record: bool,
}

impl AwkSumOp {
    pub(crate) fn new(field: usize, kernel: SumKernel) -> Self {
        Self {
            field,
            kernel,
            accumulator: 0.0,
            batch: Vec::with_capacity(AWK_SUM_BATCH_VALUES),
            cstr: Vec::new(),
            saw_record: false,
        }
    }

    fn numeric_prefix(&mut self, field: &[u8]) -> f64 {
        self.cstr.clear();
        self.cstr.extend_from_slice(field);
        self.cstr.push(0);
        // SAFETY: `self.cstr` is a valid NUL-terminated byte buffer that outlives the call;
        // the end pointer is null, which strtod permits.
        unsafe {
            libc::strtod(
                self.cstr.as_ptr().cast::<libc::c_char>(),
                std::ptr::null_mut(),
            )
        }
    }

    fn flush_batch(&mut self) -> Result<(), OperatorError> {
        if self.batch.is_empty() {
            return Ok(());
        }
        let next = self
            .kernel
            .sum(self.accumulator, &self.batch)
            .map_err(|error| OperatorError::Message(error.to_string()))?;
        self.accumulator = next;
        self.batch.clear();
        Ok(())
    }
}

impl Operator for AwkSumOp {
    fn push(&mut self, record: Record<'_>, _out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        self.saw_record = true;
        let field = field_slice(record.bytes, self.field);
        let value = self.numeric_prefix(field);
        self.batch.push(value);
        if self.batch.len() >= AWK_SUM_BATCH_VALUES {
            self.flush_batch()?;
        }
        Ok(Flow::Continue)
    }

    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        if !self.saw_record {
            // An uninitialized awk variable prints as an empty string when END runs
            // without any input records; any record executes `+=` and yields numeric 0.
            return out.emit(Record {
                bytes: b"",
                terminated: true,
            });
        }
        self.flush_batch()?;
        let text = format_awk_number(self.accumulator)?;
        out.emit(Record {
            bytes: text.as_bytes(),
            terminated: true,
        })
    }
}

pub(crate) fn build_tier2_operator(
    op: &StageOp,
) -> Result<Option<Box<dyn Operator>>, RuntimeError> {
    match op {
        StageOp::Aggregate(AggregateSpec::AwkSum { field }) => {
            let (kernel, _outcome) = SumKernel::compile_cached()
                .map_err(|error| RuntimeError::JitUnavailable(error.to_string()))?;
            Ok(Some(Box::new(AwkSumOp::new(*field, kernel))))
        }
        _ => Ok(None),
    }
}

/// Whether the Tier 2 sum kernel can be compiled or loaded from cache.
#[must_use]
pub fn jit_sum_available() -> bool {
    SumKernel::compile_cached().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    use pipejoin_ir::Source;

    use crate::engine::{FusedChain, execute_chain};
    use crate::input::Input;
    use crate::output::OutputWriter;

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_file(tag: &str, input: &[u8]) -> (PathBuf, PathBuf) {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("pj-awk-sum-{tag}-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mk dir");
        let file = dir.join("input");
        std::fs::write(&file, input).expect("write");
        (dir, file)
    }

    fn run_candidate(field: usize, input: &[u8]) -> (Vec<u8>, i32) {
        let kernel = SumKernel::compile().expect("kernel");
        let mut chain = FusedChain::new(vec![Box::new(AwkSumOp::new(field, kernel))]);
        let (dir, file) = temp_file("cand", input);
        let mut source = Input::open(&Source::Files(vec![file])).expect("open");
        let mut sink = OutputWriter::with_capacity(Vec::new(), 16);
        let outcome = execute_chain(&mut source, &mut chain, &mut sink).expect("execute");
        let bytes = sink.finish().expect("finish");
        let _ = std::fs::remove_dir_all(&dir);
        (bytes, outcome.exit_status())
    }

    fn run_host(field: usize, input: &[u8]) -> (Vec<u8>, i32) {
        let (dir, file) = temp_file("host", input);
        let script = format!("awk '{{s += ${field}}} END {{print s}}'");
        let stdin = std::fs::File::open(&file).expect("open host input");
        let output = Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .stdin(std::process::Stdio::from(stdin))
            .env("LC_ALL", "C")
            .output()
            .expect("host awk");
        let _ = std::fs::remove_dir_all(&dir);
        (output.stdout, output.status.code().unwrap_or(128))
    }

    fn assert_parity(field: usize, input: &[u8]) {
        let (candidate, candidate_status) = run_candidate(field, input);
        let (host, host_status) = run_host(field, input);
        assert_eq!(candidate_status, host_status, "status for field {field}");
        assert_eq!(
            candidate,
            host,
            "stdout mismatch for field {field} input {:?}",
            String::from_utf8_lossy(input)
        );
    }

    #[test]
    fn numeric_and_field_parity_matches_host_awk() {
        let cases: &[&[u8]] = &[
            b"1\n2\n3\n",
            b"1.5\n2.25\n",
            b"-3\n2.5\n",
            b"-0\n0\n",
            b"",
            b"abc\nxyz\n",
            b"12abc\n3\n",
            b"1\n2\n",
            b"  2\t3\n\t4  5\n",
            b"1 2\n\n  \n3\n",
            b"0.1\n0.2\n",
            b"1000000\n",
            b"10000000\n",
            b"123456789\n",
            b"1.23456789\n",
            b"12.3456789\n",
            b"123456.789\n",
            b"0.000001\n",
            b"0.0000001\n",
            b"1e20\n",
            b"1e308\n",
            b"999999.9\n",
            b"1e309\n",
            b"inf\n",
            b"nan\n",
            b"0x10\n",
            b"+4\n-.5\n",
            b"99999999999999999999\n",
        ];
        for input in cases {
            assert_parity(1, input);
        }
        assert_parity(2, b"1\n2 3\n4\n");
        assert_parity(2, b"  2\t3\n\t4  5\n");
        assert_parity(3, b"a b\n1 2 3\n4 5\n");
        assert_parity(12, b"1 2 3 4 5 6 7 8 9 10 11 12\n");
    }

    #[test]
    fn order_sensitive_values_carry_across_batch_boundary() {
        let mut input = Vec::new();
        for _ in 0..(AWK_SUM_BATCH_VALUES - 1) {
            input.extend_from_slice(b"0\n");
        }
        input.extend_from_slice(b"1\n1e16\n1\n-1e16\n");
        assert_parity(1, &input);
        let (output, _) = run_candidate(1, &input);
        assert_eq!(output, b"0\n");

        let mut second = Vec::new();
        for _ in 0..(AWK_SUM_BATCH_VALUES - 1) {
            second.extend_from_slice(b"0\n");
        }
        second.extend_from_slice(b"1\n1e16\n1\n");
        assert_parity(1, &second);
        let (host_output, _) = run_host(1, &second);
        let (candidate_output, _) = run_candidate(1, &second);
        assert_eq!(candidate_output, host_output);
    }

    #[test]
    fn large_stream_matches_host() {
        let mut input = Vec::new();
        for index in 0..20_000 {
            input.extend_from_slice(format!("{}\n", (index % 37) - 18).as_bytes());
        }
        assert_parity(1, &input);
    }
}
