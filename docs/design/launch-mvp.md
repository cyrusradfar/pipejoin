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
   scales across cores with `--jobs` (default: auto) on large NUL-free regular inputs
   without changing output bytes.
2. **Trust.** stdout and exit status match the host platform's reference utilities
   byte-for-byte for the supported subset. Unsupported commands, flags, or unproven
   binary/streamed inputs fall back to OS pipes; they never fail the user's pipeline.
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
- Uses available CPU cores on large NUL-free regular files without changing one output byte.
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
| `grep` | `grep [-aFv] PATTERN` (stdin; `-a` raw bytes; `-F` fixed; `-v` invert) | 1 | BRE metacharacters without `-F`, other flags, file args; plain `grep` without NUL-free proof → host fallback |
| `cut` | `cut [-d C] -f LIST` (single-byte delimiter, default tab; `LIST` = `N`, `N-M`, comma list) | 1 | other flags, multi-byte delimiter, `-s`, `-c`, file args |
| `awk` (project) | `awk '{print $N[, $M...]}'` (`N >= 1`, default whitespace fields) | 1 | `$0`, `-F`, variables, expressions, other programs; no NUL-free proof → host fallback |
| `awk` (sum) | `awk '{VAR += $N} END {print VAR}'` | 2 | any other program; no NUL-free proof → host awk fallback; JIT unavailable → OS-pipe fallback |
| `jq` | `jq -r '.name'` or `jq -r '.a.b'` simple identifier path | 1 | other flags, filters, pipes, literals, indexing, functions |
| `sort` | `sort [-nru]` (combined flags allowed; in-memory) | 1 | `-k`, `-t`, files, other flags |
| `uniq` | `uniq` or `uniq -c` (stdin) | 1 | other flags, file args |
| `wc` | `wc -l` (stdin) | 1 | other flags, file args |
| `head` | `head`, `head -n N`, `head -nN` (non-negative N) | 1 | negative N, `-c`, files |
| `tail` | `tail`, `tail -n N`, `tail -nN` (positive N, default 10; stdin) | 1 | non-positive N, negative/`+N`, `-c`, files, other flags |
| `tr` | `tr SET1 SET2`, `tr -d SET1`, `tr -s SET1` (literal bytes, escapes, ranges) | 1 | classes, `-c`/`-C`/`-t`, combined `-ds`, other flags |
| `sed` | `sed -n 'Np'` or `sed -n 'N,Mp'` (stdin; 1-based inclusive line range, `1 <= N <= M`) | 1 | `N > M`, substitution, regex, `$`, file args, other flags |
| anything else | — | fallback | run through OS pipes (`/bin/sh -c`) |

Literal-safe `grep` pattern rule: without `-F`, the pattern is handled as a literal only
when it contains none of the POSIX BRE special bytes `. [ \ * ^ $` and does not start
with `-`. All other patterns go to fallback; let real `grep` handle regex semantics.

`grep` binary/NUL rule: host `grep` binary detection depends on host buffering: when NUL
bytes appear, host tools may suppress matched lines and print a host-specific binary-file
message on stdout. A fused line filter must not guess that behavior.

- `grep -a` is Tier 1 raw byte filtering, matching host `grep -a` on text and binary
  input, and is chunk-safe.
- Plain `grep` (without `-a`) is fused only when planning proves its input is NUL-free:
  one regular source with `nul_free = true` and no upstream opaque run or stage whose
  `can_introduce_nul` property is true. Otherwise planning lowers that stage to an opaque
  host `grep` fallback. The host child keeps the original pipe/file topology. In a
  leading `cat FILE | ...`, the fused source streams `FILE` through an OS pipe to the
  host `grep` child; never rewrite it to a `FILE` argument, because host `grep` buffering
  and binary detection differ between regular-file and pipe input.
- `awk` print-field and Tier 2 `awk` sum also require a NUL-free proof. Host `awk` stops
  records at NUL on tested hosts; a fused byte parser must not guess that behavior.
  Without proof, the stage lowers to host `awk` through the OS-pipe fallback.
- `jq -r` raw strings can decode `\u0000` to NUL; `tr` translation can map a byte to NUL
  via `\000`. Both set `can_introduce_nul = true` when they can do so. Other supported
  operators preserve NUL-freeness of their input (and `tr -d`/`tr -s` cannot introduce
  NUL). Because two of these stages can produce NUL, a downstream plain `grep` or `awk`
  must fall back even when the source file is NUL-free.

`sort` defaults to C-locale bytewise order. `-n` follows numeric order, `-r` reverses,
`-u` removes duplicates, and combinations are supported. Serial `sort` pins the exact
ordering, last-resort tie-break, and `-u` retention rules against host `sort` for every
supported flag combination. Parallel sort uses the same comparator and retention rule,
so its output is byte-identical to serial `sort` and host `sort`. Sort materializes input
in memory for v0.1; external merge sort is post-MVP.

`jq -r` supports a serial stream of one or more JSON values separated by JSON whitespace.
This covers JSON Lines, concatenated values, and pretty-printed multi-line JSON. It
matches `jq` 1.7.1 stdout and exit status for the simple path operations above, including
scalar/container values, missing paths, non-object inputs, and partial stdout before a
parse or type error; stderr text is not byte-pinned. Projected raw strings decode JSON
escapes (including `\u0000`). Objects and arrays are printed in `jq` 1.7.1 pretty layout
with original key order; numbers follow `jq` 1.7.1 numeric formatting (including literal
preservation/canonicalization rules). A generic Rust debug or `f64` printer is not parity.
Because values can cross lines and error order matters, `jq` is serial in v0.1
(`chunk_safe = false`).

