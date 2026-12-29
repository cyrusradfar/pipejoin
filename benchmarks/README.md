# Benchmark Suite

Tooling, manifests, and runbooks for the Pipejoin agent benchmark suite. The
committed report is [`docs/reports/benchmark-suite.md`](../docs/reports/benchmark-suite.md).

## Results at a glance

The committed snapshot from 2026-12-29 is summarized in
[`docs/reports/benchmark-suite.md`](../docs/reports/benchmark-suite.md) and
exported under `benchmarks/exports/export-d3066068247a/`.

- Linux aarch64 Docker primary (native `linux/arm64`, 4 vCPU, 4 GiB, Ubuntu
  24.04 snapshot, pinned GNU tools): 115 of 132 `pj` headline rows faster, 17
  regression, 0 inconclusive (44 headline cells × 3 `pj` arms; `pj_default` 44
  rows: 40 faster, 4 regression); top speedup 3.41x (`analysis-sum`, 16 MiB,
  `pj_serial`).
- macOS arm64 local secondary (Apple M4 Max, 16 logical cores): 128 of 132 `pj`
  headline rows faster, 3 regression, 1 inconclusive (`pj_default` 44 rows: 42
  faster, 1 inconclusive, 1 regression); top speedup 36.87x (`analysis-sum`,
  64 MiB, `pj_j4`).
- Host scope: x86_64 is covered by CI parity/smoke only; this snapshot has no
  x86_64 timing lane and makes no x86_64 timing claim. Ratios are pair-medians
  (median of per-round paired shell/arm ratios), not ratios of median times.
- Coding-agent lane: 0 statically eligible commands of 722 in the pinned
  20-trajectory SWE-bench snapshot; live A/B stop rule is stop and modeled
  1,000-task savings are negative.

