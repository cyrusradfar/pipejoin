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
   10x+ faster than the equivalent shell pipeline on one core. Its chunk-safe prefix
   scales across cores with `--jobs` (default: auto) without changing output bytes.
2. **Trust.** stdout and exit status match the host platform's reference utilities
   byte-for-byte for the supported subset. Unsupported commands or flags fall back to
   OS pipes; they never fail the user's pipeline.
3. **Glass-box behavior.** `pj --explain '<pipeline>'` shows each stage, which stages
   fused, the selected tier, eliminated forks/pipe copies, parallel plan, and fallback
   boundaries.

This is an **MVP**, not the full vision. It proves the core promise with a narrow,
well-tested command surface. The architecture leaves room for community-added operators,
passes, and Tier 2 expressions without rewriting the core.

### Why Hacker News will care

- No compiler, linker, or LLVM install. One binary, instant startup.
- Not an "AI wrapper". A low-level systems tool with reproducible benchmarks.
- Honest scope: a documented supported table, real parity tests, and graceful fallback.
- Uses available CPU cores on large regular files without changing one output byte.
- Easy to try: one install command, one demo command, one explain command.

---

## 2. Requirements and CLI UX

### 2.1 CLI contract

```text
pj '<pipeline>'                         Execute a simple pipeline.
pj [--jobs N] '<pipeline>'              Execute with N worker threads (default auto).
pj --explain [--jobs N] '<pipeline>'    Print the plan and exit 0. Do not execute.
pj --help                               Print usage and exit 0.
pj --version                            Print "pj <version>" and exit 0.
```

- The pipeline is exactly one UTF-8 positional argument. Users quote it.
- `--explain` prints to stdout. Data output stays clean when not explaining.
- `--jobs N` must be an integer in `1..=256`. `1` forces the serial path. Default is
  `available_parallelism` capped at 32. `0`, negatives, values above 256, or
  non-integers are usage errors (exit 2). `--jobs` may be combined with `--explain` to
  preview the plan.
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
| `tail` | `tail`, `tail -n N`, `tail -nN` (positive N, default 10; stdin) | 1 | negative/`+N`, `-c`, files, other flags |
| `tr` | `tr SET1 SET2`, `tr -d SET1`, `tr -s SET1` (literal bytes, escapes, ranges) | 1 | classes, `-c`/`-C`/`-t`, combined `-ds`, other flags |
| `sed` | `sed -n 'Np'` or `sed -n 'N,Mp'` (stdin; 1-based inclusive line range, `1 <= N <= M`) | 1 | `N > M`, substitution, regex, `$`, file args, other flags |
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

`tail` uses a bounded ring buffer for the last N records. `tr` supports POSIX byte sets
made of literal bytes, escapes (`\\`, `\n`, `\t`, `\r`, octal `\NNN`), and ranges
(`a-z`); POSIX classes (`[:space:]`) fall back. `sed -n` supports only simple line-range
printing from stdin; any other `sed` script falls back. Each of these new operators
follows host-native output and final-newline behavior, pinned by parity tests.

**Chunk-safe for parallel execution:** `grep`, `cut`, `awk` print-field, `jq -r`, and
`tr` translation/`-d` (not `tr -s`) are line-local or byte-local and can run in
parallel chunks when the input is a large regular file. `head`, `tail`, `sed -n`,
`uniq`, `wc`, `sort`, and `awk` sum are order-dependent or stateful; they run after the
parallel prefix (except `sort`, which has a dedicated parallel merge path). See §3.7.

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
  spawned by Pipejoin, forks eliminated, OS-pipe copies eliminated, fallback boundaries;
- a parallel line: worker policy from `--jobs`/default, chunk threshold, whether the
  fast path is eligible, the parallel prefix range, parallel sort range, or why the
  serial path is selected (small input, streamed input, multiple files, fallback
  present, `--jobs 1`, or no chunk-safe leading stage).

Count definitions for a pipeline with `N` stages and `B` stage boundaries:

- A boundary inside a supported fused group is eliminated: it removes 1 fork and 1 OS
  pipe copy compared with the shell pipeline.
- Every remaining boundary is a fallback boundary.
- `forks eliminated + fallback boundaries = N - 1` (for a simple pipeline).
- `pipe copies eliminated = forks eliminated`.
- Planned processes = `1 + number of opaque runs`.