`tail` uses a bounded ring buffer for the last N records. `tr` supports POSIX byte sets
made of literal bytes, escapes (`\\`, `\n`, `\t`, `\r`, octal `\NNN`, including `\000`),
and ranges (`a-z`); POSIX classes (`[:space:]`) fall back. `sed -n` supports only simple
line-range printing from stdin; any other `sed` script falls back. Each operator follows
host-native output and final-newline behavior, pinned by parity tests.

**Chunk-safe for parallel execution:** `grep` (when fused, including `-a`), `cut`, `awk`
print-field, and `tr` translation/`-d` (not `tr -s`) are line-local or byte-local and can
run in parallel chunks when the single regular input is NUL-free and at least 8 MiB. `jq`,
`head`, `tail`, `sed -n`, `uniq`, `wc -l`, and `awk` sum run serially; `sort` has a
dedicated parallel merge path. See §3.7.

### 2.3 Unsupported input never breaks the pipeline

Three fallback layers, in order:

1. **Whole-pipeline fallback.** If the pipeline uses shell syntax outside the v0.1
   simple pipeline grammar (redirection, `&&`, `||`, `;`, command substitution,
   variable expansion, globs, subshells, background `&`, unquoted tilde prefixes,
   comments, newlines/line continuations, reserved words or compound commands), execute
   the original string with `/bin/sh -c`. `--explain` labels it `Whole-pipeline fallback`.
2. **Stage/run fallback.** If a stage is unknown, uses unsupported flags, or loses its
   NUL-free proof (plain `grep`, `awk` print, `awk` sum), execute contiguous opaque
   stages with `/bin/sh -c` and connect them to fused supported runs with standard OS
   pipes. The host child keeps the original pipe/file topology. Never rewrite a piped
   plain `grep` into a file-operand `grep` when it falls back.
3. **Tier 2 fallback.** If Cranelift compilation or cache loading fails for a Tier 2
   stage, execute that stage as an opaque stage through the OS-pipe path.

Quoting rules: the lexer follows POSIX quoting for literal words (single quotes, double
quotes, backslash escapes). Literal `$` inside single quotes is data (needed for
`awk '{print $1}'`). Shell-expanding constructs (unquoted `$`, backticks, glob bytes,
redirections, control operators) force whole-pipeline fallback. Inside double quotes, a
backslash only escapes `$`, backtick, `"`, `\`, and newline; before any other byte it is
literal data. Escaped `\$` inside double quotes is a literal `$`. Unquoted leading `~`
(tilde expansion), `#` at word start (comment), unquoted newline or backslash-newline,
and reserved/compound shell words (`!`, `{`, `}`, `case`, `do`, `done`, `elif`, `else`,
`esac`, `fi`, `for`, `if`, `in`, `then`, `until`, `while`, plus `select`, `time`, `coproc`,
`function`, `[[`, `]]`) also force whole-pipeline fallback. Quoted or escaped forms are
literal data. Malformed simple pipeline syntax (empty stage, leading/trailing `|`) also
returns whole-pipeline fallback so `/bin/sh` owns the error behavior and exit status.

### 2.4 Stream, exit-status, and error contract

- **Byte safety:** non-JSON stages operate on bytes. NUL bytes, invalid UTF-8, CRLF,
  empty input, and missing final newlines are in scope. Plain `grep` and all `awk` forms
  use host fallback unless the input is proven NUL-free (see §2.2); `grep -a`, `cut`,
  `sort`, windows, and `tr` handle raw NUL bytes directly with parity tests.
- **stdout parity:** stdout bytes must equal the host reference pipeline.
- **Exit status:** the pipeline exit status is the **last stage's** status, matching
  default shell behavior (no `pipefail`).
  - `grep`: 0 when at least one line is selected, 1 when none are selected.
  - `cat` missing file: diagnostic to stderr, continue remaining files, stage status 1;
    if a later stage is last, that later stage's status is the pipeline status.
  - `head` early stop: stop upstream work silently; do not print broken-pipe errors.
  - `jq` parse errors: match `jq` 1.7.1 status code and pinned stdout behavior.
  - A fallback child terminated by a signal maps to the shell convention exit status
    `128 + signal`; the last stage still controls the pipeline status.
- **stdout only is byte-pinned.** stderr diagnostics are readable and useful, but not
  byte-identical to reference tools.
- **Output newline rules are per operator.** Example: `grep` and `awk print` add a
  newline; `cut`, `head`, `uniq`, and other filters follow the host's per-input
  final-newline behavior (parity tests pin whether absence is preserved or a newline is
  added). Every rule is pinned by parity tests, never guessed from one example.
- **Hybrid concurrency:** spawned fallback children inherit stderr, wait cleanly, and are
  killed/reaped if a fused downstream stage stops early. No zombie or deadlock leaks.

### 2.5 `--explain` output

`pj --explain` parses, probes the input profile (metadata plus a read-only NUL scan when
required by §3.7), applies profile lowering and passes, and plans only. It does not
execute stages, write pipeline stdout, or compile Tier 2 code. A missing option or
unreadable/missing input becomes `Streamed`; the probe may mmap-read one regular input to
compute `nul_free`. It prints:

- the original pipeline;
- for a parsed simple pipeline, one line per original stage with index, command, operator
  kind, tier, fusion group, and source/removed/barrier/supported/opaque marker;
- a summary: supported stage count, fused group count, Tier 1/Tier 2 counts, processes
  spawned by Pipejoin, forks eliminated, OS-pipe copies eliminated, fallback boundaries;
- a parallel line: effective worker policy from `--jobs`/default, thresholds, whether the
  fast path is eligible, the parallel prefix range (possibly `none`), eligible parallel
  sort stages (possibly `none`; used when collected bytes reach the sort threshold), or
  the serial reason with precedence: `fallback present`, `jobs=1`, `multiple files`,
  `streamed input`, `small input`, `binary input`, `no chunk-safe leading stage or sort
  stage`.

