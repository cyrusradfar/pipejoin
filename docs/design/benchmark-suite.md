# Agent Benchmark Suite Design

* **Status:** Draft for review (2026-12-27)
* **Date:** 2026-12-27
* **ADR:** `docs/init-vision.md` (ADR-0001)
* **Tickets:** `docs/tickets/benchmark-suite.md`
* **Burndown:** `docs/tickets/benchmark-suite-burndown.md`
* **Predecessor:** `docs/design/launch-mvp.md`, `docs/benchmarks.md`, `scripts/bench.rs`

---

## 1. Goal and Thesis

Build a reproducible benchmark suite and a generated report. The report shows
where Pipejoin (`pj`) is faster than the command line for agent work. It
segments results into **Search & Extraction**, **Analysis & Aggregation**, and
**Coding Tasks**.

**Launch claim we want to support (honestly):**

> On pinned external corpora, `pj` cuts wall time and CPU work for eligible
> pipelines. Agents get the largest gain on data-heavy pipelines. Coding agents
> run only a minority of eligible pipelines today. The report gives measured
> speedups, the measured routing share in real coding-agent traces, and a
> modeled time/compute/USD range for 1,000 coding tasks.

**What this suite does not claim:**

- It does not claim token or LLM API cost savings. `pj` output is byte-identical,
  so token use stays the same unless a live A/B run shows a difference. Live A/B
  is deferred (§11).
- It does not compare `pj` to databases, Python, or `rg`. The comparator is the
  agent's current shell: `/bin/sh -c '<pipeline>'` on the same host and input.
- It does not tune or change engine code. A performance bug found by the suite
  becomes a separate ticket or issue.

**Primary user:** an agent-harness operator who decides whether to route shell
pipelines through `pj-sh` or `pj`.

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

### 2.3 Verified external inputs (2026-12-27)

| Source | Verified fact | Use |
| --- | --- | --- |
| Loghub (Zenodo 8196385, `logpai/loghub`) | License CC-BY-4.0. Zips: `Hadoop.zip` 3.4 MB (~48.6 MiB raw), `SSH.tar.gz` 4.6 MB (~70 MiB raw), `BGL.zip` 57 MB (~709 MiB raw), `HDFS_v1.zip` 187 MB | Real logs: search + analysis |
| OpenSubtitles 2016 mono en (OPUS, via ripgrep benchsuite) | `en.txt.gz` 2.9 GB compressed; pinned in `anomalyco/blood-benchmarks` approach | Real text: search |
| JSONBench (ClickHouse/ClickBench `json/`) | Bluesky Jetstream, `file_0001.json.gz` 135,176,827 B = 1M NDJSON events; fields `kind`, `commit.collection`, `did`; S3 `eu-central-1` URL in `json/download-data` | Real JSONL: analysis |
| NL2Bash (`TellinaTool/nl2bash` `data/bash`) | `all.cm` 12,607 one-liners; data under MIT (repo GPL-3.0) | Command-mix census |
| DeepSeek V4 Flash SWE-bench trajectories (`Yi30/deepseek-v4-swebench-trajectories`) | MIT, 20 `.traj.json` files (10 `no_think`, 10 `think_high`), mini-SWE-agent on SWE-bench Verified; has commands, token usage, cost | Coding command census |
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

## 3. Claims Policy and Success Criteria

### 3.1 Claim labels (mandatory in report)

| Label | Meaning | Source |
| --- | --- | --- |
| **Measured** | Same-host wall time and CPU time from timed runs with parity | Suite runs |
| **Modeled** | Arithmetic from measured deltas + census mix + explicit assumptions | Replay + calculator |
| **Observed** | Real live-agent A/B task delta | Deferred (not in v1) |

Rules:

- Headline speedups come only from **Measured** rows.
- Per-task and USD numbers are **Modeled** ranges with low/base/high inputs.
- Tokens and LLM API cost: state "unchanged (assumed)" until an observed run
  exists. Do not put token savings in any headline.
- A case with a paired speedup 95% CI that includes 1.0 is **inconclusive** and
  gets no speedup claim (show the numbers and the label).
- USD savings use the measured `--jobs 4` or serial arm, never default jobs.
  Never price all host cores as one vCPU.
- Report each host separately. Never pool or average macOS and Linux numbers.

### 3.2 Headline units

- **Measured:** wall ms and CPU user+sys ms for shell, `pj --jobs 1`,
  `pj --jobs 4`, `pj` default; speedup + 95% CI; by segment, case, slice size,
  and host.
- **Measured:** seconds and CPU-seconds saved per **1,000 eligible pipeline
  calls** (per case, slice size, and segment).
