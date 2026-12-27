# Agent Benchmark Suite Work Tickets

* **Initiative:** benchmark-suite
* **Design:** `docs/design/benchmark-suite.md`
* **Burndown:** `docs/tickets/benchmark-suite-burndown.md`
* **Date:** 2026-12-27
* **Total:** 19 tickets, 51 SP

**Global rules for every ticket**

- One ticket = one atomic commit (subject names the ticket ID and subject).
- No ticket exceeds 3 SP; split larger work.
- Gate: `just check` passes (`cargo fmt --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test --workspace --all-targets`) with
  zero warnings and zero failures. Tooling code lives in
  `crates/pipejoin-cli/examples/bench_suite/` and `benchmarks/common.rs`; it
  obeys the workspace lints, complexity ceiling < 10, no `.unwrap()`/`.expect()`
  in non-test paths, named constants, and rustdoc on public items.
- Test first: add the failing test, then implement, then re-run.
- No new Cargo crates or external dependencies. `libc` is already a
  `pipejoin-cli` dev-dependency for the example target. No production `pj`
  behavior or release artifact change. No compiler in the Docker runtime image.
- No performance claim is hardcoded in code or docs. Numbers come from a run
  and carry `evidence_class` (`measured`/`modeled`/`observed`) and `outcome`
  (`faster`/`inconclusive`/`regression`/`baseline`/`not_applicable`).
- Any stdout/exit parity mismatch against live `/bin/sh -c` is a P0 failure:
  stop, fix the root cause, do not time or publish that case.
- Data rules (design §3.1, AC-1..AC-13): composite keys include `run_id` and
  `host_id`; skips are explicit (`status=skipped`, `skip_reason`); cold/warm
  JIT rows are never merged; fallback/self-test/emulated/noisy/dirty/modeled
  rows are never headline claims; default jobs are never priced; `--check`
  drift guards must pass on committed snapshots.
- Update the burndown row (status, lint, tests, commit SHA) in the same step
  the ticket commits. Run `date '+%Y-%m-%d'` before writing dates.
- Commit explicit paths. Keep `target/` corpora and slices out of git.

---

## Phase 0 — Tooling and verification (13 SP)

### PJ-101 — Shared benchmark helpers and linted gate (2 SP)

- **Depends on:** —
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - Create `benchmarks/common.rs` (std-only; no crate or `libc` imports) with:
    pure-std SHA-256 (NIST test vectors), sanitized `Command` env builder, exit
    code mapping, median/MAD/mean helpers, host OS/CPU info, `effective_jobs`,
    chunked byte-file comparison, `escape_bytes`.
  - Rewire `scripts/bench.rs` to include it (`#[path = "../benchmarks/common.rs"]
    mod common;`). Keep `just bench`, `scripts/bench.sh --smoke`, and
    `--fixtures-only` output columns identical.
  - Change `just test` to `cargo test --workspace --all-targets`.
  - Create the Cargo example skeleton `crates/pipejoin-cli/examples/bench_suite/
    main.rs` that includes `common.rs` via
    `#[path = "../../../../benchmarks/common.rs"] mod common;` (four levels up
    from `examples/bench_suite/main.rs` to repo root) and has a `selftest`
    subcommand that calls every shared helper
    (dead-code plan: every helper is used in the non-test build; no
    `#[allow(dead_code)]`). `just check` then covers `common.rs` with fmt,
    clippy, and unit tests.
- **Acceptance:**
  - `just check` runs and passes the helper unit tests: SHA-256 NIST vectors
    (empty, `abc`, multi-block), env sanitize, exit code mapping, stats odd/even,
    byte compare (empty, binary, no trailing newline).
  - `cargo build -p pipejoin-cli --example bench_suite` is clippy-clean with no
    dead-code warnings; `just bench-suite-test` later wraps this.
  - `./scripts/bench.sh --smoke` passes; `just bench` prints the same columns
    and passes parity on all 6 launch pipelines.
- **Gate:** `just check`, `./scripts/bench.sh --smoke`.

### PJ-102 — Core suite runner, raw schemas, validation and claim rules (3 SP)