Count definitions use the original parsed stage count `N` (not the lowered stage list).
Identity `cat` removal and leading `cat FILE` source extraction retain explain rows
(marked removed/source) so their eliminated processes and boundaries still count. For a
parsed simple pipeline with `N` original stages and `N - 1` stage boundaries:

- A boundary with a supported stage on both sides is eliminated: it removes 1 fork and 1
  OS pipe copy compared with the shell pipeline. This holds across fusion-group barriers
  such as `Sort`, because all supported stages run in one process with no OS pipe.
- A boundary with an opaque stage on either side is a fallback boundary (inside an opaque
  run, or bridged with an OS pipe between an opaque run and a supported run).
- `forks eliminated + fallback boundaries = N - 1`.
- `pipe copies eliminated = forks eliminated`.
- Planned processes = `1 + number of opaque runs` (the `pj` process plus one `/bin/sh -c`
  child per opaque run; internal shell stages of an opaque run are owned by that shell).

Whole-pipeline fallback has no parsed stage plan. Explain prints the original pipeline,
`Whole-pipeline fallback`, and `Parallel: serial (reason=fallback present)`; it does not
compute stage, fusion, or fork counts because `/bin/sh -c` owns the whole pipeline.

### 2.6 Agent and subagent pipeline audit

Agents and subagents run many shell pipelines. The v0.1 surface targets the high-value
ones. Unsupported tools stay usable through fallback; they do not block the pipeline.

| Agent workflow | Common commands | v0.1 decision |
| --- | --- | --- |
| Code search | `rg`, `grep`, `git grep` | Literal `grep` fused (Tier 1) on NUL-free regular inputs; `grep -a` raw mode fused; plain `grep` on streaming/binary inputs delegates to host fallback. `rg` and `git grep` stay opaque fallback: `rg` is already parallel and its flag/output surface is too large for this MVP. Downstream fused stages still work around them. `rg` subset is a roadmap candidate. |
| File and output windows | `head`, `tail`, `sed -n`, `wc -l` | `head`, `tail`, `wc -l`, and simple `sed -n 'N,Mp'` fused (Tier 1). |
| Text shaping | `cut`, `awk` print, `tr`, `sed` substitution | `cut`, `awk '{print $N}'`, and `tr` translation/delete/squeeze fused (Tier 1). `sed` substitution and regex fallback. |
| JSON logs and tool output | `jq -r '.a.b'`, `jq -c`, `yq` | Simple `jq -r` path fused serially for streams of JSON values (JSONL or pretty-printed). `jq -c`, filters, `.[]`, functions, and `yq` fallback. |
| Aggregation | `sort`, `uniq`, `wc -l` | All fused (Tier 1), with parallel chunk sort + merge when collected input reaches the 8 MiB threshold. |
| Process and agent control | `xargs`, `find`, `fd`, `tee`, `git`, `gh`, `curl`, `opencode`, `claude`, `python`, `node`, `bash` | Opaque fallback. These spell process/file/network semantics or have large flag surfaces. `/bin/sh -c` preserves exact behavior. |
| Agent stream shaping | `printf`, `echo`, `cat`, `tr '\n' ' '`, `jq -r`, `head`, `tail` | `cat` source/identity, `tr`, `jq -r` (serial), `head`, `tail` fused. `printf`/`echo` are usually first-stage generators; fallback for v0.1. |

Reasoning: keep the operator set small, byte-exact, and cheap to verify. `tail`, `tr`,
and `sed -n` line ranges cover common log and output-shaping pipelines. Plain `grep`,
`awk` print, and `awk` sum fuse only on NUL-free proof; binary or streamed inputs fall
back to host tools and still match their stdout and status. `rg`, `fd`, `xargs`, and full
`sed`/`jq` are deliberately fallback for v0.1 because their semantics are large or
process-oriented, not because they are excluded from the vision.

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
`just build`, `just parity`, `just parity-full`, `just bench`, `just demo`, `just verify`
(fmt-check → clippy → test → parity smoke → release build).

### 3.2 Data flow

