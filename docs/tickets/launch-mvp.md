# Launch MVP Work Tickets

* **Initiative:** launch-mvp (Pipejoin v0.1.0)
* **Design:** `docs/design/launch-mvp.md`
* **Burndown:** `docs/tickets/launch-mvp-burndown.md`
* **Date:** 2026-12-26
* **Total:** 31 tickets, 73 SP

**Global rules for every ticket**

- One ticket = one atomic commit (subject names the ticket ID and subject).
- Gate: `just check` passes (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`) with zero warnings and zero failures. Add the ticket's parity/fallback
  tests. No `.unwrap()` or `.expect()` in production paths.
- Complexity ceiling < 10 (`clippy.toml` threshold 9). Split helpers instead of raising it.
- Update the burndown row (status, lint, tests, commit SHA) in the same step the ticket
  commits. Use `date '+%Y-%m-%d'` before writing dates.
- Do not add dependencies outside the design without recording why in the design.

---

## Phase 0 — Bootstrap (5 SP)

### PJ-001 — Workspace scaffold, lint baseline, justfile (2 SP)

- **Depends on:** —
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - Create private repo layout with the six workspace crates from the design and the
    `pj` binary in `pipejoin-cli`.
  - `rust-toolchain.toml` (1.93.1), `Cargo.toml` workspace metadata, `clippy.toml`
    (`cognitive-complexity-threshold = 9`), workspace lints (`clippy::all`,
    `clippy::pedantic`, selected nursery `cognitive_complexity`/`use_self`, rust
    `missing_docs = "deny"`), `.gitignore`, license files (MIT OR Apache-2.0), minimal
    README placeholder.
  - `justfile` with recipes: default help, `fmt`, `fmt-check`, `clippy`, `test`,
    `test-one`, `check`, `build`. Add `verify` placeholder only when parity lands.
  - Update `AGENTS.md` toolchain section with verified `just` commands.
- **Acceptance:**
  - `just check` passes on the skeleton.
  - A fixture function with cognitive complexity > 9 fails clippy; the threshold is
    proven active (keep the test in a temp branch or CI lint fixture, not production).
  - Workspace `cargo metadata` shows all six crates and acyclic internal dependencies.
- **Gate:** `just check` + complexity fixture test documented.

### PJ-002 — CI and release artifact workflow (2 SP)

- **Depends on:** PJ-001
- **Owner:** orchestrator
- **Scope:**
  - `.github/workflows/ci.yml` on push/PR: install Rust 1.93.1 + `just` + jq 1.7.1;
    run `just check` and `cargo build --release` on `ubuntu-24.04` and `macos-14`
    (add arm64 Linux job if runner availability is confirmed).
  - `.github/workflows/release.yml` on `v*` tags (and `workflow_dispatch`): build
    `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
    `aarch64-apple-darwin`, `x86_64-apple-darwin`; package tarballs containing `pj`,
    README, LICENSE; generate `.sha256`; upload to GitHub Release.
  - Linux musl binary static-link check; `pj --version` smoke on each platform.
- **Acceptance:**
  - CI green on `main` for the bootstrap commit.
  - Release workflow dry-run creates all four tarballs + checksums and each binary
    prints version; Linux binaries have no dynamic libc dependency (`ldd`/`file`).
- **Gate:** workflow runs verified; no lint/test regressions.

### PJ-003 — CLI contract skeleton (1 SP)

- **Depends on:** PJ-001
- **Owner:** orchestrator
- **Scope:**
  - Parse args in `pipejoin-cli`: `pj '<pipeline>'`, `--explain '<pipeline>'`,
    `--jobs N`, `--help`, `--version`, `--`. Exactly one pipeline arg required;
    non-UTF-8 arg and empty/whitespace pipeline exit 2 with diagnostic.
  - `--jobs N`: integer 1..=256; `1` forces serial; default is
    `available_parallelism` capped at 32; out-of-range/non-integer exit 2. Works with
    `--explain`.
  - `--version` prints `pj <Cargo package version>`; help lists usage and exit codes.
  - Planner/execution call stubs with typed errors (wired in later tickets).
- **Acceptance:**
  - Tests cover help/version exit 0; missing/unknown/empty/extra args exit 2; `--`
    handling; `--jobs` validation (`0`, negative, 257, non-integer exit 2; `1` and
    `256` accepted; default policy capped at 32); `--explain` recognized (placeholder
    path until PJ-020).
- **Gate:** `just check` + CLI unit tests.

---

## Phase 1 — Syntax, IR, and command registry (8 SP)

### PJ-004 — Shell pipeline lexer and fallback detection (3 SP)

- **Depends on:** PJ-003
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - Implement `pipejoin-syntax::lex`: split simple pipelines on unquoted `|`; parse
    literal words with single quotes, double quotes, backslash escapes; keep raw spans
    per stage.
  - Return `WholeFallback` when pipeline contains shell constructs outside the grammar:
    `&&`, `||`, `;`, `&`, redirections (`>`, `<`), `$(...)`, backticks, unquoted `$`,
    glob bytes (`*`, `?`, `[`), subshells, comments, malformed quotes.
  - Allow literal `$` inside single quotes (`awk '{print $1}'`); handle escaped `\$`
    inside double quotes as literal `$`. `|` inside quotes is data.
  - Empty/whitespace pipeline returns `Empty` (CLI maps to exit 2).
- **Acceptance:**
  - Table-driven tests for every quoting/escape case, raw spans, multiple pipes,
    `$1` in single quotes accepted, `$VAR`/glob/redirection/control ops → fallback,
    malformed quotes → fallback.
  - Complexity < 10; small state helper functions.
- **Gate:** `just check` + lexer tests.

### PJ-005 — Typed IR and optimization pass framework (3 SP)

- **Depends on:** PJ-001
- **Owner:** orchestrator (systems-architect + engineering-manager review)
- **Scope:**
  - Define `PipelineIr`, `Source`, `PlanItem::{Stage,OpaqueRun}`, `Stage`,
    `StageOp` variants (`FilterSpec`, `ProjectSpec`, `MapSpec`, `RangeSpec`,
    `AggregateSpec`, `SortSpec`, `WindowSpec`), `Tier`,
    `StageProperties { tier, materializing, chunk_safe }`.
  - Implement `Pass` trait, `PassManager`, `DropIdentityCatPass` (remove bare `cat`
    identity), and `FuseStreamingPass` (group consecutive supported non-materializing
    stages; `Sort` and opaque runs break groups; compute explain counts per design).
  - Plan metadata for explain: stage name, op kind, tier, fusion group, barrier,
    fallback boundary, counts. Explain fields live in IR without CLI formatting.
- **Acceptance:**
  - Unit tests for pass purity (input unchanged), ordering, identity removal in first
    and middle positions, group boundaries around `Sort`, mixed supported/opaque runs,
    count formulas (all-fused, one opaque, whole fallback), and `chunk_safe` carried
    through specs without name checks.
  - Rustdoc on public traits/IR definitions; no unwrap/expect.
- **Gate:** `just check` + IR/pass tests.

### PJ-006 — Command adapter registry (2 SP)

- **Depends on:** PJ-004, PJ-005
- **Owner:** orchestrator
- **Scope:**
  - `pipejoin-ops`: `CommandAdapter` trait and `CommandParse::{Source, Stage,
    Unsupported}` outcome; registry keyed by exact command name; unknown commands
    become opaque stages.
  - `cat` adapter baseline for leading `Source::Files` vs identity vs unsupported.
  - Tests with a fake adapter and `cat`; unsupported flags never surface as errors.
- **Acceptance:**
  - Registry unit tests cover source/stage/unsupported outcomes, exact command matching
    (`/usr/bin/grep` is unsupported), and opaque preservation of raw text.
- **Gate:** `just check` + registry tests.

---

## Phase 2 — Tier 1 runtime and operators (36 SP)

### PJ-007 — Input, line scanner, and buffered output (3 SP)

- **Depends on:** PJ-001
- **Owner:** orchestrator
- **Scope:**
  - `pipejoin-runtime` input: mmap regular files and regular stdin (via fstat); buffered
    streaming for pipes/FIFOs/char devices; no zero-length mmap.
  - `memchr`-based line scanner yielding `Record { bytes, terminated }`; chunk-boundary
    safe; raw bytes, no UTF-8 assumptions, CRLF preserved as data.
  - Buffered writer with reusable buffer; flush errors surfaced; broken pipe handled as
    early termination.
  - Typed errors (`thiserror`), no panics on I/O errors.
- **Acceptance:**
  - Tests for empty file, single line no newline, multiple newlines, binary/NUL bytes,
    invalid UTF-8, CRLF, long line > buffer, streaming pipe input, write/flush error.
  - Fuzz/random chunk-boundary test of scanner vs naive splitter.
- **Gate:** `just check` + runtime IO tests.

### PJ-008 — Fused operator engine and exit-status semantics (3 SP)

- **Depends on:** PJ-005, PJ-007
- **Owner:** orchestrator
- **Scope:**
  - `Operator` trait, `Emit`, `Record`, `Flow::{Continue,Stop}`, per-operator scratch
    reuse; build chain from fused groups; push and finish propagation.
  - Stage status tracking; pipeline exit status = last stage status; early stop from
    upstream `Stop` still runs downstream `finish`; `finish` order fixes aggregates.
  - Broken-pipe / downstream stop handling; typed errors propagated with stage mapping.
- **Acceptance:**
  - Mock operators test chain ordering, finish order, `Stop` semantics, aggregate that
    emits on finish, last-stage status overriding earlier failures (including grep 1 then
    wc 0), empty input, and error propagation.
  - No per-line heap allocation in engine loop.
- **Gate:** `just check` + engine unit tests.

### PJ-009 — `cat` source and identity behavior (2 SP)

- **Depends on:** PJ-006, PJ-007, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - `cat` adapter: leading `cat FILE...` → `Source::Files`; bare `cat` → identity
    (removed by pass); non-leading files or any flag → opaque stage fallback.
  - File read loop via runtime input; missing file prints diagnostic, continues other
    files, sets stage status 1; downstream still runs; last stage controls exit status.
  - Output exact bytes for empty/binary/no-newline/multiple files.
- **Acceptance:**
  - Integration tests: single/multiple files, missing file, missing + valid file,
    missing cat followed by wc (exit 0), bare cat, non-leading cat fallback.
- **Gate:** `just check` + cat integration parity tests.

### PJ-010 — `grep` literal filter (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `grep [-Fv] PATTERN` and literal-safe bare pattern rule (no BRE
    metacharacters, not starting with `-`); unsupported flags/patterns/file args →
    opaque.
  - Operator uses `memchr`/`memmem` over raw line bytes; `-v` inversion; output adds
    newline per reference; stage status 0/1; binary-safe.