- **Depends on:** PJ-101
- **Owner:** orchestrator (systems-architect + QA review)
- **Scope:**
  - Example modules: CLI skeleton (`smoke`, `run`, `hash`/verify-sha256 backed
    by pure-std SHA-256 for fetch/slice checks), TSV parser/serializer,
    `cases.tsv` metadata schema, `plans.tsv` schema keyed `(case_id, slice_id,
    arm)`, raw schemas `meta.tsv`, `results.tsv`, `samples.tsv` (design §5.3,
    §5.7; `schema_version=1`).
  - Shared validated model foundation: composite keys including `run_id` and
    `host_id`; `status`/`skip_reason`; `evidence_class`/`outcome` derivation
    with `MIN_CLAIM_RUNS = 5`; `headline_eligible` rule (case_class=headline,
    status=ok, native host, not noisy, git_dirty=0, measured); `exclusion_reason`.
  - Runner: arms `shell` (`/bin/sh -c`), `pj_serial` (`--jobs 1`), `pj_j4`
    (`--jobs 4`), `pj_default`, optional `pj_sh`; sanitized env, `LC_ALL=C`,
    pinned `PJ_SUITE_PATH` default `/usr/local/bin:/usr/bin:/bin` with resolved
    paths/versions recorded, per-run temp HOME/TMPDIR/PWD and
    `PIPEJOIN_CACHE_DIR`, stdin null, one stdout temp sink.
  - Balanced rotating rounds (ABBA), warmups, `PJ_SUITE_RUNS` default 7
    (smoke 1), `PJ_SUITE_WARMUP` default 2 (smoke 0); per-case load before/after
    recorded in `results.tsv` plus `noisy` flag (`PJ_SUITE_MAX_LOAD` default
    2 × logical CPUs; smoke exempt).
  - Wall via `Instant`; CPU user+system via `libc::getrusage(RUSAGE_CHILDREN)`
    delta; no per-run peak RSS (lifetime-max caveat in design §5.3).
  - Parity every run: stream-compare stdout bytes + exit code against shell
    reference; equal non-zero exit passes; record `parity_ok`, `output_bytes`,
    `exit_code`. stderr diagnostic only on failure.
  - Plan gate against `plans.tsv`: run `pj --explain` with that arm's `--jobs`;
    parse stage rows, tier counts, opaque runs, fallback boundaries, `Parallel:`
    line; parse whole-fallback output separately (no `Summary:` counters).
    `--jobs 1` expects serial reason `jobs=1`. Pre-timing once per case × slice
    × JIT cache mode × arm (documented limit). `plan_assertion =
    static_explain_runtime_fallback` covers forced JIT failure: assert static
    Tier 2, record flag, never assert fallback boundaries through explain.
  - Per-round paired wall and CPU ratios; medians, MAD, min/max, raw samples;
    bootstrap 95% CI for wall ratio, CPU ratio, CPU delta (4,000 resamples,
    seed `0x504A_5355_4954_45`); outcome derivation (`faster` iff
    headline_eligible, n ≥ 5, ci_low > 1.0; `regression` iff ci_high < 1.0;
    `inconclusive` otherwise; `baseline` shell; `not_applicable` fallback/
    self-test/skipped/modeled). Cold/warm modes kept separate
    (`jit_cache_mode = none|warm|cold`).
  - Unit tests: TSV round-trip/escaping, plan parser incl whole-fallback, stats
    and bootstrap determinism, composite-key duplicate rejection, mixed schema
    versions rejected, bad-data fixture calls rejected (faster with ci_low ≤
    1.0, CI reversed/missing, n ≠ runs, n = 1 claiming faster, cold/warm merge,
    fallback/self-test/emulated/noisy/dirty headline, skipped without reason,
    missing metric with status ok), all-inconclusive data valid.
  - Minimal happy-path smoke on tiny local fixtures only; no self-test matrix,
    fake-`pj` negatives, or corpora fetch (those are PJ-103/PJ-104).
- **Acceptance:**
  - `just check` green; `just bench-suite-smoke` (minimal happy path) writes
    schema-valid `meta.tsv`, `results.tsv`, `samples.tsv` under
    `target/bench-suite/results/smoke/`.
  - Parity and plan gate pass on the happy-path fixture; bad-data tests pass.
- **Gate:** `just check`, `just bench-suite-smoke` minimal.

### PJ-103 — Runner verification: edge self-tests and negative fixtures (3 SP)

