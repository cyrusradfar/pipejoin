# ADR-0001: Pipejoin Vision, Architecture, and Success Criteria

* **Status:** Proposed
* **Date:** 2026-12-26
* **Project:** Pipejoin (`pj`)

---

## 1. Context

Unix pipelines (`cmd1 | cmd2 | cmd3`) are a foundational abstraction for composability, but they incur structural overhead at runtime:

* **Process and kernel overhead:** Each stage spawns a separate OS process and copies byte streams across kernel pipe buffers.
* **Redundant parsing:** Downstream tools repeatedly scan, tokenize, and deserialize text that upstream tools just processed.
* **Toolchain friction in existing optimizers:** Approaches that transpile pipelines to C/C++ or rely on external compilers (e.g., FTLC, `gcc`, `clang`, or system LLVM) introduce heavy installation dependencies and cold-start compilation latency that negates speedups on small-to-medium inputs.

Pipejoin exists to eliminate pipeline execution overhead while preserving the simplicity, composability, and zero-friction UX of standard Unix CLI tools.

---

## 2. Vision

Pipejoin is a source-available, single-binary CLI optimizer that parses a Unix pipeline upfront and dynamically executes a fused, zero-copy native program—without requiring FTLC or any external compiler toolchain.

Pipejoin is designed to be:

1. **Instant and self-contained:** Distributed as a single static binary with zero runtime dependencies.
2. **Transparent and trustworthy:** Byte-identical to standard utilities for supported operations, with inspectable execution plans.
3. **Radically composable:** Architected as an extensible workspace where the developer community can add new commands, flags, and optimization passes with minimal friction.

---

## 3. Architectural Decisions

### 3.1 Language and Distribution

* **Decision:** Build Pipejoin in **Rust**, targeting a single static binary across macOS (`arm64`, `x86_64`) and Linux (`arm64`, `x86_64`).
* **Rationale:** Rust provides predictable zero-cost abstractions, memory safety for `mmap` and slice-based zero-copy processing, first-class SIMD crate support, and effortless static distribution (`brew`, `cargo`, and standalone GitHub Release binaries).

### 3.2 Two-Tier Execution Model with Hybrid Fallback

Pipejoin decouples pipeline parsing from execution through a typed Intermediate Representation (IR) and three execution strategies:

1. **Tier 1 — Fused Streaming Operators (Instant Startup):**
* Compiles recognized pipeline stages (`Scan`, `Filter`, `Project`, `Map`, `Aggregate`, `Sort`, `Limit`) into a single push-based in-memory loop over `mmap`’d inputs or large reusable buffers.
* Leverages SIMD primitives (e.g., `memchr` for byte/line scanning, `simd-json` for structured projections) to achieve order-of-magnitude speedups with near-zero startup overhead.


2. **Tier 2 — In-Process JIT Compilation:**
* Uses **Cranelift** embedded directly in the binary to compile complex fused expressions (e.g., `awk` arithmetic, chained transforms, custom predicates) straight to native machine code in milliseconds.
* Caches compiled artifacts via content-addressed hashing of the normalized pipeline AST (`~/.cache/pipejoin/`) to eliminate repeat compilation costs in scripts, cron jobs, and CI.


3. **Hybrid OS-Pipe Fallback:**
* When Pipejoin encounters an unsupported command, external binary (e.g., `curl`, `ssh`), or unimplemented flag, it never fails the user's pipeline.
* Instead, it fuses all contiguous supported segments and seamlessly bridges unsupported boundaries with standard OS pipes.



### 3.3 Composable, Source-Available-First Architecture

To ensure the codebase scales with community contributions, Pipejoin enforces strict separation of concerns via a Cargo workspace with narrow, trait-driven boundaries:

| Crate | Responsibility |
| --- | --- |
| `pipejoin-syntax` | Shell pipeline lexer/parser and per-command flag/AST parsing. |
| `pipejoin-ir` | Typed, backend-agnostic pipeline IR and algebraic optimization/fusion passes. |
| `pipejoin-ops` | Self-contained, trait-implementing Tier 1 streaming operators (one module per command/operator). |
| `pipejoin-jit` | Cranelift lowering from `pipejoin-ir` to native code and content-addressed artifact cache. |
| `pipejoin-runtime` | Buffer management, `mmap` I/O, hybrid OS-pipe orchestration, and execution driver. |
| `pipejoin-cli` | Thin CLI entrypoint, `--explain` plan formatter, and optional shell hook integration. |

**Extensibility Rules:**

* **Plug-in operator traits:** Adding a new command or flag requires implementing a parser adapter and an IR lowering/operator trait without modifying the core fusion loop or unrelated commands.
* **Pass-based optimization:** Fusion, predicate pushdown, and projection pruning are implemented as independent, testable IR-to-IR passes.
* **No monolithic dispatch tables:** Command registration and optimization passes are modularized to prevent merge conflicts and keep diffs localized.