Raw runs, census/replay/calc aggregates, and report/export drift checks are
described under [Committed snapshot and chart guide](#committed-snapshot-and-chart-guide).

## Corpora and licenses

Pinned sources live in [`benchmarks/corpora.tsv`](corpora.tsv). Each row pins
the URL, revision/ETag, archive bytes and SHA-256 (when the full archive is
fetched), member selection, extraction rule, sample bytes, sample SHA-256,
license, and attribution. Raw corpora, samples, trajectory files, and slices
are **never committed**; they stay under `target/bench-suite/`.

| id | Source | License | Attribution |
| --- | --- | --- | --- |
| `loghub-hadoop` | Loghub `Hadoop.zip` (`*.log` members concatenated, full sample ~46.3 MiB) | CC-BY-4.0 | Loghub (`logpai/loghub`), Zenodo record 8196385: <https://zenodo.org/records/8196385> |
| `loghub-openssh` | Loghub `SSH.tar.gz` member `SSH.log` (first 64 MiB prefix) | CC-BY-4.0 | Loghub (`logpai/loghub`), Zenodo record 8196385: <https://zenodo.org/records/8196385> |
| `loghub-bgl` | Loghub `BGL.zip` member `BGL.log` (first 64 MiB prefix) | CC-BY-4.0 | Loghub (`logpai/loghub`), Zenodo record 8196385: <https://zenodo.org/records/8196385> |
| `opensubtitles-en` | OPUS OpenSubtitles v2016 mono `en.txt.gz` (first 64 MiB decoded prefix) | OPUS OpenSubtitles v2016 terms (see below) | OPUS OpenSubtitles 2016 mono en: <https://opus.nlpl.eu/legacy/OpenSubtitles-v2016.php> |
| `jsonbench-bluesky` | JSONBench/ClickBench Bluesky `file_0001.json.gz` (first 64 MiB decoded prefix) | CC-BY-NC-SA-4.0 | ClickHouse JSONBench/ClickBench `json/` directory: <https://github.com/ClickHouse/ClickBench/tree/main/json> |
| `nl2bash` | `TellinaTool/nl2bash` `data/bash/all.cm` (12,607 one-liners) | MIT data; repository GPL-3.0 | `TellinaTool/nl2bash` commit `10963c9f418e9726944ec0b67ab4bf2926c5180d`: <https://github.com/TellinaTool/nl2bash> |
| `swe-deepseek-v4-flash` | 20 `.traj.json` files (10 `no_think`, 10 `think_high`) from HuggingFace dataset | MIT | `Yi30/deepseek-v4-swebench-trajectories` revision `6c0056f70c0bc895c2b1b7ee4322942bc6e89fe0`: <https://huggingface.co/datasets/Yi30/deepseek-v4-swebench-trajectories> |

No-redistribution note: Loghub, OpenSubtitles, JSONBench/ClickBench, NL2Bash,
and the SWE-bench trajectories are third-party corpora. This repository
commits only aggregate measurements, manifests, hashes, and normalized
templates; raw samples and trajectory files are fetched locally into
`target/bench-suite/corpora/` and are not redistributed here.

License notes:

- **Loghub** (`loghub-hadoop`, `loghub-openssh`, `loghub-bgl`): CC-BY-4.0;
  attribution to Loghub / `logpai/loghub` and Zenodo record 8196385.
- **OpenSubtitles** (`opensubtitles-en`): OPUS OpenSubtitles v2016 terms
  recorded at fetch time: "IMPORTANT: If you use the OpenSubtitle corpus:
  Please, add a link to http://www.opensubtitles.org/ to your website and to
  your reports and publications produced with the data!" Cite J. Tiedemann,
  2012, *Parallel Data, Tools and Interfaces in OPUS*, LREC 2012, and P. Lison
  and J. Tiedemann, 2016, *OpenSubtitles2016: Extracting Large Parallel Corpora
  from Movie and TV Subtitles*, LREC 2016.
- **JSONBench / ClickBench** (`jsonbench-bluesky`): `json/LICENSE` is the
  Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International
  Public License (CC-BY-NC-SA-4.0). Dataset: Bluesky Jetstream NDJSON events,
  `file_0001.json.gz`, hosted on a public S3 bucket referenced by the JSONBench
  README.
- **NL2Bash** (`nl2bash`): command data under MIT; the `TellinaTool/nl2bash`
  repository is GPL-3.0.
- **DeepSeek V4 Flash SWE-bench trajectories** (`swe-deepseek-v4-flash`):
  MIT-licensed HuggingFace dataset; 20 trajectories from DeepSeek V4 Flash on
  10 SWE-bench Verified instances using the mini-SWE-agent bash-only scaffold
  (one model, one scaffold; the dataset card calls it an informal personal
  test, not official model performance). Raw trajectory files are not
  committed; only aggregate census rows and templates are committed.

## Fetching and verifying samples

```sh
just bench-suite-fetch          # build helper + fetch/verify all pinned samples
./scripts/fetch-bench-suite-corpora.sh --offline
./scripts/fetch-bench-suite-corpora.sh --manifest PATH --cache-dir DIR
```

`scripts/fetch-bench-suite-corpora.sh` downloads with `curl -fsSL`, verifies
full archives when the rule fetches one, extracts the declared member or
stream prefix, cuts at the last newline at or before the target byte, verifies
sample bytes and SHA-256, and writes
`target/bench-suite/corpora/<id>/sample`. All hashing and line-boundary cuts
use the `bench_suite` helper's pure-std SHA-256 (`hash`, `verify-sha256`,
`verify-file`, `cut-lines`); there is no `shasum`/`sha256sum` dependency.
`--offline` verifies the cache only and fetches nothing. Missing or corrupt
cache entries fail closed with a specific message.

Extraction rules in `benchmarks/corpora.tsv`:

- `zip-member:cut=<bytes>` / `zip-glob:cut=<bytes>` / `tar-gz-member:cut=<bytes>`:
  fetch and verify the full archive, check the member exists, extract it
  capped at `<bytes>`, then cut to the last newline.
- `gzip-stream-prefix:cut=<bytes>`: stream `curl | gzip -dc | head -c <bytes>`
  (expected SIGPIPE is handled), then cut to the last newline; the pinned
  ETag and sample SHA-256 gate upstream drift.
- `raw:full`: fetch and verify the raw file, then cut at the full byte size
  (the file ends with a newline).
- `files-manifest`: fetch every member listed in `member` (semicolon
  separated) from the pinned URL base; the sample is a deterministic
  `path<TAB>sha256<TAB>bytes` manifest and the raw files live in
  `target/bench-suite/corpora/<id>/files/`.

