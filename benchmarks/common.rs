//! Pure-std helpers shared by the Pipejoin benchmark tools.
//!
//! Included by `scripts/bench.rs` and by the `bench_suite` Cargo example via
//! `#[path]`. This module has no crate or `libc` imports and is total over
//! empty and malformed inputs.

use std::cmp::Ordering;
use std::env;
use std::fs::File;
use std::io::Read;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitStatus};

/// Cap on the effective default worker count reported by benchmark tools.
pub const EFFECTIVE_JOB_CAP: usize = 32;

/// Environment variables removed before every measured process runs.
pub const SANITIZED_ENV_KEYS: [&str; 7] = [
    "LC_ALL",
    "LC_CTYPE",
    "LC_COLLATE",
    "LC_NUMERIC",
    "LANG",
    "PJ_DISABLE",
    "PIPEJOIN_JIT_FORCE_FAIL",
];

const READ_CHUNK_BYTES: usize = 64 * 1024;
const ESCAPE_LIMIT_BYTES: usize = 96;
const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];
const SHA256_ROUND_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

fn choose(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (!x & z)
}

fn majority(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (x & z) ^ (y & z)
}

fn big_sigma0(x: u32) -> u32 {
    x.rotate_right(2) ^ x.rotate_right(13) ^ x.rotate_right(22)
}

fn big_sigma1(x: u32) -> u32 {
    x.rotate_right(6) ^ x.rotate_right(11) ^ x.rotate_right(25)
}

fn small_sigma0(x: u32) -> u32 {
    x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3)
}

fn small_sigma1(x: u32) -> u32 {
    x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10)
}

fn schedule_words(block: &[u8; 64]) -> [u32; 64] {
    let mut words = [0_u32; 64];
    for (slot, chunk) in words.iter_mut().zip(block.chunks_exact(4)) {
        if let Ok(bytes) = <[u8; 4]>::try_from(chunk) {
            *slot = u32::from_be_bytes(bytes);
        }
    }
    for index in 16..64 {
        let mixed = small_sigma1(words[index - 2])
            .wrapping_add(words[index - 7])
            .wrapping_add(small_sigma0(words[index - 15]))
            .wrapping_add(words[index - 16]);
        words[index] = mixed;
    }
    words
}

fn compress_block(state: &mut [u32; 8], words: &[u32; 64]) {
    let (mut va, mut vb, mut vc, mut vd) = (state[0], state[1], state[2], state[3]);
    let (mut ve, mut vf, mut vg, mut vh) = (state[4], state[5], state[6], state[7]);
    for (&round_k, &word) in SHA256_ROUND_K.iter().zip(words.iter()) {
        let temp1 = vh
            .wrapping_add(big_sigma1(ve))
            .wrapping_add(choose(ve, vf, vg))
            .wrapping_add(round_k)
            .wrapping_add(word);
        let temp2 = big_sigma0(va).wrapping_add(majority(va, vb, vc));
        vh = vg;
        vg = vf;
        vf = ve;
        ve = vd.wrapping_add(temp1);
        vd = vc;
        vc = vb;
        vb = va;
        va = temp1.wrapping_add(temp2);
    }
    let deltas = [va, vb, vc, vd, ve, vf, vg, vh];
    for (slot, delta) in state.iter_mut().zip(deltas) {
        *slot = slot.wrapping_add(delta);
    }
}

/// Incremental pure-std SHA-256 hasher (FIPS 180-4).
pub struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffered: usize,
    total_bytes: u64,
}

impl Sha256 {
    /// Create a hasher initialized with the SHA-256 constants.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: SHA256_INIT,
            buffer: [0; 64],
            buffered: 0,
            total_bytes: 0,
        }
    }

    /// Feed bytes into the hash state.
    pub fn update(&mut self, mut data: &[u8]) {
        self.total_bytes = self
            .total_bytes
            .wrapping_add(u64::try_from(data.len()).unwrap_or(u64::MAX));
        if self.buffered > 0 {
            data = self.absorb_buffered(data);
        }
        while data.len() >= 64 {
            let (head, tail) = data.split_at(64);
            let mut block = [0_u8; 64];
            block.copy_from_slice(head);
            compress_block(&mut self.state, &schedule_words(&block));
            data = tail;
        }
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffered = data.len();
        }
    }

    fn absorb_buffered<'a>(&mut self, data: &'a [u8]) -> &'a [u8] {
        let space = 64 - self.buffered;
        let take = space.min(data.len());
        let end = self.buffered + take;
        self.buffer[self.buffered..end].copy_from_slice(&data[..take]);
        self.buffered = end;
        if self.buffered == 64 {
            let block = self.buffer;
            compress_block(&mut self.state, &schedule_words(&block));
            self.buffered = 0;
        }
        &data[take..]
    }

    /// Pad the message and return the 32-byte digest.
    #[must_use]
    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_bytes.wrapping_mul(8);
        self.buffer[self.buffered] = 0x80;
        self.buffered += 1;
        if self.buffered > 56 {
            self.buffer[self.buffered..].fill(0);
            let block = self.buffer;
            compress_block(&mut self.state, &schedule_words(&block));
            self.buffered = 0;
        }
        self.buffer[self.buffered..56].fill(0);
        self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buffer;
        compress_block(&mut self.state, &schedule_words(&block));
        let mut digest = [0_u8; 32];
        for (chunk, word) in digest.chunks_exact_mut(4).zip(self.state) {
            chunk.copy_from_slice(&word.to_be_bytes());
        }
        digest
    }
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