- **Measured:** routing rates (funnel below, Wilson 95% CI) from the census.
- **Modeled:** per 1,000 coding-agent tasks at the observed command mix: tool
  wall seconds, core-seconds, vCPU-hours, and USD range. Assumptions are inputs
  to the calculator, not constants.

### 3.3 Coding routing funnel (census)

1. **All shell commands** executed (denominator).
2. **Simple single-pipeline shape** (parsed simple pipeline, ≥ 2 stage rows):
   upper bound for `pj-sh -c` interception.
3. **Statically eligible** (`pj shell-eligible` rule: every row
   `Supported`/`Source`): upper bound for fusion; runtime probe may still fall
   back.
4. **Locale-eligible**: only under `LC_ALL=C` / POSIX. Non-C locale makes the
   whole pipeline fall back. Report separately; never fold into (3).
5. **Runtime-fused on replay**: measured on replay cases with real corpora.
6. **Parallel-eligible on replay**: measured on replay cases with a single
   regular NUL-free slice ≥ 8 MiB and a chunk-safe prefix or sort stage.

### 3.4 Acceptance criteria

- **AC-1 Parity:** every timed run of every case (headline, fallback, self-test)
  matches live `/bin/sh -c` stdout bytes and exit code. Any mismatch aborts the
  run. Non-zero oracle exit codes are valid and compared.
- **AC-2 Plan gate:** each arm's `--explain` runs with that arm's `--jobs` and
  asserts expected tier (`Tier 1`/`Tier 2`), `Fallback boundaries`, `Opaque
  runs`, and the `Parallel:` line (enabled, or serial with expected reason).
  Drift aborts. Headline cases must have 0 opaque runs and 0 fallback
  boundaries.
- **AC-3 Noise rule:** paired ratio per round, percentile bootstrap 95% CI
  (fixed seed). CI spanning 1.0 means "inconclusive", no speedup claim.
- **AC-4 Honest fallback:** whole, partial, profile, locale, and JIT-failure
  fallback cases get parity, plan, and overhead rows. They are excluded from
  headline speedups and enter the blended model as measured overhead.
- **AC-5 Edge self-tests:** empty input, no trailing newline, binary/NUL
  (profile fallback), non-zero exit, streamed stdin (pipe), multiple files,
  symlink input, and non-C locale (when available) pass parity and are never
  headline claims.
- **AC-6 External inputs:** corpus URL, archive SHA-256, member, sample rule,
  sample SHA-256, sample bytes, license, and attribution are pinned and
  fail-closed. Corpus data is never committed; raw slices live under
  `target/bench-suite/`.
- **AC-7 Two hosts:** Linux Docker is the primary lane; macOS local is
  secondary. Each results file records OS, arch, platform/emulation flag, CPU,
  logical cores, cgroup quota, tool versions/paths, `pj` version + SHA-256,
  commit + dirty flag, manifest SHA-256, shares, runs, warmups, load average,
  UTC timestamp. Emulated platforms are marked non-headline.
- **AC-8 Docker isolation:** pinned base digest and pinned package versions.
  Timed input lives in container-local storage (`docker cp`, no bind mount).
  Run uses `--network none`; checksums are verified inside the container.
- **AC-9 Generated report:** deterministic Markdown from result TSVs; validates
  schema; decision-first; includes method, commands, variance, raw sample
  values, licenses, limits, and "where pj does not help".
- **AC-10 Tooling gate:** helper code is a Cargo example under
  `crates/pipejoin-cli/examples/bench_suite/` (fmt, clippy `-D warnings`,
  complexity < 10, unit + negative tests). `just test` runs
  `cargo test --workspace --all-targets`.
- **AC-11 CI:** offline `just bench-suite-smoke` passes on `ubuntu-24.04` and
  `macos-15` in CI. The full run is not a CI gate. Docker smoke runs on Linux CI.
- **AC-12 TDD + atomic:** each ticket starts with a failing test, adds a
  passing one, updates its burndown row in the same commit.

### 3.5 Non-goals

- Engine, operator, IR, or CLI behavior changes.
- Live LLM A/B runs in v1 (deferred, see §11).
- Comparisons against DuckDB/Polars/Python/`rg` or database rankings.
- Cold page-cache or disk-throughput testing. Scope is warm page cache (the
  common agent state), plus cold/warm Tier 2 JIT cache.
- New command surface or new operators to make a benchmark case eligible.

---

## 4. CLI UX

```text
just bench-suite-test                  # cargo fmt/clippy + helper unit + negative tests
just bench-suite-smoke                 # offline, tiny slices, CI gate (macOS + Linux)
just bench-suite-fetch                 # verify/download pinned corpora samples (network)
just bench-suite                       # full local lane (macOS), writes results + report
just bench-suite-docker                # full Linux Docker lane (primary), writes results
just bench-suite-docker --smoke        # Linux container smoke
just bench-suite-report                # merge stored results, regenerate report
just bench-suite-census                # routing census from NL2Bash + trajectories
just bench-suite-replay                # command-mix replay -> modeled per-task savings
just bench-suite-calc                  # modeled savings calculator from stored results
```