Fetcher tests use local `file://` fixtures and a fake manifest:

```sh
./scripts/test-fetch-bench-suite-corpora.sh
```

They cover checksum mismatch, missing member, byte mismatch, offline missing
cache, offline valid/corrupt cache, stream-prefix cutting, and files-manifest
verification.

## Slicing

Slices are materialized under the run directory
(`target/bench-suite/runs/<run-id>/slices/<corpus>/<slice-id>`) and verified
before timing.

- Targets: `xs` 16 KiB, `s` 1 MiB, `m` 16 MiB, `l` 64 MiB.
- A slice is the first `min(target, sample_bytes)` bytes cut at the last
  newline. Empty samples and prefixes with no newline fail closed.
- Actual slice bytes and SHA-256 are recorded per result row. The cached
  sample is verified against the pinned size and SHA-256 before slicing, and
  the slice file is verified before it is copied into the run directory.
- Helper subcommands for scripts and the Docker lane:
  - `./scripts/bench-suite.sh slice <sample> <xs|s|m|l> <out>` prints
    `<slice_id>\t<bytes>\t<sha256>`.
  - `./scripts/bench-suite.sh verify-file <path> <expected_bytes> <expected_sha256>`
    checks byte length and SHA-256 and exits non-zero on mismatch.

## Runbook

### Quick start

```sh
just bench-suite-test        # fmt, clippy, example unit/negative tests, helper selftest, fetch-tooling tests
just bench-suite-smoke       # offline smoke: 1 round, 0 warmups, synthetic fixtures only
just bench-suite-fetch       # download and verify pinned corpus samples (network)
just bench-suite             # full local lane (secondary host), raw results under target/
just bench-suite-docker      # full Linux Docker lane (primary host), raw results copied to target/
just bench-suite-docker --smoke
just bench-suite-census       # static routing census from pinned NL2Bash + SWE trajectories
just bench-suite-replay       # command-mix replay -> modeled per-task savings
just bench-suite-calc         # measured per-1,000-call + modeled per-1,000-task calculator + sensitivity
just bench-suite-export --out benchmarks/exports/<run-id>
just bench-suite-report --inputs <result dirs...> --out docs/reports/benchmark-suite.md
just bench-suite-report --check
```

`just bench-suite` and `just bench-suite-docker` write schema-valid raw tables
(`meta.tsv`, `results.tsv`, `samples.tsv`) under
`target/bench-suite/results/<run-id>/`. Fetched corpora are required for the
full lanes; run `just bench-suite-fetch` first (the Docker lane runs
`fetch-bench-suite-corpora.sh --offline` before copying samples into the
container).

Environment overrides: `PJ_SUITE_PJ` (binary path; used by negative tests),
`PJ_SUITE_PATH` (pinned tool `PATH`; overrides default
`/usr/local/bin:/usr/bin:/bin`), `PJ_SUITE_RUNS` (default 7),
`PJ_SUITE_WARMUP` (default 2), `PJ_SUITE_MAX_LOAD` (default 2 × logical CPUs),
`PJ_SUITE_RUN_ID`, `PJ_SUITE_CORPORA_DIR`, `PJ_SUITE_DOCKER_CPUS` (default 4),
`PJ_SUITE_DOCKER_MEMORY` (default 4g), `PJ_SUITE_PLATFORM` (Docker platform
override; `--platform` also works). Resolved paths and versions are recorded in
`meta.tsv`; Homebrew paths are not implicit, so install tools in the pinned
`PATH` or set `PJ_SUITE_PATH`.

### Local vs Docker lanes

- **Linux Docker lane (primary):** `scripts/bench-suite-docker.sh` builds
  `benchmarks/docker/Dockerfile`, then `docker create`s a container with
  `--platform`, `--network none`, explicit `--cpus`/`--memory`, and no bind
  mounts. Manifests and cached corpus samples are copied with `docker cp` into
  container-local storage; `docker inspect` asserts the container has no
  mounts before it starts. Corpus sample bytes/SHA-256 and slice bytes/SHA-256
  are verified inside the container before timing (fail closed). Raw results
  are copied back to `target/bench-suite/results/<run-id>/`. Native Linux
  Docker records `is_primary_host=1`, `run_kind=docker`, cgroup v2 limits,
  image digest, base digest, apt snapshot URL/date, pinned package versions,
  package-lock SHA-256, uname/arch/platform, resolved tools, `pj` version and
  SHA-256, generator SHA-256, git commit/dirty flag, and manifest SHA-256.