- **Depends on:** PJ-102
- **Owner:** orchestrator (QA review)
- **Scope:**
  - Complete self-test cases on tiny synthetic fixtures: empty file, no trailing
    newline, binary/NUL profile fallback, non-zero exit pipeline, streamed stdin
    (pipe), multiple files, symlink input, non-C locale (explicit skipped row
    with reason if locale absent). Each asserts parity + expected plan;
    `case_class = self_test`, never headline.
  - Fake `pj` negative tests through `PJ_SUITE_PJ`: one-byte stdout mismatch
    fails parity; exit-code-only mismatch fails parity; equal non-zero exit
    passes; silent fallback fails plan gate; explain drift fails; whole-fallback
    explain parsed without Summary counters.
  - Data-invariant negatives (all must fail before fix and pass after): smoke
    1-round row claiming `faster`; CI spanning 1.0 yields `inconclusive`;
    all-inconclusive input is valid and renders "no headline claim"; duplicate
    composite key; mixed schema versions; n=0/n=1 stats; skipped row without
    reason; fallback/self-test/emulated/noisy/dirty row marked headline;
    zero/negative/NaN/Inf denominators (`x/0`, `0/0`, zero CPU baseline) yield
    blank ratio + blank CI + `zero_denominator`/`zero_cpu_baseline` flag and no
    claim (never NaN/Inf).
  - Finalize `scripts/bench-suite.sh`, `just bench-suite-test`,
    `just bench-suite-smoke` (offline, 1 round, 0 warmup). Remove the minimal
    fixture in favor of this suite.
- **Acceptance:**
  - `just bench-suite-test` passes all unit + negative tests; negative tests
    were seen failing before their fix.
  - `just bench-suite-smoke` passes offline on macOS; leaves `git status` clean.
- **Gate:** `just check`, `just bench-suite-test`, `just bench-suite-smoke`.

### PJ-104 — Pinned corpus manifest and fetch/pin tooling (3 SP)

- **Depends on:** PJ-102
- **Owner:** orchestrator (QA review)
- **Scope:**
  - Create `benchmarks/corpora.tsv` with fields from design §5.4 and entries:
    `loghub-hadoop` (Hadoop.zip member, Zenodo 8196385, CC-BY-4.0),
    `loghub-openssh` (SSH.tar.gz member, CC-BY-4.0),
    `loghub-bgl` (BGL.zip member, sample 64 MiB, CC-BY-4.0),
    `opensubtitles-en` (stream prefix 64 MiB), `jsonbench-bluesky`
    (`file_0001.json.gz` stream prefix 64 MiB), `nl2bash`
    (`data/bash/all.cm`, MIT data), `swe-deepseek-v4-flash` (20 pinned
    `.traj.json` files, MIT). Pin revision/commit or ETag/last-modified;
    record exact archive SHA-256 + sample SHA-256 after verified fetch. All
    hashing uses the helper's pure-std SHA-256 subcommand (no `shasum`/
    `sha256sum` dependency).
  - Create `scripts/fetch-bench-suite-corpora.sh`: `curl -fsSL`, verify archive
    SHA-256 when fully fetched, extract sample with declared rule (zip member,
    tar member, gzip stream prefix), enforce byte target + line-boundary cut,
    verify sample SHA-256, write `target/bench-suite/corpora/<id>/sample`.
    `--offline` verifies cache only. Fail closed with specific messages. Handle
    expected SIGPIPE from `head -c` in stream prefixes.
  - Fetcher tests with local `file://` fixtures/fake manifest: checksum
    mismatch, missing member, byte mismatch, offline missing cache, offline
    valid cache, stream-prefix handling.
- **Acceptance:**
  - Fetch completes for all entries; `--offline` rerun passes; corrupted cached
    sample fails closed; missing sample fails before timing.
  - Raw corpora/trajectory files stay under `target/`; `git status` clean after
    fetch. No slicing or README work here (PJ-105).
- **Gate:** `just check`, fetch + offline verify.

### PJ-105 — Slice materialization and corpus docs/licenses (2 SP)

- **Depends on:** PJ-102, PJ-104
- **Owner:** orchestrator (QA + docs review)
- **Scope:**
  - Helper slice logic: targets `xs` 16 KiB, `s` 1 MiB, `m` 16 MiB, `l` 64 MiB;
    first `min(target, sample_bytes)` bytes cut at the last `\n`; record actual
    bytes + SHA-256; reject a prefix with no newline; materialize under the run
    dir; verify sample + slice SHA-256 before timing (pure-std SHA). Helper
    subcommands for slice + verify so Docker can reuse them.
  - Unit tests: line boundary, clip to sample length, empty sample, no-newline
    failure, slice SHA stability.
  - Write corpus section of `benchmarks/README.md`: sources, licenses,
    attribution, sample rules, no-redistribution note, fetch + `--offline`
    usage. Add `just bench-suite-fetch` recipe.
- **Acceptance:**
  - Slice tests pass; checksum mismatch fails closed.
  - `just bench-suite-fetch` works; all Markdown links resolve; `git status`
    clean after fetch; `just check`.
- **Gate:** `just check`, `just bench-suite-test`.

---

## Phase 1 — Local measured data lanes (10 SP)

### PJ-106 — Search & Extraction headline cases (3 SP)