```text
pipeline string
  → pipejoin-syntax lexer (words, raw spans, unsupported-syntax flag)
  → pipejoin-ops command adapters (per-command flag parsing → candidate IR stages or opaque)
  → pipejoin-runtime input probe → InputProfile (metadata + read-only NUL scan when needed)
  → pure pipejoin-ir planning:
       apply_input_profile (NUL-sensitive stages → opaque when unproven)
       PassManager (identity cat removal, fusion grouping, explain counts)
       plan_parallelism (final IR + InputProfile + jobs + thresholds → ParallelPlan)
  → pipejoin-runtime execution:
       fused supported runs run in-process over mmap/buffered input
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
- Unrecognized shell constructs, malformed quotes, and malformed simple pipeline syntax
  (empty stage, leading/trailing `|`) return `WholeFallback` so `/bin/sh` owns the error
  behavior and exit status. Empty/whitespace-only input returns `Empty`.
- POSIX quoting rules from §2.3 apply; double-quote backslash escaping follows POSIX, not
  C.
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
- `Tier::{Tier1, Tier2}` and
  `StageProperties { tier, materializing, chunk_safe, requires_nul_free_input, can_introduce_nul }`.
  Adapters set these properties from the operator contract; planners read them and never
  hardcode command names.
  - `chunk_safe`: true for fused `grep` (including `-a`), `cut`, `awk` print-field, and
    `tr` translate/`-d`; false for `jq`, `tr -s`, `sort`, aggregates, windows, and range.
  - `requires_nul_free_input`: true for plain `grep` (without `-a`), `awk` print-field,
    and `awk` sum.
  - `can_introduce_nul`: true for `tr` translation when SET2 maps a byte to NUL, and
    conservatively for `jq -r` (raw strings can emit NUL). False for the other supported
    operators.
  - `materializing`: true for `Sort` (needs all input before emitting); false for
    stateful streaming operators such as `tail`, `uniq`, and aggregates.
- `InputProfile`:
  `SingleRegular { size_bytes: u64, nul_free: bool }`, `Streamed`, or `MultipleFiles`.
  `nul_free == true` means a proven NUL-free regular source; unscanned or unreadable
  sources are never reported as `true`.
- Pure profile lowering: `apply_input_profile(ir, &InputProfile) -> PipelineIr` walks the
  items tracking NUL-free proof. A `SingleRegular` source with `nul_free` starts proven
  (an empty file is vacuously NUL-free); `Streamed`, `MultipleFiles`, and unproven
  regular sources are not proven. A stage with `requires_nul_free_input` becomes an
  `OpaqueRun` with its original raw text when incoming proof is false. An existing opaque
  run resets proof to false. A kept stage leaves proof true only when input was proven
  and `can_introduce_nul` is false. This runs before passes so fusion and explain counts
  see the real fallback.
- `Pass` trait: `fn name(&self) -> &'static str; fn run(&self, ir: PipelineIr) -> Result<PipelineIr, PassError>;`
  Passes are pure IR-to-IR transformations and return a new plan.
- `PassManager` runs passes in order. Initial passes:
  - `DropIdentityCatPass`: remove bare `cat` stages that are identity.
  - `FuseStreamingPass`: group consecutive supported non-materializing stages into
    streaming fusion groups; each materializing `Sort` is its own supported barrier group;
    opaque runs break groups. A group boundary between supported groups is an
    optimization scope, not a process or pipe boundary. The pass also computes explain
    counts from §2.5 using supported-vs-opaque stage boundaries and original stage rows.
- Future passes (`ProjectionPruningPass`, `PredicatePushdownPass`) plug in without
  changing the fusion loop or operator traits.

`Source` from leading `cat FILE...` is parsed by the `cat` adapter; `OpaqueRun` carries
the original raw shell text for one or more contiguous unsupported or lowered stages.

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
- Operator properties are declared by each adapter/operator, not checked by command name
  in the engine. `chunk_safe` means output for a byte range of whole records depends only
  on those records and records combine without changing aggregate semantics. Version 0.1
  marks fused `grep` (including `-a`), `cut`, `awk` print-field, and `tr` translate/`-d`
  as chunk-safe. `jq -r`, `tr -s`, aggregates, windows, and range are not chunk-safe;
  `sort` has its own parallel merge path. `requires_nul_free_input` marks plain `grep`,
  `awk` print-field, and `awk` sum. `can_introduce_nul` marks NUL-producing `tr`
  translations and, conservatively, `jq -r`.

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
- **Fused engine:** builds the operator chain from a supported run, including streaming
  fusion groups and supported barriers, pushes records, propagates `finish` in order,
  tracks each stage status, and returns the last stage's status. Write/read I/O errors are
  typed and mapped to the correct stage/exit status.
- **Parallel executor:** runs the chunk-safe prefix and/or parallel sort described in
  §3.7. It uses `std::thread::scope` and bounded `std::sync::mpsc::sync_channel`; no
  thread-pool crate is added. Spawn failure before any output falls back to the serial
  chain. All setup errors are reported as values, never panics.
- **Hybrid orchestrator:** partitions items into maximal contiguous supported runs and
  opaque runs. Supported runs execute in one process and connect their fusion groups and
  barriers in memory with no OS pipe. Only opaque boundaries create OS pipes: each opaque
  run runs via `/bin/sh -c <raw>` with piped stdin/stdout and inherited stderr, and the
  consuming/producing supported runs or children run in threads where needed to avoid
  deadlock. Unused pipe ends are closed; all children are waited, killed if a downstream
  stop requires it, and reaped. The final status is the last stage's status. Stage/whole
  fallbacks preserve shell expansion and glob semantics because `/bin/sh` sees the raw
  text and the original pipe/file topology.

### 3.7 Data-parallel execution (`pipejoin-ir` planner + `pipejoin-runtime`)

The parallel planner is a pure function in `pipejoin-ir`, run after profile lowering
and passes: `plan_parallelism(ir, &InputProfile, jobs, thresholds) -> ParallelPlan`.
`ParallelPlan` records effective jobs, thresholds, `prefix` (optional stage range),
`parallel_sort` (eligible `Sort` stage indices), and a `serial_reason`.

**Input profile probe (`pipejoin-runtime`):**

- A single regular file from leading `cat FILE` or regular redirected stdin becomes
  `SingleRegular { size_bytes, nul_free }`. Leading `cat` with multiple files becomes
  `MultipleFiles`. Pipes, FIFOs, character devices, sockets, and missing/unreadable
  inputs become `Streamed`.
- Metadata comes from `fstat`/path metadata. When any stage has
  `requires_nul_free_input` or a `SingleRegular` input is at least
  `PARALLEL_PREFIX_MIN_BYTES`, the probe does a read-only `mmap` scan for NUL with
  `memchr` to set `nul_free`. A zero-length regular file is vacuously NUL-free without a
  mapping. Unscanned/unproven inputs are `nul_free = false`. Probing executes no stages
  and writes no pipeline output; `--explain` uses the same probe.

**Serial reason precedence (deterministic):**