- **Local lane (secondary):** `just bench-suite` runs the same runner on the
  host (`is_primary_host=0`, `run_kind=local`). Local results are never pooled
  with Docker results; the report requires at least one primary host.
- **Emulated platforms:** when the Docker target platform arch differs from
  the host arch (for example `PJ_SUITE_PLATFORM=linux/amd64` on an arm64
  host), the container is marked `emulated=1`, `host_headline_eligible=0`,
  `is_primary_host=0`, and all rows are excluded with
  `exclusion_reason=emulated_platform`. `scripts/bench-suite-docker.sh
  --print-platform` prints the computed platform/emulation flag.
- The runtime image has no compiler (`gcc`, `clang`, `rustc`, `cargo`) and no
  network tools (`curl`, `wget`); `gawk` is installed as `awk` (GNU awk),
  `en_US.UTF-8` is generated, and `jq` 1.7.1 is installed by the
  checksum-pinned `scripts/install-jq.sh` in the builder stage.
- Negative Docker check: `scripts/bench-suite-docker.sh
  --test-corrupt-sample` copies a corrupted sample into the container and
  verifies the run fails closed with a sample byte/checksum mismatch before
  timing.

### Smoke

`just bench-suite-smoke` is offline, uses synthetic `generated-*` fixtures
only (edge self-tests plus whole-compound and NUL-profile fallback cases), runs
1 round with 0 warmups, and writes to `target/bench-suite/results/smoke/`.
It must pass on macOS and Linux CI and leave `git status` clean. Any parity,
plan-gate, or schema validation failure exits non-zero.

### Report and shared validated model

`./scripts/bench-suite.sh report --inputs <result dirs...> --out <path>
[--check]` (or `just bench-suite-report ...`) loads every `meta.tsv`,
`results.tsv`, and `samples.tsv` through the shared validated model, validates
each dataset, rejects duplicate `host_id`s and missing primary hosts, orders
hosts primary-first, and renders deterministic Markdown (per-host segment
tables, explicit fallback/skipped/self-test views, "where pj does not help",
host metadata, method/limits, guardrails, and relative raw links). Output never
pools hosts, slices, or cache modes and contains no dynamic timestamps. With
no `--inputs`, it uses committed directories under `benchmarks/results/`, or
else the latest `target/bench-suite/results/docker-2*` run. `--check`
regenerates in memory and fails on any drift from the committed report.

The shared validator rejects duplicate composite keys
(`run_id, host_id, case_id, slice_id, jit_cache_mode, arm`), mixed or unknown
schema versions, duplicate/unknown enums, non-finite numbers, missing metrics
for `status=ok`, skipped/failed rows without a reason, reversed or missing CI
for headline claims, `faster` with `ci_low <= 1.0` or `n < min_claim_runs`,
zero-baseline ratios without the matching blank/flag, headline claims on
fallback/self-test/emulated/noisy/dirty/modeled rows, and sample counts that
do not match `n_runs`. All-inconclusive datasets are valid and render
`no headline claim`.

### Census and replay

`just bench-suite-census` (or `./scripts/bench-suite.sh census [--out <dir>]`)
extracts commands offline from the pinned NL2Bash corpus and the 20 pinned
DeepSeek V4 Flash trajectories (via the pinned jq 1.7.1 filter under
`TRAJECTORY_JQ_FILTER` in `census.rs`), verifies the pinned sample/file hashes,
classifies commands in-process with `pipejoin_ops::build_pipeline` +
`CommandRegistry` + `pipejoin_ir::RowStatus`, and writes aggregate TSVs to
`benchmarks/results/census-<date>/`:

- `census_funnel.tsv`: per-source funnel stages (all extracted commands,
  single-pipeline shape with >= 2 stages, statically eligible) with
  `measured` evidence. NL2Bash is descriptive with no CI; the trajectory
  snapshot reports Wilson 95% binomial intervals over commands labeled as a
  snapshot interval (n=20 trajectories, 1 model, 1 scaffold), never pooled
  with NL2Bash. The `LC_ALL=C` locale envelope is recorded in notes, not as a
  count stage. Stop-rule inputs (eligible share, median eligible commands per
  task, stop/clear decision) are recorded in the snapshot notes.
- `census_templates.tsv`: normalized templates (command sequence + flag shape,
  arguments replaced by `<arg>`) with top eligible and ineligible counts.
- `census_per_task.tsv`: per-trajectory command counts and classification
  counts (instance id and mode retained).

`benchmarks/replay_map.tsv` is pre-registered and maps every eligible census
template (100% of eligible NL2Bash commands in the committed census) to a
measured case and low/base/high slices (`xs`/`s`/`m`). `just bench-suite-replay`
(or `./scripts/bench-suite.sh replay [--census DIR] [--inputs DIRS...]
[--map PATH] [--out DIR]`) re-extracts the trajectory command mix offline,
reconciles per-task counts against `census_per_task.tsv`, loads measured
headline deltas (`shell - arm`) for `pj_serial` and `pj_j4` and the measured
fallback overhead from fallback rows/samples (paired per-round
`arm - shell` deltas, median + bootstrap 95% CI), then writes
`benchmarks/results/replay-<date>/replay.tsv` and `replay_per_task.tsv`:

- `eligible_wall_saved_ms = sum(measured delta for mapped eligible commands)`;
  `fallback_wall_overhead_ms = median fallback overhead ms * ineligible command count`;
  `modeled_net_wall_saved_ms = eligible_wall_saved_ms - fallback_wall_overhead_ms`
  (same for CPU; seconds = ms / 1000). Unmapped eligible commands contribute 0
  and are reported via `mapped_coverage`; zero eligible commands get coverage
  1.0 vacuously.
- `replay.tsv` aggregates mean/median per task and per 1,000 tasks for both
  arms across low/base/high size scenarios, with traceability (`run_id`,
  `host_id`, `source_id`), `formula_version=replay_v1`,
  `evidence_class=modeled`, `outcome=not_applicable`, and the live A/B stop
  rule (stop when static-eligible share < 2.0% or median eligible commands per
  task is 0; exactly 2.0% clears when median > 0). No `observed` rows are
  produced. The fallback overhead CI-includes-zero flag is recorded per row.

### Savings calculator and report integration

`just bench-suite-calc` (or `./scripts/bench-suite.sh calc [--vcpu-hour LOW BASE HIGH]
[--vcpus LOW BASE HIGH] [--critical-path LOW BASE HIGH] [--size xs|s|m]
[--replay DIR] [--census DIR] [--inputs DIRS...] [--out DIR]`) reads raw
measured results, the latest `replay-*` and `census-*` directories, and writes
`benchmarks/results/calc-<date>/calc.tsv` and `calc_sensitivity.tsv`
(`formula_version=calc_v1`). Defaults: vCPU-hour USD `0.02/0.05/0.10`, vCPUs
`2/4/8`, critical path `0.25/0.5/1.0`, size `s` (low/base/high scenarios map
sizes `xs`, `--size`, `m`).

- Measured `per_1000_eligible_calls` rows (evidence `measured`): per
  segment × size × arm, median `(shell - arm)` delta across headline cases;
  delta ms per call numerically equals seconds saved per 1,000 calls
  (`wall_saved_s`, `cpu_saved_s`).
- Modeled `per_1000_coding_tasks` rows (evidence `modeled`, never headline):
  from replay mean net per-task savings × 1000. Formulas:
  `agent_wall_saved_s = wall_saved_s × critical_path`;
  `container_vcpu_saved_s = wall_saved_s × critical_path × vcpus`;
  `container_usd = container_vcpu_saved_s × vcpu_hour_usd / 3600`;
  `shared_cpu_usd = cpu_saved_s × vcpu_hour_usd / 3600` (may be negative);
  `llm_cost_delta_usd = 0` (byte-identical output assumption; token use
  assumed unchanged; live token check deferred; no token-cost savings
  claimed). Only `pj_serial` and `pj_j4` enter pricing; `pj_default` is
  rejected in pricing inputs. Zero eligible → zero; `critical_path=0` zeroes
  agent wall and container cost; non-finite inputs/outputs are rejected.