- **Depends on:** PJ-102, PJ-105
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add the 4 search cases from design §5.5 to `benchmarks/cases.tsv`:
    `search-log-count` (Loghub Hadoop), `search-log-topk` (Loghub OpenSSH),
    `search-log-filter` (Loghub BGL), `search-text-rare` (OpenSubtitles). All
    pipelines stay inside v0.1 surface.
  - Choose literals/fields against real samples; require non-empty results;
    record hit counts/sample outputs and provenance notes (DevBench, ripgrep
    benchsuite, uawk-bench shapes).
  - Fill `benchmarks/plans.tsv` for every case × slice × arm from reviewed
    `--explain` output (tier, stage counts, opaque 0, boundaries 0, parallel
    line or serial reason); lock them.
  - Add `--segment` filter to runner; run all 4 search cases × available slices
    (`xs`, `s`, `m`, `l`) × 4 arms.
- **Acceptance:**
  - Full search run passes parity every run and plans gate every arm/slice;
    headline rows are `outcome` faster/inconclusive/regression correctly
    derived; no plan drift.
  - Raw `results.tsv` + `samples.tsv` rows exist for 4 cases × 4 slices × 4
    arms with slice bytes and SHA-256.
  - Deliberate plan edit fails the gate (test).
- **Gate:** `just check`, full search run.

### PJ-107 — Analysis & Aggregation Tier 1 cases (3 SP)

- **Depends on:** PJ-102, PJ-105
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add 4 Tier 1 analysis cases from design §5.5: `analysis-wordcount`
    (Loghub Hadoop), `analysis-distinct` (Loghub OpenSSH),
    `analysis-jsonl-topk` and `analysis-jsonl-distinct` (JSONBench Bluesky).
  - Choose fields/paths against real samples (`.commit.collection`, `.did`);
    require non-empty results; record hit counts/provenance (uawk-bench,
    ClickBench query shapes, DevBench, JSONBench).
  - Fill/lock `plans.tsv` for every case × slice × arm. `jq -r`-led cases use
    the serial/parallel plan observed in the reviewed explain run.
- **Acceptance:**
  - Full Tier 1 analysis run passes parity + plans gate for every run, arm, and
    size.
  - Raw rows for 4 cases × 4 slices × 4 arms; slice hashes recorded.
- **Gate:** `just check`, full Tier 1 analysis run.

### PJ-108 — Tier 2 `awk` sum and cold/warm JIT cache mode (2 SP)

- **Depends on:** PJ-107, PJ-102
- **Owner:** orchestrator (QA review)
- **Scope:**
  - Add `analysis-sum` case: `cat {file} | awk '{s += $<N>} END {print s}'`
    on Loghub OpenSSH; choose a numeric field with nonzero sum against the
    real sample; record provenance (uawk-bench sum).
  - Add `jit_cache_mode` support (`none|warm|cold`): `warm` pre-populates
    `PIPEJOIN_CACHE_DIR` once before warmups/rounds; `cold` uses a fresh empty
    cache dir per timed run and no warmup (includes compile + cache write).
  - Fill `plans.tsv` for `analysis-sum` (Tier 2: `Tier 2 stages: 1`, 0 opaque,
    0 boundaries, per-size/arm parallel line).
  - Tests: cold run sees empty cache; warm run sees populated cache; cold has
    no warmup; parity + expected plan for both; cold/warm rows carry different
    `jit_cache_mode` and are never merged.
- **Acceptance:**
  - `analysis-sum` produces cold and warm raw rows for all slices × arms;
    parity + plans gate pass.
  - Tier 2 explain assertions pass; cache-mode tests pass.
- **Gate:** `just check`, full `analysis-sum` run.

### PJ-109 — Fallback matrix and wrapper overhead (2 SP)

- **Depends on:** PJ-102, PJ-105, PJ-108
- **Owner:** orchestrator (QA review)
- **Scope:**
  - Add fallback/wrapper cases from design §5.5 to `cases.tsv` and `plans.tsv`
    with `case_class = fallback`: partial flag (`grep -i`), partial regex
    (`grep -E`), complex `jq`, whole compound fallback, profile fallback
    (NUL-injected generated log), non-C locale (`LC_ALL=en_US.UTF-8`; explicit
    skipped row with `skip_reason` if locale absent), Tier 2 JIT failure
    (`PIPEJOIN_JIT_FORCE_FAIL=1`), wrapper overhead (`pj-sh -c` via temp symlink
    vs `pj --` vs shell; `pj_sh` arm).
  - Write all fallback/wrapper rows into `results.tsv` with
    `case_class = fallback` (no separate `fallback.tsv`), `outcome =
    not_applicable`, `headline_eligible = 0`, `exclusion_reason = fallback`.
    Skipped locale row uses `status = skipped`, blank metrics, `skip_reason`.
  - Assert expected plans: opaque/boundaries > 0 for partial/whole/profile,
    whole-fallback parser for compound/locale, static Tier 2 explain for JIT
    failure with runtime flag `forced_jit_fallback` (no fallback-boundary
    assertion). Parity every run.
  - Tests: fallback rows never headline; skipped row preserved; JIT-fail plan
    uses static explain; wrapper parity; duplicate key check.
