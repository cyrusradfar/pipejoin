# Launch MVP Design: Pipejoin v0.1.0

* **Status:** Proposed (awaiting user sign-off)
* **Date:** 2026-12-26
* **ADR:** `docs/init-vision.md` (ADR-0001)
* **Tickets:** `docs/tickets/launch-mvp.md`
* **Burndown:** `docs/tickets/launch-mvp-burndown.md`

---

## 1. Goal and Launch Thesis

Ship **Pipejoin v0.1.0** as a single static Rust binary (`pj`) that can be launched on
Hacker News.

**Launch hook:** *"Pipejoin fuses a Unix pipeline into one zero-copy process — no external
compiler, byte-identical output, and automatic OS-pipe fallback for unsupported stages."*

The launch must show three things in under one minute:

1. **A real speedup on a real pipeline.** A multi-stage log or JSONL pipeline runs
   10x+ faster than the equivalent shell pipeline on the same machine.
2. **Trust.** stdout and exit status match the host platform's reference utilities
   byte-for-byte for the supported subset. Unsupported commands or flags fall back to
   OS pipes; they never fail the user's pipeline.
3. **Glass-box behavior.** `pj --explain '<pipeline>'` shows each stage, which stages
   fused, the selected tier, eliminated forks/pipe copies, and fallback boundaries.

This is an **MVP**, not the full vision. It proves the core promise with a narrow,
well-tested command surface. The architecture leaves room for community-added operators,
passes, and Tier 2 expressions without rewriting the core.

### Why Hacker News will care

- No compiler, linker, or LLVM install. One binary, instant startup.
- Not an "AI wrapper". A low-level systems tool with reproducible benchmarks.
- Honest scope: a documented supported table, real parity tests, and graceful fallback.
- Easy to try: one install command, one demo command, one explain command.

---

## 2. Requirements and CLI UX

### 2.1 CLI contract

```text
pj '<pipeline>'              Execute a simple pipeline.
pj --explain '<pipeline>'    Print the plan and exit 0. Do not execute.
pj --help                    Print usage and exit 0.
pj --version                 Print "pj <version>" and exit 0.
```

- The pipeline is exactly one UTF-8 positional argument. Users quote it.
- `--explain` prints to stdout. Data output stays clean when not explaining.
- Unknown flags or missing pipeline: diagnostic to stderr, exit 2.
- Empty/whitespace-only pipeline: usage error, exit 2.
- `--` ends flag parsing; the next argument is the pipeline.
- Non-UTF-8 pipeline argument: diagnostic to stderr, exit 2.
- Launch binary name is `pj`, built from package `pipejoin-cli`.

### 2.2 Supported pipeline surface (v0.1)

The host-native reference is the target. On macOS this is BSD/coreutils-compatible
system tools; on Linux this is GNU coreutils. Tests run references with `LC_ALL=C`.
Output layout that differs by OS (for example `uniq -c` count width and `wc -l`
padding) follows the **host** reference. `jq` reference is **1.7.1**.

| Stage | Supported form | Tier | Falls back when |
| --- | --- | --- | --- |
| `cat` | `cat [FILE...]` as first stage; bare `cat` as identity anywhere | 1 | flags, file args outside first stage |
| `grep` | `grep [-Fv] PATTERN` (stdin; `-F` fixed; `-v` invert) | 1 | BRE metacharacters without `-F`, other flags, file args |
| `cut` | `cut [-d C] -f LIST` (single-byte delimiter, default tab; `LIST` = `N`, `N-M`, comma list) | 1 | other flags, multi-byte delimiter, `-s`, `-c`, file args |
| `awk` (project) | `awk '{print $N[, $M...]}'` (default whitespace fields) | 1 | `-F`, variables, expressions, other programs |
| `awk` (sum) | `awk '{VAR += $N} END {print VAR}'` | 2 | any other program; JIT unavailable → OS-pipe fallback |
| `jq` | `jq -r '.name'` or `jq -r '.a.b'` simple identifier path | 1 | other flags, filters, pipes, literals, indexing, functions |
| `sort` | `sort [-nru]` (combined flags allowed; in-memory) | 1 | `-k`, `-t`, files, other flags |
| `uniq` | `uniq` or `uniq -c` (stdin) | 1 | other flags, file args |
| `wc` | `wc -l` (stdin) | 1 | other flags, file args |
| `head` | `head`, `head -n N`, `head -nN` (non-negative N) | 1 | negative N, `-c`, files |
| anything else | — | fallback | run through OS pipes (`/bin/sh -c`) |