- **Acceptance:**
  - Parity tests vs host grep: match/no match, `-v`, `-F`, combined flags, empty pattern,
    empty input, binary/NUL, missing trailing newline, regex pattern triggers fallback
    and still produces identical output.
  - Exit status tests when grep is last vs when downstream is last.
- **Gate:** `just check` + grep parity tests.

### PJ-011 — `cut` field projector (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `cut [-d C] -f LIST` with single-byte delimiter (default tab), LIST
    items `N`, `N-M`, comma-separated; reject multi-byte delimiters, `-s`, `-c`, file
    args, other flags → opaque.
  - Operator emits selected fields with delimiter; lines without delimiter pass through
    unchanged; out-of-range fields per host reference; borrowed slices + scratch buffer;
    preserve final-newline semantics.
- **Acceptance:**
  - Parity tests vs host cut: single field, list order/duplicates/ranges, missing
    delimiter line, out-of-range field, empty input, no trailing newline, binary;
    unsupported flags fall back.
- **Gate:** `just check` + cut parity tests.

### PJ-012 — `awk` field projection (Tier 1) (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for exactly `awk '{print $N}'` and comma-separated field prints
    (`{print $1, $3}`) with default whitespace splitting; no flags.
  - Operator splits on runs of spaces/tabs, ignores leading/trailing whitespace, `$0`
    and higher fields per rule (`$0` unsupported unless specified in tests), prints
    fields separated by one space + newline; parity with host awk.
  - Any other program, `-F`, variables, expressions → opaque.