- **Acceptance:**
  - Fallback/wrapper run passes parity + expected plans; rows in `results.tsv`
    with correct classes/flags; skipped locale row explicit; tests pass.
- **Gate:** `just check`, fallback run.

---

## Phase 2 — Docker, report, CI (11 SP)

### PJ-110 — Docker image, pinned toolchain, offline smoke (3 SP)

- **Depends on:** PJ-102, PJ-103
- **Owner:** orchestrator (systems-architect + QA review)
- **Scope:**
  - `benchmarks/docker/Dockerfile` two stages:
    - Builder: pinned `rust:1.93.1@sha256:<digest>` builds `pj` and
      `bench_suite` example `--locked`.
    - Runtime: pinned `ubuntu:24.04@sha256:<digest>` with apt sources pointing
      at a pinned Ubuntu snapshot repository URL/date in
      `benchmarks/docker/packages.lock`; exact apt versions for `gawk`,
      `locales` (generate `en_US.UTF-8`), base shell/core tools; `jq` 1.7.1 via
      checksum-pinned `scripts/install-jq.sh`; copies `/opt/bench/pj`,
      `/opt/bench/bench_suite`, manifests. No compiler in runtime.
  - `.dockerignore` (exclude target, corpora, .git). `scripts/bench-suite-docker.sh`
    image build + `docker run --platform <host> --network none` smoke using
    synthetic fixtures only (no corpora, no bind mounts). Record image ID/base
    digest. Add `just bench-suite-docker --smoke`. Do NOT add CI job here
    (PJ-113 owns Docker CI).
  - Tests/checks: runtime image has no gcc/clang/rustc; pinned package versions
    and snapshot URL present; `--network none` smoke passes locally on Docker
    28.1.1 `linux/arm64`; non-native platform handled (basic emulated flag).
- **Acceptance:**
  - `just bench-suite-docker --smoke` passes offline inside the container;
    packages/snapshot pinned; no compiler runtime; no bind mount; `just check`.
- **Gate:** `just check`, `just bench-suite-docker --smoke`.

### PJ-111 — Docker full runner: container-local data, checksums, metadata (3 SP)

- **Depends on:** PJ-110, PJ-105, PJ-106, PJ-107, PJ-108, PJ-109
- **Owner:** orchestrator (systems-architect + QA review)
- **Scope:**
  - Extend script: `docker create` with `--platform`, `--network none`,
    explicit CPU/memory flags (`PJ_SUITE_DOCKER_CPUS`, `PJ_SUITE_DOCKER_MEMORY`;
    recorded; cgroup v2); `docker cp` corpus samples, slices, manifests into
    the container (container-local; no bind mounts); helper verifies sample +
    slice SHA inside container before timing; run full suite; copy raw results
    out; remove container safely.
  - Meta complete (AC-7/AC-8): image/base digest, apt snapshot URL + date,
    package versions + lock SHA, uname/arch/platform, emulated flag, cgroup v2
    `cpu.max`/`cpuset.cpus.effective`/`memory.max`, logical CPUs, resolved tool
    paths/versions, pinned PATH, pj version + SHA, generator SHA, git commit +
    dirty flag, manifest SHA, shares, starts, runs, warmups, UTC timestamps.
    Emulated platform → `host_headline_eligible=0`,
    `exclusion_reason=emulated_platform`. Dirty source excluded from headline.
  - Tests/checks: corrupt sample inside container fails closed before timing;
    script assertion that no bind mount is used for timed input; meta
    completeness test; `--platform` override recorded.
- **Acceptance:**
  - Full Docker run passes parity + plans gate on all fetched cases; checksums
    verified inside; meta fields complete; emulated/dirty excluded from
    headline; corrupt sample fails closed.
- **Gate:** `just check`, full Docker run.

### PJ-112 — Shared validated model and multi-host Markdown report v1 (3 SP)