Literal-safe `grep` pattern rule: without `-F`, the pattern is handled as a literal only
when it contains none of the POSIX BRE special bytes `. [ \ * ^ $` and does not start
with `-`. All other patterns go to fallback; let real `grep` handle regex semantics.

`sort` defaults to C-locale bytewise order. `-n` follows numeric order, `-r` reverses,
`-u` removes duplicates, and combinations are supported. Sort materializes input in
memory for v0.1; external merge sort is post-MVP.

`jq -r` supports JSON Lines on stdin. It matches `jq` 1.7.1 output for the simple path
operations above, including scalar and container values. Malformed JSON follows
`jq` 1.7.1 exit-status behavior as pinned by parity tests; stderr text is not
byte-pinned.

### 2.3 Unsupported input never breaks the pipeline

Three fallback layers, in order:

1. **Whole-pipeline fallback.** If the pipeline uses shell syntax outside the v0.1
   simple pipeline grammar (redirection, `&&`, `||`, `;`, command substitution,
   variable expansion, globs, subshells, background `&`), execute the original string
   with `/bin/sh -c`. `--explain` labels it `Whole-pipeline fallback`.
2. **Stage/run fallback.** If a stage is unknown or uses unsupported flags, execute
   contiguous opaque stages with `/bin/sh -c` and connect them to fused supported runs
   with standard OS pipes.
3. **Tier 2 fallback.** If Cranelift compilation or cache loading fails for a Tier 2
   stage, execute that stage as an opaque stage through the OS-pipe path.

Quoting rules: the lexer follows POSIX quoting for literal words (single quotes, double
quotes, backslash escapes). Literal `$` inside single quotes is data (needed for
`awk '{print $1}'`). Shell-expanding constructs (unquoted `$`, backticks, glob bytes,
redirections, control operators) force whole-pipeline fallback. Escaped `\$` inside
double quotes is a literal `$`.

### 2.4 Stream, exit-status, and error contract

- **Byte safety:** non-JSON stages operate on bytes. NUL bytes, invalid UTF-8, CRLF,
  empty input, and missing final newlines are in scope.
- **stdout parity:** stdout bytes must equal the host reference pipeline.
- **Exit status:** the pipeline exit status is the **last stage's** status, matching
  default shell behavior (no `pipefail`).
  - `grep`: 0 when at least one line is selected, 1 when none are selected.
  - `cat` missing file: diagnostic to stderr, continue remaining files, stage status 1;
    if a later stage is last, that later stage's status is the pipeline status.
  - `head` early stop: stop upstream work silently; do not print broken-pipe errors.
  - `jq` parse errors: match `jq` 1.7.1 status code and pinned stdout behavior.
- **stdout only is byte-pinned.** stderr diagnostics are readable and useful, but not
  byte-identical to reference tools.
- **Output newline rules are per operator.** Example: `grep` and `awk print` add a
  newline; `cut`, `head`, and `uniq` preserve the input's final-newline state where the
  host reference does. Every rule is pinned by parity tests, not guesses.
- **Hybrid concurrency:** spawned fallback children inherit stderr, wait cleanly, and are
  killed/reaped if a fused downstream stage stops early. No zombie or deadlock leaks.

### 2.5 `--explain` output

`pj --explain` parses and plans only. It does not execute stages or compile Tier 2 code.
It prints:

- the original pipeline;
- one line per stage with index, command, operator kind, tier, and fusion group or
  barrier/fallback marker;
- a summary: supported stage count, fused group count, Tier 1/Tier 2 counts, processes
  spawned by Pipejoin, forks eliminated, OS-pipe copies eliminated, fallback boundaries.

Count definitions for a pipeline with `N` stages and `B` stage boundaries:

- A boundary inside a supported fused group is eliminated: it removes 1 fork and 1 OS
  pipe copy compared with the shell pipeline.
- Every remaining boundary is a fallback boundary.
- `forks eliminated + fallback boundaries = N - 1` (for a simple pipeline).
- `pipe copies eliminated = forks eliminated`.
- Planned processes = `1 + number of opaque runs`.

---

## 3. Technical Design

### 3.1 Workspace and toolchain