- Sensitivity rows give one-way low/base/high values for each lever
  (`vcpu_hour_usd`, `vcpus`, `critical_path`, `size_class`) per arm and metric
  (`container_usd`, `wall_saved_s`) with all other levers at base.

`bench_suite report` accepts optional `--census DIR`, `--calc DIR`, and `--export DIR` (defaults
to the latest matching directories under `benchmarks/results/`) and renders the
"How much does this save agents?" section: measured seconds saved per 1,000
eligible calls, snapshot static-eligible routing share with its snapshot
interval, modeled per-1,000-task table and low/base/high range, formula,
assumptions, one-way sensitivity table, and explicit Measured vs Modeled
labels. Without census/calc inputs the section shows pending placeholders.
`--check` still regenerates and fails on drift.

### Presentation export, data dictionary, and chart specs

`just bench-suite-export --out benchmarks/exports/<run-id> [--check]` (or
`./scripts/bench-suite.sh export [--inputs DIRS...] [--census DIR] [--replay DIR]
[--calc DIR] [--out DIR] [--check]`) derives every chart-ready file from the
same shared validated model and writes deterministic UTF-8 CSV (RFC 4180
quoting, LF endings, decimal dot, no dynamic timestamps):

- `observations.csv` (tidy measured metrics per run/host/case/slice/cache/arm/
  metric/statistic; skipped/failed rows explicit with blank metrics and
  `skip_reason`; zero-denominator ratios blank with flags; no non-finite
  numbers), `samples.csv` (every raw round), `coverage.csv` (expected/present/
  skipped/failed/missing), `hosts.csv` (flattened run metadata), `cases.csv`
  (case + corpus/license metadata), and `assumptions.csv` (locale, input
  profile, wrapper routing, snapshot caveat, size classes, editable calculator
  levers, token-cost invariance, pricing arms, fallback term, stop rule).
- `funnel.csv`, `templates.csv`, `per_task.csv` from census aggregates (never
  pooled; locale is an assumption, not a count stage; raw commands are never
  exported).
- `replay_per_task.csv` (modeled per-task savings), `scenarios.csv` (measured
  per-1,000-call + modeled per-1,000-task scenarios), and `sensitivity.csv`
  (one-way tornado data), all traceable to run/host/source.
- `manifest.json` (`export_schema_version`, deterministic `export_id`,
  `run_ids`, `generator_commit`, `claim_policy_version`, input/output path +
  SHA-256 + row counts + columns, schema/dictionary/charts versions; uses the
  pure-std SHA-256 helper).
- `data_dictionary.json` + `DATA_DICTIONARY.md` generated from the same CSV
  header constants: files, column dictionary (name, type, unit, allowed values,
  description), label/outcome rules, canonical ordering, precision, null/skip
  semantics, guardrails, and chart map.
- `charts.json` with 10 named chart specifications (speedup by size, arm
  comparison, wall vs CPU tradeoff, cold vs warm Tier 2, fallback overhead,
  routing funnel, template frequency, per-task views, savings tornado, where
  pj does not help) listing real files, columns, filters, encodings, notes, and
  guardrails.

Same inputs produce byte-identical outputs; shuffled input order produces the
same canonical ordering; `--check` fails on any drift from an existing export
directory. The report links the export directory (`manifest.json`,
`data_dictionary.json`, `DATA_DICTIONARY.md`, `charts.json`) under Raw inputs
when supplied with `--export` (or auto-discovered under `benchmarks/exports/`).

### Committed snapshot and chart guide

The current committed snapshot (`2026-12-29`) contains:

- Raw runs: `benchmarks/results/docker-20261229T194352Z/` (native Linux Docker
  primary host) and `benchmarks/results/local-20261229t194130/` (macOS local
  secondary host), each with `meta.tsv`, `results.tsv`, and `samples.tsv`.
- Census, replay, and calculator aggregates:
  `benchmarks/results/census-2026-12-27/` (corpus-only; unchanged by the
  v0.1.2 rerun), `benchmarks/results/replay-2026-12-29/`, and
  `benchmarks/results/calc-2026-12-29/`.