- **Depends on:** PJ-106, PJ-107, PJ-108, PJ-109
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Shared validated model modules (`model.rs`, `validate.rs`) consumed by
    report, export, calc, census validation: schema validation, composite-key
    duplicate rejection (run+host+case+slice+cache+arm; export adds
    metric+statistic), mixed schema version rejection, status/skip rules,
    derived `headline_eligible`/`outcome`, headline invariance checks, all-
    inconclusive allowed ("no headline claim"), host ordering primary first,
    never pooled.
  - `bench_suite report --inputs <result dirs...> --out <path> [--check]` +
    `just bench-suite-report`: Markdown with Bottom line (labels +
    placeholders pending census/calc), measured tables per host/segment/size
    (serial/4-job/default; wall+CPU+CI+MAD+n; plan; outcome; flags), fallback
    rows view (`case_class=fallback`, skips explicit), "where pj does not
    help", method/versions/hashes/limits, raw links. Guardrail notes (n=7 raw,
    no smooth density/significance stars, cold JIT separate, default jobs
    host-specific). Deterministic output; `--check` fails on drift.
  - Tests: golden fixture report; bad-data fixtures (faster with ci_low ≤ 1.0,
    reversed/missing CI, n mismatch, duplicate composite key, mixed schemas,
    fallback/self-test/emulated/noisy/dirty headline rejected, default arm
    pricing not applicable, skipped vs missing, non-finite/zero-denominator
    ratios rejected or blanked, missing primary host fails merge, duplicate
    host_id fails); host order/no pooling; `--check` detects drift.
- **Acceptance:**
  - Golden and validation tests pass; `just bench-suite-report` deterministic;
    `--check` catches drift.
- **Gate:** `just check`, `just bench-suite-report`.

### PJ-113 — CI smoke, recipes, runbook v1 (2 SP)

- **Depends on:** PJ-103, PJ-110, PJ-112
- **Owner:** orchestrator
- **Scope:**
  - CI (`.github/workflows/ci.yml`): `just check` (all-targets example tests),
    install pinned jq + gawk on Linux, run `just bench-suite-smoke` on
    `ubuntu-24.04` and `macos-15`, and the Docker smoke job on `ubuntu-24.04`
    (only ticket owning Docker CI).
  - Add/verify justfile recipes: `bench-suite-test`, `bench-suite-smoke`,
    `bench-suite-fetch`, `bench-suite`, `bench-suite-docker`,
    `bench-suite-report` (census/replay/calc/export recipes land later).
  - `benchmarks/README.md` runbook v1: quick start, fetch/offline, local vs
    Docker, smoke, report, corpus licenses, adding a case + `plans.tsv`,
    claims/outcome rules, troubleshooting. Link from `README.md` Benchmarks and
    `docs/benchmarks.md`; update `AGENTS.md` toolchain recipes/current state.
- **Acceptance:**
  - CI green on `ubuntu-24.04` and `macos-15`; smoke leaves git clean; Docker
    smoke job green; all links resolve; `just --list` shows recipes; existing
    `just bench`, `just demo`, `just verify` unchanged/green.
- **Gate:** `just check`, CI, local `just verify`.

---

## Phase 3 — Coding-agent evidence (9 SP)

### PJ-114 — Static routing census from pinned sources (3 SP)

- **Depends on:** PJ-102, PJ-104
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add `bench_suite census` and `just bench-suite-census`.
  - Extract commands: NL2Bash `all.cm` lines (trim, skip blanks); pinned
    DeepSeek V4 Flash trajectories via pinned jq 1.7.1 filter (pinned in code
    + tests; each executed command once; instance id retained; run offline
    after fetch).
  - Classify in-process with `pipejoin_ops::build_pipeline` +
    `CommandRegistry` + `pipejoin_ir::RowStatus` (exact import; no execution,
    no file reads): `compound_or_unparsed`, `single_stage`,
    `pipeline_ineligible` (simple, ≥ 2 rows, any opaque),
    `pipeline_static_eligible` (simple, ≥ 2 rows, all rows Supported/Source).
  - Normalize templates (command sequence + flag shape; args → `<arg>`); count
    top eligible + ineligible templates.
  - Raw outputs under `benchmarks/results/census-<date>/`: `census_funnel.tsv`
    (source_id, lane, stage_order, stage_id, stage_label, numerator,
    denominator, proportion, ci_low, ci_high, ci_method, n_tasks,
    evidence_class, notes), `census_templates.tsv`, `census_per_task.tsv`.
    NL2Bash = descriptive (no CI); snapshot = Wilson 95% binomial interval
    labeled snapshot; never pooled; locale requirement kept separate in
    notes/assumptions, not a count stage. Record revisions/hashes, n=20/one
    model/one scaffold caveat. Do not commit raw commands/trajectory files.
  - Tests: trajectory extraction filter, classification categories, template
    normalization, Wilson CI edges (n=0, n=1, known value), no pooling, input
    hash checks. Emit stop-rule inputs (eligible share, median eligible/task).