- **Acceptance:**
  - Parity tests vs host awk: leading/multiple/trailing spaces, tabs, empty lines,
    missing field, high field index, missing trailing newline, unsupported program
    falls back.
- **Gate:** `just check` + awk projection parity tests.

### PJ-013 — `sort` operator (3 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `sort` with `-n`, `-r`, `-u` and combined short flags; files/keys/other
    flags → opaque.
  - Materializing operator: collect owned line bytes, sort with bytewise C-locale
    compare by default, numeric compare for `-n`, reverse `-r`, dedupe `-u`; host
    reference newline behavior; stage status 0; handles empty/one line/large lines.
- **Acceptance:**
  - Parity tests vs host sort: lexical, `-r`, `-u`, `-n`, `-nr`, `-nu`, negative and
    decimal numbers, leading whitespace, ties, duplicates, empty input, missing final
    newline. Deterministic random numeric/string inputs compared with host reference.
  - Unsupported flags fallback.
- **Gate:** `just check` + sort parity tests including randomized cases.

### PJ-014 — `uniq` and `wc -l` aggregates (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - `uniq [-c]` adapter/operator: collapse only adjacent duplicates, flush final run at
    `finish`, host-native `uniq -c` count layout, preserve final-newline semantics;
    other flags/files → opaque.
  - `wc -l` adapter/operator: count `\n` bytes, emit host-native output layout at
    `finish`; other flags/files → opaque.
