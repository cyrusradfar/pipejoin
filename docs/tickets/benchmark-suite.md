# Agent Benchmark Suite Work Tickets

* **Initiative:** benchmark-suite
* **Design:** `docs/design/benchmark-suite.md`
* **Burndown:** `docs/tickets/benchmark-suite-burndown.md`
* **Date:** 2026-12-27
* **Total:** 13 tickets, 35 SP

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
  behavior or release artifact change.
- No performance claim is hardcoded in code or docs. Numbers come from a run
  and are labeled Measured, Modeled, or Observed (design §3.1).
- Any stdout/exit parity mismatch against live `/bin/sh -c` is a P0 failure:
  stop, fix the root cause, do not time or publish that case.
- Update the burndown row (status, lint, tests, commit SHA) in the same step
  the ticket commits. Run `date '+%Y-%m-%d'` before writing dates.
- Commit explicit paths. Keep `target/` corpora and slices out of git.

---

## Phase 0 — Foundations and measured lanes (23 SP)

### PJ-101 — Shared benchmark helper module (2 SP)

- **Depends on:** —
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - Create `benchmarks/common.rs` with pure, std-only helpers shared by
    `scripts/bench.rs` and the new suite: sanitized `Command` env builder, exit
    code mapping, median/MAD/mean helpers, host OS/CPU info, `effective_jobs`,
    chunked byte-file comparison, and `escape_bytes`.
  - Rewire `scripts/bench.rs` to include it (`#[path = "../benchmarks/common.rs"]
    mod common;`). Move no behavior change into the rewrite; keep `just bench`,
    `scripts/bench.sh --smoke`, and `--fixtures-only` output columns identical.
  - Add unit tests for the shared helpers (empty files, missing trailing
    newline, binary bytes, exit code spill, stats on odd/even sample counts).
- **Acceptance:**
  - `just check` passes; shared-helper tests pass.
  - `./scripts/bench.sh --smoke` passes; `just bench` prints the same columns
    and passes parity on all 6 launch pipelines.
  - No duplicated env-sanitize or parity helper remains in `scripts/bench.rs`.
- **Gate:** `just check`, `./scripts/bench.sh --smoke`, helper unit tests.

### PJ-102 — Suite driver, schemas, timing rigor, smoke lane (3 SP)

- **Depends on:** PJ-101
- **Owner:** orchestrator (QA + systems-architect review)
- **Scope:**
  - Add Cargo example target `crates/pipejoin-cli/examples/bench_suite/`
    (main + modules) and `scripts/bench-suite.sh` with `smoke` and `run`
    subcommands. Add `just` recipes `bench-suite-test`, `bench-suite-smoke`.
    Change `just test` to `cargo test --workspace --all-targets`.
  - Define `benchmarks/cases.tsv` schema v1 (design §5.5) and results schema v1
    (`meta.tsv`, `results.tsv`, design §5.7) with a `schema_version` column and
    strict validation.
  - Implement the arm runner for smoke cases: `shell` (`/bin/sh -c`),
    `pj_serial` (`pj --jobs 1 --`), `pj_j4` (`pj --jobs 4 --`), `pj_default`
    (`pj --`). Sanitized env, `LC_ALL=C`, pinned PATH, per-run temp dir and JIT
    cache dir, stdin null, one stdout sink, raw sample storage, interleaved
    balanced round order (ABBA rotations), warmups, `PJ_SUITE_RUNS` (default
    7; smoke 1), `PJ_SUITE_WARMUP` (default 2; smoke 0), load average before
    and after.
  - Measure wall time (`Instant`) and CPU user+system (`libc::getrusage`,
    `RUSAGE_CHILDREN` delta), peak RSS when available, output byte count, exit
    code. Compare stdout bytes + exit code against the shell reference on every
    run (temp files, streaming compare).
  - Plan gate: run `pj --explain` with the arm's `--jobs`; parse stage rows,
    `Tier 1 stages`, `Tier 2 stages`, `Opaque runs`, `Fallback boundaries`, and
    `Parallel:`; compare with expected plan for the case and slice bytes
    (8 MiB threshold; serial reason). Hard-fail on drift.
  - Paired ratio per round, median paired speedup, percentile bootstrap 95% CI
    (fixed seed), claim label `faster` / `inconclusive` / `regression`.
  - Self-test cases on synthetic fixtures under `target/bench-suite/`:
    empty input, no trailing newline, binary/NUL profile fallback, non-zero exit
    pipeline, streamed stdin (pipe), multiple files, symlink input, non-C
    locale (skipped row if locale absent). Each asserts parity and expected
    plan; none is a headline claim.