1. `fallback present`: opaque run or whole-pipeline fallback.
2. `jobs=1`: effective worker count is 1 (`--jobs 1` or a single-core default).
3. `multiple files`: `InputProfile::MultipleFiles`.
4. `streamed input`: `InputProfile::Streamed`.
5. `small input`: `SingleRegular` below `PARALLEL_PREFIX_MIN_BYTES` (8 MiB default).
6. `binary input`: `SingleRegular` with `nul_free == false`.
7. `no chunk-safe leading stage or sort stage`: no leading chunk-safe prefix and no
   `Sort` stage.

**Eligibility and plan (v0.1):**

- Effective jobs: `--jobs N` validated `1..=256`; default `available_parallelism` capped
  at 32. Explicit `--jobs 1` forces serial.
- The base profile must pass steps 1–6 above.
- **Parallel prefix:** longest leading run of stages with `StageProperties.chunk_safe`
  true. In v0.1: fused `grep` (including `-a`), `cut`, `awk` print-field, and `tr`
  translate/`-d`; `jq -r`, `tr -s`, `sort`, aggregates, windows, and range are not
  chunk-safe. The prefix may be empty.
- **Parallel sort:** every `Sort` stage in the fully supported pipeline is listed as
  parallel-sort eligible, even when the prefix is empty (for example a first-stage
  `sort`). At runtime a listed sort uses the parallel path only when its collected record
  bytes reach `PARALLEL_SORT_MIN_BYTES` (8 MiB default); below threshold it uses serial
  in-memory sort. `--explain` reports eligible sort stages and the threshold. A plan with
  an empty prefix and at least one sort stage is enabled with `prefix=none`.
- Thresholds are named constants passed to the planner and runtime. Tests pass small
  values directly; the CLI exposes no parallelism tuning environment variables.

**Chunked prefix algorithm:**

1. Split the mmap at newline boundaries into `workers * 4` byte ranges of roughly equal
   size (a trailing unterminated line is a valid final record; no record is ever split
   across chunks). Chunk count is capped by available newline breaks; fewer than two
   chunks runs serial. Chunk metadata is slices into the mmap.
2. Assign chunks round-robin to `workers` scoped threads. Each worker builds its own
   operator chain from the frozen `StageOp` specs, so scratch buffers and operator state
   are per worker.
3. Each worker checks a shared stop flag per batch, emits borrowed slices/copies into
   reusable output batches, and sends them over its own bounded `sync_channel`. Bound the
   channel to two batches per worker (batch size is a named constant, 256 KiB).
4. The collector drains chunk indices in input order from the owning worker channel.
   This enforces deterministic output and bounded memory (`workers × (scratch + 2
   batches)`, independent of total input size beyond the largest single record).
   Backpressure blocks fast workers until their chunk is consumed.
5. The collector feeds the ordered prefix output into any remaining serial stages in the
   same process (for example `jq`, `sort`, `uniq`, `head`). These stages see the exact
   serial record order; `jq` is never chunked. Each chunk carries per-stage status
   evidence; `grep` aggregates as "any selected line". The pipeline status is only the
   last stage's status.
6. If a downstream serial stage stops pulling (`head`), errors, or returns a status
   (for example a `jq` parse/type error after emitting earlier output), the collector
   records that stage's result, sets the stop flag, drops all worker channels, and joins
   all workers. Serial `jq` stdout and exit status are preserved. No SIGPIPE diagnostics
   are printed. Worker and channel errors are typed values. Any thread-spawn failure
   before output stops/joins spawned workers and runs the serial chain; a joined panic
   maps to an internal error.

**Parallel sort algorithm:**

- When an eligible sort's collected record bytes reach `PARALLEL_SORT_MIN_BYTES` and
  jobs > 1, split the collected records into `workers * 4` index ranges and sort each
  range in parallel with the exact serial comparator (including reverse and last-resort
  tie-break rules pinned against host `sort`). Collected records keep their input indices
  through chunk sorting. Then k-way merge the sorted ranges in order with the same
  comparator. For `-u`, merge applies the exact serial duplicate/retention rule (pinned
  against host), so output is byte-identical to serial `sort` and host `sort`. First-stage
  sort with an empty prefix uses the same path. Below threshold or jobs = 1 uses the
  serial sort unchanged. Memory remains in-memory sort memory plus index arrays; external
  sort is post-MVP.
- When sort follows a parallel prefix, prefix workers feed the ordered collector into
  sort collection first; the parallel merge starts after collection completes. When
  prefix is empty, sort reads directly from the input source before parallel merge.
- `awk` sum is deliberately not chunked: changing floating-point addition order can
  change the `%.6g` result and break byte parity. It stays serial, and its Tier 2 kernel
  keeps a running accumulator across batches (§3.8).

`--explain` prints `Parallel: enabled (jobs=..., prefix=stages A-B|none,
parallel_sort=stages ...|none, thresholds=...)` or `Parallel: serial (reason=...)` using
the exact precedence above. It computes the plan from the profile/metadata and never
spawns workers or compiles JIT code. Runtime may still use the serial path for an enabled
plan when fewer than two record chunks exist or a listed sort collects less than the sort
threshold.

### 3.8 Tier 2 JIT (`pipejoin-jit`)

v0.1 ships one narrow Tier 2 expression, enough to prove the two-tier model and artifact
cache:

- Supported program: `awk '{VAR += $N} END {print VAR}'` (identifier `VAR`, field
  `N >= 1`, default whitespace FS, no flags). Like `awk` print-field, it has
  `requires_nul_free_input = true`: unproven/binary/streamed inputs lower to the host
  `awk` OS-pipe fallback before JIT lowering.
