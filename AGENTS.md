# AGENTS.md

OpenCode loads this file automatically. This repo is OpenCode-only — there is no `CLAUDE.md`. Keep instructions here and fix the root cause when a rule is violated.

## What this is

**Pipejoin** (`pj`) is a single-binary Rust CLI that parses a Unix pipeline and executes a fused, zero-copy native program, with no external compiler toolchain. Read `docs/adr/0001-init-vision.md` (ADR-0001) before any design or code work — it is the source of truth for architecture, constraints, and success criteria.

Current state: v0.1.2 tester-feedback fixes complete (17 tickets, 32 SP, all Done; release prepared on top of v0.1.0 launch MVP and v0.1.1 MITNC-1.0/version automation). Six-crate Cargo workspace, `justfile`, lint baseline, complexity gate, CI, release workflow, install script, and in-repo Homebrew formula (`Formula/pipejoin.rb`) exist. `CONTRIBUTING.md`, `.github/ISSUE_TEMPLATE/mission.md`, and a 56-mission board in `docs/missions.md` provide the contributor path; license wording is source-available (MITNC-1.0, not OSI open source). The launch post is deferred to the user's personal website and is not part of this repo.

v0.1.2 fixes non-regular input/FIFO fallback, jq 1.7.1 BOM/invalid UTF-8/NaN/Infinity/depth parity, closed-fd and EPIPE stream behavior, empty-pipeline and non-C-locale explain contracts, typed jq/missing-file diagnostics, safe hook alias resolution with `PJ_DISABLE=0`, mixed zero-copy parallel prefix batches, expanded parity edge cases, and refreshed benchmarks. Runtime fd sentinels live in `crates/pipejoin-runtime/src/fd.rs`; diagnostics propagate through runtime outcomes and print once in the CLI.

Benchmark-suite initiative complete — 19 tickets, 51 SP, all Done. Tooling lives in `crates/pipejoin-cli/examples/bench_suite/` plus `benchmarks/common.rs` with pinned corpora fetch/slicing (`benchmarks/corpora.tsv`, `scripts/fetch-bench-suite-corpora.sh`), cases/plans/replay map (`benchmarks/cases.tsv`, `plans.tsv`, `replay_map.tsv`), pinned Linux Docker image and lane (`benchmarks/docker/`, `scripts/bench-suite-docker.sh`), census/replay/calculator/report/export subcommands, committed raw runs and presentation export (`benchmarks/results/`, `benchmarks/exports/export-d3066068247a/`), generated report (`docs/reports/benchmark-suite.md`), and runbook (`benchmarks/README.md`). The 2026-12-29 snapshot has Linux aarch64 Docker primary, macOS arm64 secondary, and x86_64 CI parity/smoke only with no timing claim; `report --check` and `export --check` run in CI, while full local/Docker lanes are manual.

## Toolchain (verified 2026-12-29)

- Rust 1.93.1 pinned in `rust-toolchain.toml` (cargo/rustc 1.93.1, rustfmt, clippy).
- `just 1.59.0` at `/opt/homebrew/bin/just`.
- Recipes: `just check` (fmt-check → clippy → test with `--all-targets`), `just test`, `just test-one <pattern>`, `just build`, `just parity` (offline seeded differential harness), `just parity-full` (larger seeded run + pinned checksum-verified upstream corpus fetched to `target/corpus/`), `just verify` (check + parity smoke + release build), `just bench` (release build + deterministic fixture benchmark), `just demo` (explain, activation, demo pipeline, measured speedups), `just complexity-gate` (proves threshold 9 rejects a fixture under `target/`), plus benchmark-suite recipes: `just bench-suite-test`, `just bench-suite-smoke`, `just bench-suite-fetch`, `just bench-suite` (full local lane), `just bench-suite-docker` (`--smoke`, `--print-platform`, `--test-corrupt-sample`, `--platform`), `just bench-suite-census`, `just bench-suite-replay`, `just bench-suite-calc`, `just bench-suite-report`, and `just bench-suite-export`.
- Host reference tools for local parity: `jq` 1.7.1 (Apple build), BSD `awk`, zsh 5.9, bash 5.3.20 and `/bin/bash` 3.2.57, fish 4.10.0; fish and bash >= 4 must be installed for shell hook tests (CI installs them and sets `PJ_REQUIRE_SHELLS=1`; `old_bash` is macOS-qualified). The Linux benchmark lane runs in Docker 28.1.1 (`linux/arm64`) with pinned `ubuntu:24.04` snapshot packages and GNU awk (`gawk`); macOS benchmark runs use host tools in the pinned `PATH` (`/usr/local/bin:/usr/bin:/bin` by default, or `PJ_SUITE_PATH`).

## Non-negotiable product constraints

- **Distribution:** Rust, one static binary for macOS (`arm64`, `x86_64`) and Linux (`arm64`, `x86_64`) via Homebrew, Cargo, and GitHub Releases.
- **Crate boundaries:** `pipejoin-syntax` (lexer/parser + flag/AST parsing), `pipejoin-ir` (typed IR + optimization passes), `pipejoin-ops` (Tier 1 streaming operators, one module per command/operator), `pipejoin-jit` (Cranelift lowering + content-addressed cache in `~/.cache/pipejoin/`), `pipejoin-runtime` (buffers, `mmap` I/O, hybrid OS-pipe orchestration, execution driver), `pipejoin-cli` (thin entrypoint, `--explain`, optional shell hooks). Keep the separation; no monolithic dispatch tables.
- **Three execution tiers:** Tier 1 fused streaming SIMD operators; Tier 2 in-process Cranelift JIT for complex expressions; hybrid OS-pipe fallback for unsupported commands, external binaries, or unimplemented flags. Unsupported input must fall back seamlessly — never fail the user's pipeline.
- **No external compilers:** never require `gcc`, `clang`, LLVM, or FTLC at build, install, or runtime.
- **Byte-for-byte parity:** stdout bytes, exit codes, empty inputs, missing trailing newlines, and binary-safe bytes must match GNU/BSD coreutils and `jq`. Any discrepancy is a P0 bug. Stderr is diagnostic-only and not byte-parity guaranteed. Differential fuzzing is required for every supported operator; fixed examples alone are not proof.
- **Extensibility:** a new command = parser adapter + operator/lowering trait; a new optimization = independent IR-to-IR pass. Do not edit the core fusion loop to add a utility.
- **Observability:** `pj --explain` must report fused stages, forks/pipe copies eliminated, selected tier, parallel plan (prefix/sort or serial reason), and fallback boundaries.

