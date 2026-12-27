//! Line-boundary slicing for cached corpus samples.
//!
//! Slice rules (design §5.4): targets are `xs` 16 KiB, `s` 1 MiB, `m` 16 MiB,
//! and `l` 64 MiB. A slice is the first `min(target, sample_bytes)` bytes cut
//! at the last newline. Empty samples and prefixes without a newline fail.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::common;
use crate::constants::SLICE_TARGETS;
use crate::tsv::Table;

/// Return the byte target for a slice identifier.
pub(crate) fn target_bytes(slice_id: &str) -> Result<u64, String> {
    SLICE_TARGETS
        .iter()
        .find(|(id, _)| *id == slice_id)
        .map(|(_, bytes)| *bytes)
        .ok_or_else(|| format!("unknown slice id {slice_id:?} (expected xs, s, m, or l)"))
}

/// Cut a sample to the last newline at or before `target` bytes.
pub(crate) fn slice_prefix(sample: &[u8], target: u64) -> Result<&[u8], String> {
    if sample.is_empty() {
        return Err("cannot slice an empty sample".to_owned());
    }
    let limit = usize::try_from(target)
        .unwrap_or(usize::MAX)
        .min(sample.len());
    let prefix = &sample[..limit];
    let Some(position) = prefix.iter().rposition(|byte| *byte == b'\n') else {
        return Err(format!("sample prefix of {limit} bytes has no newline"));
    };
    Ok(&prefix[..=position])
}

/// Materialize one slice file and verify its SHA-256 by reading it back.
pub(crate) fn materialize_slice(
    sample_path: &Path,
    slice_id: &str,
    out_path: &Path,
) -> Result<(u64, String), String> {
    let target = target_bytes(slice_id)?;
    let sample = fs::read(sample_path)
        .map_err(|error| format!("read sample {}: {error}", sample_path.display()))?;
    let slice = slice_prefix(&sample, target)?;
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    fs::write(out_path, slice).map_err(|error| format!("write {}: {error}", out_path.display()))?;
    let bytes = u64::try_from(slice.len()).unwrap_or(0);
    let expected = common::sha256_hex(slice);
    let actual = common::sha256_file_hex(out_path)?;
    if actual != expected {
        return Err(format!(
            "slice checksum verification failed for {}: expected {expected} got {actual}",
            out_path.display()
        ));
    }
    Ok((bytes, expected))
}

/// Load pinned sample sizes and SHA-256 values from `corpora.tsv`.
pub(crate) fn load_corpus_expectations(
    root: &Path,
) -> Result<BTreeMap<String, (u64, String)>, String> {
    let path = root.join("benchmarks/corpora.tsv");
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(BTreeMap::new());
    };
    let table = Table::parse(&text)?;
    let id_column = table.column("id")?;
    let bytes_column = table.column("sample_bytes")?;
    let sha_column = table.column("sample_sha256")?;
    let mut expectations = BTreeMap::new();
    for row in &table.rows {
        let Some(id) = row.get(id_column) else {
            return Err("corpora row is missing id".to_owned());
        };
        let bytes_raw = row
            .get(bytes_column)
            .ok_or_else(|| format!("corpora row {id} is missing sample_bytes"))?;
        let sha = row
            .get(sha_column)
            .ok_or_else(|| format!("corpora row {id} is missing sample_sha256"))?;
        let bytes = bytes_raw
            .parse::<u64>()
            .map_err(|error| format!("corpora row {id} sample_bytes {bytes_raw:?}: {error}"))?;
        expectations.insert(id.clone(), (bytes, sha.clone()));
    }
    Ok(expectations)
}

/// Path of the cached sample for a corpus id.
pub(crate) fn corpus_sample_path(cache_dir: &Path, corpus_id: &str) -> PathBuf {
    cache_dir.join(corpus_id).join("sample")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "pj-slices-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let _ = fs::create_dir_all(&path);
        path
    }

    #[test]
    fn cuts_at_last_newline_within_target() {
        let sample = b"aaa\nbbbb\nccc";
        assert_eq!(slice_prefix(sample, 8), Ok(&b"aaa\n"[..]));
        assert_eq!(slice_prefix(sample, 9), Ok(&b"aaa\nbbbb\n"[..]));
        assert_eq!(slice_prefix(sample, 4), Ok(&b"aaa\n"[..]));
    }

    #[test]
    fn clips_to_sample_length_when_shorter_than_target() {
        let sample = b"first\nsecond\n";
        assert_eq!(slice_prefix(sample, 1024), Ok(&sample[..]));
        assert_eq!(slice_prefix(b"one line\n", 1024), Ok(&b"one line\n"[..]));
    }

    #[test]
    fn rejects_empty_and_no_newline_samples() {
        assert!(slice_prefix(b"", 1024).is_err());
        assert!(slice_prefix(b"no newline here", 1024).is_err());
        assert!(slice_prefix(b"long line without newline", 4).is_err());
    }

    #[test]
    fn target_bytes_cover_all_slice_ids() {
        assert_eq!(target_bytes("xs"), Ok(16 * 1024));
        assert_eq!(target_bytes("s"), Ok(1024 * 1024));
        assert_eq!(target_bytes("m"), Ok(16 * 1024 * 1024));
        assert_eq!(target_bytes("l"), Ok(64 * 1024 * 1024));
        assert!(target_bytes("xl").is_err());
    }

    #[test]
    fn materialized_slice_sha_is_stable_and_differs_by_size() {
        let dir = temp_dir("stable");
        let sample = dir.join("sample");
        let mut data = Vec::new();
        for index in 0..2000 {
            data.extend_from_slice(format!("line {index:04} payload\n").as_bytes());
        }
        assert!(fs::write(&sample, &data).is_ok());
        let xs = dir.join("xs");
        let first = materialize_slice(&sample, "xs", &xs);
        let second = materialize_slice(&sample, "xs", &xs);
        let s = materialize_slice(&sample, "s", &dir.join("s"));
        let (first_bytes, first_sha) = match first {
            Ok(value) => value,
            Err(error) => panic!("slice failed: {error}"),
        };
        assert_eq!(second, Ok((first_bytes, first_sha.clone())));
        assert!(first_bytes <= 16 * 1024);
        assert!(first_bytes > 16 * 1024 - 32);
        match s {
            Ok((s_bytes, s_sha)) => {
                assert!(s_bytes > first_bytes);
                assert_ne!(s_sha, first_sha);
            }
            Err(error) => panic!("slice s failed: {error}"),
        }
        assert!(materialize_slice(&dir.join("missing"), "xs", &xs).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corpus_expectations_parse_from_manifest() {
        let dir = temp_dir("corpora");
        assert!(fs::create_dir_all(dir.join("benchmarks")).is_ok());
        let manifest = "id\turl\trevision_or_etag\tarchive_sha256\tarchive_bytes\tpayload\tmember\textract_rule\tsample_bytes\tsample_sha256\tlicense\tattribution\tnotes\ncorpus-a\tfile://x\trev\t-\t-\tpayload\t-\traw:full\t10\tabc\tlic\tattr\tnote\n";
        assert!(fs::write(dir.join("benchmarks/corpora.tsv"), manifest).is_ok());
        let map = load_corpus_expectations(&dir);
        match map {
            Ok(map) => assert_eq!(map.get("corpus-a"), Some(&(10, "abc".to_owned()))),
            Err(error) => panic!("load failed: {error}"),
        }
        assert_eq!(
            corpus_sample_path(Path::new("/cache"), "corpus-a"),
            PathBuf::from("/cache/corpus-a/sample")
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