- **Acceptance:**
  - `just bench-suite-test` passes: unit tests for TSV round-trip, slice env
    sanitize, plan-line parser, stats/bootstrap determinism, and negative tests:
    fake `pj` with a one-byte mismatch fails parity with a clear diagnostic;
    fake `pj` with silent fallback fails the plan gate; explain drift fails;
    CI spanning 1.0 yields `inconclusive`.
  - `just bench-suite-smoke` passes offline on macOS (and on Linux when run
    later in CI/Docker) with 1 round and 0 warmups.
  - Results TSV + meta TSV are written under `target/bench-suite/results/smoke/`.
- **Gate:** `just check`, `just bench-suite-test`, `just bench-suite-smoke`.

### PJ-103 — Pinned corpora manifest, fetch, and slices (3 SP)

- **Depends on:** PJ-102
- **Owner:** orchestrator (QA review)
- **Scope:**
  - Create `benchmarks/corpora.tsv` with all fields in design §5.4 and entries:
    `loghub-hadoop` (`Hadoop.zip` member, Zenodo 8196385, CC-BY-4.0),
    `loghub-openssh` (`SSH.tar.gz` member, Zenodo 8196385, CC-BY-4.0),
    `loghub-bgl` (`BGL.zip` member, sample 64 MiB, CC-BY-4.0),
    `opensubtitles-en` (stream prefix 64 MiB), `jsonbench-bluesky`
    (`file_0001.json.gz` stream prefix 64 MiB), `nl2bash`
    (`data/bash/all.cm`, MIT data), `swe-deepseek-v4-flash` (20 pinned
    `.traj.json` files, MIT). Pin commit/revision or object ETag/last-modified
    as available; record exact archive SHA-256 and sample SHA-256 after a
    verified fetch.
  - Create `scripts/fetch-bench-suite-corpora.sh`: download with `curl -fsSL`,
    verify archive SHA-256 when fully fetched, extract sample with the declared
    rule (zip member, tar member, gzip stream prefix), enforce byte target and
    line-boundary cut, verify sample SHA-256, write to
    `target/bench-suite/corpora/<id>/`. `--offline` verifies cache only. Fail
    closed with a specific message. Handle expected SIGPIPE from `head -c` on
    stream prefixes.
  - Implement slice materialization in the suite helper: prefix targets `xs`
    16 KiB, `s` 1 MiB, `m` 16 MiB, `l` 64 MiB; first `min(target, sample_len)`
    bytes cut at the last `\n`; record actual bytes + SHA-256; reject a prefix
    with no newline.
  - Add `benchmarks/README.md` corpus table with source links, licenses,
    attribution, sample rules, and the no-redistribution note.
- **Acceptance:**
  - `./scripts/fetch-bench-suite-corpora.sh` fetches and verifies all entries;
    a second `--offline` run passes; a corrupted cached sample fails closed;
    a missing sample fails before any timing.
  - Unit tests: line-boundary slicing, clip to sample length, no-newline
    failure, checksum mismatch failure (local `file://` fixtures or fake
    manifest), slice SHA stability.
  - Raw corpora and trajectory files stay under `target/`; `git status` stays
    clean after fetch.
- **Gate:** `just check`, `just bench-suite-test`, fetch + offline verification.

### PJ-104 — Search & Extraction segment cases (3 SP)

