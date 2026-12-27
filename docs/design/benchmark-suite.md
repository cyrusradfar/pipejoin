# Agent Benchmark Suite Design

* **Status:** Approved by all reviewer perspectives (2026-12-27; see §9) — awaiting user approval
* **Date:** 2026-12-27
* **ADR:** `docs/init-vision.md` (ADR-0001)
* **Tickets:** `docs/tickets/benchmark-suite.md`
* **Burndown:** `docs/tickets/benchmark-suite-burndown.md`
* **Predecessor:** `docs/design/launch-mvp.md`, `docs/benchmarks.md`, `scripts/bench.rs`

---

## 1. Goal and Thesis

Build a reproducible benchmark suite, a generated report, and a chart-ready data
export. They show where Pipejoin (`pj`) is faster than the command line for
agent work. Results cover **Search & Extraction**, **Analysis & Aggregation**,
and **Coding Tasks**.

**The honest claim this suite supports:**

> On pinned external corpora, inside the curated eligible catalog, `pj --jobs 1`
> (serial fusion) cuts wall time and CPU work for eligible pipelines. `pj --jobs
> 4` and default jobs cut wall time on parallel-eligible inputs and can spend
> equal or more CPU than the shell. In the pinned 20-trajectory SWE-bench
> snapshot (one model, one scaffold), statically eligible pipelines are a
> minority of extracted commands. The report gives measured speedups, that
> snapshot's routing share, and a modeled time/compute/USD range for 1,000 coding
> tasks.

**What this suite does not claim:**

- It does not claim token or LLM API cost savings. `pj` output is byte-identical,
  so token use stays the same unless a live A/B run shows a difference. Live A/B
  is deferred (§8).
- It does not compare `pj` to databases, Python, or `rg`. The comparator is the
  agent's current shell: `/bin/sh -c '<pipeline>'` on the same host and input.
- It does not generalize the 20-trajectory snapshot to all agents or models.
- It does not tune or change engine code. A performance bug found by the suite
  becomes a separate ticket or issue.

**Primary users:**

1. An agent-harness operator who decides whether to route shell pipelines
   through `pj-sh` or `pj`.
2. A designer or author who builds charts, slides, or a written presentation
   from the exported dataset without parsing prose.

---

## 2. SENSE: Current State, Gaps, and Prior Decisions

### 2.1 What exists

- `just bench` (`scripts/bench.sh`, `scripts/bench.rs`, 660 lines, std-only
  `rustc` helper) benchmarks 6 synthetic pipelines on 16 MiB `access.log`,
  ~12.6 MiB `events.jsonl`, and 1 MiB `cold.log` under `target/fixtures/`.
- Method today: 5 runs, median wall time, live `/bin/sh -c` parity (stdout bytes
  + exit code), `pj --jobs 1` serial and default parallel arms, `--explain`
  parallel line, macOS M4 Max only.
- Recorded launch results (`docs/benchmarks.md`): 1.48x–77.65x shell speedup;
  `sort-unique-count` parallel scaling 0.91x is reported as a regression.
- Supported v0.1 surface: `cat`, `grep [-aFv]` literal (BRE metacharacters
  without `-F` fall back), `cut [-d C] -f LIST`, `awk '{print $N...}'` (Tier 1),
  `awk '{v += $N} END {print v}'` (Tier 2 Cranelift), `jq -r '.a'`/`.a.b`,
  `sort [-nru]`, `uniq [-c]`, `wc -l`, `head`, `tail`, `tr`, `sed -n 'Np'/'N,Mp'`.
- Envelopes: `LC_ALL=C`; parallel only for one regular NUL-free input ≥ 8 MiB;
  chunk-safe prefix = `grep`/`cut`/`awk` print/`tr` translate/delete; parallel
  sort; `jq -r` is serial.
- Activation: `pj-sh`/`pj-bash` wrappers route only exact `pj-sh -c '<pipeline>'`
  (3 args); `pj init` hooks are interactive only. `pj shell-eligible` is static;
  it never probes input and can still fall back at runtime.
- Parity oracle: live host `/bin/sh -c` under `LC_ALL=C`; `jq` 1.7.1 pinned;
  Linux Tier 2 formatting targets GNU awk. CI runs `ubuntu-24.04` and
  `macos-15`; Docker 28.1.1 is available on this host.
- Explain limits verified in code: `pj --explain` always shows static Tier 2 for
  `awk` sum. It never checks JIT availability or `PIPEJOIN_JIT_FORCE_FAIL`.
  Whole-fallback plans have no `Summary:` counters.

### 2.2 Gaps in the launch benchmark

1. Synthetic fixtures only. No external corpora or existing benchmark shapes.
2. One host (macOS). No Linux Docker lane, though agents run mostly in Linux.
3. No input-size sweep. Agents often work on small files (< 8 MiB parallel
   threshold), where fusion and startup cost dominate.
4. No CPU measurement and no money model. Parallel wall wins can cost more CPU.
5. No cold Tier 2 JIT measurement. First-call compile cost is invisible today.
6. No coding-agent segment: no routing/eligibility rate, no per-task view.
7. Fallback overhead is not measured. Non-C locale and ineligible pipelines are
   not in any table.
8. `docs/benchmarks.md` is hand-written. No versioned results schema, no merge
   across hosts, no generated report.
9. `--explain` is called without `--jobs`, so serial arm plans are not gated.
10. No chart-ready export, column dictionary, or chart specifications. Raw TSV
    layouts beyond `results.tsv`/`meta.tsv` are not defined. A designer cannot
    build charts without prose parsing and ad-hoc joins.

### 2.3 Verified external inputs (2026-12-27)

| Source | Verified fact | Use |
| --- | --- | --- |
| Loghub (Zenodo 8196385, `logpai/loghub`) | License CC-BY-4.0. Zips: `Hadoop.zip` 3.4 MB (~48.6 MiB raw), `SSH.tar.gz` 4.6 MB (~70 MiB raw), `BGL.zip` 57 MB (~709 MiB raw), `HDFS_v1.zip` 187 MB | Real logs: search + analysis |
| OpenSubtitles 2016 mono en (OPUS, via ripgrep benchsuite) | `en.txt.gz` 2.9 GB compressed; pinned in `anomalyco/blood-benchmarks` approach | Real text: search |
| JSONBench (ClickHouse/ClickBench `json/`) | Bluesky Jetstream, `file_0001.json.gz` 135,176,827 B = 1M NDJSON events; fields `kind`, `commit.collection`, `did`; S3 `eu-central-1` URL in `json/download-data` | Real JSONL: analysis |
| NL2Bash (`TellinaTool/nl2bash` `data/bash`) | `all.cm` 12,607 one-liners; data under MIT (repo GPL-3.0) | Command-mix census |
| DeepSeek V4 Flash SWE-bench trajectories (`Yi30/deepseek-v4-swebench-trajectories`) | MIT, 20 `.traj.json` files (10 `no_think`, 10 `think_high`), mini-SWE-agent on SWE-bench Verified; has commands, token usage, cost | Coding command census (snapshot) |
| SWE-bench Verified / Bash Only | 500 instances, mini-SWE-agent harness | Deferred live A/B |
| Terminal-Bench 2.0 / Harbor | 89 tasks (2.0), data-processing category (e.g. `log-summary-date-ranges`), pinned revision/content hash | Deferred live A/B |

### 2.4 Prior decisions that this plan keeps

- Crate map stays at six crates. No new crate. Benchmark code is tooling, not a
  product crate.
- No external compilers for `pj`. The Docker builder compiles `pj` from source
  with the pinned Rust toolchain. Runtime image has no compiler.
- Parity and explain assertions stay live-oracle based. No `pj` goldens.
- `LC_ALL=C` envelope; host-specific reference tools; per-host claims only.
- Tickets ≤ 3 SP, story points only, one atomic commit per ticket.
- `just check` stays the mandatory gate. New tooling joins it.

---

## 3. Claims Policy, Data Contract, and Success Criteria

### 3.1 Evidence class and outcome (separate fields, mandatory)

Every measured/modeled data row has two separate fields:

| Field | Allowed values | Meaning |
| --- | --- | --- |
| `evidence_class` | `measured` / `modeled` / `observed` | How the number came to exist. `observed` is reserved for deferred live A/B. |
| `outcome` | `faster` / `inconclusive` / `regression` / `baseline` / `not_applicable` | Verdict for measured head-to-head rows. `baseline` = shell arm. `not_applicable` = fallback, self-test, modeled, skipped. |

Derivation rules (one shared function; tested with bad-data fixtures):

- `headline_eligible = 1` only when:
  - `case_class = headline`, and
  - `status = ok`, and
  - host is native (not emulated), not marked `noisy`, and source `git_dirty = 0`,
    and
  - `evidence_class = measured`.
- `outcome = faster` only when `headline_eligible = 1`, `n_runs >= 5`
  (`MIN_CLAIM_RUNS`), `ci_low > 1.0`, and `ci_low <= ci_high`.
- `outcome = regression` only when `headline_eligible = 1` and `ci_high < 1.0`.
- `outcome = inconclusive` when CI spans 1.0, or `n_runs < MIN_CLAIM_RUNS`.
  All-inconclusive datasets are valid. They produce "no headline claim", not a
  failed run and not an invented number.
- `outcome = baseline` for the shell arm; `not_applicable` for fallback,
  self-test, skipped, and modeled rows.
- A `faster` row with `ci_low <= 1.0`, reversed CI, missing CI, `n != runs`, a
  smoke row (`n = 1`), a cold/warm mode missing, or a fallback/self-test/
  emulated/noisy/dirty row is invalid data. The shared validator rejects it.