Direct entrypoint: `./scripts/bench-suite.sh <fetch|run|smoke|docker|census|calc|report> [flags]`.
`PJ_SUITE_PJ=<path>` overrides the `pj` binary for negative tests.

User stories:

- **US-1 (maintainer):** run one command locally or in Docker and get versioned
  results plus a report.
- **US-2 (agent operator):** see measured speedups by task segment and input
  size, and see where `pj` is slower or ineligible.
- **US-3 (agent operator):** see routing share in real coding-agent traces and a
  modeled per-1,000-task time/compute/USD range with editable assumptions.
- **US-4 (skeptic):** reproduce numbers from pinned sources and raw result files,
  and see the variance and parity gates.
- **US-5 (contributor):** add a case by editing one TSV row plus a provenance
  note; no core-loop or runner code change.

---

## 5. Technical Design

### 5.1 Layout (no new crate)

```text
benchmarks/
  common.rs                 # pure std helpers shared with scripts/bench.rs
  corpora.tsv               # pinned sources, hashes, licenses, sample rules
  cases.tsv                 # workload catalog + expected plan fields
  replay_map.tsv            # pre-registered census template -> case mapping
  docker/Dockerfile         # two-stage: pinned Rust builder + pinned Ubuntu runtime
  docker/packages.lock      # exact apt package versions
  results/<run-id>/         # committed raw TSVs + meta + census/calc artifacts
  README.md                 # runbook, licenses, how to add a case
scripts/
  bench-suite.sh            # entrypoint (build example, call subcommands, fetch)
  fetch-bench-suite-corpora.sh  # curl + sha256 + extract samples (fail closed)
  bench.rs / bench.sh       # existing launch bench; rewired to benchmarks/common.rs
crates/pipejoin-cli/examples/bench_suite/
  main.rs, timing.rs, slices.rs, report.rs, census.rs, calc.rs, tests...
docs/reports/benchmark-suite.md   # generated snapshot
```

Why a Cargo example, not a new crate or standalone `rustc` file:

- It uses existing workspace deps (`pipejoin-ir`, `pipejoin-ops`,
  `pipejoin-syntax`, `pipejoin-cli`) so census classification uses the real
  parser and adapters. No duplicate shell parser.
- `libc` is already a dev-dependency of `pipejoin-cli`. `getrusage` gives
  user/system CPU and peak RSS for child processes.
- It is covered by `cargo fmt --check`, `cargo clippy --workspace --all-targets
  -- -D warnings` (complexity ceiling 9), and `cargo test --all-targets`.
- It is not part of the `pj` binary. The `pj` release artifact is unchanged.

SUPER mapping: pure parsing/slice/stats/report/calculator functions in modules;
process spawn, file I/O, and Docker live at the edge; env and data flow are
explicit; no mutable globals; `common.rs` stays total over empty/bad input.

### 5.2 Timing engine: one owner

Decision: **the helper owns timing**. `hyperfine` is rejected (reviewer
consensus): it adds a shell layer or shell-startup correction, its JSON/CSV
stats lack paired-round ratios, and it cannot do per-run parity/plan gates. The
suite records raw samples. We reuse the launch bench's helpers via
`benchmarks/common.rs` (env sanitize, exit code, median/MAD, host info, chunked
byte compare, stats). `scripts/bench.rs` includes this module; `just bench`
keeps its current output columns.

### 5.3 Arms, rounds, environment

**Arms per case × slice × cache mode:**

1. `shell`: `/bin/sh -c '<pipeline>'` (the baseline; host reference tools).
2. `pj_serial`: `pj --jobs 1 -- '<pipeline>'` (pure fusion).
3. `pj_j4`: `pj --jobs 4 -- '<pipeline>'` (fixed fair parallel quota).
4. `pj_default`: `pj -- '<pipeline>'` (what an agent gets by default).
5. Fallback/wrapper cases add `pj_sh` (`pj-sh -c '<pipeline>'` via a temp
   symlink) and env variants (`PIPEJOIN_JIT_FORCE_FAIL=1`, non-C locale).

**Environment (sanitized, pinned):**

- `LC_ALL=C`; remove `LC_CTYPE`, `LC_COLLATE`, `LC_NUMERIC`, `LANG`, `PJ_DISABLE`,
  `PIPEJOIN_JIT_FORCE_FAIL` (unless the case sets it).