- **Depends on:** PJ-103
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add the 4 headline search cases from design §5.5 to
    `benchmarks/cases.tsv`: `search-log-count` (Loghub Hadoop), `search-log-topk`
    (Loghub OpenSSH), `search-log-filter` (Loghub BGL), `search-text-rare`
    (OpenSubtitles). All pipelines stay inside the v0.1 surface.
  - Choose literal patterns and fields by scanning the real samples; require
    non-empty result sets; record hit counts/sample outputs and provenance in
    notes (adapted from DevBench CLI, ripgrep benchsuite, uawk-bench shapes).
  - Fill expected plan fields from a reviewed `pj --explain` run per arm and
    size class (tier, opaque 0, boundaries 0, parallel enabled or serial with
    reason). Lock them into `cases.tsv`.
  - Add `--segment` filter (default all) and size filter to the runner. Run
    all 4 search cases × available slice sizes (xs, s, m, l) with default runs.
- **Acceptance:**
  - Full search run passes parity on every run and the plan gate on every arm
    and size; no inconclusive/failed gate for headline cases.
  - Results TSV has rows for 4 cases × 4 slice sizes × 4 arms; slice bytes and
    SHA-256 recorded.
  - A deliberate expected-plan edit makes the gate fail (test or documented
    negative check).
- **Gate:** `just check`, `just bench-suite-test`, full search run.

### PJ-105 — Analysis & Aggregation segment + cold/warm Tier 2 (3 SP)

- **Depends on:** PJ-103 (parallel with PJ-104 after PJ-103)
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add the 5 analysis cases from design §5.5: `analysis-wordcount`
    (Loghub Hadoop), `analysis-distinct` (Loghub OpenSSH),
    `analysis-jsonl-topk` and `analysis-jsonl-distinct` (JSONBench Bluesky),
    and `analysis-sum` (Tier 2, numeric field with nonzero sum chosen from a
    real log sample).
  - Add `cache_mode` support: `warm` pre-populates `PIPEJOIN_CACHE_DIR` once;
    `cold` gives every timed run a fresh empty cache dir and uses no warmup.
    `analysis-sum` produces both `cold` and `warm` rows.
  - Choose fields/paths against real samples (JSON paths `.commit.collection`
    and `.did` per design; verify against actual NDJSON); require non-empty
    results; record hit counts and provenance notes (uawk-bench, ClickBench
    query shapes, DevBench, JSONBench).
  - Fill and lock expected plan fields per arm/size; `jq -r`-led cases expect
    the serial/parallel plan observed by the reviewed explain run.
- **Acceptance:**
  - Full analysis run passes parity + plan gate for every run, arm, size, and
    cache mode; Tier 2 explain shows `Tier 2 stages: 1`, 0 opaque, 0 fallback.
  - Cold and warm rows both exist for `analysis-sum`; cold runs use a fresh
    empty cache (asserted in tests), warm runs hit a populated cache.
  - Results TSV has rows for 5 cases × 4 sizes × 4 arms plus the second cache
    mode for `analysis-sum`.
- **Gate:** `just check`, `just bench-suite-test`, full analysis run.

### PJ-106 — Fallback matrix, wrapper overhead, edge self-tests (2 SP)

- **Depends on:** PJ-102, PJ-105
- **Owner:** orchestrator (QA review)
- **Scope:**
  - Add the fallback/wrapper cases from design §5.5 to `benchmarks/cases.tsv`
    with `claim=fallback`: partial flag (`grep -i`), partial regex (`grep -E`),
    complex `jq`, whole compound fallback, profile fallback (NUL-injected
    generated log), non-C locale (`LC_ALL=en_US.UTF-8`; explicit skipped row if
    locale is absent), Tier 2 JIT failure (`PIPEJOIN_JIT_FORCE_FAIL=1`), and
    wrapper overhead (`pj-sh -c` via temp symlink vs `pj --` vs shell).
  - Assert fallback-expected plans where applicable (opaque rows/boundaries > 0,
    whole fallback, or JIT fallback) and parity for all runs. Measure overhead
    with the same interleaved protocol and CI. Keep these rows out of headline
    tables in results/report.
  - Complete self-test coverage if any edge case from PJ-102 is missing.
