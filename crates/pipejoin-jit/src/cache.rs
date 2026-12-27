//! Content-addressed cache for compiled JIT artifacts.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cranelift::codegen::isa::TargetIsa;
use cranelift_module::Module;

use crate::error::JitError;
use crate::sum::{
    SumKernel, build_module, compile_bytes, declare_kernel, load_compiled, new_module_and_func,
};

const MAGIC: &[u8; 8] = b"PJOBJ\0\0\x01";
const FORMAT_VERSION: u32 = 1;
const CHECKSUM_BYTES: usize = 32;
const MAX_ALIGNMENT: u64 = 1 << 20;
const KERNEL_DESCRIPTOR: &str =
    "sum_f64_v1: extern \"C\" fn(acc: f64, values: *const f64, len: usize) -> f64 sequential";
const TEMP_ATTEMPTS: usize = 16;
const CACHE_EXTENSION: &str = "pjobj";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Result of a cached JIT compile attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheOutcome {
    /// Loaded and validated an existing artifact from the cache.
    Hit,
    /// Compiled in memory and atomically stored a new artifact.
    MissStored,
    /// Compiled in memory without storing (no cache dir, write failure, or relocations).
    MissUncached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TargetInfo {
    target: String,
    features: String,
    flags: String,
    cranelift_version: String,
}

fn target_info(isa: &dyn TargetIsa) -> TargetInfo {
    let mut features: Vec<String> = isa.isa_flags().iter().map(ToString::to_string).collect();
    features.sort();
    TargetInfo {
        target: isa.triple().to_string(),
        features: features.join(","),
        flags: isa.flags().to_string(),
        cranelift_version: cranelift::VERSION.to_owned(),
    }
}

fn cache_key(info: &TargetInfo) -> String {
    let mut hasher = blake3::Hasher::new();
    let parts = [
        KERNEL_DESCRIPTOR,
        info.target.as_str(),
        info.features.as_str(),
        info.flags.as_str(),
        info.cranelift_version.as_str(),
    ];
    for part in parts {
        let len = u32::try_from(part.len()).unwrap_or(u32::MAX);
        hasher.update(&len.to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

fn artifact_path(dir: &Path, hash: &str) -> PathBuf {
    dir.join(format!("{hash}.{CACHE_EXTENSION}"))
}

/// Resolve the cache directory from an environment lookup closure.
fn cache_dir_from_lookup<F>(lookup: F) -> Option<PathBuf>
where
    F: Fn(&str) -> Option<OsString>,
{
    if let Some(dir) = lookup("PIPEJOIN_CACHE_DIR")
        && !dir.is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    let home = lookup("HOME")?;
    if home.is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".cache").join("pipejoin"))
}

/// Resolve the cache directory from the process environment.
#[must_use]
pub fn cache_dir_from_env() -> Option<PathBuf> {
    cache_dir_from_lookup(|key| std::env::var_os(key))
}

fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_string(out: &mut Vec<u8>, text: &str) -> Option<()> {
    let len = u32::try_from(text.len()).ok()?;
    write_u32(out, len);
    out.extend_from_slice(text.as_bytes());
    Some(())
}

fn serialize_artifact(info: &TargetInfo, alignment: u64, code: &[u8]) -> Option<Vec<u8>> {
    let code_len = u64::try_from(code.len()).ok()?;
    let mut out = Vec::with_capacity(128 + code.len());
    out.extend_from_slice(MAGIC);
    write_u32(&mut out, FORMAT_VERSION);
    write_string(&mut out, &info.target)?;
    write_string(&mut out, &info.features)?;
    write_string(&mut out, &info.flags)?;
    write_string(&mut out, &info.cranelift_version)?;
    write_u64(&mut out, alignment);
    write_u64(&mut out, code_len);
    let mut hasher = blake3::Hasher::new();
    hasher.update(&out);
    hasher.update(code);
    out.extend_from_slice(hasher.finalize().as_bytes());
    out.extend_from_slice(code);
    Some(out)
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(len)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn u32(&mut self) -> Option<u32> {
        let bytes: [u8; 4] = self.take(4)?.try_into().ok()?;
        Some(u32::from_le_bytes(bytes))
    }

    fn u64(&mut self) -> Option<u64> {
        let bytes: [u8; 8] = self.take(8)?.try_into().ok()?;
        Some(u64::from_le_bytes(bytes))
    }

    fn string(&mut self) -> Option<String> {
        let len = usize::try_from(self.u32()?).ok()?;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).ok()
    }
}

fn expect_string(reader: &mut Reader<'_>, expected: &str) -> Option<()> {
    let value = reader.string()?;
    (value == expected).then_some(())
}

fn parse_header(reader: &mut Reader<'_>, info: &TargetInfo) -> Option<(u64, usize)> {
    if reader.take(MAGIC.len())? != MAGIC || reader.u32()? != FORMAT_VERSION {
        return None;
    }
    expect_string(reader, &info.target)?;
    expect_string(reader, &info.features)?;
    expect_string(reader, &info.flags)?;
    expect_string(reader, &info.cranelift_version)?;
    let alignment = reader.u64()?;
    if alignment == 0 || alignment > MAX_ALIGNMENT || !alignment.is_power_of_two() {
        return None;
    }
    let code_len = usize::try_from(reader.u64()?).ok()?;
    Some((alignment, code_len))
}

fn verify_checksum(header: &[u8], code: &[u8], stored: &[u8]) -> Option<()> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(header);
    hasher.update(code);
    (hasher.finalize().as_bytes() == stored).then_some(())
}