- Cold (`jit_cache_mode = cold`) and warm (`warm`) rows are never merged.
- Zero-denominator and non-finite rule: every ratio or percent metric
  (`wall_ratio`, `cpu_ratio`, overhead %, CPU ratio in samples) requires a
  positive denominator. If the shell baseline median (or relevant denominator)
  is 0 or unusable, write a blank value and blank CI, never `NaN`/`Inf`, add
  flag `zero_denominator`, and set `outcome = not_applicable`, `headline_
  eligible = 0`, `exclusion_reason = zero_baseline` for the affected row (a CPU
  zero-denominator blanks only the CPU ratio fields and adds
  `zero_cpu_baseline`; the wall verdict remains valid). All loaders and the
  validator reject non-finite numbers in every table. Absolute times may be 0
  (the paired ratio is then blank, no claim).
- Default-jobs arm (`pj_default`) is shown but never used for USD pricing. Only
  `pj_serial` and `pj_j4` enter the calculator. Validator rejects `pj_default`
  in pricing inputs.
- `exclusion_reason` is non-empty whenever `headline_eligible = 0` for a
  measured row: `fallback`, `self_test`, `emulated_platform`, `noisy_run`,
  `dirty_source`, `skipped`, or `modeled`.
- No smoothing, no significance stars, no pooled hosts or sources.

### 3.2 Headline units

- **Measured:** wall ms and CPU user+sys ms for shell, `pj --jobs 1`,
  `pj --jobs 4`, `pj` default; paired wall and CPU ratios + 95% CI; MAD; n; by
  segment, case, slice size, JIT cache mode, and host.
- **Measured:** seconds and CPU-seconds saved per **1,000 eligible pipeline
  calls** (per case, slice size, and segment).
- **Measured (routing):** command counts and proportions for the pinned
  NL2Bash corpus (descriptive, full corpus) and the pinned 20-trajectory
  snapshot (binomial 95% interval, explicitly not a population CI). Sources are
  never pooled.
- **Modeled:** per 1,000 coding tasks at the observed snapshot command mix: tool
  wall seconds, core-seconds, vCPU-hours, and USD range with one-way sensitivity
  (tornado) data. Assumptions are inputs to the calculator, not constants.

### 3.3 Coding routing funnel

The denominator is the commands extracted by the pinned filter from each pinned
source (not "all shell commands" in general).

1. **All extracted commands** (per source; never pooled).
2. **Single-pipeline shape** (parsed simple pipeline, ≥ 2 stage rows): upper
   bound for `pj-sh -c` interception.
3. **Statically eligible** (`pj shell-eligible` rule: every row
   `Supported`/`Source`): upper bound for fusion; runtime probe may still fall
   back.
4. **Locale envelope (separate, not a count stage):** `LC_ALL=C` is required.
   In a non-C locale the whole pipeline falls back. The funnel file does not
   fold locale into its counts; the assumption registry and data dictionary
   state it.
5. **Runtime-fused on replay:** measured on replay cases with real corpora.
6. **Parallel-eligible on replay:** measured on replay cases with a single
   regular NUL-free slice ≥ 8 MiB and a chunk-safe prefix or sort stage.

Confidence policy:

- NL2Bash: descriptive full-corpus proportions (`ci_method = descriptive`, CI
  fields blank or `not_applicable`).
- Trajectory snapshot (n = 20 instances, 1 model, 1 scaffold): report counts,
  proportions, and a Wilson 95% binomial interval labeled as a snapshot
  interval, not a population confidence interval. Also show per-task
  distribution (median/mean/min/max/IQR).
- Never pool NL2Bash and trajectory sources.

### 3.4 Acceptance criteria

- **AC-1 Parity:** every timed run of every case (headline, fallback, self-test)
  matches live `/bin/sh -c` stdout bytes and exit code. A one-byte stdout
  mismatch and an exit-code-only mismatch both abort. Equal non-zero exit codes
  pass. Non-zero oracle exit codes are valid and compared.
- **AC-2 Plan gate:** expected plans live in `benchmarks/plans.tsv` keyed by
  `(case_id, slice_id, arm)`, not inline in `cases.tsv`. Each `pj` arm's
  `--explain` runs with that arm's `--jobs` and asserts tier, opaque runs,
  fallback boundaries, and the `Parallel:` line (or whole-fallback output
  parsed separately, without `Summary:` counters). The gate runs once per case
  × slice × JIT cache mode × arm before timing. It is not a per-round check.
  Headline cases assert 0 opaque runs and 0 fallback boundaries. Forced JIT
  failure (`PIPEJOIN_JIT_FORCE_FAIL=1`) keeps the static Tier 2 explain
  expectation; its runtime fallback is flagged `forced_jit_fallback` and is not
  asserted through explain.
- **AC-3 Noise and claim rule:** paired ratio per round (wall and CPU),
  percentile bootstrap 95% CI (fixed seed, 4,000 resamples), `MIN_CLAIM_RUNS =
  5`. CI spanning 1.0 or n < 5 gives `inconclusive`. Bad-data fixtures
  (faster with CI low ≤ 1.0, CI reversed/missing, n ≠ runs, default-arm pricing,
  fallback/self-test/emulated/noisy/dirty headline rows) are rejected.
- **AC-4 Fallback rows:** whole, partial, profile, locale, and JIT-failure
  fallback rows live in `results.tsv` with `case_class = fallback` (no separate
  `fallback.tsv`). Skipped rows are explicit (`status = skipped`,
  `skip_reason`). They have parity, expected plan (or static-explain note for
  JIT failure), and overhead fields, are excluded from headline claims, and
  enter the blended model as measured overhead.
- **AC-5 Edge self-tests:** empty input, no trailing newline, binary/NUL
  (profile fallback), non-zero exit, streamed stdin (pipe), multiple files,
  symlink input, and non-C locale (explicit skipped row when absent) pass
  parity and are never headline claims.
- **AC-6 Pinned external inputs:** corpus URL, revision/ETag, archive SHA-256,
  member, sample rule, sample SHA-256, sample bytes, license, and attribution
  are pinned and fail-closed. One owner for SHA-256: pure-std SHA-256 in the
  helper (`benchmarks/common.rs`), tested with NIST vectors. Corpus data is
  never committed; raw slices live under `target/bench-suite/`.
- **AC-7 Host metadata:** Linux Docker is primary, macOS local secondary. Each
  run records OS, kernel, arch, platform/emulation flag, CPU, logical cores,
  cgroup quota, resolved tool paths and versions, pinned PATH, `pj` version +
  SHA-256, generator SHA-256, commit + dirty flag, manifest SHA-256, shares,
  runs, warmups, load before/after per case, UTC timestamps. Emulated, noisy,
  or dirty runs are excluded from headline eligibility. `meta.tsv` holds
  run-level fields only; per-case load and `noisy` live in `results.tsv`.
- **AC-8 Docker isolation:** pinned base digest, pinned apt snapshot repository
  date + exact package versions (`packages.lock`). Timed input lives in
  container-local storage (`docker cp`, no bind mount). Run uses `--network
  none`; sample and slice checksums are verified inside the container. No
  compiler in the runtime image.
- **AC-9 Generated report and shared validator:** deterministic Markdown from
  one shared validated model; rejects duplicate composite keys, mixed schema
  versions, missing values for `status = ok`, and invalid headline claims;
  allows null metrics only for `status = skipped` with a reason. Decision-first
  with method, variance, raw sample values, licenses, limits, and "where pj
  does not help". `report --check` fails on drift from committed inputs.
- **AC-10 Tooling gate:** `benchmarks/common.rs` is std-only and included by
  the Cargo example via `#[path]` so `cargo fmt --check`, `cargo clippy
  --workspace --all-targets -- -D warnings`, and `cargo test --workspace
  --all-targets` cover it. No `#[allow(dead_code)]`; every helper is used by a
  `selftest` subcommand. Complexity < 10; no `.unwrap()`/`.expect()` in
  non-test paths.
- **AC-11 CI:** offline `just bench-suite-smoke` passes on `ubuntu-24.04` and
  `macos-15`. Docker smoke runs on Linux CI. Full runs are not a CI gate.
  Committed report and export have a `--check` regeneration gate once the
  snapshot lands (PJ-118/PJ-119).
- **AC-12 TDD + atomic:** each ticket starts with a failing test, adds a
  passing one, updates its burndown row in the same commit.
- **AC-13 Presentation dataset:** deterministic CSV + JSON export in
  `benchmarks/exports/<run-id>/` with tidy observations, raw samples, coverage,
  funnel, templates, per-task, modeled scenarios, sensitivity, hosts, cases,
  assumptions, manifest hashes, `data_dictionary.json`, `DATA_DICTIONARY.md`
  (with column dictionary and chart map), and `charts.json`. Every chart spec
  references real files and columns. Export reconciles with raw results and the
  report through the shared validated model. `export --check` fails on drift.
  Guardrails are encoded in the data and the dictionary (§5.8).

### 3.5 Non-goals

- Engine, operator, IR, or CLI behavior changes.
- Chart rendering, slides, dashboards, or HTML report generation.
- Live LLM A/B runs in v1 (deferred, see §8).
- Comparisons against DuckDB/Polars/Python/`rg` or database rankings.
- Cold page-cache or disk-throughput testing. Page cache is always warm; JIT
  cache mode is `none`, `warm`, or `cold`.
- New command surface or new operators to make a benchmark case eligible.

---

## 4. CLI UX