- **Acceptance:**
  - `just bench-suite-census` deterministic from pinned artifacts; full funnel
    stages present; locale caveat present; tests pass; raw commands stay under
    `target/`.
- **Gate:** `just check`, `just bench-suite-test`, census run.

### PJ-115 — Coding command-mix replay and modeled savings (3 SP)

- **Depends on:** PJ-106, PJ-107, PJ-108, PJ-109, PJ-114
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add `bench_suite replay` and `just bench-suite-replay`.
  - Create `benchmarks/replay_map.tsv` pre-registered (before measuring/
    computing): maps eligible census templates (all, or threshold covering
    ≥ 95% of eligible commands) to measured cases and size classes (xs low,
    s base, m high). Add a fused case first if a frequent eligible template has
    no clean case; commit map before savings.
  - For each trajectory: sum per-command measured Δwall (serial + 4-job) and
    ΔCPU from mapped case/slice; add measured fallback overhead × ineligible
    command count as a negative term (flag when CI includes 0); aggregate
    mean/median per task and per 1,000 tasks with low/base/high size range;
    record mapped coverage. Raw outputs `replay.tsv`, `replay_per_task.tsv`
    with `run_id`, `host_id`, `source_id` traceability columns,
    `evidence_class = modeled`, `outcome = not_applicable`, formula_version;
    no `observed`.
  - Stop rule: stop live A/B when static-eligible share < 2.0% OR median
    eligible commands/task = 0; exactly 2.0% clears if median > 0. Boundary
    tests 1.99% stops, 2.0% clears, median 0 stops. Record outcome line.
  - Tests: synthetic census + results known values; zero/one eligible; empty
    trajectories; partial mapping coverage; fallback sign/CI includes 0;
    stop-rule boundary; recomputation.
- **Acceptance:**
  - `just bench-suite-replay` reproducible; every row modeled, never headline;
    mapping table committed and covers stated share; stop-rule tests pass.
- **Gate:** `just check`, `just bench-suite-test`, replay run.

### PJ-116 — Savings calculator, sensitivity, report integration (3 SP)

- **Depends on:** PJ-112, PJ-115
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add `bench_suite calc` and `just bench-suite-calc` with flags:
    `--vcpu-hour` low/base/high (defaults 0.02 / 0.05 / 0.10 USD),
    `--vcpus` (2 / 4 / 8), `--critical-path` (0.25 / 0.5 / 1.0), `--size`
    (xs / s / m).
  - Write `calc.tsv` (long: per_1000_eligible_calls measured rows + per_1000_
    coding_tasks modeled scenario rows with `run_id`, `host_id`, `source_id`,
    assumption columns, metric, value, unit, evidence_class, formula_version,
    coverage) and `calc_sensitivity.tsv` (one-way low/base/high per lever
    `vcpu_hour_usd`, `vcpus`, `critical_path`, `size_class` for tornado charts,
    with `run_id`, `host_id`, `source_id`). Metrics:
    wall_saved_s, cpu_saved_s, agent_wall_saved_s, container_vcpu_saved_s,
    container_usd, shared_cpu_usd (may be negative), llm_cost_delta_usd = 0
    with byte-identical assumption note.
  - Pricing uses serial/4-job arms only; reject `pj_default` in pricing
    inputs (test). Zero eligible → zero; critical_path 0 → zero wall/cost;
    negative CPU allowed; zero/negative/equal wall or CPU baseline deltas
    produce finite values (or zero); never NaN/Inf; recompute from raw/replay
    in tests; known hand-computed example.
  - Integrate into `bench_suite report`: "How much does this save agents?"
    section with the three headline numbers (measured seconds saved per 1,000
    eligible calls; snapshot routing share; modeled range per 1,000 tasks),
    formula, assumptions, sensitivity table, Measured vs Modeled labels.
- **Acceptance:**
  - `just bench-suite-calc` + report regeneration deterministic; tests cover
    all formulas/branches/reconciliation; no token savings claim.
- **Gate:** `just check`, `just bench-suite-test`, calc + report regeneration.

---

## Phase 4 — Presentation export (3 SP)

### PJ-117 — Presentation dataset export, data dictionary, chart specs (3 SP)