Cargo workspace, Rust edition 2024, `rust-version = "1.93"`, pinned via
`rust-toolchain.toml` to `1.93.1` (the verified local toolchain).

| Crate | Responsibility | Depends on |
| --- | --- | --- |
| `pipejoin-syntax` | Shell pipeline lexer: words, quotes, spans, unsupported-syntax detection | — |
| `pipejoin-ir` | Typed IR, stage specs, plan/opaque model, optimization passes, plan metadata | — |
| `pipejoin-ops` | Command adapters (parse flags → IR) and operator implementations (one module per command) | `syntax`, `ir` |
| `pipejoin-jit` | Cranelift lowering, compiled numeric kernel, artifact cache, JIT fallback errors | `ir` |
| `pipejoin-runtime` | `mmap` I/O, line scanner, buffered writer, fused operator chain, hybrid OS-pipe orchestration | `ir`, `ops`, `jit` |
| `pipejoin-cli` | Thin `pj` binary: argument parsing, planning, `--explain`, execution dispatch | `syntax`, `ir`, `ops`, `runtime` |

Dependency direction is acyclic. Runtime does not parse shell text. CLI does not contain
operator logic. JIT does not know about CLI or OS-pipe spawning.

Lint and quality baseline (workspace-level):

- `cargo fmt --check`.
- `cargo clippy --all-targets -- -D warnings` with `clippy::all`, `clippy::pedantic`,
  and selected `clippy::nursery` lints (initial: `cognitive_complexity`, `use_self`).
- `clippy.toml`: `cognitive-complexity-threshold = 9` (hard ceiling below 10).
- Rust lint `missing_docs = "deny"` for public items; rustdoc on public traits and IR types.
- No `.unwrap()` / `.expect()` in production paths; typed errors via `thiserror`.
- Named constants; no magic numbers. No `unsafe` without a safety comment and test.

`justfile` recipes: `just` (help), `just fmt`, `just fmt-check`, `just clippy`,
`just test`, `just test-one <pattern>`, `just check` (fmt-check → clippy → test),
`just build`, `just parity`, `just bench`, `just demo`, `just verify`
(fmt-check → clippy → test → parity smoke → release build).

### 3.2 Data flow

```text
pipeline string
  → pipejoin-syntax lexer (words, raw spans, unsupported-syntax flag)
  → pipejoin-ops command adapters (per-command flag parsing → typed IR stage or opaque)
  → pipejoin-ir plan + passes (identity cat removal, streaming fusion grouping)
  → pipejoin-runtime execution:
       fused groups run in-process over mmap/buffered input
       opaque runs spawn /bin/sh -c and bridge with OS pipes
       Sort acts as an in-process barrier phase
  → buffered stdout, last-stage exit status
```

`--explain` stops after planning and formats the grouped plan.

### 3.3 Syntax (`pipejoin-syntax`)

- `lex(input) -> LexOutcome`: `Parsed(Vec<RawStage>)`, `WholeFallback`, or `Empty`.
- `RawStage { raw: String, words: Vec<String> }`; raw spans preserve original text for
  fallback commands.
- Recognized: spaces/tabs, single quotes, double quotes, backslash escapes, `|` between
  stages.
- Unsupported shell constructs and malformed quotes return `WholeFallback` so `/bin/sh`
  owns the error behavior and exit status.
- Zero external dependencies; complexity kept in small lexer states and helpers.

### 3.4 IR and passes (`pipejoin-ir`)

Types (names may evolve; semantics are fixed):

- `PipelineIr { source: Source, items: Vec<PlanItem> }`
- `Source::Stdin | Source::Files(Vec<PathBuf>)`
- `PlanItem::Stage(Stage) | PlanItem::Opaque(OpaqueRun)`
- `Stage { raw, op: StageOp }`
- `StageOp` variants: `Filter(FilterSpec)`, `Project(ProjectSpec)`,
  `Map(MapSpec)`, `Aggregate(AggregateSpec)`, `Sort(SortSpec)`, `Limit(LimitSpec)`.
- `Tier::{Tier1, Tier2}`; `StageProperties { tier, materializing: bool }`.
- `Pass` trait: `fn name(&self) -> &'static str; fn run(&self, ir: PipelineIr) -> Result<PipelineIr, PassError>;`
  Passes are pure IR-to-IR transformations and return a new plan.