fn parse_artifact(bytes: &[u8], info: &TargetInfo) -> Option<(u64, Vec<u8>)> {
    let mut reader = Reader {
        data: bytes,
        pos: 0,
    };
    let (alignment, code_len) = parse_header(&mut reader, info)?;
    let checksum_pos = reader.pos;
    let stored = reader.take(CHECKSUM_BYTES)?;
    let code = reader.take(code_len)?;
    if reader.pos != bytes.len() {
        return None;
    }
    verify_checksum(&bytes[..checksum_pos], code, stored)?;
    Some((alignment, code.to_vec()))
}

fn store_artifact(dir: &Path, hash: &str, info: &TargetInfo, alignment: u64, code: &[u8]) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    let Some(artifact) = serialize_artifact(info, alignment, code) else {
        return false;
    };
    let final_path = artifact_path(dir, hash);
    for attempt in 0..TEMP_ATTEMPTS {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_path = dir.join(format!(
            ".{hash}.{CACHE_EXTENSION}.tmp.{}.{}.{}",
            std::process::id(),
            seq,
            attempt
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let Ok(mut file) = options.open(&temp_path) else {
            continue;
        };
        let written = file
            .write_all(&artifact)
            .and_then(|()| file.sync_all())
            .is_ok();
        drop(file);
        if written && fs::rename(&temp_path, &final_path).is_ok() {
            return true;
        }
        let _ = fs::remove_file(&temp_path);
        return false;
    }
    false
}

fn load_artifact(dir: &Path, hash: &str, info: &TargetInfo) -> Option<(u64, Vec<u8>)> {
    let bytes = fs::read(artifact_path(dir, hash)).ok()?;
    parse_artifact(&bytes, info)
}

/// Compile or load the sum kernel, optionally using a cache directory.
pub(crate) fn compile_cached_sum(
    cache_dir: Option<&Path>,
) -> Result<(SumKernel, CacheOutcome), JitError> {
    if std::env::var_os("PIPEJOIN_JIT_FORCE_FAIL").is_some_and(|value| !value.is_empty()) {
        return Err(JitError::Init(
            "forced JIT failure via PIPEJOIN_JIT_FORCE_FAIL".to_owned(),
        ));
    }
    let benchmark_module = build_module()?;
    let info = target_info(benchmark_module.isa());
    let hash = cache_key(&info);
    if let Some(dir) = cache_dir
        && let Some((alignment, code)) = load_artifact(dir, &hash, &info)
    {
        let mut module = build_module()?;
        let func_id = declare_kernel(&mut module)?;
        if load_compiled(&mut module, func_id, alignment, &code, &[]).is_ok() {
            return Ok((SumKernel::from_module(module, func_id), CacheOutcome::Hit));
        }
    }
    let (mut module, func_id) = new_module_and_func()?;
    let (bytes, relocs, alignment) = compile_bytes(&module, func_id)?;
    load_compiled(&mut module, func_id, alignment, &bytes, &relocs)?;
    let mut outcome = CacheOutcome::MissUncached;
    if let Some(dir) = cache_dir
        && relocs.is_empty()
        && store_artifact(dir, &hash, &info, alignment, &bytes)
    {
        outcome = CacheOutcome::MissStored;
    }
    Ok((SumKernel::from_module(module, func_id), outcome))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::atomic::AtomicU64;

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("pj-jit-cache-{tag}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn assert_sum(kernel: &SumKernel) {
        let values = [1.5, -2.25, 4.0, 0.125, 10.0];
        let expected = 13.375_f64;
        let actual = kernel.sum(0.0, &values).expect("sum");
        assert_eq!(actual.to_bits(), expected.to_bits());
    }

    fn current_info_hash() -> (TargetInfo, String) {
        let module = build_module().expect("module");
        let info = target_info(module.isa());
        let hash = cache_key(&info);
        (info, hash)
    }

    #[test]
    fn miss_stores_then_hit_loads_and_results_match() {
        let dir = temp_dir("hit");
        let (miss_kernel, miss_outcome) = SumKernel::compile_cached_in(&dir).expect("miss compile");
        assert_eq!(miss_outcome, CacheOutcome::MissStored);
        let (info, hash) = current_info_hash();
        let path = artifact_path(&dir, &hash);
        assert!(path.exists());
        let first_meta = fs::metadata(&path).expect("metadata");
        assert_sum(&miss_kernel);
        let (hit_kernel, hit_outcome) = SumKernel::compile_cached_in(&dir).expect("hit compile");
        assert_eq!(hit_outcome, CacheOutcome::Hit);
        let second_meta = fs::metadata(&path).expect("metadata");
        assert_eq!(first_meta.len(), second_meta.len());
        assert_sum(&hit_kernel);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir_mode = fs::metadata(&dir)
                .expect("dir metadata")
                .permissions()
                .mode()
                & 0o777;
            if dir_mode != 0o700 {
                // Some filesystems ignore chmod; the directory must at least be private on Unix.
                assert_eq!(
                    dir_mode & 0o077,
                    0,
                    "cache dir must not be group/world accessible"
                );
            }
        }
        assert!(!info.target.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_artifact_is_recompiled() {
        let dir = temp_dir("corrupt");
        let (_, first) = SumKernel::compile_cached_in(&dir).expect("first");
        assert_eq!(first, CacheOutcome::MissStored);
        let (_, hash) = current_info_hash();
        let path = artifact_path(&dir, &hash);
        fs::write(&path, b"not a valid artifact").expect("corrupt");
        let (kernel, outcome) = SumKernel::compile_cached_in(&dir).expect("recompile");
        assert_ne!(outcome, CacheOutcome::Hit);
        assert_sum(&kernel);
        let (_, next) = SumKernel::compile_cached_in(&dir).expect("hit after rewrite");
        assert_eq!(next, CacheOutcome::Hit);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_target_or_bad_checksum_header_is_ignored() {
        let dir = temp_dir("header");
        fs::create_dir_all(&dir).expect("dir");
        let (info, hash) = current_info_hash();
        let path = artifact_path(&dir, &hash);
        let wrong = TargetInfo {
            target: "definitely-wrong-target".to_owned(),
            ..info.clone()
        };
        let wrong_artifact = serialize_artifact(&wrong, 16, b"code").expect("serialize");
        fs::write(&path, &wrong_artifact).expect("write wrong header");
        let (kernel, outcome) = SumKernel::compile_cached_in(&dir).expect("compile");
        assert_ne!(outcome, CacheOutcome::Hit);
        assert_sum(&kernel);

        let mut flipped = serialize_artifact(&info, 16, b"code").expect("serialize");
        let last = flipped.len() - 1;
        flipped[last] ^= 0xFF;
        fs::write(&path, &flipped).expect("write bad checksum");
        let (_, outcome) = SumKernel::compile_cached_in(&dir).expect("compile checksum");
        assert_ne!(outcome, CacheOutcome::Hit);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_only_cache_dir_still_compiles_in_memory() {
        let dir = temp_dir("readonly");
        fs::create_dir_all(&dir).expect("dir");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).expect("chmod");
        }
        let (kernel, outcome) = SumKernel::compile_cached_in(&dir).expect("readonly compile");
        assert_ne!(outcome, CacheOutcome::Hit);
        assert_sum(&kernel);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).expect("restore chmod");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_writers_do_not_corrupt_artifact() {
        let dir = temp_dir("concurrent");
        fs::create_dir_all(&dir).expect("dir");
        let outcomes: Vec<CacheOutcome> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..6)
                .map(|_| {
                    let path = dir.clone();
                    scope.spawn(move || {
                        let (kernel, outcome) =
                            SumKernel::compile_cached_in(&path).expect("compile");
                        assert_sum(&kernel);
                        outcome
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("join"))
                .collect()
        });
        assert!(outcomes.iter().all(|outcome| matches!(
            outcome,
            CacheOutcome::Hit | CacheOutcome::MissStored | CacheOutcome::MissUncached
        )));
        let (kernel, outcome) = SumKernel::compile_cached_in(&dir).expect("final hit");
        assert_eq!(outcome, CacheOutcome::Hit);
        assert_sum(&kernel);
        let entries: Vec<_> = fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext == CACHE_EXTENSION)
            })
            .collect();
        assert_eq!(entries.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_env_override_lookup() {
        fn lookup_for(map: &BTreeMap<String, OsString>) -> impl Fn(&str) -> Option<OsString> + '_ {
            move |key| map.get(key).cloned()
        }
        let mut map = BTreeMap::new();
        map.insert("HOME".to_owned(), OsString::from("/home/user"));
        assert_eq!(
            cache_dir_from_lookup(lookup_for(&map)),
            Some(PathBuf::from("/home/user/.cache/pipejoin"))
        );
        map.insert(
            "PIPEJOIN_CACHE_DIR".to_owned(),
            OsString::from("/tmp/pj-cache"),
        );
        assert_eq!(
            cache_dir_from_lookup(lookup_for(&map)),
            Some(PathBuf::from("/tmp/pj-cache"))
        );
        map.insert("PIPEJOIN_CACHE_DIR".to_owned(), OsString::new());
        assert_eq!(
            cache_dir_from_lookup(lookup_for(&map)),
            Some(PathBuf::from("/home/user/.cache/pipejoin"))
        );
        map.remove("PIPEJOIN_CACHE_DIR");
        map.remove("HOME");
        assert_eq!(cache_dir_from_lookup(lookup_for(&map)), None);
    }
}