- **Depends on:** PJ-112, PJ-114, PJ-115, PJ-116
- **Owner:** orchestrator (product + systems-architect + QA review)
- **Scope:**
  - Add `bench_suite export --inputs <result dirs...> --out
    benchmarks/exports/<run-id>/ [--check]` and `just bench-suite-export`.
    Derives everything from the shared validated model; same inputs →
    byte-identical output; shuffled input order → same canonical ordering; no
    dynamic timestamps; UTF-8 CSV RFC 4180; pure-std SHA-256 for manifest.
  - Emit all files from design §5.8: `observations.csv`, `samples.csv`,
    `coverage.csv`, `hosts.csv`, `cases.csv`, `assumptions.csv`, `funnel.csv`,
    `templates.csv`, `per_task.csv`, `replay_per_task.csv`, `scenarios.csv`,
    `sensitivity.csv`, `manifest.json` (inputs/outputs with SHA-256, rows,
    columns), `data_dictionary.json`, `DATA_DICTIONARY.md` (column dictionary,
    units, allowed values, null/skip rules, precisions, guardrails, chart map),
    `charts.json` (named chart specs with files/filters/encodings validated
    against actual export columns; chart map in design §5.8).
  - Data rules: `case_class`, `headline_eligible`, `exclusion_reason`,
    `evidence_class`/`outcome`, `jit_cache_mode`, status/skip rows included
    explicitly; no pooled hosts/sources; default jobs never priced; modeled
    rows never headline; no raw commands/corpus contents.
  - Tests: golden fixture export; every dictionary column matches CSV header;
    every `charts.json` file/column exists; manifest hashes verify; shuffled
    input deterministic; reconciliation (export totals vs raw results/report,
    funnel sums, replay sums, calc recompute); all-inconclusive dataset valid;
    skipped locale row present in coverage/observations; zero-denominator rows
    export blank value/CI + flag (no NaN/Inf); missing-primary-host export
    fails; duplicate host id fails; `--check` catches drift; report links
    export directory.
- **Acceptance:**
  - Golden + schema/dictionary/chart consistency/reconciliation tests pass;
    `just bench-suite-export` deterministic; `--check` fails on drift; a
    designer can build the chart map from exports without prose parsing.
- **Gate:** `just check`, `just bench-suite-test`, `just bench-suite-export`.

---

## Phase 5 — Snapshot and closeout (5 SP)

### PJ-118 — Full runs and committed raw/presentation snapshot (3 SP)

- **Depends on:** PJ-101..PJ-117 (needs PJ-111, PJ-113, PJ-116, PJ-117)
- **Owner:** orchestrator (QA review)
- **Scope:**
  - Fetch verified corpora; run full suite on Linux Docker (primary) and macOS
    local (secondary) with default runs/warmups; run census, replay, calc,
    report, export.
  - Commit raw results under `benchmarks/results/<run-id>/` (meta, results,
    samples, census/replay/calc TSVs) and presentation export under
    `benchmarks/exports/<run-id>/` plus `docs/reports/benchmark-suite.md` (no
    corpora, no raw trajectory commands, no slices). Verify `report --check`
    and `export --check` regenerate byte-identically from committed inputs.
  - Verify every manifest input/output hash; raw sample rows reconcile with
    aggregates; all-inconclusive/inconclusive flags present honestly.
- **Acceptance:**
  - Snapshot artifacts committed; `--check` passes; manifest hashes verify;
    `git status` clean; no corpus or raw trajectory data committed.
- **Gate:** `just check`, `just verify`, full runs, regeneration diff empty.

### PJ-119 — Report audit, AC verification, docs closeout, burndown (2 SP)

- **Depends on:** PJ-118
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Audit report + exports against raw data: `evidence_class`/`outcome`
    labels, host separation, serial vs 4-job vs default arms, CPU CI, cold vs
    warm JIT, fallback/skip rows, "where pj does not help", snapshot n=20
    language, assumptions, licenses, limits. Check AC-1..AC-13 and record the
    checklist in the report.
  - Verify presentation readiness: `DATA_DICTIONARY.md`, `charts.json` chart
    map, `manifest.json`; test every chart spec's files/columns; confirm
    guardrails present (no pooling, no default pricing, n=7 raw points, no
    significance stars, inconclusive handling, modeled styling).
  - Update docs: README Benchmarks, `docs/benchmarks.md`, `benchmarks/README.md`
    full runbook (census, replay, calc, export, column dictionary + chart
    guide), `AGENTS.md` current state/recipes, CHANGELOG if applicable; verify
    links/repro commands exactly. Close burndown (all Done + SHAs).
- **Acceptance:**
  - AC-1..AC-13 met and recorded; docs links valid; `just check`, `just
    verify`, `just bench-suite-smoke`, `report --check`, `export --check` pass;
    burndown complete.
- **Gate:** `just check`, `just verify`, report/export `--check`, docs checks.