### 2.6 Agent and subagent pipeline audit

Agents and subagents run many shell pipelines. The v0.1 surface targets the high-value
ones. Unsupported tools stay usable through fallback; they do not block the pipeline.

| Agent workflow | Common commands | v0.1 decision |
| --- | --- | --- |
| Code search | `rg`, `grep`, `git grep` | Literal `grep` fused (Tier 1). `rg` and `git grep` stay opaque fallback: `rg` is already parallel and its flag/output surface is too large for this MVP. Downstream fused stages still work around them. `rg` subset is a roadmap candidate. |
| File and output windows | `head`, `tail`, `sed -n`, `wc -l` | `head`, `tail`, `wc -l`, and simple `sed -n 'N,Mp'` fused (Tier 1). |
| Text shaping | `cut`, `awk` print, `tr`, `sed` substitution | `cut`, `awk '{print $N}'`, and `tr` translation/delete/squeeze fused (Tier 1). `sed` substitution and regex fallback. |
| JSON logs and tool output | `jq -r '.a.b'`, `jq -c`, `yq` | Simple `jq -r` path fused (Tier 1). `jq -c`, filters, `.[]`, functions, and `yq` fallback. |
| Aggregation | `sort`, `uniq`, `wc -l` | All fused (Tier 1), with parallel chunk sort + merge when collected input reaches the 8 MiB threshold. |
| Process and agent control | `xargs`, `find`, `fd`, `tee`, `git`, `gh`, `curl`, `opencode`, `claude`, `python`, `node`, `bash` | Opaque fallback. These spell process/file/network semantics or have large flag surfaces. `/bin/sh -c` preserves exact behavior. |
| Agent stream shaping | `printf`, `echo`, `cat`, `tr '\n' ' '`, `jq -r`, `head`, `tail` | `cat` source/identity, `tr`, `jq -r`, `head`, `tail` fused. `printf`/`echo` are usually first-stage generators; fallback for v0.1. |

Reasoning: keep the operator set small, byte-exact, and cheap to verify. `tail`, `tr`,
and `sed -n` line ranges cover common log and output-shaping pipelines. `rg`, `fd`,
`xargs`, and full `sed`/`jq` are deliberately fallback for v0.1 because their semantics
are large or process-oriented, not because they are excluded from the vision.

---

## 3. Technical Design

### 3.1 Workspace and toolchain

Cargo workspace, Rust edition 2024, `rust-version = "1.93"`, pinned via
`rust-toolchain.toml` to `1.93.1` (the verified local toolchain).

| Crate | Responsibility | Depends on |
| --- | --- | --- |
| `pipejoin-syntax` | Shell pipeline lexer: words, quotes, spans, unsupported-syntax detection | — |
| `pipejoin-ir` | Typed IR, stage specs, plan/opaque model, optimization passes, plan metadata | — |
| `pipejoin-ops` | Command adapters (parse flags → IR) and operator implementations (one module per command); worker-safe chain construction | `syntax`, `ir` |
| `pipejoin-jit` | Cranelift lowering, compiled numeric kernel, artifact cache, JIT fallback errors | `ir` |
| `pipejoin-runtime` | `mmap` I/O, line scanner, buffered writer, fused operator engine, ordered chunk scheduler, hybrid OS-pipe orchestration | `ir`, `ops`, `jit` |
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
  → pure parallel planner (IR + input profile + jobs → ParallelPlan)
  → pipejoin-runtime execution:
       fused groups run in-process over mmap/buffered input
       chunk-safe prefix runs in parallel chunks with ordered collection
       sort runs serial, or parallel chunk sort + ordered merge above threshold
       opaque runs spawn /bin/sh -c and bridge with OS pipes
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
- `StageOp` variants: `Filter(FilterSpec)` (literal grep), `Project(ProjectSpec)`
  (cut, awk field print, jq path), `Map(MapSpec)` (tr), `Range(RangeSpec)` (sed -n),
  `Aggregate(AggregateSpec)` (uniq, wc -l, awk sum), `Sort(SortSpec)`,
  `Window(WindowSpec)` (head, tail).