- `PATH` = `PJ_SUITE_PATH` default `/usr/local/bin:/usr/bin:/bin`. Resolve and
  record every reference tool path and version (`sh`, `grep`, `cut`, `awk`,
  `sort`, `uniq`, `wc`, `head`, `tail`, `tr`, `sed`, `jq`, `gawk`, `dash`).
- `HOME`, `TMPDIR` point to a per-run temp dir; `PWD` is the run directory where
  `{file}` slices are materialized. `PIPEJOIN_CACHE_DIR` is a fresh per-run
  dir (warm mode: pre-populated once).
- stdin is `/dev/null` (headline cases read `{file}` operands). Streamed-stdin
  is a self-test case only (pipe input; compare shell vs pj).
- stdout goes to a fresh temp file (one sink for all arms). After each run:
  compare bytes to the shell reference, record byte count, then discard.
  stderr is captured only for diagnostics on failure.

**Rounds and order:**

- Warmups: `PJ_SUITE_WARMUP` default 2 (0 for cold-cache and smoke).
- Rounds: `PJ_SUITE_RUNS` default 7 (1 in smoke), odd for median.
- Each round runs all arms in a balanced rotating order (ABBA/rotations) so
  drift hits all arms equally. One paired ratio per round per arm:
  `shell_wall / arm_wall` and `shell_cpu / arm_cpu`.
- Stats: median wall, median CPU user+sys, MAD, min, max, raw sample lists;
  median paired speedup + percentile bootstrap 95% CI (4,000 resamples, fixed
  seed `0x504A_5355_4954_45`). CPU is measured via `getrusage(RUSAGE_CHILDREN)`
  delta around the child; peak RSS recorded where available.
- Load average is recorded before and after each case. A run whose load average
  exceeds `PJ_SUITE_MAX_LOAD` (default: 2 × logical CPUs, smoke exempt) is
  marked `noisy` in meta; report shows the flag.
- Claim rule: CI lower bound > 1.0 means measured speedup; CI includes 1.0
  means `inconclusive` (no claim); CI upper bound < 1.0 means `regression`.

**Plan gate:**

- Before timing a case × slice × cache mode, run for each `pj` arm:
  `pj --explain --jobs N -- '<pipeline>'` (N = 1, 4, or omitted for default)
  in the run dir with the slice present, under the same env (cache mode
  irrelevant). Parse `Stage` rows, `Tier 1 stages`, `Tier 2 stages`,
  `Opaque runs`, `Fallback boundaries`, and `Parallel:`.
- Assert exact match against the case's expected plan: tier, opaque count,
  fallback boundary count, parallel enabled/none, and serial reason. Headline
  cases assert `Opaque runs: 0` and `Fallback boundaries: 0`.
- Parallel expectations depend on actual slice bytes vs the 8 MiB threshold
  and the case's declared parallel eligibility/reason. `--jobs 1` expects
  `serial (reason=jobs=1)` where the pipeline is otherwise parallel-eligible.
- A mismatch is a hard failure with case, slice, arm, expected vs observed.

**Cache modes (Tier 2 `awk` sum):**

- `warm`: pre-populate the JIT cache once before warmups; timed runs hit cache.
- `cold`: each timed run gets a fresh empty cache dir. Parity, explain, and
  timing all see a cold cache. No warmup. Report both rows side by side.
- Tier 1 cases run warm page cache only; no JIT cache is involved.

### 5.4 Corpora, slices, and pinned samples

`benchmarks/corpora.tsv` fields:

`id | url | revision_or_etag | archive_sha256 | payload | member | extract_rule |
sample_bytes | sample_sha256 | license | attribution`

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

- Fetch script downloads with `curl -fsSL`, verifies archive SHA-256 when an
  archive is fully fetched, extracts the sample, verifies sample SHA-256, and
  writes to `target/bench-suite/corpora/<id>/`. Failure (network, missing
  member, byte size, SHA-256 mismatch) is fatal.
- Prefix samples via stream (`curl | gzip -dc | head -c`) stop at sample size.
  Expected SIGPIPE is handled; the sample SHA-256 is the gate.
- `--offline` verifies cached samples and fetches nothing.
- Sample cuts: truncate to the last `\n` at or before the target byte. If no
  `\n` exists, fail. Sample size target and SHA are recorded after the first
  verified fetch and committed in the manifest. Changes require a manifest
  update reviewed in a ticket.
- Slice targets: `xs` 16 KiB, `s` 1 MiB, `m` 16 MiB, `l` 64 MiB. Slice =
  first `min(target, sample_bytes)` bytes truncated to the last `\n`. Actual
  bytes and slice SHA-256 are recorded per run (so a 48.6 MiB Hadoop sample
  serves `l` at ~48.6 MiB; report shows actual bytes).
- Slices are materialized under `target/bench-suite/runs/<run-id>/slices/`
  (container-local `/work/slices` in Docker) and checksum-verified inside the
  container before timing.