- **Acceptance:**
  - Parity tests vs host uniq/wc on both platforms (width differences pinned by host
    reference): empty input, no trailing newline, all duplicates, no duplicates, `-c`,
    adjacent vs non-adjacent duplicates, binary input.
- **Gate:** `just check` + uniq/wc parity tests.

### PJ-015 — `head` limit operator (1 SP)

- **Depends on:** PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `head`, `head -n N`, `head -nN` (non-negative integer, default 10);
    negative, `-c`, files, other flags → opaque.
  - Operator emits first N records, returns `Flow::Stop` upstream; preserves exact
    record bytes/newline state; `head -n 0` emits nothing; stage status 0.
- **Acceptance:**
  - Parity tests vs host head: N=0, N>lines, N<lines, no trailing newline, empty input,
    head before/after another stage, early stop does not print broken-pipe errors.
- **Gate:** `just check` + head parity tests.

### PJ-016 — `tail` window operator (1 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `tail`, `tail -n N`, `tail -nN` with positive integer N, default 10,
    stdin only; N=0, negative, `+N`, `-c`, files, other flags → opaque.
  - Operator keeps a bounded ring buffer of the last N owned records and emits them in
    original order at `finish` with exact bytes and final-newline state; stage status 0,
    memory O(N × line length). Mark `chunk_safe = false`.
- **Acceptance:**
  - Parity tests vs host tail: default 10, N=1, N<lines, N==lines, N>lines, empty
    input, no trailing newline, binary/CRLF; memory stays bounded for many more than N
    input records; fallback for N=0, negative, `+N`, `-c`, files.
- **Gate:** `just check` + tail parity tests.

### PJ-017 — `tr` byte translator (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `tr SET1 SET2`, `tr -d SET1`, `tr -s SET1` only. Sets contain literal
    bytes, escapes (`\\`, `\n`, `\t`, `\r`, octal `\NNN`), and byte ranges (`a-z`);
    POSIX classes, `-c`/`-C`/`-t`, combined `-ds`, other flags, and files → opaque.
  - Byte-set parser returns typed results; any unsupported syntax lowers to opaque.
    Translation honors host `tr` SET2 padding semantics; delete removes bytes; squeeze
    collapses runs of SET1 bytes with state carried across line/read boundaries.
    Preserve bytes/newline state. Mark translate/delete `chunk_safe = true` and
    squeeze `chunk_safe = false`.
- **Acceptance:**
  - Parity tests vs host tr: translation, `-d`, `-s`, short/long SET2, escapes/octals/
    ranges, CRLF, NUL, binary, empty input, no trailing newline, squeeze across line
    boundaries; unsupported classes/flags fallback; `tr -s` leading stage explains as
    serial (no parallel prefix).
- **Gate:** `just check` + tr parity tests.

### PJ-018 — `sed -n` line-range selector (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `sed -n 'Np'` and `sed -n 'N,Mp'` only, with positive integers and
    `1 <= N <= M`; stdin only. N>M, `$`, regex, substitution, `-e`, `-f`, `-i`, other
    flags, files → opaque so host `sed` owns those semantics.
  - Operator counts records from 1 and emits records in the inclusive range with exact
    bytes/newline state; continues consuming after M while emitting nothing to preserve
    upstream behavior; stage status 0. Mark `chunk_safe = false`.
- **Acceptance:**
  - Parity tests vs host sed: single line, range, N==M, ranges out of bounds, empty
    input, no trailing newline, binary/CRLF; N>M, substitution, `$`, `-e`, files
    fallback and still match host behavior.
- **Gate:** `just check` + sed parity tests.

### PJ-019 — `jq -r` simple path projection (3 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `jq -r '.a'`/`'.a.b'` simple ASCII identifier path only; any other
    flag/filter → opaque. Mark `chunk_safe = true`.
  - JSONL input: use `simd-json` (with `serde_json`-compatible formatting path as
    needed) to select path value and print matching `jq` 1.7.1 `-r` output for strings,
    numbers, booleans, null, arrays, and objects. Preserve number literal formatting
    where jq 1.7.1 does. Missing path prints `null` raw; missing final newline and empty
    input follow jq.
  - Malformed JSONL: match jq 1.7.1 exit status and stdout behavior per tests; stderr
    message is diagnostic only.
