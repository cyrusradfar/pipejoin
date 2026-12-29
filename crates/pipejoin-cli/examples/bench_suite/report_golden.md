# Pipejoin Agent Benchmark Report

*Deterministic output from `bench_suite report` over 1 validated run dataset(s) using the shared validated model. Raw samples, hashes, and environment metadata are linked under Raw inputs.*

## Bottom line

**Measured (`evidence_class=measured`, per host, never pooled):**
- Linux arm64 (docker, linux/arm64) (`docker-linux-arm64`, run `docker-golden`): 1 faster and 0 regression headline rows (faster=1, inconclusive=0, regression=0, baseline=1).

**Modeled (`evidence_class=modeled`, coding-agent lane):**
- Routing share from the pinned NL2Bash corpus and SWE-bench trajectory snapshot: pending census (PJ-114).
- Modeled per-1,000-task time/compute/USD range and one-way sensitivity: pending replay and calculator (PJ-115/PJ-116).
- Live LLM A/B: deferred (`observed` evidence lane).

**Host disclosure:** Linux aarch64 Docker is the primary host (native `linux/arm64`, 4 vCPU / 4 GiB); macOS arm64 local is the secondary host; x86_64 is covered by CI parity/smoke only. This snapshot has no x86_64 timing lane and makes no x86_64 timing claim.

**Per-arm disclosure:**
- `docker-linux-arm64` (`Linux arm64 (docker, linux/arm64)`): 1 headline cells × 3 `pj` arms = 1 `pj` headline rows; `shell` baseline rows=1; `pj_default` rows=0 (headline-eligible=0: faster=0, inconclusive=0, regression=0).

## How much does this save agents?

_Pending census and calculator inputs (PJ-114/PJ-115/PJ-116). Run `just bench-suite-census`, `just bench-suite-calc`, and pass `--census`/`--calc` (or commit the results directories)._

## Hosts and run metadata

### Linux arm64 (docker, linux/arm64) (`docker-linux-arm64`, run `docker-golden`)

- Role: primary (native Linux Docker); host headline eligible: `1`
- OS: Linux 6.1.0; arch `arm64`; platform `linux/arm64`; emulated `0`
- CPU: Test CPU; logical CPUs 4; cgroup cpu.max `-`; cpuset `-`; memory.max `-`; max load 8.0
- Source: git commit `abc123`; dirty `0`; manifest sha256 `manhash`
- Binaries: `pj 0.1.0` sha256 `pjhash`; generator sha256 `genhash`
- Environment: pinned PATH `/usr/bin:/bin`; shell `/bin/sh` (`dash`)
- Resolved tool paths: `sh=/bin/sh`
- Resolved tool versions: `sh=dash`
- Container: image `sha256:image`; base `sha256:base`; apt snapshot `https://snapshot.example/ date=2026-12-27`; packages `gawk=1`; packages lock sha256 `lockhash`
- Protocol: runs 7; warmups 2; min_claim_runs 5; bootstrap seed `0x504a5355495445`; slice targets `xs=16384;s=1048576;m=16777216;l=67108864`; raw sample rows 0
- UTC: started `2026-12-27T00:00:00Z`; finished `2026-12-27T00:00:10Z`

## Measured results

Each table is per host and segment; hosts, slices, and cache modes are never pooled. Ratios are the pair-median (the median of per-round paired shell / arm ratios, not the ratio of median times; higher means `pj` is faster); CI is the 95% paired percentile bootstrap interval over per-round paired ratios. `—` means blank or not applicable.

### Linux arm64 (docker, linux/arm64) (`docker-linux-arm64`)

#### Search & Extraction (`search_extraction`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| golden-case | xs | none | shell | — | 7 | 10.00 | 10.00 | 0.50 | 1.00 [1.00, 1.00] | 8.00 | 8.00 | 0.20 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| golden-case | xs | none | pj_serial | 1 | 7 | 10.00 | 5.00 | 0.50 | 2.00 [1.50, 2.50] | 8.00 | 4.00 | 0.20 | 2.00 [1.50, 2.50] | 4.00 [3.00, 5.00] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |

## Fallback and wrapper rows (`case_class=fallback`)

Fallback, wrapper, locale, profile, and JIT-failure rows live in `results.tsv` and are never headline claims; skipped rows are explicit with blank metrics and a reason.

### Linux arm64 (docker, linux/arm64) (`docker-linux-arm64`)

| Case | Slice | Cache | Arm | Status | Skip reason | Shell wall ms | Wall ms | Wall ratio [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- | --- | --- |
| golden-skip | xs | none | pj_serial | skipped | required locale unavailable: xx_YY.UTF-8 | — | — | — | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | skipped | — |

## Self-test rows (`case_class=self_test`)

Edge self-tests assert parity and plans only; they never appear as headline claims.

### Linux arm64 (docker, linux/arm64) (`docker-linux-arm64`)

_No self-test rows._

## Where pj does not help

Inconclusive (95% CI spans 1.0 or n < min_claim_runs) is not a win; fallback, skipped, noisy, emulated, dirty, and self-test rows carry no speedup claim.

### Linux arm64 (docker, linux/arm64) (`docker-linux-arm64`)

- Regression headline rows: none.
- Inconclusive headline rows: none.
- Rows excluded from headline claims: skipped=1; explicit skipped rows: 1.

## Workloads, licenses, and provenance

_No workload metadata loaded._

## Acceptance criteria checklist (AC-1..AC-13)

- [x] **AC-1 Parity:** 2 ok rows with `parity_ok=1`; 1 explicit skipped rows; every timed run is checked byte-for-byte for stdout and equal exit code against live `/bin/sh -c` (equal non-zero exits pass).
- [x] **AC-2 Plan gate:** `pj --explain` asserted pre-timing for 2 pj-arm rows; headline rows have 0 opaque runs and 0 fallback boundaries; whole-fallback output parsed without `Summary:` counters; `forced_jit_fallback` rows: 0 (static Tier 2 explain, no boundary assertion).
- [x] **AC-3 Noise and claim rule:** paired ratios, bootstrap 95% CI (4,000 resamples, fixed seed), `MIN_CLAIM_RUNS = 5`; outcomes: faster=1, inconclusive=0, regression=0, baseline=1, not_applicable=1; bad-data fixtures (CI low <= 1.0, reversed/missing CI, n mismatch, default pricing, excluded headline rows) rejected by shared validator tests.
- [x] **AC-4 Fallback rows:** 1 fallback/wrapper rows live in `results.tsv` (no `fallback.tsv`); skipped rows are explicit with blank metrics and reason; excluded from headline claims and included as measured fallback overhead in replay/calculator.
- [x] **AC-5 Edge self-tests:** 0 self_test rows cover empty input, missing trailing newline, binary/NUL profile fallback, non-zero exit, streamed stdin pipe, multiple files, symlink input, and non-C locale; all pass parity/plans and are never headline claims.
- [x] **AC-6 Pinned external inputs:** `benchmarks/corpora.tsv` pins URLs/revisions/archive and sample SHA-256/license/attribution; fetch and slice hash gates fail closed; export manifest hashes verify; no corpus data or raw trajectory commands are committed.
- [x] **AC-7 Host metadata:** 1 host(s) ordered primary-first with OS/kernel/arch/platform, emulation flag, CPU/logical cores/cgroup, resolved tool paths/versions, pinned PATH, pj/generator SHA-256, git commit/dirty, manifest SHA-256, runs/warmups, per-case load/noisy in results.tsv, and UTC timestamps; emulated/noisy/dirty rows excluded from headline.
- [x] **AC-8 Docker isolation:** primary host records image `sha256:image`, base `sha256:base`, apt snapshot `https://snapshot.example/ date=2026-12-27`, packages lock sha256 `lockhash`, cgroup cpu.max `-`, memory.max `-`; container runs `--network none` with explicit CPU/memory limits, container-local `docker cp` inputs, no bind mounts, pinned base digests and exact snapshot packages, and no compiler in the runtime image.
- [x] **AC-9 Generated report and shared validator:** this report is deterministic from one shared validated model; rejects duplicate composite keys, mixed schema versions, missing metrics, invalid headline claims, and skipped rows without reasons; allows all-inconclusive datasets (`no headline claim`); `--check` drift guards active for report and export.
- [x] **AC-10 Tooling gate:** `benchmarks/common.rs` is std-only and included by the Cargo example; `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace --all-targets` cover it; complexity < 10; no `.unwrap()`/`.expect()` in production paths; no `#[allow(dead_code)]`; `selftest` calls every shared helper.
- [x] **AC-11 CI:** offline `just bench-suite-smoke` runs on `ubuntu-24.04` and `macos-15`; Docker smoke job runs on `ubuntu-24.04`; full runs are not CI gates; committed report/export `--check` regeneration gates are active.
- [x] **AC-12 TDD + atomic:** 19 tickets, 51 SP, one atomic commit per ticket with failing test first, full gate after each ticket, burndown row updated in the same step.
- [x] **AC-13 Presentation dataset:** no export directory supplied to this report.

## Method, versions, and limits

- Comparator oracle: live `/bin/sh -c '<pipeline>'` under `LC_ALL=C` on the same host and input; every timed run is checked for byte-identical stdout and equal exit code (equal non-zero exits pass).
- Environment: sanitized env, pinned `PATH`, per-run `HOME`/`TMPDIR`/`PWD` and `PIPEJOIN_CACHE_DIR`; stdin `/dev/null` except streamed-stdin self-tests.
- Arms: `shell` baseline, `pj_serial` (`--jobs 1`), `pj_j4` (`--jobs 4`), `pj_default`, and `pj_sh` wrapper where applicable. Default jobs are host-specific and never used for USD pricing; pricing arms: `pj_serial, pj_j4`.
- Rounds: warmups then timed rounds in balanced rotating order; wall via monotonic clock; CPU user+system via `getrusage(RUSAGE_CHILDREN)` deltas; no per-run peak RSS (lifetime-max caveat).
- Claims: paired ratios shell / arm per round, median paired ratio, percentile bootstrap 95% CI (4,000 resamples, fixed seed), MAD, n; CI spanning 1.0 or n < min_claim_runs is inconclusive; cold and warm JIT cache modes are never merged.
- Plan gate: `pj --explain --jobs N` is asserted once per case × slice × JIT cache mode × arm before timing (not inside every round); whole-fallback output is parsed without `Summary:` counters; forced JIT failure asserts the static Tier 2 explain plan and records `forced_jit_fallback`.
- Recorded run configuration: `docker-linux-arm64` runs=7 warmups=2 min_claim_runs=5 seed=0x504a5355495445.
- Limits: warm page-cache only; per-host claims only (hosts, sources, cases, and slices are never pooled); curated eligible catalog only; no smoothing and no significance stars; `pj` output is byte-identical so no token-cost savings are claimed; Docker corpus I/O uses overlayfs and warmups hide first read.

## Guardrails

- Never pool hosts, sources, cases, or slice sizes; `host_id` and `source_id` exist on every exported row.
- `pj_default` jobs are host-specific and never used for USD pricing; only `pj_serial` and `pj_j4` enter pricing inputs.
- Raw runs: default n=7 (smoke n=1); show every sample; no smooth densities; no significance stars.
- Inconclusive = `outcome=inconclusive` (CI spans 1.0 or n < min_claim_runs); show neutrally, never as a win.
- `evidence_class` separates `measured`, `modeled`, and deferred `observed`; modeled rows are never headline claims.
- Cold and warm JIT rows stay separate (`jit_cache_mode`).
- Per-case `noisy`, emulated host, dirty source, and skipped rows are excluded from headline eligibility via `headline_eligible=0` + `exclusion_reason`.
- Claims cover only the curated eligible catalog, not all shell pipelines.
- No raw commands or corpus contents appear in this report; only aggregates and measured numbers.

## Raw inputs

- Linux arm64 (docker, linux/arm64) (`docker-linux-arm64`, run `docker-golden`): [meta.tsv](../../benchmarks/results/docker-golden/meta.tsv), [results.tsv](../../benchmarks/results/docker-golden/results.tsv), [samples.tsv](../../benchmarks/results/docker-golden/samples.tsv)