- Licenses: Loghub CC-BY-4.0; NL2Bash data MIT; DeepSeek trajectories MIT;
  OpenSubtitles and JSONBench/ClickBench terms recorded verbatim in
  `benchmarks/README.md` at fetch time. Raw corpora and trajectory commands are
  not committed; only aggregate census rows and measured samples are committed.

### 5.5 Workload catalog (pre-registered; provenance required)

Every case row in `benchmarks/cases.tsv` has: `id`, `segment`, `corpus`,
`provenance`, `pipeline` (uses `{file}` placeholder), `claim`
(`headline`/`fallback`/`self_test`), `sizes`, `cache_mode`, `expected_tier`,
`expected_opaque`, `expected_boundaries`, `parallel_eligible`, `serial_reason`,
and `notes`. Pipeline literals (grep patterns, awk fields) are chosen at
authoring time against the real sample and recorded with hit counts in notes.
Expected plan fields are filled from a reviewed explain run and asserted
thereafter.

**Search & Extraction (headline, ~4 cases):**

| id | Corpus / size | Pipeline shape | Provenance |
| --- | --- | --- | --- |
| `search-log-count` | `loghub-hadoop` | `cat {file} \| grep -F '<literal>' \| wc -l` | DevBench CLI "Count ERROR, log"; ripgrep benchsuite literal search |
| `search-log-topk` | `loghub-openssh` | `cat {file} \| grep -F '<literal>' \| cut -d' ' -f<N> \| sort \| uniq -c \| sort -nr \| head -n 10` | DevBench/ripgrep top-K log search |
| `search-log-filter` | `loghub-bgl` | `cat {file} \| grep -Fv '<literal>' \| wc -l` (or `tr a-z A-Z \| grep -F '<LITERAL>' \| wc -l`) | uawk-bench filter/select shape; launch bench `tr+grep` |
| `search-text-rare` | `opensubtitles-en` | `cat {file} \| grep -F '<rare literal>' \| wc -l` | ripgrep benchsuite subtitles literal; DevBench rare token |

**Analysis & Aggregation (headline, ~5 cases):**

| id | Corpus / size | Pipeline shape | Provenance |
| --- | --- | --- | --- |
| `analysis-wordcount` | `loghub-hadoop` | `cat {file} \| awk '{print $<N>}' \| sort \| uniq -c \| sort -nr \| head -n 10` | uawk-bench wordcount/groupby; DevBench sort 500k lines |
| `analysis-sum` (cold + warm rows) | `loghub-openssh` (numeric field with nonzero sum) | `cat {file} \| awk '{s += $<N>} END {print s}'` | uawk-bench sum; Tier 2 Cold/Warm JIT |
| `analysis-distinct` | `loghub-openssh` | `cat {file} \| grep -F '<literal>' \| cut -d' ' -f<N> \| sort -u \| wc -l` | ClickBench Q5/Q6 COUNT(DISTINCT) shape |
| `analysis-jsonl-topk` | `jsonbench-bluesky` | `cat {file} \| jq -r '.commit.collection' \| sort \| uniq -c \| sort -nr \| head -n 10` | JSONBench + ClickBench Q9/Q13 group-by top-K shape; jq `.a.b` path |
| `analysis-jsonl-distinct` | `jsonbench-bluesky` | `cat {file} \| jq -r '.did' \| sort -u \| wc -l` | JSONBench + Q5 distinct shape |

Notes: `jq -r` cases are serial-led; their expected parallel result comes from
the reviewed explain run (no parallel prefix claim). `analysis-sum` has two
cache-mode rows (`cold` and `warm`) on one case id. Field/column indices and
literal hit counts are recorded at authoring; zero-hit patterns are rejected.

**Fallback & wrapper matrix (no speedup claim; separate table):**

| id | Path tested | Example |
| --- | --- | --- |
| `fallback-partial-flag` | partial fallback, unsupported flag | `cat {file} \| grep -i '<lit>' \| wc -l` |
| `fallback-partial-regex` | partial fallback, regex flag | `cat {file} \| grep -E '<alt>' \| wc -l` |
| `fallback-partial-jq` | partial fallback, complex `jq` | `cat {file} \| jq -r 'select(.kind == "commit") \| .did' \| wc -l` |
| `fallback-whole-compound` | whole fallback (syntax) | `cat {file} && echo done` |
| `fallback-profile-nul` | profile fallback (binary/NUL) | generated NUL-injected log + `grep`/`awk` without `-a` |
| `fallback-locale` | whole-pipeline locale fallback | headline pipeline under `LC_ALL=en_US.UTF-8` (skip row if absent) |
| `fallback-jit-fail` | Tier 2 JIT failure → host awk | `analysis-sum` with `PIPEJOIN_JIT_FORCE_FAIL=1` |
| `wrapper-overhead` | `pj-sh -c` vs `pj --` vs shell | headline case via temp `pj-sh` symlink |