- **Acceptance:**
  - Parity tests vs jq 1.7.1: scalars, nested object, array, empty line/input, missing
    key, invalid JSON exit/status, Unicode strings, escaped characters, numbers
    (`1.00`, exponents, negative), no trailing newline. Unsupported filter/flags fall
    back.
- **Gate:** `just check` + jq parity tests.

### PJ-020 — `--explain` renderer (2 SP)

- **Depends on:** PJ-005, PJ-006
- **Owner:** orchestrator (product-designer review)
- **Scope:**
  - Format grouped plan from IR metadata: pipeline line, stage rows (index, raw command,
    op kind, tier, fused/barrier/fallback note), summary counts per design. Basic
    renderer; PJ-021 adds the parallel plan line.
  - `--explain` does not execute, does not write JIT cache; exit 0 on valid plan;
    usage/parse fallback still reports `Whole-pipeline fallback`.
  - Renderer in CLI, no formatting in IR. Human-readable and stable for snapshot tests.
- **Acceptance:**
  - Snapshot/assert tests for all-fused pipeline, mixed fallback, whole fallback, Tier 2
    awk sum, identity cat removed; count formulas verified; no side effects.
- **Gate:** `just check` + explain snapshot tests.

### PJ-021 — Data-parallel fused chunk executor (3 SP)

- **Depends on:** PJ-003, PJ-007, PJ-008, PJ-010, PJ-011, PJ-012, PJ-017, PJ-019, PJ-020
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - `pipejoin-ir`: `InputProfile`, `ParallelPlan`, `ParallelThresholds`, and pure
    `plan_parallelism`. Eligibility: fully supported pipeline (no opaque runs), jobs > 1,
    single regular input at or above `PARALLEL_PREFIX_MIN_BYTES` (8 MiB default).
    Parallel prefix = leading stages with `chunk_safe = true`. Eligible sort stages are
    listed for PJ-022 with `PARALLEL_SORT_MIN_BYTES` (8 MiB default) on collected bytes.
    Serial reasons are explicit: small input, streamed input, multiple files, fallback
    present, jobs=1, or no chunk-safe leading stage. Unknown/missing input metadata
    resolves to Streamed (serial). Chunk count is capped by available newline breaks;
    fewer than two chunks runs serial. Thresholds are parameters; defaults are named
    constants.
  - `pipejoin-runtime`: probe input metadata into `InputProfile`; split mmap at newline
    boundaries into `workers × 4` round-robin chunks without splitting a record; each
    worker builds its own operator chain from immutable specs with private scratch
    buffers; bounded per-worker `sync_channel` (2 batches of 256 KiB named constants);
    ordered collector drains chunk indices in order and feeds remaining serial stages
    with backpressure; stop flag on downstream `Flow::Stop` (head), join workers, no
    broken-pipe diagnostics; aggregate per-stage status evidence (grep any-match 0/1;
    only last stage controls pipeline exit); on `jq` parse error, stop chunk at first
    error and emit earlier chunks + valid prefix only; typed worker/channel errors;
    thread-spawn failure before output falls back to serial. No new dependencies.
  - CLI/explain: compute `ParallelPlan` from metadata probe and print
    `Parallel: enabled (jobs=..., threshold=..., prefix=..., parallel sort=...)` or
    `Parallel: serial (reason=...)`. `--explain` does not spawn workers or touch cache.
    Update explain snapshots for the parallel line.
- **Acceptance:**
  - Planner unit tests: pure input/output, every serial reason, jobs=1, prefix range per
    operator, parallel sort eligibility, parameterized thresholds.
  - Runtime tests with small threshold parameters: chunk boundary at/around newlines,
    record longer than chunk, serial vs parallel identity for every chunk-safe operator
    and combined prefixes; bounded channel backpressure; early `head` stop cancels
    workers silently; grep no-match status aggregated; `jq` malformed JSON at first,
    middle, and last chunk yields serial stdout/status; typed error propagation;
    injected spawn failure falls back to serial with identical output; per-worker
    scratch isolation.
  - CLI integration: generated ≥8 MiB temp input run with `--jobs 4`, default, and
    `--jobs 1` gives identical stdout/status and matches host reference; `--jobs 1`
    explains serial; `--explain` enabled/serial snapshots and no side effects.