- **Acceptance:**
  - Fallback/wrapper run passes parity and expected-plan assertions for every
    row; non-C locale skip is explicit (never silently omitted).
  - `fallback.tsv` is written with wall/CPU overhead, CI, and plan reason.
  - Report input validation rejects a fallback case marked `headline` (test).
- **Gate:** `just check`, `just bench-suite-test`, fallback run.

### PJ-107 — Docker Linux lane (primary) (3 SP)

- **Depends on:** PJ-102, PJ-103
- **Owner:** orchestrator (systems-architect + QA review)
- **Scope:**
  - Add `benchmarks/docker/Dockerfile` (two stages) and
    `benchmarks/docker/packages.lock`:
    - Builder: pinned `rust:1.93.1@sha256:<digest>`; builds `pj` and the
      `bench_suite` example with `--locked`.
    - Runtime: pinned `ubuntu:24.04@sha256:<digest>`; exact apt versions for
      `gawk`, `locales` (generate `en_US.UTF-8`), and needed base tools;
      existing checksum-pinned `scripts/install-jq.sh` for jq 1.7.1; copies
      `pj`, `bench_suite`, and manifests. No compiler at runtime.
  - Add `scripts/bench-suite-docker.sh` and `just bench-suite-docker`:
    build image; record image/base digest; `docker create` with `--platform`
    (`PJ_SUITE_PLATFORM`, default host), `--network none`, explicit CPU/memory
    flags (`PJ_SUITE_DOCKER_CPUS`, `PJ_SUITE_DOCKER_MEMORY`, recorded);
    `docker cp` corpus samples/slices/manifests into the container (no bind
    mounts); verify SHA-256 inside the container; run suite/smoke inside;
    `docker cp` results out to `target/bench-suite/results/<host-id>/`.
  - Record in meta: image digest, base digest, platform, emulated flag, cgroup
    v2 `cpu.max`, `cpuset.cpus.effective`, `memory.max`, logical CPUs,
    tool/package versions and paths, load averages. Mark emulated platforms
    non-headline. Add `.dockerignore` (exclude `target`, `.git`, corpora).
  - Add a Docker smoke job to `.github/workflows/ci.yml` on `ubuntu-24.04`.
- **Acceptance:**
  - `just bench-suite-docker --smoke` passes on this host (Docker 28.1.1,
    `linux/arm64`) and in CI; full Docker run passes parity + plan gate on all
    fetched cases.
  - A corrupt sample copied into the container fails closed before timing; no
    bind mount is used for timed input (script/CI assertion).
  - Meta TSV contains all AC-7/AC-8 fields for a Docker run.
- **Gate:** `just check`, `just bench-suite-docker --smoke`, full Docker run.

### PJ-108 — Multi-host merge and report generator v1 (2 SP)

- **Depends on:** PJ-104, PJ-105, PJ-106 (parallel with PJ-107)
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add `bench_suite report --inputs <result dirs...> --out <path>`:
    validate schema versions/required columns; fail on missing data, duplicate
    host/case keys, unknown segments, or a headline case with fallback plan.
    Never average hosts; order Linux Docker primary, macOS local secondary.
  - Render Markdown: Bottom line (labels + placeholders until census/calc),
    Measured tables per host/segment/size (shell, serial, 4-job, default;
    speedups + CI; CPU user+sys; plan; claim label), fallback overhead table,
    "where pj does not help", method/versions/hashes/limits, raw result links.
  - Render deterministic output (same inputs → byte-identical output) with a
    golden-file test; add `just bench-suite-report`.
- **Acceptance:**
  - Golden fixture TSVs produce expected Markdown; host order and no-averaging
    assertions hold; schema drift/malformed rows fail with clear diagnostics;
    fallback-as-headline fails.
  - `just bench-suite-report` regenerates a report from stored results
    deterministically.
- **Gate:** `just check`, `just bench-suite-test`.

### PJ-109 — CI smoke, recipes, runbook docs (2 SP)