**Self-test cases (runner correctness, tiny synthetic inputs):** empty file,
no trailing newline, binary/NUL profile fallback, non-zero exit pipeline,
streamed stdin (pipe), multiple files, symlink input, non-C locale. Each
asserts parity; none appears in headline tables.

### 5.6 Docker Linux lane (primary)

- `benchmarks/docker/Dockerfile`, two stages:
  - Builder: `rust:1.93.1@sha256:<pinned>` builds `pj` and `bench_suite`
    (`cargo build --release --locked -p pipejoin-cli --bins --examples`).
  - Runtime: `ubuntu:24.04@sha256:<pinned>` with pinned `gawk=<ver>` (from
    `packages.lock`), `locales` generated for `en_US.UTF-8`, coreutils/dash/
    grep/sed, and `jq` 1.7.1 installed by the existing checksum-pinned
    `scripts/install-jq.sh`. No compiler, no network tools needed at run time.
    Copies `/opt/bench/pj`, `/opt/bench/bench_suite`, and benchmark manifests.
- `scripts/bench-suite-docker.sh`:
  1. Builds the image; records image ID and base digest in meta.
  2. Creates a container (`docker create`) with `--platform` (default host
     platform; `PJ_SUITE_PLATFORM` override), `--network none`, and explicit
     CPU/memory flags (`PJ_SUITE_DOCKER_CPUS`, `PJ_SUITE_DOCKER_MEMORY`;
     defaults recorded; no silent unlimited).
  3. Copies cached corpus samples, slices, and manifests into the container via
     `docker cp` (container-local storage; no bind mounts for timed input).
  4. Starts the container: verifies sample + slice SHA-256, runs the suite or
     smoke, writes results to `/work/out`.
  5. Copies results back to `target/bench-suite/results/<host-id>/`.
- Meta records: image digest, `uname`, arch, emulated flag (host arch ≠
  platform arch), cgroup v2 `cpu.max`/`cpuset.cpus.effective`/`memory.max`,
  logical CPU count, tool versions/paths, package versions.
- CI runs `just bench-suite-docker --smoke` on `ubuntu-24.04` (native Docker);
  Rosetta/QEMU runs are marked non-headline and excluded from headline tables.
- Corpus I/O is overlayfs inside the VM. Warmup + repeated rounds hide first
  read; report states warm-page-cache scope.

### 5.7 Results schema and report

Per host/run directory:

- `meta.tsv` — key/value: `schema_version=1`, run id, host id, label (`linux-
  docker` / `macos-local`), os, kernel, arch, platform, emulated, cpu, logical
  cpus, cgroup limits, image digest/base digest, package/tool versions, `sh`
  path/version, pj version + sha256, bench_suite sha256, git commit, source
  dirty flag, manifest sha256, slice sizes/bytes/sha256, runs, warmups, max
  load, load before/after, started/finished UTC, bootstrap seed.
- `results.tsv` — one row per case × slice × cache mode × arm × host:
  `schema_version`, `case_id`, `segment`, `claim`, `corpus`, `slice_id`,
  `slice_bytes`, `slice_sha256`, `cache_mode`, `arm`, `jobs`, `runs`,
  `shell_wall_ms_median`, `wall_ms_median`, `wall_ms_mad`, `wall_samples_ms`,
  `wall_speedup_median`, `speedup_ci_low`, `speedup_ci_high`, `claim_label`
  (`faster`/`inconclusive`/`regression`), `cpu_ms_median`, `cpu_samples_ms`,
  `cpu_delta_ms_median`, `shell_cpu_ms_median`, `peak_rss_kb`, `output_bytes`,
  `exit_code`, `plan_tier`, `plan_parallel`, `plan_serial_reason`, `plan_raw`.
- `fallback.tsv` — fallback/wrapper rows with overhead and CI.
- `census.tsv`, `templates.tsv`, `per_task.tsv`, `replay.tsv`, `calc.tsv`.

`bench_suite report`:

- Validates `schema_version` and required columns; fails on missing values,
  duplicate host/case keys, or unknown segment.
- Orders hosts: Linux Docker primary, macOS local secondary; never averages
  hosts.
- Sections: (1) Bottom line (three numbers + claim labels); (2) Measured
  speedups by segment/size (serial, 4-job, default; wall + CPU; CI; plan);
  (3) Where `pj` does not help (fallback overhead, small-input inconclusive,
  regressions, non-C locale, cold JIT); (4) Coding tasks: routing census funnel
  with Wilson 95% CI, top templates, replay-modeled savings, per-1,000-task
  calculator table with assumptions; (5) Method, reproduction, sources,
  licenses, hashes, versions, limits; (6) Raw result file links.
