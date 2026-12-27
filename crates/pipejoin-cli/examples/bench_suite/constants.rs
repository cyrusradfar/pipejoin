//! Named constants shared by the benchmark suite tooling.

/// Schema version written to every raw table and metadata file.
pub(crate) const SCHEMA_VERSION: u32 = 1;

/// Minimum number of rounds required before a head-to-head claim is allowed.
pub(crate) const MIN_CLAIM_RUNS: u32 = 5;

/// Default timed rounds per arm for non-smoke runs.
pub(crate) const DEFAULT_RUNS: u32 = 7;

/// Default warmup rounds per arm for non-smoke runs.
pub(crate) const DEFAULT_WARMUP: u32 = 2;

/// Number of paired bootstrap resamples for confidence intervals.
pub(crate) const BOOTSTRAP_RESAMPLES: usize = 4_000;

/// Fixed bootstrap PRNG seed (`0x504A_5355_4954_45`).
pub(crate) const BOOTSTRAP_SEED: u64 = 0x0050_4A53_5549_5445;

/// Default pinned `PATH` used for every measured process.
pub(crate) const DEFAULT_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

/// Lower permille bound for the 95% percentile bootstrap interval.
pub(crate) const CI_LOW_PERMILLE: usize = 25;
/// Upper permille bound for the 95% percentile bootstrap interval.
pub(crate) const CI_HIGH_PERMILLE: usize = 975;

/// Allowed segment identifiers in manifests and results.
pub(crate) const SEGMENTS: [&str; 5] = [
    "search_extraction",
    "analysis_aggregation",
    "coding_tasks",
    "fallback",
    "self_test",
];

/// Allowed case classes.
pub(crate) const CASE_CLASSES: [&str; 3] = ["headline", "fallback", "self_test"];

/// Allowed JIT cache modes.
pub(crate) const CACHE_MODES: [&str; 3] = ["none", "warm", "cold"];

/// Allowed arm identifiers.
pub(crate) const ARMS: [&str; 5] = ["shell", "pj_serial", "pj_j4", "pj_default", "pj_sh"];

/// Arms allowed in USD pricing inputs (default jobs are host-specific).
pub(crate) const PRICING_ARMS: [&str; 2] = ["pj_serial", "pj_j4"];

/// Allowed row statuses.
pub(crate) const STATUSES: [&str; 3] = ["ok", "skipped", "failed"];

/// Allowed evidence classes in raw results.
pub(crate) const EVIDENCE_CLASSES: [&str; 2] = ["measured", "modeled"];

/// Allowed outcome labels.
pub(crate) const OUTCOMES: [&str; 5] = [
    "faster",
    "inconclusive",
    "regression",
    "baseline",
    "not_applicable",
];

/// Allowed plan assertion modes.
pub(crate) const PLAN_ASSERTIONS: [&str; 2] = ["explain", "static_explain_runtime_fallback"];

/// Allowed exclusion reasons.
pub(crate) const EXCLUSION_REASONS: [&str; 9] = [
    "fallback",
    "self_test",
    "skipped",
    "failed",
    "emulated_platform",
    "noisy_run",
    "dirty_source",
    "modeled",
    "zero_baseline",
];

/// Slice identifiers and target byte sizes.
pub(crate) const SLICE_TARGETS: [(&str, u64); 4] = [
    ("xs", 16 * 1024),
    ("s", 1024 * 1024),
    ("m", 16 * 1024 * 1024),
    ("l", 64 * 1024 * 1024),
];

/// Default executable names resolved from the pinned `PATH`.
pub(crate) const TOOL_NAMES: [&str; 14] = [
    "sh", "grep", "cut", "awk", "sort", "uniq", "wc", "head", "tail", "tr", "sed", "jq", "gawk",
    "dash",
];