- `PassManager` runs passes in order. Initial passes:
  - `DropIdentityCatPass`: remove bare `cat` stages that are identity.
  - `FuseStreamingPass`: group consecutive supported non-materializing stages into fused
    groups; materializing `Sort` and opaque runs break groups. Also produces explain
    counts.
- Future passes (`ProjectionPruningPass`, `PredicatePushdownPass`) plug in without
  changing the fusion loop or operator traits.

`Source` from leading `cat FILE...` is parsed by the `cat` adapter; `OpaqueRun` carries
the original raw shell text for one or more contiguous unsupported stages.

### 3.5 Command adapters and operators (`pipejoin-ops`)

- One module per command: `cat.rs`, `grep.rs`, `cut.rs`, `awk.rs`, `jq.rs`, `sort.rs`,
  `uniq.rs`, `wc.rs`, `head.rs`.
- Each module implements a `CommandAdapter`:
  `parse(words: &[String]) -> CommandParse` where result is `Source`, `Stage`, or
  `Unsupported`. The registry maps exact command name → adapter. Unknown command names
  and flags return `Unsupported`, never an error.
- Each module lowers its spec to an operator in the fused chain.
- **Operator trait (push model):**

  ```rust
  pub trait Emit {
      fn emit(&mut self, record: &Record<'_>) -> Result<(), RuntimeError>;
  }

  pub trait Operator {
      fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError>;
      fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError>;
  }

  pub enum Flow { Continue, Stop }
  ```

  `Record` carries line bytes and whether the source line was newline-terminated.
  Operators emit borrowed slices when possible. Composite output (for example `cut`
  multiple fields) reuses a per-operator scratch buffer. `Sort` owns collected records.
  `Flow::Stop` (from `head`) stops upstream pushing; downstream `finish` still runs.

- Registration is a short list of adapter modules. Adding a command means adding one
  module plus one registration line; it must not edit the fusion loop or other
  operators.

### 3.6 Runtime input/output (`pipejoin-runtime`)

- **Input source:** for regular files and stdin when `fstat` shows a regular file, use
  `memmap2`. For pipes, sockets, character devices, and empty files, use buffered
  streaming reads. Zero-length mappings are never created.
- **Line scanner:** `memchr` finds `\n`; yields records including an empty final record
  only where the reference semantics require it. It handles chunk boundaries for
  streaming reads without per-line allocation. CRLF is not stripped; `\r` stays data.
- **Output:** buffered writer (fixed reusable buffer), flushes on finish. Broken-pipe
  errors after downstream stop are treated as normal early termination.
- **Fused engine:** builds the operator chain from a fused group, pushes records,
  propagates `finish` in order, tracks each stage status, and returns the last stage's
  status. Write/read I/O errors are typed and mapped to the correct stage/exit status.
- **Hybrid orchestrator:** partitions items into supported fused groups and opaque runs.
  Each opaque run runs via `/bin/sh -c <raw>` with piped stdin/stdout and inherited
  stderr. Supported groups run in threads. Unused pipe ends are closed; all children are
  waited and cleaned up. The final status is the last stage's status. Stage/whole
  fallbacks preserve shell expansion and glob semantics because `/bin/sh` sees the raw
  text.

### 3.7 Tier 2 JIT (`pipejoin-jit`)

v0.1 ships one narrow Tier 2 expression, enough to prove the two-tier model and artifact
cache:

- Supported program: `awk '{VAR += $N} END {print VAR}'` (identifier `VAR`, field
  `N >= 1`, default whitespace FS, no flags).
- Runtime field splitting and POSIX awk numeric conversion happen in runtime/ops.
  Values are collected in a reusable batch buffer; the compiled Cranelift kernel has
  signature `extern "C" fn(values: *const f64, len: usize) -> f64` and sums the batch.
- Result is formatted like awk's default `OFMT` (`%.6g`) using the host C formatting
  path, verified against host `awk` with differential tests.
- **Artifact cache:** normalized kernel IR + target triple + CPU features + Cranelift
  version are hashed (BLAKE3). Cache path is `~/.cache/pipejoin/<hash>.pjobj` (override
  with `PIPEJOIN_CACHE_DIR` for tests). Store compiled function bytes + metadata
  atomically (temp file + rename, directory mode 0700). Load with
  `JITModule::define_function_bytes`; validate header/version/target and checksum.
  Any miss, corruption, permission error, or load failure recompiles in memory or falls
  back to the OS-pipe path. Cache is an optimization, never a correctness dependency.