- `Tier::{Tier1, Tier2}`;
  `StageProperties { tier, materializing: bool, chunk_safe: bool }`. Adapters set
  `chunk_safe` from the operator contract; the parallel planner reads it and never
  hardcodes command names.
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
  `uniq.rs`, `wc.rs`, `head.rs`, `tail.rs`, `tr.rs`, `sed.rs`.
- Each module implements a `CommandAdapter`:
  `parse(words: &[String]) -> CommandParse` where result is `Source`, `Stage`, or
  `Unsupported`. The registry maps exact command name → adapter. Unknown command names
  and flags return `Unsupported`, never an error.
- Each module lowers its spec to an operator in the fused chain. An operator chain is
  built from immutable `StageOp` specs, so each parallel worker builds its own chain
  with its own scratch buffers. No mutable operator state is shared between workers.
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
  multiple fields or `tr` translation) reuses a per-operator scratch buffer. `Sort`,
  `tail`, and `uniq` own collected state; `tail` uses a bounded ring buffer. `Flow::Stop`
  (from `head`) stops upstream pushing; downstream `finish` still runs.
- `chunk_safe` is an operator-declared property, not a command-name check in the
  engine. It means output for a byte range of whole records depends only on those
  records and records combine without changing aggregate semantics. Version 0.1 marks
  `grep` literal, `cut`, `awk` field print, `jq -r` path, and `tr` translate/`-d` as
  chunk-safe. `tr -s` is not (squeeze spans chunk boundaries). `sort` has its own
  parallel merge path; all others are serial.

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
- **Parallel executor:** runs the chunk-safe prefix or parallel sort described in §3.7.
  It uses `std::thread::scope` and bounded `std::sync::mpsc::sync_channel`; no thread
  pool crate is added. Spawn failure before any output falls back to the serial chain.
  All setup errors are reported as values, never panics.
- **Hybrid orchestrator:** partitions items into supported fused groups and opaque runs.
  Each opaque run runs via `/bin/sh -c <raw>` with piped stdin/stdout and inherited
  stderr. Supported groups run in threads. Unused pipe ends are closed; all children are
  waited and cleaned up. The final status is the last stage's status. Stage/whole
  fallbacks preserve shell expansion and glob semantics because `/bin/sh` sees the raw
  text.

### 3.7 Data-parallel execution (`pipejoin-ir` planner + `pipejoin-runtime`)

The parallel planner is a pure function in `pipejoin-ir`:
`plan_parallelism(ir, input_profile, jobs, thresholds) -> ParallelPlan`.
`InputProfile` is `SingleRegular { size_bytes }`, `Streamed`, or `MultipleFiles`.
`pipejoin-runtime` probes the real input (mmap/fstat metadata only, no read) and supplies
the profile. If metadata probing fails during `--explain` (for example a missing file
or a pipe), the profile is `Streamed`, so the plan shows `Parallel: serial`. `ParallelPlan` records the parallel prefix range, eligible parallel-sort
stages, effective jobs, thresholds, or a `serial_reason`.

**Eligibility rules (v0.1):**

- Whole pipeline must be supported: no opaque runs and no whole-pipeline fallback.
  Otherwise `serial_reason = "fallback present"`.
- Input must be one regular file or regular redirected stdin (single mmap source) with
  size ≥ `PARALLEL_PREFIX_MIN_BYTES` (8 MiB). Streamed pipes, multiple files, and small
  inputs stay serial.
- `--jobs 1` forces serial. Default jobs is `available_parallelism` capped at 32;
  explicit `--jobs N` is validated `1..=256`.
- **Parallel prefix:** the longest leading run of stages whose `StageProperties.chunk_safe`
  is true. In v0.1: literal `grep`, `cut`, `awk` field print, `jq -r` simple path, `tr`
  translate and `tr -d`. If stage 0 is not chunk-safe (for example `head`, `tail`,
  `sed -n`, `sort`, `uniq`, `wc -l`, `tr -s`, or `awk` sum), the prefix is empty and
  execution is serial.
- **Parallel sort:** every `Sort` stage in a fully supported pipeline is listed as
  parallel-sort eligible. At runtime it uses the parallel path only when its collected
  record bytes reach `PARALLEL_SORT_MIN_BYTES` (8 MiB); below the threshold it uses the
  serial in-memory sort. `--explain` reports eligible sort stages and the threshold.
- Thresholds are named constants passed into the planner. Tests call the planner and
  runtime with small threshold values; the CLI exposes no hidden tuning environment
  variables for parallelism.