```text
just bench-suite-test                  # fmt/clippy + example unit + negative tests
just bench-suite-smoke                 # offline, tiny slices, CI gate (macOS + Linux)
just bench-suite-fetch                 # verify/download pinned corpora samples (network)
just bench-suite                       # full local lane (macOS), raw results
just bench-suite-docker                # full Linux Docker lane (primary), raw results
just bench-suite-docker --smoke        # Linux container offline smoke
just bench-suite-report                # merge runs, generate Markdown; --check for drift
just bench-suite-census                # routing census from NL2Bash + trajectories
just bench-suite-replay                # command-mix replay -> modeled per-task data
just bench-suite-calc                  # modeled savings + sensitivity tables
just bench-suite-export                # chart-ready CSV/JSON + dictionary + chart map
```

Direct entrypoint: `./scripts/bench-suite.sh
<fetch|run|smoke|docker|census|replay|calc|export|report> [flags]`.
`PJ_SUITE_PJ=<path>` overrides the `pj` binary for negative tests.
`PJ_SUITE_PATH` overrides the pinned PATH; resolved tool paths are always
recorded.

User stories:

- **US-1 (maintainer):** run one command locally or in Docker and get versioned
  raw results plus a report.
- **US-2 (agent operator):** see measured speedups by task segment and input
  size, by arm, and see where `pj` is slower or ineligible.
- **US-3 (agent operator):** see the snapshot routing share and a modeled
  per-1,000-task time/compute/USD range with editable assumptions and
  sensitivity.
- **US-4 (skeptic):** reproduce numbers from pinned sources and raw result files,
  and see parity, variance, and claim guardrails.
- **US-5 (contributor):** add a case by editing `cases.tsv` and `plans.tsv`
  plus a provenance note; no core-loop or runner code change.
- **US-6 (designer/author):** open `benchmarks/exports/<run-id>/` and build
  charts directly from tidy CSV files and `charts.json` without parsing
  Markdown, joining hidden keys, or inventing units. `DATA_DICTIONARY.md` gives
  column meanings, allowed values, filters, units, caveats, and chart recipes.

---

## 5. Technical Design

### 5.1 Layout (no new crate)

```text
benchmarks/
  common.rs                 # pure std helpers: SHA-256, env sanitize, stats, compare
  corpora.tsv               # pinned sources, hashes, licenses, sample rules
  cases.tsv                 # case metadata (no per-size plan expectations)
  plans.tsv                 # expected explain plans keyed (case_id, slice_id, arm)
  replay_map.tsv            # pre-registered census template -> case mapping
  docker/Dockerfile         # pinned Rust builder + pinned Ubuntu runtime (apt snapshot)
  docker/packages.lock      # exact apt package versions + snapshot URL/date
  results/<run-id>/         # committed raw TSVs: meta, results, samples, census/replay/calc
  exports/<run-id>/         # committed chart-ready CSV/JSON, manifest, dictionary, charts
  README.md                 # runbook, cache/license rules, how to add a case
scripts/
  bench-suite.sh            # entrypoint (build example, call subcommands, fetch)
  fetch-bench-suite-corpora.sh  # curl + helper hash/verify + extract samples
  bench.rs / bench.sh       # existing launch bench; includes benchmarks/common.rs
crates/pipejoin-cli/examples/bench_suite/
  main.rs, model.rs, validate.rs, timing.rs, slices.rs, report.rs,
  export.rs, census.rs, calc.rs, tests...
docs/reports/benchmark-suite.md   # generated snapshot
```

Why a Cargo example, not a new crate or standalone `rustc` file:

- It uses existing workspace deps (`pipejoin-ir`, `pipejoin-ops`,
  `pipejoin-syntax`, `pipejoin-cli`) so census classification uses the real
  parser and adapters (`pipejoin_ir::RowStatus`; `pipejoin_ops` does not
  re-export it). No duplicate shell parser.
- `libc` is already a `pipejoin-cli` dev-dependency. `getrusage(RUSAGE_CHILDREN)`
  deltas give child user+system CPU. No per-run peak RSS (see §5.3).
- It is covered by `cargo fmt --check`, `cargo clippy --workspace --all-targets
  -- -D warnings` (complexity ceiling 9), and `cargo test --all-targets`.
  `benchmarks/common.rs` is included by the example via `#[path]` and used by
  its `selftest` subcommand, so it is linted and tested without dead code.
- It is not part of the `pj` binary. The `pj` release artifact is unchanged.

SUPER mapping: pure parsing/slice/stats/SHA-256/validation/report/export/calc
functions in modules; process spawn, file I/O, and Docker live at the edge;
env and data flow are explicit; no mutable globals; `common.rs` stays total over
empty/bad input and has no crate or `libc` imports.

### 5.2 Timing engine: one owner

Decision: **the helper owns timing**. `hyperfine` is rejected (reviewer
consensus): it adds a shell layer or shell-startup correction, its outputs lack
paired-round ratios, and it cannot do per-run parity/plan gates. The helper
records every raw round. Launch helpers live in `benchmarks/common.rs` (env
sanitize, exit code, stats, host info, chunked byte compare, pure SHA-256).
`scripts/bench.rs` includes this module; `just bench` keeps its current output
columns.

### 5.3 Arms, rounds, environment, and claim math

**Arms per case × slice × JIT cache mode:**

1. `shell`: `/bin/sh -c '<pipeline>'` (baseline, host reference tools).
2. `pj_serial`: `pj --jobs 1 -- '<pipeline>'` (pure fusion).
3. `pj_j4`: `pj --jobs 4 -- '<pipeline>'` (fixed fair parallel quota).
4. `pj_default`: `pj -- '<pipeline>'` (agent default; host-dependent jobs).
5. `pj_sh` (fallback/wrapper cases only): `pj-sh -c '<pipeline>'` via temp
   symlink.

**Environment (sanitized, pinned, recorded):**

- `LC_ALL=C`; remove `LC_CTYPE`, `LC_COLLATE`, `LC_NUMERIC`, `LANG`,
  `PJ_DISABLE`, `PIPEJOIN_JIT_FORCE_FAIL` (unless the case sets it).
- `PATH` = `PJ_SUITE_PATH` (default `/usr/local/bin:/usr/bin:/bin`). Resolve
  and record absolute path + version for every reference tool (`sh`, `grep`,
  `cut`, `awk`, `sort`, `uniq`, `wc`, `head`, `tail`, `tr`, `sed`, `jq`,
  `gawk`, `dash`). Homebrew paths are not implicit; the runbook requires tools
  in the pinned PATH or an explicit `PJ_SUITE_PATH`.
- `HOME`, `TMPDIR` point to a per-run temp dir; `PWD` is the run directory
  with `{file}` slices. `PIPEJOIN_CACHE_DIR` is a fresh per-run dir (warm mode:
  pre-populated once).
- stdin `/dev/null` for headline cases (file operands). Streamed stdin is a
  self-test case only.
- stdout goes to a fresh temp file (one sink for all arms). After each run,
  compare bytes to the shell reference and record byte count; trim/clean.
  stderr is captured for diagnostics only on failure.

**Rounds, order, stats:**

- Warmups: `PJ_SUITE_WARMUP` default 2 (0 for cold JIT mode and smoke).
- Rounds: `PJ_SUITE_RUNS` default 7 (1 in smoke), odd for median.
  `MIN_CLAIM_RUNS = 5`: fewer than 5 rounds never yields `faster`/`regression`.
- Balanced rotating arm order each round (ABBA rotations) so drift hits all
  arms equally. One paired wall ratio and one paired CPU ratio per round per
  arm (`shell / arm`).
- Wall: `Instant`. CPU: `libc::getrusage(RUSAGE_CHILDREN)` user+system delta
  around the child. Per-run peak RSS is not collected: `RUSAGE_CHILDREN`
  `ru_maxrss` is a lifetime max, not per-run; `wait4` per child is out of scope.
- Per-arm stats: median, MAD, min, max, raw samples; median paired ratio +
  percentile bootstrap 95% CI for wall ratio, CPU ratio, and CPU delta (4,000
  resamples, fixed seed `0x504A_5355_4954_45`). n = runs.
- Load average is recorded before and after each case in `results.tsv`. A case
  run with load > `PJ_SUITE_MAX_LOAD` (default 2 × logical CPUs; smoke exempt)
  gets `noisy = 1`, `headline_eligible = 0`, `exclusion_reason = noisy_run`.
  Source `git_dirty = 1` also excludes headline eligibility
  (`dirty_source`).

**Plan gate (`benchmarks/plans.tsv`):**

- One table keyed `(case_id, slice_id, arm)` holds expected plan fields:
  `expected_tier` (Tier 1 / Tier 2 / mixed), `expected_tier1_stages`,
  `expected_tier2_stages`, `expected_opaque`, `expected_boundaries`,
  `expected_parallel` (`enabled` / `serial`), `expected_serial_reason`,
  `expected_whole_fallback` (0/1), `expected_whole_detail`, `plan_assertion`
  (`explain` / `static_explain_runtime_fallback`), `reviewed_utc`, `notes`.
- Before timing a case × slice × JIT cache mode, run for each `pj` arm:
  `pj --explain --jobs N -- '<pipeline>'` (N = 1, 4, or omitted for default)
  in the run dir with the slice present and the same env. Parse stage rows,
  tier counts, opaque runs, fallback boundaries, and the `Parallel:` line.
  `--jobs 1` yields serial reason `jobs=1` (it takes precedence over small
  input).