- If Cranelift is unavailable for the host or compilation fails, the stage is lowered as
  an opaque stage and executed by host `awk` through the hybrid orchestrator.

### 3.8 Dependencies (initial, minimal)

- `memchr` (line scans, literal search), `memmap2` (mmap input), `thiserror` (errors)
- `simd-json` (JSONL parse for `jq`)
- Cranelift crates (`cranelift`, `cranelift-jit`, `cranelift-module`) for Tier 2
- `blake3` (cache key), `libc` (host formatting / fstat where std is insufficient)
- No async runtime, no shell parser crate, no external compiler or linker.

Exact versions are pinned in the first workspace commit and reviewed for musl/macOS
build compatibility.

---

## 4. Correctness and Parity Plan

### 4.1 Reference baseline

- Run all reference commands with `LC_ALL=C`.
- Compare `pj` stdout bytes and exit status against the equivalent pipeline run by
  `/bin/sh -c` (or direct reference invocation) on the **same host**.
- Host-native layout differences (for example `uniq -c` and `wc -l`) are expected and
  tested per platform. CI tests both macOS and Linux.
- `jq` reference: 1.7.1 (macOS Apple jq 1.7.1 and pinned Linux jq 1.7.1). CI installs
  the pinned version if the runner image differs.
- awk reference: host `awk` (BSD awk on macOS, GNU awk or mawk-compatible default on
  Linux as installed by the runner); numeric sum tests cover integer, decimal, negative,
  zero, non-numeric, and missing fields.

### 4.2 Test layers

1. **Unit tests** in each crate for lexer, passes, operators, errors, cache.
2. **Golden edge cases** per operator: empty input, no trailing newline, CRLF, NUL and
   invalid UTF-8 (non-JSON), very long lines, empty pattern, zero limit, sort ties,
   missing file, malformed JSON.
3. **Differential parity suite** (`just parity`): deterministic randomized inputs and
   pipeline permutations, running `pj` against native reference pipelines; compares
   stdout + exit status; prints seed, pipeline, input, and escaped byte diff on failure.
   Covers fused, partial fallback, whole fallback, and Tier 2 awk sum.
4. **Fallback tests:** unknown command, unsupported flag, control operators, redirects,
   missing file, SIGPIPE/early head stop, child exit codes, no zombies, no deadlock
   (timeout).
5. **Cache tests:** hit, miss, corrupt file, wrong target header, read-only dir,
   concurrent writers, `PIPEJOIN_CACHE_DIR` override.
6. **CI:** Linux and macOS run fmt + clippy + tests + parity smoke + release build.

### 4.3 Edge cases that must be pinned

- `printf 'foo'` (no newline) through each supported operator matches reference bytes.
- `head` in the middle and at the end; early termination with generated infinite input.
- `sort -n` signs, leading whitespace, decimals, ties, `-u`, `-r`.
- `uniq` only collapses adjacent duplicates; `uniq -c` width per host.
- `wc -l` counts newlines only; host padding matches.
- `grep` exit 1 when no line matches and it is last; exit 0 when downstream is last.
- fallback `sh -c` quoting, stderr inheritance, and last-stage exit status.
- malformed quotes / shell syntax: `/bin/sh` error behavior is preserved.
- JIT disabled/corrupt cache path still runs awk sum through fallback.

---

## 5. Performance Plan

- Deterministic synthetic fixtures generated into `target/fixtures/` (never committed):
  - `access.log` (~128 MiB) nginx-style lines with mixed status/path fields.
  - `events.jsonl` (~128 MiB) objects with `user.id`, `path`, `status`, `bytes`.
- Canonical demo pipelines:
  - Log: `cat access.log | grep -F "GET /api" | awk '{print $7}' | sort | uniq -c | sort -nr | head`
  - Aggregation: `cat access.log | grep -F "GET /api" | awk '{sum += $10} END {print sum}'`
  - JSONL: `cat events.jsonl | jq -r '.user.id' | sort | uniq -c | sort -nr | head`
- `just bench` builds release, verifies byte-identical stdout against the shell
  pipeline, runs warm-page-cache medians (N runs), and prints ms, speedup, and hardware.
- **Launch bar:** median wall-clock speedup ≥ 10x on the 128 MiB log pipeline on the
  local Apple-silicon dev machine; `pj` is faster than the shell pipeline on a 1 MiB
  fixture including cold start. Report measured numbers; never hardcode a claim that the
  harness did not measure.