**Chunked prefix algorithm:**

1. Split the mmap at newline boundaries into `workers * 4` byte ranges of roughly equal
   size (a trailing unterminated line is a valid final record; no record is ever split
   across chunks). Chunk count is capped by the available newline breaks; fewer than two
   chunks runs serial. Chunk metadata is slices into the mmap.
2. Assign chunks round-robin to `workers` scoped threads. Each worker builds its own
   operator chain from the frozen `StageOp` specs, so scratch buffers and operator state
   are per worker.
3. Each worker checks a shared stop flag per batch, emits borrowed slices into reusable
   output batches, and sends them over its own bounded `sync_channel`. Bound the channel
   to two batches per worker (batch size is a named constant, 256 KiB).
4. The collector drains chunk indices in input order from the owning worker channel.
   This enforces deterministic output and bounded memory (`workers × (scratch + 2
   batches)`, independent of total input size beyond the largest single record).
   Backpressure blocks fast workers until their chunk is consumed.
5. Each chunk result carries per-stage status evidence. `grep` status aggregates as
   "any selected line"; the pipeline exit status still comes only from the last stage.
   For `jq` malformed JSON, a worker stops at its first parse error and keeps the valid
   prefix; the collector emits chunks in order, emits the error chunk's valid prefix,
   then stops without later chunks. This reproduces serial `jq` stdout and exit status.
6. If a downstream stage (`head`) stops pulling, the collector sets the stop flag, drops
   the channels, and joins all workers. No SIGPIPE diagnostics are printed. Worker and
   channel errors are typed values. A thread-spawn failure before any output re-runs the
   serial chain; no worker panics are expected, and a joined panic maps to an internal
   error.

**Parallel sort algorithm:**

- When a sort stage's collected input reaches `PARALLEL_SORT_MIN_BYTES` and jobs > 1,
  split the collected records into `workers * 4` index ranges and sort each range in
  parallel with the exact serial comparator (including reverse and last-resort tie-break
  rules pinned against host `sort`). Then k-way merge the sorted ranges in order with
  the same comparator. `-u` removes records equal under the exact duplicate rule during
  merge. Output is byte-identical to the serial sort result. Memory remains in-memory
  sort memory plus index arrays; external sort is post-MVP.
- `awk` sum is deliberately not chunked: changing floating-point addition order can
  change the `%.6g` result and break byte parity. Parallel reductions need a fixed
  reduction tree and are deferred.

`--explain` prints `Parallel: enabled (...)` with jobs, threshold, prefix stage range,
and parallel-sort stages, or `Parallel: serial (reason: ...)`. It computes the
`ParallelPlan` from metadata only and never spawns workers or compiles JIT code.

### 3.8 Tier 2 JIT (`pipejoin-jit`)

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

### 3.9 Dependencies (initial, minimal)

- `memchr` (line scans, literal search), `memmap2` (mmap input), `thiserror` (errors)
- `simd-json` (JSONL parse for `jq`)
- Cranelift crates (`cranelift`, `cranelift-jit`, `cranelift-module`) for Tier 2
- `blake3` (cache key), `libc` (host formatting / fstat where std is insufficient)
- Threads and bounded queues use `std::thread::scope` and `std::sync::mpsc::sync_channel`;
  no async runtime, no thread-pool crate, no shell parser crate, no external compiler or
  linker.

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
   Covers fused, partial fallback, whole fallback, Tier 2 awk sum, and new operators
   (`tail`, `tr`, `sed -n`). For fully supported pipelines, each case runs with
   `--jobs 1`, default jobs, and explicit `--jobs 4`; all runs must match each other and
   the host reference byte-for-byte. The suite includes a fixture at or above the
   parallel threshold; unit/integration tests pass smaller thresholds directly to the
   planner and runtime.
4. **Parallel tests:** chunk boundary at every position inside a line, record longer
   than a chunk, round-robin worker backpressure, early `head` stop cancels workers,
   `jq` parse error at various chunk positions and ordering, `grep` no-match status
   across chunks, sort tie/`-u` merge parity, spawn-failure serial fallback, explain
   serial reasons (small, streamed, multiple files, fallback, `--jobs 1`, no chunk-safe
   leading stage), and parallel explain line.