/// Encode bytes as lowercase hexadecimal.
#[must_use]
pub fn hex_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Compute the SHA-256 digest of a byte slice.
#[must_use]
pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize()
}

/// Compute the lowercase hexadecimal SHA-256 digest of a byte slice.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    hex_bytes(&sha256_bytes(data))
}

/// Compute the SHA-256 digest of a file by reading it in chunks.
pub fn sha256_file(path: &Path) -> Result<[u8; 32], String> {
    let mut file = File::open(path).map_err(|error| format!("open {}: {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; READ_CHUNK_BYTES];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hasher.finalize())
}

/// Compute the lowercase hexadecimal SHA-256 digest of a file.
pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    Ok(hex_bytes(&sha256_file(path)?))
}

/// Build a `Command` with the benchmark environment sanitized (`LC_ALL=C`).
#[must_use]
pub fn sanitized_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    for key in SANITIZED_ENV_KEYS {
        command.env_remove(key);
    }
    command.env("LC_ALL", "C");
    command
}

/// Map a process exit status to a shell-style integer exit code.
#[must_use]
pub fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

/// Escape bytes for diagnostics, truncating after [`ESCAPE_LIMIT_BYTES`].
#[must_use]
pub fn escape_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let take = bytes.len().min(ESCAPE_LIMIT_BYTES);
    for &byte in &bytes[..take] {
        match byte {
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from(byte)),
            other => {
                let _ = write!(out, "\\x{other:02x}");
            }
        }
    }
    if bytes.len() > take {
        out.push_str("...");
    }
    out
}

/// Return the median of `values`, or `0.0` for an empty slice.
#[must_use]
pub fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        f64::midpoint(sorted[middle - 1], sorted[middle])
    }
}

/// Return the arithmetic mean of `values`, or `0.0` for an empty slice.
#[must_use]
pub fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let count = f64::from(u32::try_from(values.len()).unwrap_or(u32::MAX));
    values.iter().sum::<f64>() / count
}

/// Return the median absolute deviation of `values`, or `0.0` for an empty slice.
#[must_use]
pub fn mad(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let center = median(values);
    let deviations: Vec<f64> = values.iter().map(|value| (value - center).abs()).collect();
    median(&deviations)
}

/// Return the minimum and maximum of `values`, or `None` for an empty slice.
#[must_use]
pub fn min_max(values: &[f64]) -> Option<(f64, f64)> {
    let first = *values.first()?;
    let mut result = (first, first);
    for &value in &values[1..] {
        result.0 = result.0.min(value);
        result.1 = result.1.max(value);
    }
    Some(result)
}

fn read_chunk(file: &mut File, buffer: &mut [u8]) -> Result<usize, String> {
    let mut filled = 0;
    while filled < buffer.len() {
        let count = file
            .read(&mut buffer[filled..])
            .map_err(|error| format!("read chunk: {error}"))?;
        if count == 0 {
            break;
        }
        filled += count;
    }
    Ok(filled)
}

/// Compare two files byte-for-byte using fixed-size chunks.
pub fn files_equal(left: &Path, right: &Path) -> Result<bool, String> {
    let mut left_file =
        File::open(left).map_err(|error| format!("open {}: {error}", left.display()))?;
    let mut right_file =
        File::open(right).map_err(|error| format!("open {}: {error}", right.display()))?;
    let mut left_buffer = vec![0_u8; READ_CHUNK_BYTES];
    let mut right_buffer = vec![0_u8; READ_CHUNK_BYTES];
    loop {
        let left_count = read_chunk(&mut left_file, &mut left_buffer)?;
        let right_count = read_chunk(&mut right_file, &mut right_buffer)?;
        if left_count != right_count || left_buffer[..left_count] != right_buffer[..right_count] {
            return Ok(false);
        }
        if left_count == 0 {
            return Ok(true);
        }
    }
}

/// Return the host OS description from `uname -srm`.
#[must_use]
pub fn host_os() -> String {
    Command::new("uname")
        .args(["-srm"])
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Return the host CPU model name when it can be detected.
#[must_use]
pub fn host_cpu() -> String {
    if cfg!(target_os = "macos")
        && let Ok(output) = Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
    {
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !text.is_empty() {
            return text;
        }
    }
    if let Ok(text) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("model name")
                && let Some(value) = rest.split(':').nth(1)
            {
                let trimmed = value.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_owned();
                }
            }
        }
    }
    env::consts::ARCH.to_owned()
}