- **Gate:** `just check` + parallel executor tests.

### PJ-022 — Parallel sort merge (3 SP)

- **Depends on:** PJ-013, PJ-021
- **Owner:** orchestrator
- **Scope:**
  - When sort is eligible in a fully supported pipeline, jobs > 1, and collected record
    bytes reach `PARALLEL_SORT_MIN_BYTES` (8 MiB default), split the collected index
    range into `workers × 4` ranges, sort ranges in parallel scoped threads with the
    exact shared serial comparator (bytewise C locale, `-n`, `-r`, host-pinned
    last-resort tie rules), then k-way merge in order with the same comparator.
  - `-u` removes records equal under the exact duplicate rule during merge; preserve
    host newline and final-newline behavior. Below threshold or jobs=1 uses the
    existing serial sort unchanged. No new dependencies.
- **Acceptance:**
  - Differential parity vs host sort and `--jobs 1`: lexical, `-n`, `-nr`, `-r`, `-u`,
    `-nu`, negative/decimal/leading-whitespace keys, ties, duplicates, no trailing
    newline, empty and one-record inputs. Randomized seeded fixtures at small test
    thresholds and ≥8 MiB exercise the parallel path and match byte-for-byte.
  - Instrumented tests prove below-threshold/jobs=1 take serial path and parallel path
    is taken above threshold; status 0; explain lists eligible sort stages and
    threshold.
- **Gate:** `just check` + parallel sort parity tests.

---

## Phase 3 — Hybrid fallback and Tier 2 (12 SP)

### PJ-023 — Hybrid OS-pipe orchestrator and whole fallback (3 SP)

- **Depends on:** PJ-004, PJ-006, PJ-008, PJ-020
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - Partition planned pipeline into supported fused groups and contiguous opaque runs.
  - Spawn `/bin/sh -c <raw run>` for opaque runs with piped stdin/stdout and inherited
    stderr; run supported groups in threads; connect with OS pipes; close unused ends.
  - Wait/reap children; last stage status rules; cleanup on early stop/`head`/error
    (drop read ends, wait, kill on timeout); suppress broken-pipe diagnostics.
  - Whole-pipeline fallback: run `/bin/sh -c <raw pipeline>` inherited stdio and return
    its exit status.
- **Acceptance:**
  - Integration tests with real commands (`printf`, `seq`, `tr`, unsupported `sort -k`,
    unknown command, chained multiple opaque runs, opaque at start/middle/end), exit
    codes, SIGPIPE/early head stop, timeout guard (no deadlock), no zombie children.
  - Fallback pipelines are ineligible for parallel execution: large-input test shows
    no parallel line/workers and matches serial host reference.
  - Whole fallback tests for `&&`, redirection, `$(...)`, malformed quote; output and
    exit status match direct `sh -c`.
- **Gate:** `just check` + fallback integration tests.

### PJ-024 — Cranelift numeric kernel compiler (3 SP)

- **Depends on:** PJ-001
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - `pipejoin-jit`: compile a pure batch sum kernel
    `extern "C" fn(*const f64, usize) -> f64` using Cranelift (`cranelift`,
    `cranelift-jit`, `cranelift-module`); host target setup; declare/call typed fn
    pointer safely with documented safety boundary.
  - Typed `JitError` for init/compile/finalize/execute-precondition failures; no panics;
    if target unsupported, return error so runtime can fall back to OS pipes.
  - In-memory compilation and execution only; no disk cache yet.
- **Acceptance:**
  - Unit tests compile and execute sum for empty slice, single value, mixed positives/
    negatives, large slice; repeated calls reuse module; result matches Rust sum.
  - `cargo clippy` clean; documented `unsafe` call boundary.
- **Gate:** `just check` + JIT unit tests.

### PJ-025 — Content-addressed JIT artifact cache (3 SP)

- **Depends on:** PJ-024
- **Owner:** orchestrator
- **Scope:**
  - Cache key = BLAKE3 over normalized kernel IR + target triple + CPU features +
    Cranelift version. Path `~/.cache/pipejoin/<hash>.pjobj` or
    `PIPEJOIN_CACHE_DIR/<hash>.pjobj`.
  - Serialize compiled function bytes + metadata/checksum; atomic temp+rename writes;
    directory mode 0700; validate magic/version/target/checksum; load via
    `JITModule::define_function_bytes`; any error → recompile in memory.
  - No correctness dependency on cache; corrupt or read-only cache still runs.