- Presentation export: `benchmarks/exports/export-d3066068247a/` with the tidy
  CSV tables, `manifest.json`, `data_dictionary.json`, `DATA_DICTIONARY.md`,
  and `charts.json`.
- Generated report: `docs/reports/benchmark-suite.md`, including the
  decision-first bottom line, per-host measured tables, fallback/self-test
  views, "where pj does not help", workloads/licenses/provenance, the
  AC-1..AC-13 acceptance checklist, method/limits, guardrails, and raw/export
  links.

Regeneration and drift checks from a clean checkout:

```sh
just bench-suite-smoke
just bench-suite-report --check
just bench-suite-export --check
```

Chart guide for designers (no prose parsing needed): open
`benchmarks/exports/export-d3066068247a/charts.json` and
`DATA_DICTIONARY.md`. Each chart spec names its CSV files, required columns,
filters, encodings, notes, and guardrails: `speedup_by_size`,
`arm_comparison`, `wall_vs_cpu_tradeoff`, `cold_vs_warm_tier2`,
`fallback_overhead`, `routing_funnel`, `template_frequency`,
`per_task_views`, `savings_tornado`, and `where_not_helped`. Labels are split
into `evidence_class` (`measured`/`modeled`/deferred `observed`) and `outcome`
(`faster`/`inconclusive`/`regression`/`baseline`/`not_applicable`); `pj_default`
is never priced; hosts and sources are never pooled; raw samples are shown as
points (`samples.csv`), not smoothed; inconclusive rows stay visible.

### Adding a case

No runner or core-loop change is needed for manifest cases:

1. Add a row to `benchmarks/cases.tsv` with columns `id`, `segment`
   (`search_extraction`, `analysis_aggregation`, `coding_tasks`, `fallback`,
   `self_test`), `corpus`, `provenance`, `pipeline` (use `{file}` for the
   materialized slice; `{file2}` is available for the synthetic
   `generated-multifile` fixture), `case_class`
   (`headline`/`fallback`/`self_test`), `sizes` (`xs,s,m,l`), `jit_cache_modes`
   (`none`, `warm`, `cold`), `env` (`KEY=VALUE;...`, e.g.
   `LC_ALL=en_US.UTF-8` or `PIPEJOIN_JIT_FORCE_FAIL=1`), and `notes`.
   Provenance must name the source artifact and adapted shape; choose literals
   and fields against the real sample, require non-empty results, and record
   hit counts/sample outputs in `notes` (zero-hit patterns are rejected).
2. Add `benchmarks/plans.tsv` rows for every `(case_id, slice_id, arm)` in
   `sizes` for the `pj` arms (`pj_serial`, `pj_j4`, `pj_default`, plus `pj_sh`
   for `id` values starting with `wrapper`). Generate them from reviewed
   `pj --explain --jobs N -- '<pipeline>'` output in a directory where the
   actual slice is present as `input` (`--jobs 1` for `pj_serial`, `--jobs 4`
   for `pj_j4`, no `--jobs` for `pj_default`/`pj_sh`). Columns:
   `expected_tier` (`Tier 1`, `Tier 2`, `mixed`, or `none` for whole
   fallback), `expected_tier1_stages`, `expected_tier2_stages`,
   `expected_opaque`, `expected_boundaries`, `expected_parallel`
   (`enabled`/`serial`), `expected_serial_reason` (for example `jobs=1`,
   `small input`, `streamed input`, `multiple files`, `fallback present`,
   `no chunk-safe leading stage or sort stage`), `expected_whole_fallback`
   (`0`/`1`), `expected_whole_detail` (prefix such as `non-C locale`, empty
   for plain compound fallback), `plan_assertion`
   (`explain` or `static_explain_runtime_fallback` for forced JIT failure,
   which asserts the static Tier 2 explain plan and skips the boundary
   assertion), `reviewed_utc`, and `notes`. Whole-fallback output has no
   `Summary:` counters and is parsed separately.
3. If the case needs a new synthetic fixture, add a `generated-*` corpus
   branch in `materialize_input` (and keep an edge self-test or fallback case
   if it exercises runner behavior). Real corpora need a pinned row in
   `benchmarks/corpora.tsv` and fetch-rule support.