5. **Fallback tests:** unknown command, unsupported flag, control operators, redirects,
   missing file, SIGPIPE/early head stop, child exit codes, no zombies, no deadlock
   (timeout).
6. **Cache tests:** hit, miss, corrupt file, wrong target header, read-only dir,
   concurrent writers, `PIPEJOIN_CACHE_DIR` override.
7. **CI:** Linux and macOS run fmt + clippy + tests + parity smoke + release build.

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
- `tail` default 10, N=1, N<lines, N>lines, no trailing newline, binary; N=0, `+N`,
  `-c`, files fall back.
- `tr` translation, `-d`, `-s`; short SET2 per host reference; escapes and ranges;
  CRLF, NUL, binary; squeeze across line boundaries; POSIX classes and `-c` fall back.
- `sed -n 'Np'` and `'N,Mp'`: single line, range, out-of-range, no trailing newline,
  binary; substitution, `$`, `-e`, files fall back.
- parallel chunk boundaries: line split never occurs; every chunk split position around
  a newline gives identical output; `jq` malformed line in chunk k emits only chunks
  before k and the valid prefix of chunk k, with serial exit status.
- parallel sort: exact tie ordering, `-r`, `-u`, equal-key lines match `--jobs 1` and
  host `sort`; below threshold uses serial.
- `--jobs` validation (`0`, negative, >256, non-integer exit 2); `--explain` shows
  `Parallel: serial (...)` for each serial reason and `Parallel: enabled (...)` for a
  large regular fully supported pipeline.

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
  It runs the canonical log pipeline with default jobs and with `--jobs 1` and reports
  parallel scaling (`serial ms / parallel ms`) separately from shell speedup.
- **Launch bar:** median wall-clock speedup ≥ 10x with default settings on the 128 MiB
  log pipeline on the local Apple-silicon dev machine; the serial (`--jobs 1`) run is
  also ≥ 10x, and the default-jobs run is no slower than `--jobs 1` beyond noise. `pj`
  is faster than the shell pipeline on a 1 MiB fixture including cold start. Report
  measured numbers; never hardcode a claim that the harness did not measure.
- Zero-copy goals: borrowed records through grep/cut/awk/jq/tr where possible; chunks
  borrow mmap slices; reusable scratch buffers and output batches; no per-line heap
  allocation in the fused hot path (checked by inspection and allocation-sensitive
  benchmarks; Sort, tail, and uniq state are the documented exceptions). Parallel
  memory is bounded by workers × (scratch + 2 output batches), not total input size
  beyond the largest single record.

---

## 6. Risks and Mitigations

| Risk | Mitigation |
| --- | --- |
| Parity bugs on newline/exit/padding edge cases | Pin every edge case in +differential tests per host; CI on macOS + Linux; fallback when unsupported. |
| awk/jq/grep semantics creep | Strict supported syntax table; all other forms detected at parse and sent to fallback. |
| JIT executable memory or cache loading fails on a platform | Return typed JIT errors; stage falls back to host `awk` via OS pipes; never panic; cache is optional. |
| Hybrid fallback deadlock/zombies/SIGPIPE | Threads + explicit pipe closure + wait/kill-on-drop; integration tests with timeouts and early head. |
| `sort` memory blowup on huge inputs | Document in-memory limit; post-MVP external merge sort; demo fixture is bounded. |
| Parallel output or exit-status divergence | Ordered collector by chunk index; `--jobs 1` is the reference path; parity matrix compares jobs=1/auto/4 and host; `jq` errors stop in chunk order; FP reductions (`awk` sum) stay serial. |
| Worker deadlock, memory growth, or oversubscription | Round-robin static chunks, bounded per-worker channels drained in order, early-stop flag on downstream `head`, default jobs capped at 32, explicit `--jobs` validated; timeout integration tests; serial fallback for ineligible inputs. |
| Parallel sort tie/newline mismatch | Serial and parallel sort share one exact comparator and host-pinned newline rules; parity tests cover ties/`-r`/`-u`; below-threshold and `--jobs 1` use serial. |
| Locale differences | Normative C-locale byte semantics; reference commands run with `LC_ALL=C`; document divergence outside C locale. |
| Pedantic Clippy + complexity < 10 slows work | Set lints and thresholds in first ticket; small modules; centralized documented allow list only for noisy pedantic lints. |
| Performance target missed | Measure early with bench ticket; optimize hot scans via `memchr`/`memmem`, scratch reuse, and buffered I/O before launch. |
| Launch claims become stale | README numbers come from `just bench`; link exact hardware and commands; limitations listed clearly. |