- Zero-copy goals: borrowed records through grep/cut/awk/jq where possible; reusable
  scratch buffers; no per-line heap allocation in the fused hot path (checked by
  inspection and allocation-sensitive benchmarks; Sort is the documented exception).

---

## 6. Risks and Mitigations

| Risk | Mitigation |
| --- | --- |
| Parity bugs on newline/exit/padding edge cases | Pin every edge case in +differential tests per host; CI on macOS + Linux; fallback when unsupported. |
| awk/jq/grep semantics creep | Strict supported syntax table; all other forms detected at parse and sent to fallback. |
| JIT executable memory or cache loading fails on a platform | Return typed JIT errors; stage falls back to host `awk` via OS pipes; never panic; cache is optional. |
| Hybrid fallback deadlock/zombies/SIGPIPE | Threads + explicit pipe closure + wait/kill-on-drop; integration tests with timeouts and early head. |
| `sort` memory blowup on huge inputs | Document in-memory limit; post-MVP external merge sort; demo fixture is bounded. |
| Locale differences | Normative C-locale byte semantics; reference commands run with `LC_ALL=C`; document divergence outside C locale. |
| Pedantic Clippy + complexity < 10 slows work | Set lints and thresholds in first ticket; small modules; centralized documented allow list only for noisy pedantic lints. |
| Performance target missed | Measure early with bench ticket; optimize hot scans via `memchr`/`memmem`, scratch reuse, and buffered I/O before launch. |
| Launch claims become stale | README numbers come from `just bench`; link exact hardware and commands; limitations listed clearly. |

---

## 7. INQUIRE Review (Explicit Evaluation)

No specialized subagent files exist yet in `.opencode/agent/`; the plan was reviewed
from each required perspective explicitly:

- **Product designer:** The one-minute demo is clear. Keep scope to log + JSON
  pipelines and `--explain`; do not add shell hooks or a website for v0.1. README must
  show copy-paste commands and honest limitations. **Accepted.**
- **Systems architect / engineering manager:** The crate boundaries match ADR-0001.
  Tier 2 is deliberately reduced to one awk sum form so Cranelift does not delay
  launch; future expressions extend the same JIT contract. Two simple passes prove the
  pass framework; projection pruning and predicate pushdown are deferred instead of
  half-built. Host-native formatting plus C-locale semantics resolves the GNU/BSD risk
  in favor of user-visible transparency. **Accepted with these refinements.**
- **QA engineer:** Added explicit edge-case list, differential fuzz harness, fallback
  tests, cache corruption/concurrency tests, and cross-platform CI. Parity must compare
  against actual local reference binaries, not hand-written expectations. **Accepted.**
- **User intent:** Private GitHub repo `cyrusradfar/pipejoin`, then public launch later.
  Launch deliverable includes README, reproducible benchmark, release binaries, and a
  checkpoint. Making the repo/release public requires explicit go-ahead at release time.
  **Aligned.**

### REFINE decisions (80/20)

- **In:** Tier 1 operator set, hybrid fallback, `--explain`, one Tier 2 awk sum with
  content-addressed cache, parity fuzz harness, benchmark demo, release artifacts,
  Homebrew tap ticket.
- **Deferred:** shell hooks (`zsh`/`bash`/`fish`), projection pruning and predicate
  pushdown passes, regex grep, `-i`, full awk/jq, other coreutils commands, locale-aware
  collation, external sort, Windows, crates.io publishing, website.
- **Cut from launch-critical:** any feature that does not strengthen the 60-second HN
  demo or the trust story.

### Open questions / structural gates

- None for planning. At release time, two user gates remain: approval to make
  `cyrusradfar/pipejoin` public, and approval to create/use a public Homebrew tap.

---

## 8. Post-MVP Roadmap (not v0.1)

- More operators and flags (`tr`, `sed` subset, `grep -i`, `grep -c`, `head -c`,
  `cut -c`, `sort -k/-t`).
- Additional IR passes: projection pruning, predicate pushdown, limit pushdown.
- More Tier 2 expressions and cache instrumentation; Cranelift lowering for custom
  predicates and arithmetic projections.
- External merge sort for unbounded files and streaming JSON arrays.
- Shell hooks for transparent pre-compilation.
- Homebrew tap automation, crates.io publication, install script polish, and a small
  docs site if demand exists.