- Whole-fallback plans (compound syntax, non-C locale) have no `Summary:`
  counters. The parser handles them separately: assert `expected_whole_fallback
  = 1` and the fallback detail prefix; do not assert counters.
- Forced JIT failure (`PIPEJOIN_JIT_FORCE_FAIL=1`) keeps the static Tier 2
  explain row (`expected_tier = Tier 2`, 1 Tier 2 stage, 0 opaque, 0
  boundaries; `plan_assertion = static_explain_runtime_fallback`). The runner
  records flag `forced_jit_fallback` and does not assert fallback boundaries in
  explain. No engine change.
- 8 MiB parallel threshold depends on actual slice bytes. Plans per slice and
  arm express this exactly (`xs`/`s` serial reasons `small input`, `m`/`l`
  enabled where eligible).
- The gate is a pre-timing gate per case × slice × cache mode × arm. It is not
  repeated inside each round; the report states this limit. A mismatch is a
  hard failure naming case, slice, arm, expected vs observed.

**JIT cache modes:**

- `none`: Tier 1 cases; page cache warm only.
- `warm`: Tier 2 case; pre-populate JIT cache once, then warmups and rounds hit
  cache.
- `cold`: Tier 2 case; every timed run gets a fresh empty cache dir (and no
  warmup); includes Cranelift compile + cache write. Parity and explain use the
  same mode. Report cold and warm rows side by side; never merge them.

### 5.4 Corpora, slices, and pinned samples

`benchmarks/corpora.tsv` fields:

`id | url | revision_or_etag | archive_sha256 | archive_bytes | payload | member |
extract_rule | sample_bytes | sample_sha256 | license | attribution | notes`

Entries (v1 standard profile):

| id | Payload / rule | Sample | Use |
| --- | --- | --- | --- |
| `loghub-hadoop` | `Hadoop.zip` member, full member | ~48.6 MiB | Search + Analysis |
| `loghub-openssh` | `SSH.tar.gz` member (OpenSSH log) | first 64 MiB | Search + Analysis |
| `loghub-bgl` | `BGL.zip` member (`unzip -p ... \| head -c`) | first 64 MiB | Search + Analysis |
| `opensubtitles-en` | `en.txt.gz` stream prefix (`curl \| gzip -dc \| head -c`) | first 64 MiB | Search |
| `jsonbench-bluesky` | `file_0001.json.gz` stream prefix | first 64 MiB | Analysis |
| `nl2bash` | `data/bash/all.cm` raw | 12,607 lines | Census |
| `swe-deepseek-v4-flash` | 20 `.traj.json` files, commit pinned | 20 files | Census |

Rules:

- `scripts/fetch-bench-suite-corpora.sh` downloads with `curl -fsSL`, verifies
  archive SHA-256 when an archive is fully fetched, extracts the sample,
  enforces byte target + line-boundary cut, verifies sample SHA-256, and writes
  `target/bench-suite/corpora/<id>/sample`. All hashing uses the helper's pure
  std SHA-256 (`bench_suite hash` / verify subcommand); no `shasum`/`sha256sum`
  dependency. Fetch script calls the built helper binary.
- Prefix samples via stream (`curl | gzip -dc | head -c`) stop at sample size.
  Expected SIGPIPE is handled; the sample SHA-256 is the gate.
- `--offline` verifies cached samples and fetches nothing. Failure (network,
  missing member, byte size, SHA-256) is fatal with a clear message.
- Sample cuts: truncate to the last `\n` at or before the target byte. If no
  `\n`, fail. Sample sizes/hashes are recorded after first verified fetch and
  committed in the manifest. Changes require a manifest update reviewed in a
  ticket.
- Slice targets: `xs` 16 KiB, `s` 1 MiB, `m` 16 MiB, `l` 64 MiB. Slice = first
  `min(target, sample_bytes)` bytes cut at the last `\n`. Actual bytes + SHA-256
  recorded per run (e.g., Hadoop `l` is ~48.6 MiB; report shows actual bytes).
- Slices are materialized under `target/bench-suite/runs/<run-id>/slices/`
  (`/work/slices` in Docker), and verified inside the container before timing.
- Licenses: Loghub CC-BY-4.0; NL2Bash data MIT; DeepSeek trajectories MIT;
  OpenSubtitles and JSONBench/ClickBench terms recorded verbatim in
  `benchmarks/README.md` at fetch time. Raw corpora and trajectory files are
  not committed; only aggregate census rows, templates, and measured samples
  are committed.

### 5.5 Workload catalog (pre-registered; provenance required)

`benchmarks/cases.tsv` holds case metadata only: `id`, `segment`, `corpus`,
`provenance`, `pipeline` (uses `{file}`), `case_class`
(`headline`/`fallback`/`self_test`), `sizes`, `jit_cache_modes`, `notes`.
Per-size, per-arm expected plans live in `benchmarks/plans.tsv` (§5.3).
Pipeline literals/fields are chosen at authoring against the real sample and
recorded with hit counts; zero-hit patterns are rejected. Expected plans are
filled from a reviewed explain run and asserted thereafter.

**Search & Extraction (headline, 4 cases):**

| id | Corpus / size | Pipeline shape | Provenance |
| --- | --- | --- | --- |
| `search-log-count` | `loghub-hadoop` | `cat {file} \| grep -F '<literal>' \| wc -l` | DevBench CLI "Count ERROR, log"; ripgrep benchsuite literal search |
| `search-log-topk` | `loghub-openssh` | `cat {file} \| grep -F '<literal>' \| cut -d' ' -f<N> \| sort \| uniq -c \| sort -nr \| head -n 10` | DevBench/ripgrep top-K log search |
| `search-log-filter` | `loghub-bgl` | `cat {file} \| grep -Fv '<literal>' \| wc -l` (or `tr a-z A-Z \| grep -F '<LITERAL>' \| wc -l`) | uawk-bench filter/select shape; launch bench `tr+grep` |
| `search-text-rare` | `opensubtitles-en` | `cat {file} \| grep -F '<rare literal>' \| wc -l` | ripgrep benchsuite subtitles literal; DevBench rare token |

**Analysis & Aggregation (headline, 4 Tier 1 cases + 1 Tier 2 case):**

| id | Corpus / size | Pipeline shape | Provenance |
| --- | --- | --- | --- |
| `analysis-wordcount` | `loghub-hadoop` | `cat {file} \| awk '{print $<N>}' \| sort \| uniq -c \| sort -nr \| head -n 10` | uawk-bench wordcount/groupby; DevBench sort 500k lines |
| `analysis-distinct` | `loghub-openssh` | `cat {file} \| grep -F '<literal>' \| cut -d' ' -f<N> \| sort -u \| wc -l` | ClickBench Q5/Q6 COUNT(DISTINCT) shape |
| `analysis-jsonl-topk` | `jsonbench-bluesky` | `cat {file} \| jq -r '.commit.collection' \| sort \| uniq -c \| sort -nr \| head -n 10` | JSONBench + ClickBench Q9/Q13 group-by top-K shape; jq `.a.b` path |
| `analysis-jsonl-distinct` | `jsonbench-bluesky` | `cat {file} \| jq -r '.did' \| sort -u \| wc -l` | JSONBench + Q5 distinct shape |
| `analysis-sum` (`jit_cache_modes = warm,cold`) | `loghub-openssh` (numeric field with nonzero sum) | `cat {file} \| awk '{s += $<N>} END {print s}'` | uawk-bench sum; Tier 2 Cold/Warm JIT |

Notes: `jq -r` cases are serial-led; their expected plan per slice/arm comes
from reviewed explain output. `analysis-sum` is the Tier 2 case; cold and warm
rows share one case id but differ by `jit_cache_mode`. Field/column indices and
literal hit counts are recorded at authoring.

**Fallback & wrapper matrix (`case_class = fallback`; in `results.tsv`; no
speedup claim):**

| id | Path tested | Example / plan note |
| --- | --- | --- |
| `fallback-partial-flag` | partial fallback, unsupported flag | `cat {file} \| grep -i '<lit>' \| wc -l` |
| `fallback-partial-regex` | partial fallback, regex flag | `cat {file} \| grep -E '<alt>' \| wc -l` |
| `fallback-partial-jq` | partial fallback, complex `jq` | `cat {file} \| jq -r 'select(.kind == "commit") \| .did' \| wc -l` |
| `fallback-whole-compound` | whole fallback (syntax) | `cat {file} && echo done`; parse whole-fallback explain separately |
| `fallback-profile-nul` | profile fallback (binary/NUL) | generated NUL-injected log + `grep`/`awk` without `-a` |
| `fallback-locale` | whole-pipeline locale fallback | headline pipeline under `LC_ALL=en_US.UTF-8`; explicit skipped row when locale absent |
| `fallback-jit-fail` | Tier 2 JIT failure → host awk | `analysis-sum` with `PIPEJOIN_JIT_FORCE_FAIL=1`; static Tier 2 explain; runtime flag `forced_jit_fallback`; no fallback-boundary assertion |
| `wrapper-overhead` | `pj-sh -c` vs `pj --` vs shell | headline case via temp `pj-sh` symlink; `pj_sh` arm |

**Self-test cases (runner correctness, tiny synthetic inputs):** empty file, no
trailing newline, binary/NUL profile fallback, non-zero exit pipeline, streamed
stdin (pipe), multiple files, symlink input, non-C locale. Each asserts parity
and expected plan; none appears in headline tables.

### 5.6 Docker Linux lane (primary)