- **Acceptance:**
  - Tests: first run writes cache, second run reads cache (instrumented counter or
    file mtime/inspection), corrupt file recompiles, wrong target header ignored,
    read-only dir succeeds, concurrent writers do not corrupt, env override works,
    cache hit and miss produce equal results.
- **Gate:** `just check` + cache tests.

### PJ-026 — awk numeric sum via Tier 2 (3 SP)

- **Depends on:** PJ-006, PJ-008, PJ-024, PJ-025
- **Owner:** orchestrator
- **Scope:**
  - Adapter recognizes exact `awk '{VAR += $N} END {print VAR}'` (identifier VAR,
    N >= 1, whitespace tolerant, no flags); other awk programs (including Tier 1 print
    forms) go to existing adapters or opaque.
  - Runtime splits default whitespace fields, parses POSIX awk numeric prefix
    (non-numeric/missing → 0), batches f64 values in reusable buffer, calls JIT sum,
    formats via host C `%.6g`/awk OFMT path; emits result + newline at finish.
  - Explain marks `Tier 2 (Cranelift)` and serial plan (`chunk_safe = false`, no chunked
    prefix if it is first) because floating-point reduction order affects byte parity.
    If JIT compile/cache/init fails, stage becomes opaque and runs host awk through
    hybrid fallback without failing the pipeline.
- **Acceptance:**
  - Differential parity vs host awk: integers, decimals, negatives, zero, empty input,
    non-numeric fields, missing fields, multiple spaces/tabs, missing trailing newline;
    matches output bytes and exit status.
  - Fallback test: force JIT failure (test hook) and verify same output via host awk.
  - `--explain` shows Tier 2 and serial plan; default execution uses cache on second run.
- **Gate:** `just check` + awk sum parity/fallback tests.

---

## Phase 4 — Verification, launch, and release (12 SP)

### PJ-027 — Differential parity harness and fuzz suite (3 SP)

- **Depends on:** PJ-009..PJ-023, PJ-026
- **Owner:** qa-engineer / orchestrator
- **Scope:**
  - `just parity` runs a deterministic differential suite (public, reproducible) using
    a seeded PRNG: generate random inputs (text, binary, no newline, CRLF, JSONL including
    invalid, numeric sort fields, tail/tr/sed edge inputs) and random supported pipelines
    covering every operator including `tail`, `tr`, `sed -n`, and chunk-safe prefixes;
    run `pj` and the equivalent host shell pipeline with `LC_ALL=C`; compare stdout
    bytes + exit status.
  - For fully supported pipelines run the jobs matrix `--jobs 1`, default, and
    `--jobs 4`; all runs must match each other and the host reference. Include at least
    one deterministic fixture at or above the 8 MiB threshold for each chunk-safe prefix
    family (`grep`, `cut`, `awk` print, `jq -r`, `tr` translate/`-d`) and for parallel
    sort. Unit/integration tests keep small-threshold coverage.
  - Include fused, partial fallback, whole fallback, Tier 2 sum, edge fixtures, and
    `--explain` smoke checks with `Parallel: enabled` and each `Parallel: serial`
    reason. Print seed/pipeline/input/escaped diff on failure. Configurable case count
    via env; default modest for `just verify`, larger for `just parity-full`.
  - Add `just verify` (check + parity smoke + build); update CI to run parity smoke and
    install/pin jq 1.7.1.
- **Acceptance:**
  - `just verify` passes locally and in CI on macOS + Linux; deliberate operator bug
    fails the suite; harness is documented in README/design; no network dependency;
    repeated runs give identical results and the jobs matrix is covered.
- **Gate:** `just verify` + suite deterministic across repeated runs.

### PJ-028 — Benchmarks, fixture generator, and demo command (2 SP)

- **Depends on:** PJ-010, PJ-012, PJ-014, PJ-017, PJ-019, PJ-021, PJ-022, PJ-026
- **Owner:** orchestrator / qa-engineer
- **Scope:**
  - `scripts/bench.sh` (or Rust helper) generates deterministic `access.log` and
    `events.jsonl` fixtures under `target/fixtures/` (never committed), runs canonical
    pipelines via `pj` (default jobs and `--jobs 1`) and `/bin/sh -c` with `LC_ALL=C`,
    verifies all stdout outputs are identical, measures median wall time, and prints
    hardware/OS, core count, effective jobs, run count, ms, shell speedup, and parallel
    scaling (serial ms / parallel ms).
  - `just bench` builds release then runs it; `just demo` prints `--explain` (including
    the `Parallel` line), runs the demo pipeline, and prints measured speedups. Include
    a 1 MiB cold-start check (below parallel threshold, so it measures serial startup).
