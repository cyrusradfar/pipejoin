# Changelog

All notable changes to Pipejoin are recorded here.

## [0.1.1] - 2026-12-29

### Added

- Agent benchmark suite tooling (`crates/pipejoin-cli/examples/bench_suite/` + `benchmarks/common.rs`): pure-std SHA-256/helpers, validated raw schemas and claim rules, live parity and pre-timing `--explain` plan gate, balanced paired rounds with bootstrap CI, edge self-tests and fake-`pj` negative fixtures.
- Pinned corpus manifest and fail-closed fetch/slice tooling for Loghub Hadoop/OpenSSH/BGL, OPUS OpenSubtitles, JSONBench Bluesky, NL2Bash, and the HuggingFace DeepSeek V4 Flash SWE-bench trajectory snapshot (raw data stays under `target/`).
- Search & Extraction, Analysis & Aggregation (including Tier 2 `awk` sum cold/warm JIT), fallback/wrapper, and edge self-test cases with reviewed `plans.tsv`.
- Pinned Ubuntu 24.04 snapshot Docker image/lane (no compiler or network tools in runtime, container-local data, no bind mounts) and offline smoke.
- Coding routing census (`bench-suite-census`), pre-registered command-mix replay (`bench-suite-replay`), savings calculator/sensitivity (`bench-suite-calc`), deterministic multi-host Markdown report (`bench-suite-report`), and chart-ready presentation export with manifest, data dictionary, and chart specs (`bench-suite-export`).
- Committed benchmark snapshot: raw runs and aggregates under `benchmarks/results/`, export under `benchmarks/exports/export-218940442df1/`, and generated report `docs/reports/benchmark-suite.md` with AC-1..AC-13 checklist.
- CI benchmark-suite smoke on Ubuntu/macOS and Docker smoke job; runbook in `benchmarks/README.md`.
- Mission board (`docs/missions.md`): 56 PR-sized coverage missions across search, text transforms, JSON/awk, windows/aggregates, scale, new command shapes, and shell reach, with dependencies, parity requirements, starter missions, and claim/PR steps. README now links the board and states that install is additive: `|` behavior stays unchanged unless you opt into a shell profile hook.

### Changed

- Project license: replaced `LICENSE-MIT` with the canonical MIT + NO CLAUDE license (MITNC-1.0, SPDX `LicenseRef-MITNC-1.0`). Removed the Apache-2.0 alternate license because it would permit Excluded Parties to use the Work. Updated Cargo metadata, README, Homebrew formula, release packaging, and Docker ignore references; README/AGENTS/missions now describe the project as source-available.
- Release packaging derives the artifact version from workspace `Cargo.toml` instead of hardcoding `0.1.0`; the install script default, README install docs, and version tests track the package version.

### Fixed

- README install steps now call out adding `~/.local/bin` to `PATH`, and the interactive hook section states that fused routing requires the C/POSIX locale (`LC_ALL=C`).
- Install-script tests derive the expected version from package metadata and assert the installer default matches, preventing version drift.
- `pj --help` now lists options and exit codes and no longer prints a circular `Try 'pj --help'.` line. `pj init --help` and `pj shell-eligible --help` print subcommand usage and exit 0.
- `--` now keeps a following `-h` as the pipeline argument instead of triggering help.
- README and design now describe host-pinned Linux Tier 2 `awk` formatting (GNU awk `%.0f` for integral finite values and `+inf`/`-inf`/`+nan`/`-nan` for non-finite values).

## [0.1.0] - 2026-12-27

Launch MVP.

### Added

- Single static `pj` binary that parses a simple Unix pipeline and executes it as a fused zero-copy Rust process.
- Tier 1 streaming operators: `cat` source/identity, `grep` literal/`-a`/`-F`/`-v`, `cut`, `awk` print-field, `jq -r` simple path streams (jq 1.7.1 formatting), `sort` (including `-n`, `-r`, `-u`, combined flags), `uniq`/`uniq -c`, `wc -l`, `head`, `tail`, `tr` translate/delete/squeeze, and `sed -n` line ranges.
- Tier 2 Cranelift JIT `awk` numeric sum (`awk '{VAR += $N} END {print VAR}'`) with a running `f64` accumulator across batches, host C formatting, and a content-addressed artifact cache under `~/.cache/pipejoin/` or `PIPEJOIN_CACHE_DIR`.
- Input-profile lowering: plain `grep`, `awk` print, and `awk` sum lower to host fallback without a proven NUL-free regular input; downstream plain `grep`/`awk` after NUL-introducing `jq`/`tr` falls back.
- Hybrid OS-pipe orchestrator for partial fallback and whole-pipeline fallback via `/bin/sh -c`; C/POSIX locale gate delegates non-C locales to the host shell.
- Data-parallel execution for fully supported pipelines with a single regular NUL-free input of at least 8 MiB: ordered chunked prefix execution for `grep`, `cut`, `awk` print, and `tr` translate/delete, plus parallel sort/merge independent of the prefix (including first-stage sort).
- `--explain` renderer with per-stage tier/group/barrier/fallback rows, summary counts, and the `Parallel:` plan or exact serial reason.
- `--jobs N` (`1..=256`, default available parallelism capped at 32).
- Transparent shell activation:
  - `pj shell-eligible [--] '<pipeline>'` static eligibility probe with no input side effects.
  - `pj init zsh|bash|fish` embedded interactive hooks (zsh 5.x ZLE widget, bash >= 4.0 Readline `bind -x`, fish binding) with history preservation, alias/function/builtin/pipefail passthrough, `PJ_DISABLE`, and a no-op diagnostic on bash < 4.
  - `pj-sh`/`pj-bash` symlink wrappers dispatching exact `-c '<pipeline>'` calls through pj and passing everything else to absolute `/bin/sh` or `/bin/bash`; guards for `PJ_DISABLE`, `SHELLOPTS=pipefail`, `BASH_ENV`, and exported `BASH_FUNC_<name>%%`.
- Live-oracle differential parity harness (`just parity`, `just verify`) with seeded random cases, both regular-file and pipe inputs, jobs matrix 1/default/4 on 8 MiB+ fixtures, wrapper smoke, and `--explain` path assertions.
- Pinned checksum-verified upstream corpus lane (`just parity-full`) fetching GNU coreutils 9.5, GNU grep 3.11, GNU awk 5.3.1, jq 1.7.1, and selected JSONTestSuite fixtures into gitignored `target/corpus/`, with documented adaptation rules and skip lists in `docs/parity-corpus.md`.
- Deterministic benchmark fixture generator, `scripts/bench.sh`, `just bench`, `just demo`, and recorded local measurements in `docs/benchmarks.md`.
- `scripts/install.sh` release installer with OS/arch detection, SHA-256 verification, `pj-sh`/`pj-bash` symlink creation, and no rc-file edits.
- In-repo Homebrew formula (`Formula/pipejoin.rb`) for macOS arm64/x86_64 and Linux arm64/x86_64 release tarballs, installing `pj` plus `pj-sh`/`pj-bash` symlinks.
- CI on macOS and Linux installing pinned jq 1.7.1 and zsh/bash >= 4/fish, running `just verify` with required shell tests and bench smoke.

### Fixed

- Trailing bare `cat` identity stages now preserve pipeline exit status (for example, `grep no-match | cat` exits 0 and `cat missing | cat` exits 0 like the host shell).
- `tr` adapter rejects POSIX class and `[c*]` repeat syntax so those forms fall back to host `tr` instead of diverging as literal bytes.