- `benchmarks/docker/Dockerfile`, two stages:
  - Builder: `rust:1.93.1@sha256:<pinned>` builds `pj` and `bench_suite`
    (`cargo build --release --locked -p pipejoin-cli --bins --examples`).
  - Runtime: `ubuntu:24.04@sha256:<pinned>`. apt sources point to a pinned
    Ubuntu snapshot repository URL/timestamp recorded in `packages.lock`;
    `gawk`, `locales` (generate `en_US.UTF-8`), coreutils/dash/grep/sed, and
    pinned exact package versions are installed from that snapshot. `jq` 1.7.1
    via the existing checksum-pinned `scripts/install-jq.sh`. No compiler and
    no network tools are needed at runtime. Copies `/opt/bench/pj`,
    `/opt/bench/bench_suite`, and benchmark manifests.
- `scripts/bench-suite-docker.sh`:
  1. Builds the image; records image ID and base digest.
  2. Creates a container (`docker create`) with `--platform` (default host
     platform; `PJ_SUITE_PLATFORM` override), `--network none`, and explicit
     CPU/memory flags (`PJ_SUITE_DOCKER_CPUS`, `PJ_SUITE_DOCKER_MEMORY`;
     defaults recorded; no silent unlimited).
  3. Copies cached corpus samples, slices, and manifests into the container via
     `docker cp` (container-local storage; no bind mounts for timed input).
  4. Starts the container: helper verifies sample + slice SHA-256 with pure-std
     SHA-256, runs the suite or smoke, writes raw results to `/work/out`.
  5. Copies results back to `target/bench-suite/results/<host-id>/`.
- Meta records: image digest, base digest, apt snapshot URL/date, package
  versions, `uname`, arch, platform, emulated flag (host arch ≠ platform arch),
  cgroup v2 `cpu.max`/`cpuset.cpus.effective`/`memory.max`, logical CPUs,
  resolved tool versions/paths, pinned PATH, load per case (in `results.tsv`),
  tool/package versions, package lock SHA-256.
- CI runs `just bench-suite-docker --smoke` on `ubuntu-24.04` (native Docker);
  Rosetta/QEMU runs are marked emulated and excluded from headline (`host
  headline_eligible = 0`, `exclusion_reason = emulated_platform`).
- Corpus I/O is overlayfs inside the VM. Warmup + repeated rounds hide first
  read; report states warm-page-cache scope.

### 5.7 Raw results schema and shared validation

Per host/run directory `benchmarks/results/<run-id>/`:

- `meta.tsv` — run-level key/value only: `schema_version=1`, `run_id`,
  `host_id`, `host_label`, `is_primary_host`, `run_kind`, `os`, `kernel`,
  `arch`, `platform`, `emulated`, `cpu_model`, `logical_cpus`, cgroup limits,
  `image_digest`, `base_image_digest`, `apt_snapshot`, `packages_lock_sha256`,
  resolved `tool_paths`/`tool_versions`, `path_env`, `shell_path`,
  `shell_version`, `pj_version`, `pj_sha256`, `bench_suite_sha256`,
  `git_commit`, `git_dirty`, `manifest_sha256`, `runs`, `warmups`,
  `min_claim_runs`, `bootstrap_seed`, `slice_targets`, `max_load`,
  `host_headline_eligible`, `started_utc`, `finished_utc`.
- `results.tsv` — one row per composite key `(run_id, host_id, case_id,
  slice_id, jit_cache_mode, arm)` for all cases, including `case_class =
  headline|fallback|self_test`. Columns: `schema_version`, `run_id`, `host_id`,
  `case_id`, `case_label`, `segment`, `corpus_id`, `slice_id`, `slice_bytes`,
  `slice_sha256`, `jit_cache_mode` (`none|warm|cold`), `arm`, `jobs`,
  `case_class`, `status` (`ok|skipped|failed`), `skip_reason`, `n_runs`,
  `shell_wall_ms_median`, `wall_ms_median`, `wall_ms_mad`,
  `wall_ratio_median`, `wall_ratio_ci_low`, `wall_ratio_ci_high`,
  `shell_cpu_ms_median`, `cpu_ms_median`, `cpu_ms_mad`, `cpu_ratio_median`,
  `cpu_ratio_ci_low`, `cpu_ratio_ci_high`, `cpu_delta_ms_median`,
  `cpu_delta_ci_low`, `cpu_delta_ci_high`, `output_bytes`, `exit_code`,
  `parity_ok`, `evidence_class` (`measured`), `outcome`, `headline_eligible`,
  `exclusion_reason`, `flags`, `load_before`, `load_after`, `noisy`,
  `plan_tier`, `plan_parallel`, `plan_serial_reason`, `plan_opaque`,
  `plan_boundaries`, `plan_raw`, `notes`. Metrics are null only when `status =
  skipped` (with `skip_reason`) or `failed`.
- `samples.tsv` — one raw round per row: `schema_version`, `run_id`, `host_id`,
  `case_id`, `segment`, `slice_id`, `slice_bytes`, `jit_cache_mode`, `arm`,
  `round`, `round_order`, `shell_wall_ms`, `arm_wall_ms`, `wall_ratio`,
  `shell_cpu_ms`, `arm_cpu_ms`, `cpu_ratio`, `parity_ok`, `output_bytes`,
  `exit_code`, `case_class`.
- `census_funnel.tsv`, `census_templates.tsv`, `census_per_task.tsv` (§5.9).
- `replay.tsv`, `replay_per_task.tsv` (§5.9).
- `calc.tsv`, `calc_sensitivity.tsv` (§5.9).
- No `fallback.tsv`. Fallback/wrapper rows are rows in `results.tsv` with
  `case_class = fallback`; report/export are views. One owner.

Shared validated model (`model.rs` / `validate.rs` in the example), used by
report, export, calc, and census validation:

- Rejects duplicate composite keys (including export keys `(run_id, host_id,
  case_id, slice_id, jit_cache_mode, arm, metric, statistic)`), mixed
  `schema_version`, unknown segments/case classes, missing metrics for `status
  = ok`, skipped rows without `skip_reason`, non-finite numbers (`NaN`/`Inf`)
  anywhere, ratios/percentages without a positive denominator (must be blank +
  `zero_denominator` flag), reversed or missing CI for `faster`, `faster` with
  `ci_low <= 1.0` or `n < MIN_CLAIM_RUNS` or `n != runs`,
  fallback/self-test/emulated/noisy/dirty rows marked headline/faster,
  cold/warm merged without `jit_cache_mode`, `pj_default` in pricing inputs.
- Merge/report/export require at least one primary host (`is_primary_host=1`,
  native Linux Docker) and unique `host_id`s. Missing primary host or duplicate
  host id fails with a clear message; hosts are ordered primary first and never
  pooled.
- Derives `headline_eligible` and `outcome` with one function (§3.1). Allows
  all-inconclusive datasets ("no headline claim").
- `report --check` and `export --check` regenerate outputs from committed inputs
  and fail on diff (CI drift guard in the final snapshot tickets).

### 5.8 Presentation dataset export (visual-ready)

Dedicated ticket PJ-117. Output directory: `benchmarks/exports/<run-id>/`
(committed in PJ-118). `bench_suite export --inputs <result dirs...> --out
benchmarks/exports/<run-id>/ [--check]` derives every file from the shared
validated model. Same inputs → byte-identical output; shuffled input order
produces the same canonical ordering. No dynamic timestamps in output files
(use run metadata). UTF-8 CSV with RFC 4180 quoting, decimal dot, no thousands
separators. Numeric precision: keep raw measured precision in CSV; round only
at display; data dictionary states units and precision.

Files (no joins or prose parsing needed; every CSV table has a `schema_version`
column; JSON files carry explicit `*_version` keys):

1. `observations.csv` — tidy measured metrics. One row per `run_id × host_id ×
   case_id × slice_id × jit_cache_mode × arm × metric × statistic`.
   Columns:
   `schema_version, run_id, host_id, host_label, is_primary_host,
   host_headline_eligible, segment, case_id, case_label, pipeline_display,
   corpus_id, license, attribution, provenance, slice_id, slice_label,
   slice_order, slice_bytes, jit_cache_mode, arm, arm_label, jobs, metric,
   statistic, value, unit, mad, n, ci_low, ci_high, baseline_value,
   evidence_class, outcome, case_class, headline_eligible, exclusion_reason,
   flags, plan_tier, plan_parallel, plan_serial_reason, plan_opaque,
   plan_boundaries, status, skip_reason, notes`.
   Metrics: `wall_time` (unit ms), `cpu_time` (ms), `wall_ratio` (ratio),
   `cpu_ratio` (ratio), `cpu_delta` (ms), `output_bytes` (bytes),
   `fallback_overhead_wall` (ms), `fallback_overhead_cpu` (ms),
   `fallback_overhead_wall_pct` (pct), `wrapper_overhead_wall` (ms).
   `statistic = median`; `value` is the median estimate; `ci_low`/`ci_high`
   is the 95% paired bootstrap interval when defined (ratio and overhead
   metrics); `baseline_value` is the shell median for paired rows. Absolute
   time rows have blank CI. `mad` is MAD of per-round values. `n` is runs.
   Only `status = ok` rows appear with values. Skipped rows appear in
   `coverage.csv` and as explicit `status = skipped` rows in `observations.csv`
   with blank metrics and `skip_reason` (never silently absent). Failed rows
   abort the run/export before publication; if a failed row is ever exported
   for audit, it stays `status = failed` with blank metrics and a reason, never
   relabeled as skipped. Blank `value`/
   `ci_low`/`ci_high` also represent a zero-denominator ratio (with
   `zero_denominator` in `flags` and `exclusion_reason = zero_baseline`); non-
   finite numbers never appear.