- **Acceptance:**
  - Output parity assertion hard-fails if shell, serial `pj`, and default-jobs `pj`
    differ.
  - Benchmark script runs from clean clone with only Rust + just + standard shell
    tools; no `hyperfine` dependency.
  - Measured numbers recorded for README draft, including serial and parallel runs;
    no hardcoded performance or scaling claims.
- **Gate:** `just check` + `just bench` run verified on local macOS; CI smoke for script
  fixture/parity (short mode).

### PJ-029 — README, launch narrative, install script (2 SP)

- **Depends on:** PJ-003, PJ-028
- **Owner:** developer-writer / orchestrator
- **Scope:**
  - README: one-sentence pitch, 60-second demo with copy-paste commands and real
    `--explain` output (including `Parallel` line), install via release script,
    supported command/flags table (including `tail`, `tr`, `sed -n`), fallback
    contract, parity target and platform formatting note, `--jobs` and parallel
    eligibility/threshold/serial-fallback rules, agent/subagent workflow examples,
    actual benchmark table with serial vs parallel scaling and reproduction commands,
    architecture link, contributing pointer, honest limitations/roadmap, license.
  - `scripts/install.sh`: detect OS/arch, download matching GitHub Release tarball +
    checksum, verify SHA-256, install `pj` to `${PJ_INSTALL_DIR:-$HOME/.local/bin}`,
    print PATH guidance; test with a local fake release layout.
  - `CHANGELOG.md` v0.1.0 entry.
- **Acceptance:**
  - Every README command runs verbatim on a clean macOS/Linux machine (checked by
    execution, not inspection); supported table matches code/explain; no unmeasured
    claims; install script verifies checksum and fails cleanly on bad hash/missing asset.
- **Gate:** `just check` + README commands verified + install script test.

### PJ-030 — Homebrew tap and cargo install verification (2 SP)

- **Depends on:** PJ-002, PJ-029
- **Owner:** orchestrator
- **Scope:**
  - Add a Homebrew formula (tap repo `cyrusradfar/homebrew-tap` or in-repo formula per
    user preference) for `pipejoin` using the published macOS release tarballs; support
    both arm64 and x86_64 bottles/source install; `brew audit --strict` and local
    install smoke.
  - Verify `cargo install --git https://github.com/cyrusradfar/pipejoin pipejoin-cli --bin pj`
    works at launch (requires public repo); document crates.io publication as post-MVP.
  - **Gate:** creating a public tap repo or publishing anything requires explicit user
    go-ahead at release time (structural gate; flagged in burndown).
- **Acceptance:**
  - Formula installs `pj` and prints version; README install section includes verified
    commands; tap creation recorded in checkpoint.
- **Gate:** `just check` + brew install smoke (public go-ahead required).

### PJ-031 — Release v0.1.0 checkpoint and launch package (3 SP)

- **Depends on:** PJ-001 through PJ-030
- **Owner:** orchestrator (user go-ahead required)
- **Scope:**
  - Run full `just verify`, `just bench`, CI green on release commit, artifact smoke on
    Linux/macOS release binaries.
  - Write `docs/checkpoint/v0.1.0.md` with date (`date '+%Y-%m-%d'`), commit, what
    landed, verification, measured numbers, known issues. Bump version to 0.1.0; tag
    `v0.1.0`; push; create GitHub Release with 4 artifacts + checksums.
  - `docs/launch/v0.1.0-hn.md`: title, URL, first comment draft, demo commands
    (including `--explain` and `--jobs`), benchmark table with serial/parallel numbers,
    FAQ/limitations (C locale, in-memory and parallel sort, parallel eligibility:
    fully supported pipeline + single large regular input ≥ 8 MiB, serial fallback for
    small/streamed/fallback inputs, `awk` sum stays serial, unsupported flags fall
    back, Tier 2 scope, agent command table, repo just went public), and a final
    checklist.
  - **Public visibility switch and Homebrew tap creation require explicit user
    confirmation before execution.**
- **Acceptance:**
  - Checkpoint committed and tagged; release artifacts downloadable and verified by
    install script; README links resolve; launch doc ready; user confirms go/no-go.
- **Gate:** full `just verify` + CI green + artifact smoke; no unreviewed public action.