---

## 7. INQUIRE Review (Explicit Evaluation)

No specialized subagent files exist yet in `.opencode/agent/`; the plan was reviewed
from each required perspective explicitly:

- **Product designer:** The one-minute demo is clear. Keep scope to log + JSONL
  pipelines and `--explain`; do not add shell hooks or a website for v0.1. Parallelism
  should be invisible by default: bytes first, `--jobs` for control, `--explain` shows
  the plan. Agent commands (`tail`, `tr`, `sed -n`) make the tool useful in agent
  workflows without widening fallback risk. README must show copy-paste commands and
  honest limitations. **Accepted.**
- **Systems architect / engineering manager:** The crate boundaries match ADR-0001.
  Tier 2 is deliberately reduced to one awk sum form so Cranelift does not delay
  launch; future expressions extend the same JIT contract. Two simple passes prove the
  pass framework; projection pruning and predicate pushdown are deferred instead of
  half-built. Host-native formatting plus C-locale semantics resolves the GNU/BSD risk
  in favor of user-visible transparency. Parallelism uses `chunk_safe` operator
  metadata, a pure IR planner, scoped threads with bounded channels, ordered collection,
  and a parallel sort merge with the exact serial comparator; no thread-pool dependency.
  Floating-point `awk` sum stays serial to preserve byte parity. **Accepted with these
  refinements.**
- **QA engineer:** Added explicit edge-case list, differential fuzz harness, fallback
  tests, cache corruption/concurrency tests, and cross-platform CI. Parity must compare
  against actual local reference binaries, not hand-written expectations. Also added a
  jobs matrix (`--jobs 1` / default / 4 vs host), chunk-boundary tests, `jq` error-order
  tests, sort-merge tie tests, and parallel explain snapshots. **Accepted.**
- **User intent:** Private GitHub repo `cyrusradfar/pipejoin`, then public launch later.
  Launch deliverable includes README, reproducible benchmark, release binaries, and a
  checkpoint. User requested the data-parallel fast path and an audit of common agent
  and subagent commands. Making the repo/release public requires explicit go-ahead at
  release time. **Aligned.**

### REFINE decisions (80/20)

- **In:** Tier 1 operator set including `tail`, `tr`, and `sed -n`; hybrid fallback;
  `--explain` with parallel plan; `--jobs`; data-parallel fused chunk executor for
  large regular inputs; parallel sort merge; one Tier 2 awk sum with content-addressed
  cache; parity fuzz harness with jobs matrix; benchmark demo with parallel scaling;
  release artifacts; Homebrew tap ticket.
- **Deferred:** shell hooks (`zsh`/`bash`/`fish`), projection pruning and predicate
  pushdown passes, regex grep, `-i`, full awk/jq, `jq -c`, `rg` supported subset,
  `sed` substitution, other coreutils commands, locale-aware collation, external sort,
  parallel reductions for `wc` and `awk` sum, Windows, crates.io publishing, website.
- **Cut from launch-critical:** any feature that does not strengthen the 60-second HN
  demo or the trust story.

### Open questions / structural gates

- None for planning. At release time, two user gates remain: approval to make
  `cyrusradfar/pipejoin` public, and approval to create/use a public Homebrew tap.

---

## 8. Post-MVP Roadmap (not v0.1)

- More operators and flags (`rg` subset, `sed` substitution, `grep -c/-i`, `head -c`,
  `tail -c`/`+N`, `cut -c`, `sort -k/-t`, `jq -c`, full `tr` classes).
- Additional IR passes: projection pruning, predicate pushdown, limit pushdown.
- Parallel reductions (`wc`, `awk` sum) with fixed-order reduction, and more chunk-safe
  operators.
- More Tier 2 expressions and cache instrumentation; Cranelift lowering for custom
  predicates and arithmetic projections.
- External merge sort for unbounded files and streaming JSON arrays.
- Shell hooks for transparent pre-compilation.
- Homebrew tap automation, crates.io publication, install script polish, and a small
  docs site if demand exists.