4. Verify with `./scripts/bench-suite.sh run --case <id>` (or `--segment`)
   and `just bench-suite-test`; a deliberate plan edit must fail the plan
   gate.

### Claims and outcome rules

- Every row carries separate `evidence_class` (`measured`/`modeled`/deferred
  `observed`) and `outcome` (`faster`/`inconclusive`/`regression`/`baseline`/
  `not_applicable`).
- `headline_eligible = 1` only when `case_class = headline`, `status = ok`,
  host is native (not emulated), not `noisy`, source `git_dirty = 0`, and
  `evidence_class = measured`.
- `outcome = faster` only when `headline_eligible = 1`, `n_runs >= 5`,
  `ci_low > 1.0`, and `ci_low <= ci_high`; `regression` only when
  `headline_eligible = 1` and `ci_high < 1.0`; CI spanning 1.0 or
  `n < min_claim_runs` is `inconclusive`; the shell arm is `baseline`;
  fallback, self-test, skipped, modeled, and zero-baseline rows are
  `not_applicable`.
- `exclusion_reason` is non-empty whenever `headline_eligible = 0`:
  `fallback`, `self_test`, `skipped`, `failed`, `emulated_platform`,
  `noisy_run`, `dirty_source`, `modeled`, or `zero_baseline`.
- Zero/negative denominators: if the shell wall baseline is unusable, wall
  ratios and CI are blank with flag `zero_denominator` and
  `exclusion_reason = zero_baseline`; if the CPU baseline is unusable, CPU
  ratio/delta/CI are blank with flag `zero_cpu_baseline` while the wall verdict
  remains valid. Non-finite numbers never appear.
- Cold and warm JIT cache modes stay separate (`jit_cache_mode`); the default
  jobs arm is reported but never used for USD pricing (`pj_serial` and
  `pj_j4` only); hosts, sources, cases, and slices are never pooled; all-
  inconclusive datasets are valid and produce "no headline claim".
- Default runs are n=7 (smoke n=1); every raw sample is written to
  `samples.tsv`; no smoothing or significance stars; `pj` output is
  byte-identical so no token-cost savings are claimed.

### Troubleshooting

- `sample missing`, `sample byte mismatch`, or `sample checksum mismatch`:
  run `just bench-suite-fetch` (or `./scripts/fetch-bench-suite-corpora.sh
  --offline` to verify only). Fetch and slice verification fail closed; a
  corrupted cache must be removed (`target/bench-suite/corpora/<id>`) and
  re-fetched, and upstream drift requires a reviewed manifest update.
- `missing plan expectation`: add the `(case_id, slice_id, arm)` row to
  `benchmarks/plans.tsv`.
- `plan gate mismatch`: compare expected vs observed in the error message;
  re-run the reviewed `pj --explain` with the arm's `--jobs` against the same
  slice bytes and update `plans.tsv`. Never bypass the gate.
- `parity mismatch`: P0 failure; stop, fix the root cause, and do not time or
  publish the case. Diagnostics include stdout/stderr previews and exit codes.
- Non-C locale smoke row is `skipped` with `skip_reason` when `en_US.UTF-8` is
  absent; generate it (the Docker image does) to exercise the whole-fallback
  path.
- Any exit code/status failure in `bench_suite` exits non-zero with a clear
  `bench_suite: ...` message. `--offline` never touches the network.
- Docker: `--print-platform` shows the resolved platform/emulation flag;
  `--platform linux/amd64` or `PJ_SUITE_PLATFORM` overrides it; CPU/memory
  defaults are recorded in the printed image/container line and in meta.
- `report drift detected`: regenerate the report with the same inputs and
  commit it; check mode never writes files.

### CI

`.github/workflows/ci.yml` runs `just verify`, `scripts/bench.sh --smoke`,
`just bench-suite-smoke` (and asserts `git status` stays clean) on
`ubuntu-24.04` and `macos-15`, with pinned `jq` and `gawk` installed on Linux.
A separate `docker-smoke` job on `ubuntu-24.04` runs
`just bench-suite-docker --smoke` and asserts a clean tree. Full local and
Docker lanes are not CI gates; the committed report and export get `--check`
regeneration gates once the snapshot lands.