2. `samples.csv` — raw per-round rows (one per case × slice × cache × arm ×
   round) with `schema_version, run_id, host_id, case_id, segment, slice_id,
   slice_bytes, jit_cache_mode, arm, round, round_order, shell_wall_ms,
   arm_wall_ms, wall_ratio, shell_cpu_ms, arm_cpu_ms, cpu_ratio, parity_ok,
   output_bytes, exit_code, case_class, evidence_class` (`measured`; ratio
   fields blank + `zero_denominator` flag when a denominator is 0). Supports
   distributions/raincloud/violin plots (n=7 points; do not smooth into
   densities or add significance stars).
3. `coverage.csv` — `schema_version, run_id, host_id, case_id, slice_id,
   jit_cache_mode, arm, expected, status (present|skipped|failed|missing),
   skip_reason, source_file`. One row per `(run_id, host_id, case_id, slice_id,
   jit_cache_mode, arm)`.
4. `hosts.csv` — flattened run-level `meta.tsv` fields per host/run
   (`schema_version, run_id, host_id, host_label, is_primary_host,
   host_headline_eligible, ...`). Per-case `noisy` is not a host field; it is in
   `observations.csv` (`flags`, `exclusion_reason`) and `coverage.csv`.
5. `cases.csv` — case dictionary: `schema_version, case_id, case_label,
   segment, case_class, corpus_id, corpus_label, license, attribution,
   provenance, pipeline_display, sizes, jit_cache_modes, notes`.
6. `assumptions.csv` — assumption registry: `schema_version, assumption_id,
   scope, name, value, unit, editable, notes` (includes `LC_ALL=C` requirement, regular
   NUL-free single input, wrapper routing `SHELL=pj-sh` exact `-c` only,
   snapshot n=20/one model/one scaffold caveat, size-class definitions,
   price/vCPU/critical-path levers, token-cost invariance assumption).