- Determinism: same inputs → byte-identical Markdown. Golden fixture tests.

### 5.8 Coding census, replay, and savings calculator

**Census (`just bench-suite-census`, no API key):**

- Inputs: NL2Bash `all.cm` (12,607 lines, exact corpus) and the 20 pinned
  DeepSeek V4 Flash trajectories (sample snapshot, state that).
- Extract executed commands with pinned `jq` 1.7.1 from trajectory messages
  (`extra.actions[].command` or one-command code block; the exact filter is
  pinned in the helper and tested). Count each executed command once.
- Classify with the real workspace parser in-process:
  `build_pipeline(cmd, &CommandRegistry::new())` → whole fallback, stage count,
  row statuses. Categories: `compound_or_unparsed`, `single_stage`,
  `pipeline_ineligible` (≥ 2 rows, any opaque), `pipeline_static_eligible`
  (≥ 2 rows, every row Supported/Source). No file reads, no execution.
- Also count normalized templates: command-name sequence with flag shape and
  `<arg>` placeholders (e.g. `cat | grep | cut | sort | uniq | sort | head`);
  top eligible templates and top ineligible templates (roadmap signal).
- Outputs: per-source funnel (counts + proportions, Wilson 95% CI where it is a
  sample), per-task eligible counts (median/mean/min/max/IQR; n=20), template
  counts, locale reminder (`LC_ALL=C` required), wrapper reminder (`pj-sh -c`
  exact single pipeline only; `SHELL=pj-sh` needed for harness routing).
- Do not commit raw commands or trajectory files; commit aggregate census TSVs.

**Replay (`replay_map.tsv`, pre-registered before measurement):**

- Map the top eligible templates (and each census template that occurs) to a
  concrete measured case and slice size scenario: low = `xs` 16 KiB, base =
  `s` 1 MiB, high = `m` 16 MiB. Add a fused case if a frequent eligible
  template has no clean mapping; the mapping table is committed before timing.
- For each trajectory: per-task tool wall saved = Σ over eligible commands of
  measured `(shell_median − arm_median)` for the mapped case and size (arms:
  serial and 4-job); CPU saved = same for user+sys CPU. Add measured fallback
  overhead × ineligible command count as a negative term (point estimate, flag
  if its CI includes 0). Report aggregate per 1,000 tasks and ranges across
  size classes. Label **Modeled**. Live A/B is not run in v1; the report says
  so on the same line as the modeled number.

**Calculator (`bench_suite calc`, flags; defaults are illustrative inputs):**

- Inputs: results TSVs, census TSV, replay TSV; `--vcpu-hour` low/base/high
  (default 0.02 / 0.05 / 0.10 USD per vCPU-hour), `--vcpus` (2 / 4 / 8),
  `--critical-path` (0.25 / 0.5 / 1.0), `--size` (xs / s / m).
- Measured per 1,000 eligible calls: wall seconds saved
  (`Δwall_ms × 1000 / 1000`), CPU-seconds saved (`Δcpu_ms × 1000 / 1000`).
- Modeled per 1,000 coding tasks at census command mix:
  - `wall_tool_saved_s` = Σ per-task Δwall × 1000
  - `agent_wall_saved_s` = `wall_tool_saved_s × critical_path`
  - `container_vcpu_saved_s` = `wall_tool_saved_s × critical_path × vcpus`
  - `container_usd` = `container_vcpu_saved_s × vcpu_hour / 3600`
  - `shared_cpu_usd` = `cpu_saved_s × vcpu_hour / 3600` (can be negative:
    parallel `pj` may spend more CPU than serial shell for a wall win)
  - `llm_token_cost_delta` = 0 (assumption: byte-identical output; live token
    check deferred).
- Output table: low/base/high for USD and wall; explicit formula text; zero-
  eligible case gives zero; negative-CPU cases shown honestly.

**Stop rule for live A/B (deferred):** if the static-eligible share of coding
commands is below 2% (or eligible commands per task median is 0), do not spend
API budget on live agent A/B now. Publish measured + modeled evidence and
revisit when operators widen supported operators or the census improves. This
rule is checked in the generated report.

### 5.9 TDD, tests, and constants

- Pure modules tested directly in the example target: TSV parse/serialize,
  line-boundary slicing, SHA-256/file compare, env sanitization, quoting,
  plan-line parser, stats/median/MAD/bootstrap determinism, report golden,
  calculator invariants, Wilson interval, template normalization, trajectory
  extraction filter, replay mapping.