- Runtime field splitting and POSIX awk numeric conversion happen in runtime/ops.
  Values are collected in a reusable batch buffer. The compiled Cranelift kernel has
  signature `extern "C" fn(acc: f64, values: *const f64, len: usize) -> f64` and adds
  each value sequentially to `acc` in input order without reassociation or vector
  reduction. The runtime starts with `0.0` and passes the returned accumulator into the
  next batch, so batching never changes IEEE-754 addition order relative to serial host
  `awk`. An empty slice returns `acc` unchanged.
- Result is formatted like awk's default `OFMT` (`%.6g`) using the host C formatting
  path in C locale, verified against host `awk` with differential tests.
- **Artifact cache:** normalized kernel IR + target triple + CPU features + Cranelift
  version are hashed (BLAKE3). Cache path is `~/.cache/pipejoin/<hash>.pjobj` (override
  with `PIPEJOIN_CACHE_DIR` for tests). Store compiled function bytes + metadata
  atomically (temp file + rename, directory mode 0700). Load with
  `JITModule::define_function_bytes`; validate header/version/target and checksum.
  Any miss, corruption, permission error, or load failure recompiles in memory or falls
  back to the OS-pipe path. Cache is an optimization, never a correctness dependency.
- If Cranelift is unavailable for the host or compilation/load fails, the stage is
  lowered as an opaque stage and executed by host `awk` through the hybrid orchestrator.
  `StageProperties` marks this stage Tier 2, `chunk_safe = false`,
  `requires_nul_free_input = true`, and `can_introduce_nul = false`.

### 3.9 Dependencies (initial, minimal)

- `memchr` (line scans, literal search), `memmap2` (mmap input), `thiserror` (errors)
- `simd-json` (stream of JSON values parse for `jq`; the `jq` output serializer and
  numeric-lexeme formatting are implemented in `pipejoin-ops` against jq 1.7.1 parity
  tests, with no generic debug/f64 printer)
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

1. **Unit tests** in each crate for lexer, profile lowering, passes, operators, errors,
   cache.
2. **Golden edge cases** per operator: empty input, no trailing newline, CRLF, NUL and
   invalid UTF-8 (non-JSON), very long lines, empty pattern, zero limit, sort ties,
   missing file, malformed JSON, JSON value streams (JSONL, concatenated, pretty-printed
   multi-line), and `jq` numeric/object formatting.
3. **Differential parity suite** (`just parity`): deterministic randomized inputs and
   pipeline permutations, running `pj` against native reference pipelines; compares
   stdout + exit status; prints seed, pipeline, input, and escaped byte diff on failure.
   Covers fused, profile-lowered fallback (plain `grep`/`awk` on streamed or NUL input),
   partial fallback, whole fallback, Tier 2 awk sum, `tail`, `tr`, `sed -n`, and `jq`
   streams. For fully supported pipelines, each case runs with `--jobs 1`, default jobs,
   and explicit `--jobs 4`; all runs must match each other and the host reference
   byte-for-byte. The suite includes a fixture at or above the 8 MiB threshold for every
   chunk-safe prefix family (`grep` including `-a`, `cut`, `awk` print, `tr` translate/
   `-d`) and for parallel sort (including first-stage sort with empty prefix).
   Unit/integration tests pass smaller thresholds directly to the planner and runtime.
4. **Parallel tests:** chunk boundary at every position around a line, record longer
   than a chunk, round-robin worker backpressure, early `head` stop cancels workers,
   downstream serial `jq` (and other serial stages) receives ordered records and a
   malformed JSON error after a parallel prefix matches serial stdout/exit status,
   `grep` no-match status across chunks, sort tie/`-u` retention merge parity including
   prefix-empty first-stage sort, spawn-failure serial fallback, explain serial reasons
   and precedence (small, streamed, multiple files, binary, fallback, jobs=1, no
   chunk-safe leading stage or sort stage), and explain enabled lines with/without prefix
   and sort.
5. **Fallback tests:** unknown command, unsupported flag, control operators, redirects,
   missing file, SIGPIPE/early head stop, child exit codes, no zombies, no deadlock
   (timeout), plain `grep` on a NUL file/pipe matching host binary behavior, and leading
   `cat FILE` fallback streaming through an OS pipe (not a file operand rewrite).
6. **Cache tests:** hit, miss, corrupt file, wrong target header, read-only dir,
   concurrent writers, `PIPEJOIN_CACHE_DIR` override.
7. **CI:** Linux and macOS run fmt + clippy + tests + parity smoke + release build; CI
   pins `jq` 1.7.1.

### 4.3 Edge cases that must be pinned

- `printf 'foo'` (no newline) through each supported operator matches reference bytes.
- `head` in the middle and at the end; early termination with generated infinite input.
- `grep -a` binary/NUL matches host; plain `grep` on a NUL-free regular file fuses;
  plain `grep` on NUL/binary file or streamed stdin falls back and matches host stdout
  (including binary-file messages) and exit status; empty pattern; regex fallback.
- `awk` print-field and sum fall back on NUL/binary/streamed input and match host awk;
  fused forms on NUL-free regular files match host awk.
- `tail` default 10, N=1, N<lines, N>lines, no trailing newline, binary; non-positive N,
  `+N`, `-c`, files fall back.
- `tr` translation, `-d`, `-s`; short SET2 per host reference; escapes including `\000`,
  ranges; CRLF, NUL, binary; squeeze across line boundaries; NUL-producing translation
  causes downstream plain `grep`/`awk` fallback; POSIX classes and `-c` fall back.
- `sed -n 'Np'` and `'N,Mp'`: single line, range, out-of-range, no trailing newline,
  binary; substitution, `$`, `-e`, files fall back.
- `sort -n` signs, leading whitespace, decimals, ties, `-u` retention, `-r`, `-nu`, `-ru`,
  distinct-byte equal-key lines, empty/one line, no trailing newline.