### 3.4 Code Quality, Formatting, and Complexity Enforcement

Pipejoin adopts a **Biome-inspired, zero-bikeshedding quality standard** enforced automatically in CI:

* **Strict Clippy baseline:** Workspace-level lint configuration enabling `clippy::all`, `clippy::pedantic`, and selected `clippy::nursery` lints as CI-blocking errors (`-D warnings`).
* **Hard complexity ceiling (< 10):** Enforce a strict cognitive/cyclomatic complexity limit below 10 (`cognitive-complexity-threshold = 9` in `clippy.toml`) across all crates. Functions exceeding this threshold must be decomposed into small, pure, single-responsibility helpers.
* **Formatting and hygiene:** Mandatory `rustfmt` compliance, explicit error types (no `.unwrap()` or `.expect()` in production paths), and required rustdoc comments on all public traits and IR definitions.

---

## 4. Key Criteria for Ultimate Success

Pipejoin is considered successful when it consistently satisfies the following measurable criteria:

### 4.1 Verifiable Correctness

* **Byte-for-byte parity:** Output for every supported pipeline matches reference GNU/BSD coreutils and `jq` byte-for-byte, including exit codes and edge cases (empty inputs, missing trailing newlines, binary-safe byte handling).
* **Differential fuzzing:** A public, reproducible differential test suite continuously validates thousands of randomized pipeline permutations against native utilities. Any discrepancy is treated as a P0 bug.

### 4.2 Step-Function Performance

* **Throughput:** Delivers **10x–100x** wall-clock speedups on multi-stage log, text, and JSON pipelines compared to standard Unix pipes.
* **Cold-start latency:** Tier 1 pipelines execute with sub-millisecond orchestration overhead so Pipejoin is faster than standard pipes even on modest input sizes.
* **Zero-copy hot path:** Minimizes heap allocations per record/line in fused loops, operating on borrowed byte slices wherever semantics allow.

### 4.3 Glass-Box Observability

* **Explainable plans:** `pj --explain` outputs a clear, human-readable breakdown of the fused IR, showing which stages were merged, how many forks and pipe copies were eliminated, which tier (Tier 1 SIMD vs. Tier 2 JIT) was selected, and where any OS-pipe fallback occurs.

### 4.4 Zero-Friction Distribution & Adoption

* **Single-command install:** Available as a standalone static binary via Homebrew, Cargo, and direct release downloads with zero system prerequisites.
* **Progressive opt-in:** Usable explicitly (`pj '<pipeline>'`) on day one, with optional lightweight shell hooks (`zsh`, `bash`, `fish`) for transparent pre-compilation without forcing a shell replacement.

### 4.5 Sustainable Source-Available Ergonomics

* **Low barrier to contribution:** A first-time contributor can implement a new utility flag, streaming operator, or IR pass in a single isolated module while staying under the complexity threshold of 10.
* **High signal CI:** Formatting, strict Clippy checks, complexity caps, unit tests, and differential tests run fast and deterministically on every pull request.

---

## 5. Non-Goals

* **Full POSIX shell replacement:** Pipejoin optimizes pipelines; it does not aim to replace `bash`, `zsh`, or `fish` as an interactive shell.
* **100% legacy flag parity:** Rare, obsolete, or non-deterministic flags are intentionally delegated to the hybrid OS-pipe fallback rather than bloating the IR.
* **External compiler orchestration:** Pipejoin will never require users to install `gcc`, `clang`, LLVM, or FTLC.
* **General-purpose analytical database:** Pipejoin targets streaming Unix CLI pipelines, not replacing SQL/columnar engines (e.g., DuckDB, Polars).

---

## 6. Consequences

### Positive

* Eliminating external compilers removes the largest barrier to developer adoption and guarantees predictable cold-start performance.
* Enforcing a complexity ceiling below 10 via Clippy keeps the codebase legible, reviewable, and approachable for contributors.
* Hybrid OS-pipe fallback enables incremental coverage of Unix tools without breaking real-world workflows.

### Trade-Offs & Risks

* **JIT peak codegen vs. LLVM:** Cranelift compiles much faster and embeds cleanly, though its peak loop vectorization trails LLVM. *Mitigation:* Handle hot byte-scanning and JSON parsing via hand-tuned SIMD primitives in Tier 1, reserving Cranelift for expression evaluation and control-flow fusion.
* **GNU vs. BSD divergence:** Subtle flag and regex differences exist between GNU coreutils and macOS BSD tools. *Mitigation:* Define an explicit compatibility target (GNU/POSIX baseline with documented flags) and surface unsupported dialect flags cleanly to the hybrid fallback.
* **Strict lint discipline:** A complexity threshold under 10 requires upfront refactoring discipline. *Mitigation:* Provide clear contributor examples demonstrating idiomatic decomposition into small, composable traits and helper functions.