- **Depends on:** PJ-107, PJ-108
- **Owner:** orchestrator
- **Scope:**
  - Update `.github/workflows/ci.yml`: run `just check` (now includes example
    tests via `--all-targets`), install pinned jq + gawk on Linux, run
    `just bench-suite-smoke` on `ubuntu-24.04` and `macos-15`, and the Docker
    smoke job from PJ-107.
  - Add/verify justfile recipes: `bench-suite-test`, `bench-suite-smoke`,
    `bench-suite-fetch`, `bench-suite`, `bench-suite-docker`,
    `bench-suite-report` (census/replay/calc recipes land in PJ-110/PJ-111/PJ-112).
  - Write `benchmarks/README.md` runbook: quick start, fetch/offline, local
    vs Docker, smoke, report, licenses, how to add a case, claim policy,
    troubleshooting. Link from `README.md` Benchmarks section and
    `docs/benchmarks.md`; update `AGENTS.md` toolchain recipes and current
    state note.
- **Acceptance:**
  - CI green on `ubuntu-24.04` and `macos-15`; smoke leaves `git status` clean.
  - All Markdown links resolve; `just --list` shows the new recipes; existing
    `just bench`, `just demo`, `just verify` unchanged and green.
- **Gate:** `just check`, CI run, local `just verify`.

---

## Phase 1 — Coding-agent evidence and final report (12 SP)

### PJ-110 — Static routing census from real agent commands (3 SP)

- **Depends on:** PJ-103, PJ-109 (docs recipes)
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add `bench_suite census` and `just bench-suite-census`.
  - Extract commands: NL2Bash `all.cm` lines (trim, skip blanks); pinned
    DeepSeek V4 Flash trajectory files via pinned jq 1.7.1 filter (pinned in
    code + tests; each executed command counted once; instance id retained).
  - Classify in-process with `pipejoin_ops::build_pipeline` +
    `CommandRegistry` + `RowStatus` (no execution, no file reads):
    `compound_or_unparsed`, `single_stage`, `pipeline_ineligible` (simple, ≥ 2
    rows, any opaque), `pipeline_static_eligible` (simple, ≥ 2 rows, all rows
    Supported/Source). Track stage count and command names.
  - Normalize templates (command sequence + flag shape; args → `<arg>`) and
    output top eligible + top ineligible templates.
  - Outputs under `benchmarks/results/census-<date>/`: `census.tsv`
    (per-source counts, proportions, Wilson 95% CI), `templates.tsv`,
    `per_task.tsv` (eligible commands per trajectory, distribution stats).
    Record source revision/hash, `LC_ALL=C` requirement, `pj-sh -c` exact-form
    caveat, and sample-size caveat (n=20 trajectories snapshot).
  - Commit only aggregates/templates, not raw trajectory commands.
- **Acceptance:**
  - Census runs deterministically from pinned artifacts; unit tests cover
    extraction filter, classification categories, template normalization, and
    Wilson CI with known values.
  - Output contains the complete funnel: all commands → simple single-pipeline
    → statically eligible; locale requirement stated; runtime-fused and
    parallel-eligible rates are deferred to replay (PJ-111).
  - `just bench-suite-census` works offline after fetch; add the
    `bench-suite-census` recipe; raw command data remains under `target/`.
- **Gate:** `just check`, `just bench-suite-test`, census run.

### PJ-111 — Coding command-mix replay and modeled savings (3 SP)

- **Depends on:** PJ-104, PJ-105, PJ-106, PJ-110
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add `bench_suite replay` and `just bench-suite-replay` recipes.
  - Create `benchmarks/replay_map.tsv` mapping census templates (all eligible
    templates that occur, or a documented threshold covering ≥ 95% of eligible
    commands) to measured cases from PJ-104/105 and to size scenarios
    (`xs` low, `s` base, `m` high). Add a fused case first if a frequent
    eligible template has no clean case; commit the mapping before computing
    savings.
  - Add `bench_suite replay`: for each trajectory, sum per-command measured
    Δwall (serial and 4-job arms) and ΔCPU from the mapped case/slice; add
    measured fallback overhead × ineligible command count as a negative term
    (flag when CI includes 0); aggregate mean/median per task and per 1,000
    tasks with low/base/high size range. Label every row **Modeled**.
  - Write `replay.tsv` + summary (eligible commands/task distribution, mapped
    coverage %, modeled wall/CPU per 1,000 tasks). Record the live A/B stop
    rule outcome (eligible share vs 2% threshold).
  - Unit tests with synthetic census + synthetic results for known outputs,
    zero-eligible tasks, and ineligible overhead sign.