- Negative tests: fake `pj` with one-byte mismatch fails parity; fake `pj` that
  silently falls back fails the plan gate; explain drift fails; CI spanning 1.0
  marks inconclusive; corrupted corpus/slice fails closed; missing corpus fails
  before timing; malformed results schema fails report.
- Smoke: offline, tiny synthetic fixtures + self-test cases, 1 round, 0 warmup,
  both macOS and Linux CI; completes without fetching corpora.
- Performance acceptance is recorded in the final report (AC-1..AC-12), not
  asserted as hardware-independent CI thresholds. CI asserts tooling behavior
  and parity only.
- Constants: slice targets (16 KiB/1 MiB/16 MiB/64 MiB), parallel threshold
  8 MiB (engine), default rounds 7, warmups 2, bootstrap resamples 4,000, seed
  `0x504A_5355_4954_45`, CI 95%, Wilson z 1.96, illustrative prices/vCPUs/
  critical-path values listed above. All in one constants module with names.

### 5.10 Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| Corpus URL drift / partial downloads | Archive + sample SHA-256, fail closed, `--offline` mode, licenses and fetch notes |
| Microbenchmark noise / thermal drift | Interleaved balanced rounds, warmups, median + MAD + raw samples, paired bootstrap CI, inconclusive rule, load-average flag |
| Parallel vs CPU confound | Separate serial, fixed 4-job, and default arms; report CPU; price only serial/4-job, never host cores as 1 vCPU |
| Overclaiming agent savings | Measured/Modeled/Observed labels; no tokens claim; stop rule; live A/B deferred; report `where pj does not help` |
| Locale trap in agent containers | Report `LC_ALL=C` requirement prominently; measure non-C locale fallback overhead; census states policy |
| macOS vs Linux reference differences | Same-host live oracle; separate host sections; never pool hosts; emulated platforms non-headline |
| Cold JIT misread as regression | Cold and warm rows side by side; Tier 1 unaffected |
| Docker I/O noise / unpinned apt | Container-local `docker cp`, no bind mounts, pinned base digest + package versions, smoke in CI, cgroup limits recorded |
| Scope creep into live LLM runs | Non-goal in v1; stop rule; follow-up initiative only after census + sign-off |
| Complexity / lint drift in tooling | Cargo example under workspace lints, complexity < 10, unit + negative tests in `just check` |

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

| Perspective | Key findings | Disposition |
| --- | --- | --- |
| Product designer | Claims need labels; census gates scope; size sweep; cold JIT; decision-first report; cut live adapters until routing is known | Adopted: §3 claims policy, §3.3 funnel, §5.5 sizes+cold/warm, §5.7 report; live A/B deferred (§11) |
| Systems architect / EM | One timing owner; split serial/parallel; schema first; streaming parity; container-local corpora + pinned packages; per-OS support; cut scope; split tickets | Adopted: no hyperfine; 4 arms; meta/results schema v1; streaming byte compare; Docker `docker cp`; 13 tickets ≤ 3 SP; helper as linted Cargo example sharing `benchmarks/common.rs` |
| QA engineer | Edge parity self-tests; explain with arm `--jobs`; quota-capped parallel; paired order + noise CI; minimal pinned env; checksums inside container; fallback path matrix; helper negative tests; platform/emulation flags | Adopted: AC-1..AC-12, §5.3 rounds/env/gates, §5.5 fallback matrix, §5.6 checks, §5.9 negative tests |
| User intent | Segments + existing benchmarks + local/Docker + report + agent time/compute/money; watch eligibility rate, wall vs CPU, adapted labels, Docker primary | Adopted; v1 keeps coding segment via real trajectory census + replay + calculator; live LLM A/B is a gated follow-up, not a silent claim |

Unresolved user decisions: none required to start. Review can reopen the
deferred live A/B scope at sign-off.

---

## 8. Deferred (Not in v1)

- **Live agent A/B (Observed lane):** mini-SWE-agent on a pre-registered
  SWE-bench Verified/Lite slice and Terminal-Bench 2.0 data-processing tasks
  via Harbor, with `SHELL=pj-sh`, pinned model/seed/slice, paired runs, pass
  rate and token/cost telemetry. Requires API budget/keys and runs only when
  the census stop rule (§5.8) is cleared. Follow-up initiative after this one.
- **Larger corpora:** Loghub `HDFS_v1` (1.47 GB), JSONBench 10M-doc split,
  ClickBench `hits.tsv` full table.
- **Other engines:** database/Python/Polars comparisons (non-goal of Pipejoin).
- **New operators for ineligible shapes:** evidence from the census informs
  roadmap tickets; this initiative does not add operators.

---

## 9. Handoff

Next step: `/orchestrate-review design` for this document and its tickets.
After approval: `/orchestrate-execute benchmark-suite`, starting at PJ-101.