7. `funnel.csv` — ordered routing stages per source (never pooled):
   `schema_version, run_id, host_id, source_id, source_label, source_kind
   (corpus|snapshot), lane (census|replay), stage_order, stage_id, stage_label,
   numerator,` (run_id/host_id are blank for pure census lanes and filled for
   replay lanes;
   denominator, proportion, ci_low, ci_high, ci_method, n_tasks,
   evidence_class, notes`. Locale is not a count stage; it lives in
   `assumptions.csv` and `notes`. `ci_method`: `descriptive` (NL2Bash),
   `wilson_binomial` (snapshot; labeled snapshot interval, not population CI),
   `none`/`not_applicable` for replay measured rows or blank when denominator 0.
8. `templates.csv` — `schema_version, source_id, rank, template_id,
   template_label, category (eligible|ineligible), count, share_of_commands,
   share_of_pipelines`.
9. `per_task.csv` — `schema_version, source_id, instance_id, command_count,
   single_pipeline_count, static_eligible_count, eligible_share,
   replay_fused_count, replay_parallel_count`.
10. `replay_per_task.csv` — modeled per-task rows, traceable to measured
    inputs: `schema_version, run_id, host_id, source_id, instance_id,
    eligible_commands, mapped_commands, mapped_coverage, size_class, arm,
    wall_saved_s, cpu_saved_s, fallback_overhead_s, modeled_net_wall_s,
    modeled_net_cpu_s, evidence_class` (`modeled`).
11. `scenarios.csv` — long-format measured per-1,000-call and modeled
    per-1,000-task table: `schema_version, run_id, host_id, source_id,
    per_basis (per_1000_eligible_calls|per_1000_coding_tasks), scope (segment
    id or coding_tasks), arm, size_class, scenario_id (low|base|high),
    vcpu_hour_usd,
    vcpus, critical_path, metric, value, unit, evidence_class (measured|modeled),
    coverage, formula_version, notes`. Metrics include `wall_saved_s`,
    `cpu_saved_s`, `agent_wall_saved_s`, `container_vcpu_saved_s`,
    `container_usd`, `shared_cpu_usd` (can be negative), `llm_cost_delta_usd`
    (zero with assumption note).
12. `sensitivity.csv` — one-way tornado data, traceable to its measured run:
    `schema_version, run_id, host_id, source_id, lever
    (vcpu_hour_usd|vcpus|critical_path|size_class), low_input, base_input,
    high_input, metric, low_value, base_value, high_value, unit, per_basis,
    evidence_class (modeled), formula_version, notes`.
13. `manifest.json` — `export_schema_version`, `export_id`, `run_ids`,
    `generator_commit`, `claim_policy_version`, `schema_versions`, `inputs`
    (path, sha256, rows), `outputs` (file, sha256, rows, columns),
    `data_dictionary_version`, `charts_version`. Input and output SHA-256 use
    the helper's pure-std SHA-256.
14. `data_dictionary.json` + `DATA_DICTIONARY.md` — generated from the same
    schema constants as the export: file list, column dictionary (name, type,
    unit, allowed values, null/skip semantics), label/outcome definitions,
    canonical ordering, precision/rounding, guardrails, and the chart map
    below. CI/test verifies dictionary columns == actual CSV headers.
15. `charts.json` — named chart specifications validated against actual export
    files/columns. Each entry: `chart_id`, `title`, `question`, `files`,
    `filters`, `encoding` (x, y, color, facet, error bars, reference lines),
    `notes`, `guardrails`. Chart map (also in `DATA_DICTIONARY.md`):

| chart_id | Question | Source / filters | Encoding |
| --- | --- | --- | --- |
| `speedup_by_size` | How does speedup scale with input size per segment? | `observations.csv`; `case_class=headline`, `evidence_class=measured`, `metric=wall_ratio`, `arm` in serial/j4/default | x=`slice_bytes` (log), y=`value`, whiskers=`ci_low`/`ci_high`, color=`arm`, facet=`host_label`, ref line y=1; inconclusive rows shown without a win claim |
| `arm_comparison` | Serial fusion vs 4-job vs default per case | `observations.csv`; same + `case_id` | x=`arm_label`, y=`value`, whiskers CI, facet=`case_id` × `host_label`, color=`segment` |
| `wall_vs_cpu_tradeoff` | When does a wall win cost more CPU? | `observations.csv`; `metric` in (`wall_ratio`,`cpu_ratio`), headline, measured | x=`wall_ratio`, y=`cpu_ratio`, color=`arm`, shape=`segment`, ref lines x=1,y=1; CI where present |
| `cold_vs_warm_tier2` | What does first-call JIT compile cost? | `observations.csv`; `case_id=analysis-sum`, `metric=wall_ratio`, `jit_cache_mode` in (cold,warm) | x=`jit_cache_mode`, y=`value`, whiskers CI, facet=`host_label` |
| `fallback_overhead` | What happens when pj falls back? | `observations.csv`; `case_class=fallback`, `metric=fallback_overhead_wall_pct` (and ms rows) | x=`case_id`, y=`value`, whiskers CI, color=`flags`/fallback kind, y=0 ref |
| `routing_funnel` | Which commands can pj fuse? | `funnel.csv`; one facet per `source_id`, never pooled | stage order on x, `proportion` on y, whiskers for `wilson_binomial`, footnote assumption `LC_ALL=C` |
| `template_frequency` | Which pipeline shapes dominate? | `templates.csv`; top N per `source_id` | horizontal bars, x=`count`, y=`template_label`, color=`category` |
| `per_task_views` | How many eligible commands per task and what is modeled savings? | `per_task.csv` + `replay_per_task.csv`; n=20 snapshot | strip/dot plots per instance, x=`size_class`, y=`modeled_net_wall_s` (or eligible count), facet=`arm`; show every point, no smooth density |
| `savings_tornado` | Which assumption drives modeled USD/wall savings? | `sensitivity.csv`; `metric=container_usd` or `wall_saved_s`, `per_basis=per_1000_coding_tasks` | lever on y, low/high delta from base on x, labels with input values |
| `where_not_helped` | What is slower, inconclusive, or skipped? | `observations.csv` (`outcome` in inconclusive/regression) + `coverage.csv` (`status` skipped/failed) + `assumptions.csv` | table/annotation strip; never hide skipped rows or CI crossing 1 |

Guardrails encoded in data and dictionary:

- Never pool hosts, sources, cases, or slice sizes; `host_id`/`source_id` exist
  on every row.
- `pj_default` jobs are host-specific and never used for USD pricing.
- Raw runs n=7 (smoke n=1); show every sample; no smooth densities; no
  significance stars.
- Inconclusive = `outcome=inconclusive` (CI spans 1.0 or n<5); no bar or win
  claim. Show CI crossing 1.0 neutrally.
- `evidence_class` styles differ: measured vs modeled. Modeled rows are never
  headline.
- Cold and warm JIT rows stay separate (`jit_cache_mode`).
- Per-case `noisy`, emulated host, dirty source, and skipped rows are excluded
  from headline via `headline_eligible = 0` + `exclusion_reason`, carried on
  measurement rows in `observations.csv` and on `coverage.csv`; host-level
  `host_headline_eligible` is in `hosts.csv`.
- Claims cover only the curated eligible catalog, not all shell pipelines.
- No raw commands or corpus contents appear in exports; only aggregates,
  normalized templates, and measured numbers.

### 5.9 Coding census, replay, and savings calculator

**Census (`just bench-suite-census`, no API key; PJ-114):**

- Inputs: NL2Bash `all.cm` (12,607 lines, exact corpus) and the 20 pinned
  DeepSeek V4 Flash trajectories (snapshot, 1 model, 1 scaffold; say so).
- Extract executed commands with pinned `jq` 1.7.1 from trajectory messages
  (filter pinned in code + tests; each executed command counted once; instance
  id retained).
- Classify in-process with `pipejoin_ops::build_pipeline` +
  `CommandRegistry` + `pipejoin_ir::RowStatus` (no execution, no file reads):
  `compound_or_unparsed`, `single_stage`, `pipeline_ineligible` (simple, ≥ 2
  rows, any opaque), `pipeline_static_eligible` (simple, ≥ 2 rows, all rows
  Supported/Source).
- Normalize templates (command sequence + flag shape; args → `<arg>`) and
  output top eligible + top ineligible templates.
- Raw outputs: `census_funnel.tsv` (stage rows: `source_id, lane,
  stage_order, stage_id, stage_label, numerator, denominator, proportion,
  ci_low, ci_high, ci_method, n_tasks, evidence_class, notes`),
  `census_templates.tsv`, `census_per_task.tsv`. Locale kept separate (in
  `notes`/assumptions, not a count stage). NL2Bash = descriptive; snapshot =
  Wilson 95% binomial interval labeled snapshot; never pool. n=20 caveat.
- No raw commands or trajectory files committed; aggregates/templates only.

**Replay (`benchmarks/replay_map.tsv`, pre-registered before measurement;
PJ-115):**

- Map eligible census templates (all, or a documented threshold covering ≥ 95%
  of eligible commands) to measured cases and size classes: xs low, s base,
  m high. Add a fused case first if a frequent eligible template has no clean
  case; commit the map before computing savings.
- For each trajectory: per-task tool wall saved = Σ over eligible commands of
  measured `(shell − arm)` for mapped case/size (serial and 4-job arms); CPU
  saved same for CPU; add measured fallback overhead × ineligible command count
  as a negative term (flag when CI includes 0). Aggregate mean/median per task
  and per 1,000 tasks with size range. Raw outputs `replay.tsv`,
  `replay_per_task.tsv`; `evidence_class = modeled`, `outcome =
  not_applicable`; mapped coverage recorded. Live A/B is not run; the report
  says so on the same line as the modeled number.
- Stop rule for live A/B (deferred): stop if static-eligible share of extracted
  commands `< 2.0%` OR median eligible commands per task `= 0`. Exactly `2.0%`
  clears if median > 0. Boundary tests: 1.99% stops, 2.0% clears, median 0
  stops. Record outcome line in report/data.

**Calculator (`bench_suite calc`; PJ-116):**

- Inputs: raw results, census, replay. Flags: `--vcpu-hour` low/base/high
  (illustrative defaults 0.02 / 0.05 / 0.10 USD per vCPU-hour), `--vcpus`
  (2 / 4 / 8), `--critical-path` (0.25 / 0.5 / 1.0), `--size` (xs / s / m).
- Only serial and 4-job arms enter pricing. Default jobs never priced.
- Measured per 1,000 eligible calls: wall seconds saved (`Δwall_ms × 1000 /
  1000`), CPU-seconds saved (`Δcpu_ms × 1000 / 1000`), per segment/size.
- Modeled per 1,000 coding tasks at snapshot command mix:
  - `wall_tool_saved_s` = Σ per-task Δwall × 1000
  - `agent_wall_saved_s` = `wall_tool_saved_s × critical_path`
  - `container_vcpu_saved_s` = `wall_tool_saved_s × critical_path × vcpus`
  - `container_usd` = `container_vcpu_saved_s × vcpu_hour / 3600`
  - `shared_cpu_usd` = `cpu_saved_s × vcpu_hour / 3600` (can be negative)
  - `llm_cost_delta_usd` = 0 (assumption: byte-identical output; live token
    check deferred).
- Raw outputs: `calc.tsv` (long rows with `per_basis`, `scenario_id`,
  assumption columns, metric, value, unit, evidence_class=modeled/measured,
  formula_version, coverage) and `calc_sensitivity.tsv` (one-way low/base/high
  per lever for tornado charts: `vcpu_hour_usd`, `vcpus`, `critical_path`,
  `size_class`).
- Zero eligible → zero; critical_path 0 → zero wall/cost; negative CPU shown
  honestly.

### 5.10 TDD, tests, and constants

- Pure modules tested directly in the example target: TSV parse/serialize
  (round-trip, escaping, quoting, RFC 4180 CSV export), line-boundary slicing,
  pure-std SHA-256 (NIST vectors: empty, `abc`, multi-block), file compare, env
  sanitization, pinned PATH resolution, plan-line parser (whole-fallback
  separate), stats/median/MAD/bootstrap determinism, Wilson interval edge cases
  (n=0, n=1), template normalization, trajectory extraction filter, replay
  mapping, stop-rule boundary, calc formulas and sensitivity recomputation,
  shared validator, dictionary/chart-spec column checks.
- Bad-data negative fixtures: faster with CI low ≤ 1.0; CI reversed; missing
  CI; n ≠ runs; 1-round smoke claiming faster; cold/warm merged without cache
  mode; fallback/self-test/emulated/noisy/dirty row in headline; pooled host
  key/unknown host; default-arm pricing; modeled row without evidence label;
  replay sum mismatch; funnel sum mismatch; skipped row without reason;
  missing metric with status ok; duplicate composite keys; mixed schema
  versions; shuffled-input non-determinism; export totals vs raw rows; report
  `--check` and export `--check` drift.
- Fake `pj` negative tests: one-byte stdout mismatch fails; exit-code-only
  mismatch fails; equal non-zero exit passes; silent fallback fails plan gate;
  explain drift fails.
- Edge fixtures: zero/one eligible command, empty trajectories, tiny slices,
  non-C locale absent (explicit skipped row), non-native Docker excluded from
  headline, missing-primary-host merge fails, duplicate host id fails,
  zero/negative/NaN/Inf denominators produce blank ratio + flag + no claim
  (`x/0`, `0/0`), all-inconclusive data valid ("no headline claim"), malformed
  results fail report, corrupt/missing corpus fails closed.
- Smoke: offline, tiny synthetic fixtures + self-test cases, 1 round, 0 warmup,
  both macOS and Linux CI; no corpus fetch.
- Performance acceptance is recorded in the report (AC-1..AC-13), not asserted
  as hardware-independent CI thresholds. CI asserts tooling behavior, parity,
  data invariants, and committed-output drift checks only.
- Constants: slice targets (16 KiB / 1 MiB / 16 MiB / 64 MiB), parallel
  threshold 8 MiB (engine), default rounds 7, warmups 2, `MIN_CLAIM_RUNS = 5`,
  bootstrap resamples 4,000, seed `0x504A_5355_4954_45`, CI 95%, Wilson z 1.96,
  live-A/B stop threshold 2.0%, illustrative prices/vCPUs/critical-path values.
  All in one constants module with names.

### 5.11 Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| Corpus URL drift / partial downloads | Archive + sample SHA-256, pure-std SHA owner, fail closed, `--offline` mode, licenses in README |
| Microbenchmark noise / thermal drift | Balanced interleaved rounds, warmups, median + MAD + raw samples, paired wall/CPU bootstrap CI, inconclusive rule, load-average flag per case |
| Parallel vs CPU confound | Separate serial, fixed 4-job, default arms; report CPU; price only serial/4-job; never host cores as 1 vCPU |
| Overclaiming agent savings | `evidence_class`/`outcome` split; n=20 snapshot language; all-inconclusive valid; stop rule; live A/B deferred; report `where pj does not help` |
| Misleading or unusable visuals | Tidy export + dictionary + chart specs; guardrails encoded; column existence tests; single validated model; `--check` drift guard |
| Bad data feeding charts | One shared validator with bad-data fixtures; derived headline eligibility; skips explicit; no pooling; default arm pricing rejected |
| Locale trap in agent containers | Report `LC_ALL=C` requirement in assumptions/funnel notes and report; measure non-C locale fallback; census states policy |
| macOS vs Linux reference differences | Same-host live oracle; separate host sections; never pool hosts; emulated platforms non-headline |
| Cold JIT misread as regression | Cold and warm rows side by side (`jit_cache_mode`); Tier 1 unaffected |
| JIT failure not visible in explain | Static Tier 2 explain assertion + runtime `forced_jit_fallback` flag; no fallback-boundary assertion; no engine change |
| Docker I/O noise / unpinned apt | Container-local `docker cp`, no bind mounts, pinned base digest + apt snapshot date + package versions, smoke in CI, cgroup limits recorded |
| PATH / tool resolution drift | Pinned PATH + `PJ_SUITE_PATH` override; resolved paths/versions recorded and reported |
| Scope creep into live LLM runs or chart rendering | Non-goals in §3.5; stop rule; export is data + specs only, no renderer |
| Ticket scope drift | 19 tickets, each ≤ 3 SP; foundation, runner verification, corpora, slicing, Tier 1/Tier 2 cases, Docker image/full runner, report, export, and snapshot split |

---

## 6. Existing Benchmarks: Reuse Map

| External artifact | What we reuse | How | Status |
| --- | --- | --- | --- |
| Loghub (CC-BY-4.0) | Real system logs (`Hadoop`, `SSH`, `BGL`) | Pinned zips → samples; search + analysis cases | In v1 |
| OpenSubtitles 2016 (via ripgrep benchsuite) | 2.9 GB English text corpus | Streamed 64 MiB prefix; rare-token search case | In v1 |
| JSONBench / ClickBench JSON | Bluesky NDJSON `file_0001.json.gz` | Streamed 64 MiB prefix; `jq -r` projection + top-K/distinct cases | In v1 |
| ClickBench query shapes | COUNT, COUNT(DISTINCT), GROUP BY top-K shapes | Mapped to supported shell pipelines over Loghub/JSONBench; no `hits.tsv` download | Shapes adapted; corpus dropped |
| uawk-bench | sum/count/filter/wordcount program families | Mapped to supported shell pipeline cases (attribution only) | Shapes adapted |
| DevBench CLI leaderboard | Workload shapes (log count, 100k JSON, 40 MB text, 500k-line sort) | Used to pick sizes/case names and as external sanity reference | Shapes adapted |
| ripgrep benchsuite | Warm page-cache method; pinned corpus list | Method reused (warmups, iterations, pinned data) | Method reused |
| NL2Bash (`all.cm`, data MIT) | 12,607 real one-liners | Command census (no execution) | In v1 |
| DeepSeek V4 Flash SWE-bench trajectories (MIT) | 20 real mini-SWE-agent trajectories with commands/tokens/cost | Coding routing census + per-task distribution | In v1 |
| SWE-bench Verified / Bash Only + mini-SWE-agent | Existing coding-agent benchmark + bash-only harness | Live A/B target with `pj-sh` routing | Deferred (stop rule) |
| Terminal-Bench 2.0 (Harbor) | Data-processing tasks (e.g. `log-summary-date-ranges`) | Live A/B target via Harbor | Deferred |
| hyperfine | Standard timing tool | Considered; rejected (one timing owner, paired rounds, plan/parity per run) | Rejected |

Provenance strings in `cases.tsv` must name the source artifact and the exact
query shape adapted. "Adapted" cases never say "from the benchmark" without
naming the translation.

---

## 7. INQUIRE Review and Dispositions

### 7.1 Planning-phase review (2026-12-27)

| Perspective | Key findings | Disposition |
| --- | --- | --- |
| Product designer (planning) | Claims need labels; census gates scope; size sweep; cold JIT; decision-first report; cut live adapters until routing is known | Adopted: §3 claims policy, §3.3 funnel, §5.5 sizes+cold/warm, report; live A/B deferred (§8) |
| Systems architect / EM (planning) | One timing owner; split serial/parallel; schema first; streaming parity; container-local corpora + pinned packages; per-OS support; cut scope; split tickets | Adopted: no hyperfine; 4+1 arms; schema v1; streaming byte compare; Docker `docker cp`; helper as linted Cargo example sharing `benchmarks/common.rs` |
| QA engineer (planning) | Edge parity self-tests; explain with arm `--jobs`; quota-capped parallel; paired order + noise CI; minimal pinned env; checksums inside container; fallback path matrix; helper negative tests; platform/emulation flags | Adopted: AC-1..AC-13, §5.3 rounds/env/gates, §5.5 fallback matrix, §5.6 checks, §5.10 negative tests |
| User intent (planning) | Segments + existing benchmarks + local/Docker + report + agent time/compute/money; watch eligibility rate, wall vs CPU, adapted labels, Docker primary | Adopted; v1 keeps coding segment via real trajectory census + replay + calculator; live LLM A/B is a gated follow-up |

### 7.2 Design-review findings (2026-12-27) and resolution

| Reviewer | Findings (blockers first) | Resolution in this revision |
| --- | --- | --- |
| Product designer | BLOCK: no chart-ready export contract; overloaded claim label; narrative overgeneralizes n=20 snapshot; CLI/runbook lacks export + chart guide | Added §5.8 export contract with tidy files + `charts.json` + dictionary; split `evidence_class` vs `outcome`; arm-qualified claim + snapshot wording (§1, §3.3); `just bench-suite-export`, US-6, runbook dictionary/chart guide; new PJ-117 |
| Engineering manager | Blockers: viz data not delivered and table columns undefined; ticket scopes exceed 3 SP; concerns: schema key conflict, fallback row owner, per-case load in meta, CPU lacks CI, `common.rs` outside Cargo gate, census import/dependency | Added §5.8; rewrote tickets into 19 scopes ≤ 3 SP (runner/schema vs verification; fetch vs slices; Tier 1 vs Tier 2 cache; Docker image vs full runner; snapshot vs audit; dedicated export ticket); composite keys fixed; `fallback.tsv` deleted (rows in `results.tsv`); load/noise per case; CPU ratio + CI added; example includes `common.rs` + selftest + `just test --all-targets`; census depends on PJ-102/104 and uses `pipejoin_ir::RowStatus` |
| Systems architect | Blockers: no presentation dataset; JIT-failure explain gate impossible; per-size plan expectations do not fit `cases.tsv`; concerns: naming/identity, skips vs missing, SHA owner, Docker apt pins, peak RSS, drift guard, whole-fallback parsing, PATH | Added §5.8 + PJ-117; JIT-fail static explain + runtime flag (AC-2, §5.3, §5.5); `plans.tsv` keyed case/slice/arm (AC-2, §5.3); `run_id`/`host_id` everywhere, `evidence_class`/`outcome`, `jit_cache_mode`; `status`/`skip_reason` rules; pure-std SHA-256 in `common.rs`; apt snapshot URL+date in `packages.lock`; per-run RSS dropped (lifetime max noted); `--check` drift guards; whole-fallback parser; pinned PATH + `PJ_SUITE_PATH` |
| QA engineer | Blockers: missing visual dataset; data-level claim checks incomplete; reconciliation/edge tests missing; concerns: plan gate once vs per round, missing `host_id`/`status`/`skip_reason`, exit-code-only mismatch, min runs rule, stop-rule boundary | Added §5.8 + AC-13 + PJ-117; derived `headline_eligible`/outcome rules + bad-data fixtures (AC-1, AC-3, §5.10); composite-key/schema/skip/reconciliation/edge tests across PJ-103/112/114/115/116/117/118; plan gate documented pre-timing; raw schema fields added; fake exit-code-only mismatch + equal non-zero pass; `MIN_CLAIM_RUNS=5`; stop-rule boundary tests |

All BLOCKER and CONCERN items are closed in this revision. Reviewer
re-confirmation is recorded in §9.

---

## 8. Deferred (Not in v1)

- **Live agent A/B (Observed lane):** mini-SWE-agent on a pre-registered
  SWE-bench Verified/Lite slice and Terminal-Bench 2.0 data-processing tasks
  via Harbor, with `SHELL=pj-sh`, pinned model/seed/slice, paired runs, pass
  rate and token/cost telemetry. Requires API budget/keys and runs only when
  the census stop rule (§5.9) is cleared. Follow-up initiative after this one.
- **Larger corpora:** Loghub `HDFS_v1` (1.47 GB), JSONBench 10M-doc split,
  ClickBench `hits.tsv` full table.
- **Chart rendering:** HTML slides, dashboards, Vega-Lite renderer, or Figma
  template. v1 delivers data + chart specs only.
- **Other engines:** database/Python/Polars comparisons (non-goal of Pipejoin).
- **New operators for ineligible shapes:** evidence from the census informs
  roadmap tickets; this initiative does not add operators.
- **Per-run peak RSS:** needs `wait4`/per-child rusage work; not required for
  v1 claims.

---

## 9. Approvals

| Perspective | Reviewer | Verdict | Conditions / notes | Date |
| --- | --- | --- | --- | --- |
| Product designer | subagent design review | **APPROVE** (initial BLOCK; re-check 2026-12-27) | P0 chart-ready export, P1 narrative integrity, P2 CLI/runbook closed. Non-blocking notes fixed: per-case `noisy` lives in `observations.csv`/`coverage.csv`, not `hosts.csv`; every CSV header has `schema_version`. No open conditions. | 2026-12-27 |
| Engineering manager | subagent design review | **APPROVE** (initial APPROVE WITH CONDITIONS; re-check 2026-12-27) | All blockers, concerns, and suggestions closed: §5.8 viz export + PJ-117; 19 tickets / 51 SP, max 3 SP; composite keys; single fallback owner; per-case load/noise; CPU CI; `common.rs` linted gate; census import/dependency. Editorial `schema_version` header note fixed. No open conditions. | 2026-12-27 |
| Systems architect | subagent design review | **APPROVE** (initial BLOCK; re-check + confirmation 2026-12-27) | B1–B3 closed. Follow-up conditions closed: `#[path]` depth `../../../../benchmarks/common.rs` in PJ-101; `run_id`/`host_id`/`source_id` traceability in `replay_per_task.csv`, `sensitivity.csv`, and raw replay/calc outputs; failed rows stay `status=failed` (not relabeled skipped). No open conditions. | 2026-12-27 |
| QA engineer | subagent design review | **APPROVE** (initial APPROVE WITH CONDITIONS; re-check + confirmation 2026-12-27) | B1–B3 closed. Remaining B3 gaps closed: zero/negative/NaN/Inf denominators produce blank ratio + blank CI + `zero_denominator`/`zero_cpu_baseline` flag and no claim; missing-primary-host and duplicate-host merge fails; fixtures in PJ-103, PJ-112, PJ-116, PJ-117. Plan gate documented pre-timing; exit-code-only mismatch + equal non-zero pass; stop-rule boundary tests. No open conditions. | 2026-12-27 |
| User | user | **Pending** | Review summary presented 2026-12-27; explicit approval requested. No reviewer blockers open. | 2026-12-27 |

**Design gate status:** Reviewer approvals complete for all four perspectives
with all conditions closed. User approval is pending. Do not start execution
until the user approves.

---

## 10. Handoff

Next step: user approval of this design review.
After approval: `/orchestrate-execute benchmark-suite`, starting at PJ-101.