- **Acceptance:**
  - `just bench-suite-replay` runs from stored results + census; output
    reproducible; mapping table committed and covers stated eligible command
    share.
  - Every modeled row says `Modeled`; no row is labeled `Observed`.
  - Stop-rule line is present in the summary; no live API call is made.
- **Gate:** `just check`, `just bench-suite-test`, replay run.

### PJ-112 — Savings calculator and report integration (3 SP)

- **Depends on:** PJ-108, PJ-111
- **Owner:** orchestrator (product + QA review)
- **Scope:**
  - Add `bench_suite calc` and `just bench-suite-calc` with editable flags:
    `--vcpu-hour` low/base/high (illustrative defaults 0.02/0.05/0.10 USD),
    `--vcpus` (2/4/8), `--critical-path` (0.25/0.5/1.0), `--size` (xs/s/m).
  - Compute and write `calc.tsv`:
    - per 1,000 eligible calls (measured): wall-seconds saved, CPU-seconds
      saved, per segment and size;
    - per 1,000 coding tasks (modeled range): tool wall seconds saved, agent
      wall saved (`× critical-path`), container vCPU-seconds (`× vcpus`),
      container USD, shared CPU USD (can be negative), token/LLM cost delta
      fixed at 0 with the byte-identical assumption stated.
  - Integrate into `bench_suite report`: "How much does this save agents?"
    section with the three headline numbers (measured seconds saved per 1,000
    eligible calls; routing share; modeled range per 1,000 tasks), formula,
    assumptions, and low/base/high sensitivity. Use measured serial/4-job arms
    only; never price default host jobs as one vCPU.
  - Unit tests: zero eligible → zero; known hand-computed example; negative
    CPU savings handled; critical-path 0 → zero wall/cost; determinism.
- **Acceptance:**
  - `just bench-suite-calc` and `just bench-suite-report` produce the savings
    section from committed results/census/replay; formulas match design §5.8.
  - No token savings claim appears; label text distinguishes Measured from
    Modeled; tests cover all formula branches.
- **Gate:** `just check`, `just bench-suite-test`, calc + report regeneration.

### PJ-113 — Full runs, generated report snapshot, docs verification (3 SP)

- **Depends on:** PJ-101..PJ-112
- **Owner:** orchestrator
- **Scope:**
  - Fetch corpora (verified cache); run the full suite on Linux Docker
    (primary) and macOS local (secondary) with default runs/warmups; run
    census, replay, calc.
  - Generate `docs/reports/benchmark-suite.md` and commit raw result TSVs +
    meta + census/replay/calc outputs under `benchmarks/results/<run-id>/`
    (no corpora, no raw trajectory commands). Verify regeneration is
    byte-identical.
  - Audit every number and label against raw data: Measured/Modeled labels,
    CI/noise flags, serial vs 4-job vs default arms, host separation, cold vs
    warm Tier 2, fallback overhead, "where pj does not help", non-C locale
    requirement, cold-start/small-input results, licenses and limitations.
  - Update README Benchmarks section, `docs/benchmarks.md`, `AGENTS.md`
    current state/commands, CHANGELOG if applicable; ensure links and repro
    commands work exactly as written. Close the burndown.
- **Acceptance:**
  - Committed report + raw data exist; regenerating from raw data matches the
    committed report; AC-1..AC-12 satisfied and checked off in the report
    (parity, plan gate, noise rule, fallback, self-tests, pinned inputs, host
    metadata, Docker isolation, report, tooling gate, CI, TDD).
  - `just check`, `just bench-suite-smoke`, `just bench-suite-docker --smoke`,
    and `just verify` pass on the final commit; all burndown rows Done with
    commit SHAs.
- **Gate:** `just check`, `just verify`, full local + Docker runs, report
  regeneration diff empty.