- `uniq` only collapses adjacent duplicates; `uniq -c` width per host.
- `wc -l` counts newlines only; host padding matches.
- `grep` exit 1 when no line matches and it is last; exit 0 when downstream is last.
- `jq -r` JSONL, concatenated values, pretty-printed multi-line values, scalar/missing
  path `null`, non-object path error, malformed JSON before/middle/after valid values
  (prior stdout + exit status), empty/whitespace input, strings with escapes/Unicode/
  `\u0000` (raw NUL), objects/arrays pretty layout/key order/numeric formatting; unsupported
  filters/flags fall back.
- JIT disabled/corrupt cache path still runs awk sum through fallback; order-sensitive
  values split across batches match serial host awk (`%.6g`).
- fallback `sh -c` quoting, stderr inheritance, and last-stage exit status; double-quote
  escape rules; reserved words and malformed pipeline syntax trigger whole fallback.
- parallel chunk boundaries: never split a record; every split position around a newline
  gives identical output; downstream serial `jq` parse error after prefix matches serial;
  prefix-empty first-stage sort uses parallel merge and matches serial.
- parallel sort: exact tie ordering, `-r`, `-u`/`-nu` retention with distinct bytes,
  equal-key lines match `--jobs 1` and host `sort`; below threshold uses serial.
- `--jobs` validation (`0`, negative, >256, non-integer exit 2); `--explain` shows exact
  `Parallel: serial (reason=...)` for each reason in precedence order and
  `Parallel: enabled (...)` for eligible pipelines (including `prefix=none` with sort);
  explain counts and whole-fallback shape match §2.5.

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
  parallel scaling (`serial ms / parallel ms`) separately from shell speedup. The JSONL
  demo starts with serial `jq -r`, so it is reported as a serial fused speedup and never
  as a parallel scaling result. Bench timings include the profile probe (including NUL
  scan for large regular inputs).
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
| Parity bugs on newline/exit/padding edge cases | Pin every edge case in differential tests per host; CI on macOS + Linux; fallback when unsupported. |
| Binary/NUL or streamed input diverges in fused `grep`/`awk` | Require NUL-free proof; lower unproven stages to host fallback with original pipe topology; parity tests for file vs piped input, NUL, and `grep -a`. |
| `jq` numeric/pretty formatting or stream error order diverges | Serial stream parser; own jq-1.7.1-pinned serializer; parity tests for pretty objects/arrays, number lexemes, multi-line/concatenated values, partial stdout/status on error; unsupported forms fallback. |
| Explain counts mislabel supported groups as fallback | Count supported-vs-opaque boundaries per §2.5; supported groups across `Sort` have no OS pipe; snapshot all-fused, sort-barrier, mixed opaque runs, and whole fallback. |
| awk/jq/grep semantics creep | Strict supported syntax table; all other forms detected at parse and sent to fallback. |
| JIT executable memory or cache loading fails on a platform | Return typed JIT errors; stage falls back to host `awk` via OS pipes; never panic; cache is optional. |
| Tier 2 FP batching changes awk sum parity | Kernel takes a running `f64` accumulator and adds values sequentially in input order without reassociation; empty returns accumulator; order-sensitive multi-batch parity tests. |
| Hybrid fallback deadlock/zombies/SIGPIPE | Threads + explicit pipe closure + wait/kill-on-drop; integration tests with timeouts and early head. |
| `sort` memory blowup on huge inputs | Document in-memory limit; post-MVP external merge sort; demo fixture is bounded. |
| Parallel output or exit-status divergence | Ordered collector by chunk index; `--jobs 1` is the reference path; parity matrix compares jobs=1/auto/4 and host; downstream serial stages including `jq` see ordered records and stop collection on error; FP reductions stay serial with a running accumulator; parallel sort independent of prefix. |
| Worker deadlock, memory growth, or oversubscription | Round-robin static chunks, bounded per-worker channels drained in order, early-stop flag on downstream `head`/error, default jobs capped at 32, explicit `--jobs` validated; timeout integration tests; serial fallback for ineligible inputs. |
| Parallel sort tie/newline mismatch | Serial and parallel sort share one exact comparator and `-u` retention rule, with input indices carried through chunk sort/merge; parity tests cover ties, distinct-byte `-u`/`-nu`, `-r`, first-stage sort; below-threshold and `--jobs 1` use serial. |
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
  is invisible by default: bytes first, `--jobs` for control, `--explain` shows the plan
  and serial reason. Agent commands (`tail`, `tr`, `sed -n`) make the tool useful in
  agent workflows without widening fallback risk. `jq` streams are serial and honest
  about it; README shows copy-paste commands, the 8 MiB NUL-free eligibility rule, and
  limitations. **Accepted.**
- **Systems architect / engineering manager:** The crate boundaries match ADR-0001.
  Tier 2 is deliberately reduced to one awk sum form so Cranelift does not delay
  launch; future expressions extend the same JIT contract. Two simple passes prove the
  pass framework; projection pruning and predicate pushdown are deferred. Pure
  `apply_input_profile` lowers NUL-sensitive stages before fusion; `StageProperties`
  carries `chunk_safe`, `requires_nul_free_input`, and `can_introduce_nul` without name
  checks. Parallelism uses a pure planner, scoped threads with bounded ordered channels,
  and a parallel sort merge independent of the prefix with the exact serial comparator
  and `-u` retention rule. Floating-point `awk` sum stays serial and passes a running
  `f64` accumulator across batches to preserve addition order. Supported runs execute
  in-process with no OS pipes across group barriers; only opaque boundaries use OS
  pipes. **Accepted with these refinements.**