## Code standards (enforced)

- Mandatory: `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` with `clippy::all`, `clippy::pedantic`, and selected `clippy::nursery`.
- Hard cognitive complexity ceiling **< 10** (`cognitive-complexity-threshold = 9` in `clippy.toml`). Decompose into small helpers; never raise the threshold.
- No `.unwrap()` or `.expect()` in production paths — use explicit error types (`thiserror`) and `?`.
- Rustdoc required on every public trait and IR definition. Name constants; no magic numbers. No `unsafe` without a justification and safety comment.
- Zero-copy hot path: operate on borrowed byte slices where semantics allow; minimize per-record allocations.

## SUPER + SPIRALS (mandatory)

Every task follows **SUPER** for code and **SPIRALS** for process. Local doctrine lives in `docs/process/super.md`, `docs/process/spirals.md`, and `docs/process/workflow.md`.

- **SUPER:** Side effects at the edge (mmap/OS pipes/process I/O in `pipejoin-runtime`; IR and passes pure) · Uncoupled logic (crates and operators compose through traits) · Pure & total functions (deterministic; handle empty, binary, and no-trailing-newline inputs) · Explicit data flow (typed IR; no hidden mutable globals) · Replaceable by value (pure IR transforms; cache keys from the normalized AST).
- **SPIRALS:** Sense → Plan → Inquire → Refine → Act → Learn → Scan.

## Required workflow

All planning and execution goes through these commands unless the user explicitly directs otherwise:

1. `/orchestrate-plan <initiative>` — run SENSE → PLAN → INQUIRE → REFINE non-stop, then write `docs/design/<name>.md`, `docs/tickets/<name>.md`, and `docs/tickets/<name>-burndown.md` (local-only, gitignored). Start only on a clean tree; if dirty, stop and ask the user to commit/stash/discard.
2. `/orchestrate-review <requirements|design|implementation|tests>` — documented review and approvals before work proceeds. Record blockers and approvals; approval is a gate, not a formality.
3. `/orchestrate-execute <initiative>` — ACT → LEARN → SCAN non-stop until every ticket is `Done` or a structural blocker stops you. One ticket = one atomic commit; update the burndown and the todo list in the same beat; run the full gate after each ticket.
4. `/orchestrate-release <version>` — release gates, write `docs/checkpoint/<version>.md` (local-only, gitignored), tag, and publish. Only after local gates and CI are green.
5. `/developer-writer <file or text>` — review and rewrite developer-facing content (README, docs, CHANGELOG, rustdoc, CLI help) for clarity and to remove AI writing patterns. Never hand-edit generated reports, exports, or golden fixtures; change the generator and regenerate.

A **structural blocker** is a fact only the user can resolve: missing/unauthenticated tool, destructive action needing confirmation, plan assumption proven false in a way that changes scope/correctness, or user interruption. Lint/test failures, minor path differences, and choices between two reasonable defaults are not blockers — pick the simpler option, document it, and continue.

## Working rules

- No human-time estimates. Use story points and dependency phases; tickets ≤ 3 SP (split larger ones).
- Before acting: check `git status`, read `docs/adr/0001-init-vision.md` plus any relevant local design/ticket notes, and check existing code first. Reuse over rebuild.
- Test-first per ticket: write the failing test → implement → re-run. Expected gate (once the workspace exists): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Once a `justfile` is added, use its recipes (`just check`, `just test`) instead of raw toolchain calls.
- Never bypass safety or quality gates. Fix the root cause.
- Run `date '+%Y-%m-%d'` before writing any date; never guess today's date.
- Update this file and `docs/` when commands, layout, or constraints land. Delete stale claims.
- When the supported surface changes, update the README supported table and the mission board in `docs/missions.md`.

## Where things live

- `docs/adr/` — architecture decision records; `0001-init-vision.md` is the vision, architecture, constraints, and success criteria (source of truth)
- `docs/missions.md` — mission board: PR-sized coverage missions, dependencies, claim and PR workflow
- `docs/process/` — local SUPER / SPIRALS / workflow doctrine
- `docs/benchmarks.md`, `docs/reports/benchmark-suite.md`, `docs/parity-corpus.md` — measurement record, generated benchmark report, parity corpus notes
- `CONTRIBUTING.md`, `.github/ISSUE_TEMPLATE/mission.md` — manual contributor workflow and mission issue template
- `docs/design/`, `docs/tickets/`, `docs/checkpoint/`, `docs/launch/` — ephemeral local work docs, gitignored and never committed
- `Formula/pipejoin.rb` — in-repo Homebrew formula using published release tarballs and SHA-256 values (update URLs/hashes with each release)
- `.opencode/command/` — the orchestration and writing slash commands
- Workspace crates as listed above once created; do not invent crate boundaries outside the plan.