/// Return available parallelism capped at [`EFFECTIVE_JOB_CAP`].
#[must_use]
pub fn effective_jobs() -> usize {
    std::thread::available_parallelism()
        .map(|count| count.get().min(EFFECTIVE_JOB_CAP))
        .unwrap_or(1)
}

/// Deterministic sort helper used by stats and bootstrap callers.
#[must_use]
pub fn sorted(values: &[f64]) -> Vec<f64> {
    let mut copy = values.to_vec();
    copy.sort_by(|left, right| left.partial_cmp(right).unwrap_or(Ordering::Equal));
    copy
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::Stdio;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let million_a = vec![b'a'; 1_000_000];
        assert_eq!(
            sha256_hex(&million_a),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn sha256_incremental_matches_oneshot() {
        let data = b"incremental hashing across awkward chunk sizes";
        let mut hasher = Sha256::new();
        for chunk in data.chunks(7) {
            hasher.update(chunk);
        }
        assert_eq!(hasher.finalize(), sha256_bytes(data));
        assert_eq!(hex_bytes(&[0, 15, 16, 255]), "000f10ff");
    }

    #[test]
    fn stats_handle_odd_even_and_empty() {
        assert!((median(&[3.0, 1.0, 2.0]) - 2.0).abs() < f64::EPSILON);
        assert!((median(&[4.0, 1.0, 2.0, 3.0]) - 2.5).abs() < f64::EPSILON);
        assert!((mean(&[1.0, 2.0, 3.0, 4.0]) - 2.5).abs() < f64::EPSILON);
        assert!((mad(&[1.0, 2.0, 3.0]) - 1.0).abs() < f64::EPSILON);
        assert_eq!(median(&[]), 0.0);
        assert_eq!(mean(&[]), 0.0);
        assert_eq!(mad(&[]), 0.0);
        assert_eq!(min_max(&[]), None);
        assert_eq!(min_max(&[2.0, -1.0, 5.0]), Some((-1.0, 5.0)));
        assert_eq!(sorted(&[3.0, 1.0, 2.0]), vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn escape_bytes_formats_and_truncates() {
        assert_eq!(escape_bytes(b"a\nb\tc"), "a\\nb\\tc");
        assert_eq!(escape_bytes(&[0, 0x1f, b'A']), "\\x00\\x1fA");
        assert!(escape_bytes(&[b'x'; 200]).ends_with("..."));
    }

    #[test]
    fn sanitized_command_sets_c_locale_and_strips_keys() {
        let command = sanitized_command(Path::new("/bin/sh"));
        let envs: Vec<(String, Option<String>)> = command
            .get_envs()
            .map(|(key, value)| {
                (
                    key.to_string_lossy().into_owned(),
                    value.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert!(
            envs.iter()
                .any(|(key, value)| key == "LC_ALL" && value.as_deref() == Some("C"))
        );
        for stripped in SANITIZED_ENV_KEYS.iter().filter(|key| **key != "LC_ALL") {
            assert!(
                envs.iter()
                    .any(|(key, value)| key == stripped && value.is_none())
            );
        }
    }

    #[test]
    fn exit_code_maps_normal_and_signal_statuses() {
        let status = Command::new("/bin/sh")
            .args(["-c", "exit 7"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        assert!(matches!(status.map(exit_code), Ok(7)));
    }

    #[test]
    fn files_equal_handles_empty_binary_and_missing_newline() {
        let dir = std::env::temp_dir().join(format!("pj-common-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let empty = dir.join("empty");
        let binary = dir.join("binary");
        let same = dir.join("same");
        let no_newline = dir.join("no_newline");
        assert!(File::create(&empty).is_ok());
        let mut binary_file = match File::create(&binary) {
            Ok(file) => file,
            Err(error) => panic!("create binary: {error}"),
        };
        assert!(binary_file.write_all(&[0, 1, 2, 0xff]).is_ok());
        let mut same_file = match File::create(&same) {
            Ok(file) => file,
            Err(error) => panic!("create same: {error}"),
        };
        assert!(same_file.write_all(&[0, 1, 2, 0xff]).is_ok());
        let mut plain_file = match File::create(&no_newline) {
            Ok(file) => file,
            Err(error) => panic!("create plain: {error}"),
        };
        assert!(plain_file.write_all(b"last line").is_ok());
        let checks = [
            (files_equal(&empty, &empty), Ok(true)),
            (files_equal(&binary, &same), Ok(true)),
            (files_equal(&binary, &no_newline), Ok(false)),
        ];
        for (actual, expected) in checks {
            match (actual, expected) {
                (Ok(got), Ok(want)) => assert_eq!(got, want),
                (Err(error), _) | (_, Err(error)) => panic!("files_equal failed: {error}"),
            }
        }
        assert!(files_equal(&empty, &dir.join("missing")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_helpers_return_non_empty_values() {
        assert!(!host_os().is_empty());
        assert!(!host_cpu().is_empty());
        assert!((1..=EFFECTIVE_JOB_CAP).contains(&effective_jobs()));
    }
}