- **QA engineer:** Added explicit edge-case list, differential fuzz harness, fallback
  tests, cache corruption/concurrency tests, and cross-platform CI. Parity compares
  against actual local reference binaries under `LC_ALL=C`, not hand-written
  expectations. Jobs matrix (`--jobs 1` / default / 4 vs host), chunk-boundary tests,
  downstream serial `jq` error-order tests, NUL/binary/streamed `grep`/`awk` fallback
  tests, first-stage parallel sort and `-u` retention tests, and explain snapshot/count
  tests are required. **Accepted.**
- **User intent:** Private GitHub repo `cyrusradfar/pipejoin`, then public launch later.
  Launch deliverable includes README, reproducible benchmark, release binaries, and a
  checkpoint. User requested the data-parallel fast path and an audit of common agent
  and subagent commands. Making the repo/release public requires explicit go-ahead at
  release time. **Aligned.**

### REFINE decisions (80/20)

- **In:** Tier 1 operator set including `tail`, `tr`, and `sed -n`; hybrid fallback;
  `--explain` with parallel plan/counts and whole-fallback shape; `--jobs`;
  NUL-free profile lowering and host fallback for plain `grep`/`awk`; serial streaming
  `jq -r` for JSON value streams; data-parallel fused chunk executor for large NUL-free
  regular inputs; parallel sort merge (including first-stage sort); one Tier 2 awk sum
  with running accumulator and content-addressed cache; parity fuzz harness with jobs
  matrix; benchmark demo with parallel scaling; release artifacts; Homebrew tap ticket.
- **Deferred:** shell hooks (`zsh`/`bash`/`fish`), projection pruning and predicate
  pushdown passes, regex grep, `-i`, full awk/jq, `jq -c`, `rg` supported subset,
  `sed` substitution, other coreutils commands, locale-aware collation, external sort,
  parallel reductions for `wc` and `awk` sum, Windows, crates.io publishing, website.
- **Cut from launch-critical:** any feature that does not strengthen the 60-second HN
  demo or the trust story.

### Open questions / structural gates

- Design review blockers are resolved (§9). The only planning gate left is explicit
  user sign-off.
- At release time, two user gates remain: approval to make `cyrusradfar/pipejoin`
  public, and approval to create/use a public Homebrew tap.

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

---

## 9. Approvals

### Design Review Findings — 2026-12-26

Blockers fixed in this review:

1. **`jq -r` chunking contradiction.** `jq` supports a serial stream of JSON values
   (JSONL, concatenated, pretty-printed multi-line) and is `chunk_safe = false`. Removed
   all worker/chunk parse-error claims; downstream serial `jq` fed by a parallel prefix
   receives ordered records and preserves serial stdout/status.
2. **Binary/NUL parity.** Plain `grep`, `awk` print, and `awk` sum require NUL-free proof
   from a single regular source with no upstream opaque run or NUL-introducing stage.
   Added `InputProfile.nul_free`, `StageProperties.requires_nul_free_input` /
   `can_introduce_nul`, pure `apply_input_profile` lowering before passes, and host
   fallback that keeps the original pipe topology (never rewrites piped grep to a file
   operand).
3. **Parallel plan truthfulness.** Parallel sort is independent of the prefix; empty
   prefix plus an eligible `Sort` is enabled (`prefix=none`), not serial. Serial reasons
   have fixed precedence. Explain counts now distinguish supported-supported boundaries
   (eliminated across `Sort` barriers too) from opaque boundaries, and define the
   whole-fallback output shape.
4. **Tier 2 floating-point order.** Kernel signature is
   `fn(acc: f64, values: *const f64, len: usize) -> f64` with sequential additions in
   input order and running accumulator across batches, so batching cannot change
   `%.6g` parity.
5. **Lexer/parity coverage gaps.** POSIX double-quote escape rules, full reserved-word
   list, malformed simple pipeline syntax → whole fallback, `jq` formatting/error-order
   tests, sort `-u` retention with distinct bytes, first-stage parallel sort tests, and
   explain snapshots are specified in the design and tickets.
6. **Dependency/alias consistency.** Added `just parity-full` recipe, fixed PJ-028
   dependencies (`sort`, `head`), renamed PJ-005 for profile lowering, and aligned the
   tickets/burndown with this design.

| Perspective | Decision | Date | Conditions |
| --- | --- | --- | --- |
| Engineering manager | ✅ Approved | 2026-12-26 | Keep 31 tickets/73 SP scope; no ticket > 3 SP; complexity threshold stays 9; NUL-free fallback and running-accumulator sum preserve parity; no hooks, extra commands, or new crates in v0.1. |
| Systems architect | ✅ Approved | 2026-12-26 | Pure `apply_input_profile` and `plan_parallelism` in `pipejoin-ir`; properties drive lowering/fusion/parallelism without command-name checks; supported runs use no OS pipes across group barriers; no new dependencies or thread-pool crate; FP sum in input order. |
| Product designer | ✅ Approved | 2026-12-26 | `--jobs` optional, `--explain` reports enabled plan or exact serial reason; README states C-locale semantics, 8 MiB NUL-free parallel eligibility, serial `jq`, in-memory sort, and honest benchmark numbers; no site/hooks. |
| QA engineer | ✅ Approved | 2026-12-26 | Differential parity vs host under `LC_ALL=C` for jobs matrix (1/default/4), NUL/binary/streamed fallback, JSON value streams and partial errors, chunk boundaries/backpressure/stop cleanup, first-stage sort and `-u` retention, explain count/serial-reason snapshots; CI macOS+Linux with pinned jq 1.7.1. |
| User sign-off | ⏳ Pending | — | Explicit approval required. After approval, run `/orchestrate-execute launch-mvp`. |
