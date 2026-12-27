# Launch MVP Work Tickets

* **Initiative:** launch-mvp (Pipejoin v0.1.0)
* **Design:** `docs/design/launch-mvp.md`
* **Burndown:** `docs/tickets/launch-mvp-burndown.md`
* **Date:** 2026-12-26
* **Total:** 35 tickets, 84 SP

**Global rules for every ticket**

- One ticket = one atomic commit (subject names the ticket ID and subject).
- No ticket exceeds 3 SP; split larger work.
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
    literal words with POSIX single quotes, double quotes, and backslash escapes; keep
    raw spans per stage. Empty/whitespace input returns `Empty`.
  - Double-quote escaping follows POSIX: a backslash only escapes `$`, backtick, `"`,
    `\`, and newline; before other bytes it stays literal. Literal `$` inside single
    quotes is data (`awk '{print $1}'`); escaped `\$` inside double quotes is literal `$`.
  - Return `WholeFallback` for shell constructs outside the simple pipeline grammar:
    unquoted dirty operators (`&&`, `||`, `;`, `&`), redirections (`>`, `<`), `$(...)`,
    backticks, unquoted `$`, unquoted glob bytes (`*`, `?`, `[`), subshells, comments
    (`#` at word start), unquoted newline/backslash-newline, unquoted leading `~`, and
    reserved/compound words (`!`, `{`, `}`, `case`, `do`, `done`, `elif`, `else`, `esac`,
    `fi`, `for`, `if`, `in`, `then`, `until`, `while`, `select`, `time`, `coproc`,
    `function`, `[[`, `]]`).
  - Return `WholeFallback` for malformed quotes and malformed simple pipeline syntax
    (empty stage, leading/trailing `|`) so `/bin/sh` owns errors and exit status.
- **Acceptance:**
  - Table-driven tests for every quoting/escape case, raw spans, multiple pipes, POSIX
    double-quote backslash rules, `$1` in single quotes accepted, `$VAR`/glob/redirection/
    control ops/reserved words/comments/tilde/newline → fallback, malformed quotes and
    empty-stage/trailing-pipe → fallback, empty/whitespace → `Empty`.
  - Complexity < 10; small state helper functions.
- **Gate:** `just check` + lexer tests.

### PJ-005 — Typed IR, input-profile lowering, and pass framework (3 SP)

- **Depends on:** PJ-001
- **Owner:** orchestrator (systems-architect + engineering-manager review)
- **Scope:**
  - Define `PipelineIr`, `Source`, `PlanItem::{Stage,OpaqueRun}`, `Stage`,
    `StageOp` variants (`FilterSpec`, `ProjectSpec`, `MapSpec`, `RangeSpec`,
    `AggregateSpec`, `SortSpec`, `WindowSpec`), `Tier`, `StageProperties { tier,
    materializing, chunk_safe, requires_nul_free_input, can_introduce_nul }`,
    `InputProfile::{SingleRegular { size_bytes, nul_free }, Streamed, MultipleFiles}`.
  - Implement pure `apply_input_profile(ir, &InputProfile) -> PipelineIr`: track
    NUL-free proof from source (`nul_free` only for `SingleRegular`; empty file
    vacuously NUL-free); convert a stage with `requires_nul_free_input` to `OpaqueRun`
    preserving raw stage text when proof is false; opaque resets proof false; kept stages
    preserve proof only when input proven and `can_introduce_nul` is false.
  - Implement `Pass` trait, `PassManager`, `DropIdentityCatPass` (remove bare `cat`
    identity), and `FuseStreamingPass` (group consecutive supported non-materializing
    stages; each `Sort` is its own supported barrier group; opaque runs break groups;
    supported group boundaries are optimization scopes, not fallback/process boundaries).
  - Plan metadata for explain per design §2.5: original stage rows
    (source/removed/supported/opaque), fusion group, barrier, fallback boundary, counts
    for supported-vs-opaque boundaries, whole fallback shape. Explain fields live in IR
    without CLI formatting.
- **Acceptance:**
  - Unit tests for pass purity (input unchanged), ordering, identity removal in first
    and middle positions, group boundaries around `Sort`, mixed supported/opaque runs,
    multi-stage opaque run counts, count formulas (all-fused, sort barrier keeps all
    boundaries eliminated, one opaque, whole fallback has no counts), and class fields
    carried through specs without command-name checks.
  - `apply_input_profile` tests: NUL-free regular source keeps plain `grep`/`awk`;
    binary/NUL or streamed/multiple-file source converts them to opaque preserving raw
    text; `grep -a` unaffected; `tr` NUL translation and `jq -r` set
    `can_introduce_nul` and cause downstream plain `grep`/`awk` fallback; already opaque
    stage resets proof.
  - Rustdoc on public traits/IR definitions; no unwrap/expect.
- **Gate:** `just check` + IR/profile/pass tests.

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
    reuse; build chain from supported runs spanning streaming fusion groups and supported
    barriers; push and finish propagation.
  - Stage status tracking; pipeline exit status = last stage status; early stop from
    upstream `Stop` still runs downstream `finish`; `finish` order fixes aggregates.
  - Broken-pipe / downstream stop handling; typed errors propagated with stage mapping.
  - Supported stages in one maximal supported run, including boundaries around `Sort`,
    execute in one process with no OS pipe.
- **Acceptance:**
  - Mock operators test chain ordering, finish order around a materializing barrier,
    `Stop` semantics, aggregate that emits on finish, last-stage status overriding
    earlier failures (including grep 1 then wc 0), empty input, and error propagation;
    instrumented test shows no OS pipe across a `Sort` barrier.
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
  - Adapter for `grep [-aFv] PATTERN` (any order/combined short flags from `-a`, `-F`,
    `-v`; stdin), literal-safe bare pattern rule (no BRE special bytes and pattern not
    starting with `-`), empty pattern allowed. Unsupported flags/patterns/file args →
    opaque.
  - Operator uses `memchr`/`memmem` over raw line bytes; `-v` inversion, `-a` raw binary
    mode, host-pinned newline output; stage status 0 if any line selected, else 1.
  - Properties: `chunk_safe = true`, `requires_nul_free_input = true` only when `-a` is
    absent, `can_introduce_nul = false`. Plain `grep` fuses only when
    `apply_input_profile` proves NUL-free input; otherwise it lowers to opaque host
    `grep` fallback preserving pipe topology.
- **Acceptance:**
  - Parity tests vs host grep under `LC_ALL=C`: match/no match, `-v`, `-F`, combined
    flags (`-aF`, `-av`, `-vFa`), empty pattern, empty input, regex pattern triggers
    fallback and matches host, missing trailing newline, exit status when grep is last vs
    downstream is last.
  - `grep -a` on binary/NUL input fuses (chunk-safe) and matches host `grep -a`.
  - Plain `grep` on NUL-free regular file fuses; on NUL/binary file or streamed stdin
    lowers to opaque host fallback and matches host stdout (including binary-file
    messages) and status. Leading `cat FILE | grep` fallback receives a pipe, not a file
    argument, and matches the host pipeline.
- **Gate:** `just check` + grep parity/fallback tests.

### PJ-011 — `cut` field projector (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `cut [-d C] -f LIST` with single-byte delimiter (default tab), LIST
    items `N`, `N-M`, comma-separated; reject multi-byte delimiters, `-s`, `-c`, file
    args, other flags → opaque.
  - Operator emits selected fields with delimiter; lines without delimiter pass through
    unchanged; out-of-range fields and final-newline behavior per host reference; borrowed
    slices + scratch buffer. Properties: `chunk_safe = true`,
    `requires_nul_free_input = false`, `can_introduce_nul = false`.
- **Acceptance:**
  - Parity tests vs host cut under `LC_ALL=C`: single field, list order/duplicates/ranges,
    missing delimiter line, out-of-range field, empty input, no trailing newline, binary/
    NUL; unsupported flags fall back.
- **Gate:** `just check` + cut parity tests.

### PJ-012 — `awk` field projection (Tier 1) (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for exactly `awk '{print $N}'` and comma-separated field prints
    (`{print $1, $3}`) with `N >= 1` and default whitespace splitting; no flags.
  - Operator splits on runs of spaces/tabs, ignores leading/trailing whitespace, prints
    fields separated by one space + newline; host-pinned missing-field behavior. `$0`,
    `-F`, variables, expressions, other programs → opaque.
  - Properties: `chunk_safe = true`, `requires_nul_free_input = true`,
    `can_introduce_nul = false`. Without NUL-free proof, `apply_input_profile` converts
    the stage to opaque host `awk` fallback (host awk truncates records at NUL).
- **Acceptance:**
  - Parity tests vs host awk on NUL-free regular input: leading/multiple/trailing
    spaces, tabs, empty lines, missing field, high field index, missing trailing newline;
    unsupported program/flags fallback and match host.
  - NUL/binary file and streamed stdin lower to opaque host `awk` fallback and match
    host stdout/status (including NUL behavior); property flags correct.
- **Gate:** `just check` + awk projection parity/fallback tests.

### PJ-013 — `sort` operator (3 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `sort` with `-n`, `-r`, `-u` and combined short flags; files/keys/other
    flags → opaque.
  - Materializing operator: collect owned line bytes, sort with bytewise C-locale
    compare by default, numeric compare for `-n`, reverse `-r`, dedupe `-u`; host-pinned
    ordering, last-resort tie-break, and `-u` retention rules; host reference newline
    behavior; stage status 0; handles empty/one line/large lines. Properties:
    `chunk_safe = false`, `requires_nul_free_input = false`, `can_introduce_nul = false`.
  - Preserve input indices with collected records so PJ-022 can apply the same duplicate
    retention rule across parallel merge.
- **Acceptance:**
  - Parity tests vs host sort under `LC_ALL=C`: lexical, `-r`, `-u`, `-n`, `-nr`, `-nu`,
    `-ru`, negative and decimal numbers, leading whitespace, ties, duplicates with
    distinct bytes, empty input, missing final newline. Deterministic random numeric/
    string inputs compared with host reference.
  - Unsupported flags fallback.
- **Gate:** `just check` + sort parity tests including randomized cases.

### PJ-014 — `uniq` and `wc -l` aggregates (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - `uniq [-c]` adapter/operator: collapse only adjacent duplicates, flush final run at
    `finish`, host-native `uniq -c` count layout, host-pinned final-newline behavior;
    other flags/files → opaque.
  - `wc -l` adapter/operator: count `\n` bytes, emit host-native output layout at
    `finish`; other flags/files → opaque.
  - Properties: both `chunk_safe = false`, `requires_nul_free_input = false`,
    `can_introduce_nul = false`.
- **Acceptance:**
  - Parity tests vs host uniq/wc on both platforms (width differences pinned by host
    reference): empty input, no trailing newline, all duplicates, no duplicates, `-c`,
    adjacent vs non-adjacent duplicates, binary/NUL input.
- **Gate:** `just check` + uniq/wc parity tests.

### PJ-015 — `head` limit operator (1 SP)

- **Depends on:** PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `head`, `head -n N`, `head -nN` (non-negative integer, default 10);
    negative, `-c`, files, other flags → opaque.
  - Operator emits first N records, returns `Flow::Stop` upstream; preserves exact
    record bytes/newline state; `head -n 0` emits nothing and stops without reading all
    input; stage status 0. Properties: `chunk_safe = false`,
    `requires_nul_free_input = false`, `can_introduce_nul = false`.
- **Acceptance:**
  - Parity tests vs host head: N=0, N>lines, N<lines, no trailing newline, empty input,
    binary/NUL, head before/after another stage, early stop does not print broken-pipe
    errors.
- **Gate:** `just check` + head parity tests.

### PJ-016 — `tail` window operator (1 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `tail`, `tail -n N`, `tail -nN` with positive integer N, default 10,
    stdin only; N=0, negative, `+N`, `-c`, files, other flags → opaque.
  - Operator keeps a bounded ring buffer of the last N owned records and emits them in
    original order at `finish` with exact bytes and final-newline state; stage status 0,
    memory O(N × record bytes), independent of total record count. Properties:
    `chunk_safe = false`, `requires_nul_free_input = false`, `can_introduce_nul = false`.
- **Acceptance:**
  - Parity tests vs host tail: default 10, N=1, N<lines, N==lines, N>lines, empty
    input, no trailing newline, binary/CRLF; memory stays bounded for many more than N
    input records; fallback for N=0, non-positive, `+N`, `-c`, files.
- **Gate:** `just check` + tail parity tests.

### PJ-017 — `tr` byte translator (2 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `tr SET1 SET2`, `tr -d SET1`, `tr -s SET1` only. Sets contain literal
    bytes, escapes (`\\`, `\n`, `\t`, `\r`, octal `\NNN` including `\000`), and byte
    ranges (`a-z`); POSIX classes, `-c`/`-C`/`-t`, combined `-ds`, other flags, and files
    → opaque.
  - Byte-set parser returns typed results; any unsupported syntax lowers to opaque.
    Translation honors host `tr` SET2 padding/length behavior; delete removes bytes;
    squeeze collapses runs of SET1 bytes with state carried across line/read boundaries,
    including binary/NUL. Output newline behavior host-pinned.
  - Properties: translation and `-d` are `chunk_safe = true`; `-s` is
    `chunk_safe = false`; `requires_nul_free_input = false`; `can_introduce_nul = true`
    only for translation whose SET2 contains NUL (`-d` and `-s` are false).
- **Acceptance:**
  - Parity tests vs host tr under `LC_ALL=C`: translation, `-d`, `-s`, short/long SET2,
    escapes/octals/ranges/`\000`, CRLF, NUL, binary, empty input, no trailing newline,
    squeeze across line boundaries; unsupported classes/flags fallback; `tr -s` leading
    stage explains serial (no parallel prefix).
  - Property tests: NUL-producing translation makes downstream plain `grep`/`awk` lower
    to fallback; `tr -d`/`-s` do not set `can_introduce_nul`; `tr -s` is not chunk-safe.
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
    upstream behavior; stage status 0. Properties: `chunk_safe = false`,
    `requires_nul_free_input = false`, `can_introduce_nul = false`.
- **Acceptance:**
  - Parity tests vs host sed under `LC_ALL=C`: single line, range, N==M, ranges out of
    bounds, empty input, no trailing newline, binary/CRLF; N>M, substitution, `$`, `-e`,
    files fallback and still match host behavior.
- **Gate:** `just check` + sed parity tests.

### PJ-019 — `jq -r` simple path projection (3 SP)

- **Depends on:** PJ-006, PJ-008
- **Owner:** orchestrator
- **Scope:**
  - Adapter for `jq -r '.a'`/`'.a.b'` simple ASCII identifier path only; any other
    flag/filter → opaque. Properties: `chunk_safe = false`,
    `requires_nul_free_input = false`, `can_introduce_nul = true` (raw strings can emit
    `\u0000`), Tier 1.
  - Serial stream parser using `simd-json`: accept one or more JSON values separated by
    JSON whitespace, covering JSONL, concatenated values, and pretty-printed multi-line
    values; buffer only what is needed for the current value. Preserve object key order
    and number lexemes needed for exact `jq` 1.7.1 formatting.
  - Operator selects the path value and prints exactly `jq` 1.7.1 `-r` output: raw
    decoded strings (escapes, Unicode, `\n`/`\t`/`\u0000`), `null` for missing paths,
    scalars, pretty-printed objects/arrays with two-space indent and key order, jq
    numeric formatting (e.g., `1.00`, exponents, negatives, large decimals), and one
    trailing newline per value where jq emits it. Implement the serializer in
    `pipejoin-ops`; do not use generic debug/f64 printing.
  - For non-object/scalar traversal or parse error, emit outputs for prior values and
    valid partial output before the error, match `jq` 1.7.1 exit status and stdout;
    stderr diagnostic is not byte-pinned.
- **Acceptance:**
  - Parity tests vs `jq` 1.7.1 under `LC_ALL=C`: JSONL, concatenated values, pretty-
    printed multi-line values, empty/whitespace input, scalars, missing key → `null`,
    arrays, nested objects (pretty layout, key order, numbers `1.00`, `1e3`, `1e-3`,
    negative, large integers/decimals), Unicode/escapes, raw NUL string `\u0000`,
    trailing-newline state.
  - Error tests: malformed JSON at first/middle/last value and non-object path error
    emit prior/partial stdout with host jq status; stderr non-pinned. Unsupported
    filter/flags fallback.
  - Property/pipeline tests: `jq -r` stays serial with `Parallel: serial`; output
    containing NUL makes downstream plain `grep`/`awk` lower to host fallback and match
    host pipeline.
- **Gate:** `just check` + jq streams/formatting/fallback parity tests.

### PJ-020 — `--explain` renderer (2 SP)

- **Depends on:** PJ-005, PJ-006
- **Owner:** orchestrator (product-designer review)
- **Scope:**
  - Format grouped plan from IR metadata: pipeline line, original stage rows (index,
    raw command, op kind, tier, source/removed/supported/opaque, fusion group, barrier/
    fallback note), summary counts per design §2.5. Basic renderer; PJ-021 adds the
    parallel plan line.
  - Whole-pipeline fallback output: original pipeline and `Whole-pipeline fallback`
    (renderer accepts an optional detail label, e.g. ` (non-C locale)` wired by
    PJ-023), with no stage/fusion counts; PJ-021 adds the `Parallel: serial
    (reason=fallback present)` line.
  - `--explain` does not execute, write pipeline stdout, or touch the JIT cache; exit 0
    on valid plan.
  - Renderer in CLI, no formatting in IR. Human-readable and stable for snapshot tests.
- **Acceptance:**
  - Snapshot/assert tests for all-fused pipeline, supported pipeline with `Sort` barrier
    (no fallback boundaries; all supported-supported boundaries eliminated), mixed
    fallback with a multi-stage opaque run (counts formula verified), whole fallback
    (no counts, optional detail label), Tier 2 awk sum, identity cat removed and leading
    cat source rows; no side effects.
- **Gate:** `just check` + explain snapshot/count tests.

### PJ-021 — Data-parallel fused chunk executor (3 SP)

- **Depends on:** PJ-003, PJ-007, PJ-008, PJ-010, PJ-011, PJ-012, PJ-017, PJ-019, PJ-020
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - `pipejoin-ir`: consume `InputProfile` from PJ-005; add `ParallelPlan`,
    `ParallelThresholds`, `SerialReason`, and pure `plan_parallelism`. Base eligibility:
    fully supported final IR, effective jobs > 1, `SingleRegular` input with
    `nul_free = true` and size >= `PARALLEL_PREFIX_MIN_BYTES` (8 MiB default). Serial
    reason precedence: fallback present, jobs=1, multiple files, streamed input, small
    input, binary input, no chunk-safe leading stage or sort stage. Prefix = longest
    leading run of stages with `chunk_safe = true` (may be empty). Every `Sort` stage is
    listed as parallel-sort eligible with `PARALLEL_SORT_MIN_BYTES` (8 MiB default) on
    collected bytes, independent of the prefix (empty prefix + sort is enabled with
    `prefix=none`). Thresholds are parameters; defaults are named constants. Chunk count
    is capped by available newline breaks; fewer than two chunks runs serial.
  - `pipejoin-runtime`: probe `InputProfile` (fstat/path metadata; read-only mmap NUL
    scan via `memchr` when a stage has `requires_nul_free_input` or `SingleRegular` size
    >= threshold; zero-length file vacuously NUL-free without mmap; missing/unreadable
    metadata → Streamed). Split mmap at newline boundaries into `workers × 4` round-robin
    chunks without splitting a record; each worker builds its own operator chain from
    immutable specs with private scratch buffers; bounded per-worker `sync_channel` (2
    batches of 256 KiB named constants); ordered collector drains chunk indices in input
    order and feeds remaining serial stages (including `jq`, `sort`, `uniq`, `head`)
    with backpressure. Stop flag on downstream `Flow::Stop` (head) or downstream serial
    error: record stage result, drop all worker channels, join workers, no broken-pipe
    diagnostics. Aggregate per-stage status evidence (grep any-match 0/1; only last stage
    controls pipeline exit). A serial downstream `jq` error after a parallel prefix keeps
    serial stdout/status because records arrive in order. Typed worker/channel errors;
    thread-spawn failure before output joins spawned workers and falls back to serial.
    No new dependencies.
  - CLI/explain: compute `ParallelPlan` from profile probe and print
    `Parallel: enabled (jobs=..., prefix=stages A-B|none, parallel_sort=stages ...|none,
    thresholds=...)` or `Parallel: serial (reason=...)` using exact reason precedence.
    `--explain` does not spawn workers or touch cache. Update explain snapshots for the
    parallel line.
- **Acceptance:**
  - Planner unit tests: pure input/output, every serial reason in precedence order,
    jobs=1, binary vs streamed vs multiple-file vs small profile, prefix range per
    operator (`grep` uniform/`-a`, `cut`, `awk` print, `tr` translate/`-d`; `jq`,
    `tr -s`, sort, aggregates, windows not chunk-safe), empty prefix with sort stage is
    enabled (`prefix=none`), empty prefix with no sort is serial, parameterized
    thresholds.
  - Runtime tests with small threshold parameters: chunk boundary at/around newlines,
    record longer than chunk, serial vs parallel identity for every chunk-safe operator
    and combined prefixes; bounded channel backpressure; early `head` stop cancels
    workers silently; downstream serial `jq` with malformed JSON in records after a
    parallel prefix yields serial stdout/status; grep no-match status aggregated; typed
    error propagation; injected spawn failure falls back to serial with identical output;
    per-worker scratch isolation.
  - CLI integration: generated ≥8 MiB NUL-free temp input run with `--jobs 4`, default,
    and `--jobs 1` gives identical stdout/status and matches host reference; binary/NUL
    input and streamed stdin show `serial (reason=binary input/streamed input)` and
    plain `grep`/`awk` fallback matches host; `--jobs 1` explains serial;
    `--explain` enabled (including `prefix=none` sort) / serial snapshots and no side
    effects.
- **Gate:** `just check` + parallel executor tests.

### PJ-022 — Parallel sort merge (3 SP)

- **Depends on:** PJ-013, PJ-021
- **Owner:** orchestrator
- **Scope:**
  - When a `Sort` stage is parallel-eligible in a fully supported pipeline, jobs > 1,
    and its collected record bytes reach `PARALLEL_SORT_MIN_BYTES` (8 MiB default), split
    the collected records into `workers × 4` index ranges and sort ranges in parallel
    scoped threads with the exact shared serial comparator (bytewise C locale, `-n`,
    `-r`, host-pinned last-resort tie rules), carrying input indices, then k-way merge
    in order with the same comparator. Applies whether or not there is a parallel prefix,
    including first-stage `sort` with `prefix=none`.
  - `-u` applies the exact serial duplicate/retention rule during merge (using carried
    input indices where the rule needs them), so ties with distinct bytes match serial
    and host. Preserve host newline and final-newline behavior. Below threshold or
    jobs=1 uses the existing serial sort unchanged. No new dependencies.
- **Acceptance:**
  - Differential parity vs host sort and `--jobs 1`: lexical, `-n`, `-nr`, `-r`, `-u`,
    `-nu`, `-ru`, negative/decimal/leading-whitespace keys, ties, duplicates with
    distinct bytes, no trailing newline, empty and one-record inputs. Randomized seeded
    fixtures at small test thresholds and ≥8 MiB exercise the parallel path and match
    byte-for-byte.
  - First-stage `sort` pipeline at/above threshold uses the parallel path with empty
    prefix; explain lists eligible sort stages and threshold with `prefix=none`.
  - Instrumented tests prove below-threshold/jobs=1 take serial path and parallel path
    is taken above threshold; status 0.
- **Gate:** `just check` + parallel sort parity tests.

---

## Phase 3 — Hybrid fallback and Tier 2 (12 SP)

### PJ-023 — Hybrid OS-pipe orchestrator and whole fallback (3 SP)

- **Depends on:** PJ-003, PJ-004, PJ-006, PJ-008, PJ-020
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - Locale gate at the CLI edge, before lexing/planning: read effective values for
    `LC_CTYPE`, `LC_COLLATE`, `LC_NUMERIC` (`LC_ALL` if non-empty, else category var if
    non-empty, else `LANG` if non-empty, else `C`); only unset/empty/`C`/`POSIX` pass.
    Pure helper over an env lookup, unit-tested. On failure, run the original pipeline
    via `/bin/sh -c` with inherited stdio/env and return its exit status; `--explain`
    prints original pipeline, `Whole-pipeline fallback (non-C locale)`, and `Parallel:
    serial (reason=fallback present)` without lexing stages, probing input, or touching
    the cache. Applies to explicit, hook, and wrapper invocation (same CLI path).
  - Partition planned pipeline into maximal contiguous supported runs and contiguous
    opaque runs. Supported runs execute in-process, connecting fusion groups/barriers
    in memory with no OS pipe; only opaque boundaries create OS pipes.
  - Spawn `/bin/sh -c <raw run>` for opaque runs with piped stdin/stdout and inherited
    stderr; run supported/opaque neighbors in threads where needed to avoid deadlock;
    close unused pipe ends. Never rewrite a piped stage into a file-operand command; for
    example leading `cat FILE | grep` with plain-grep fallback streams FILE through an
    OS pipe to the host `grep` child.
  - Wait/reap children; last stage status rules; cleanup on early stop/`head`/error
    (drop read ends, wait, kill on timeout); suppress broken-pipe diagnostics.
  - Whole-pipeline fallback: run `/bin/sh -c <raw pipeline>` with inherited stdio and
    return its exit status.
- **Acceptance:**
  - Integration tests with real commands (`printf`, `seq`, `tr`, unsupported `sort -k`,
    unknown command, chained multiple opaque runs, opaque at start/middle/end), exit
    codes, SIGPIPE/early head stop, timeout guard (no deadlock), no zombie children,
    and no OS pipe between supported groups across a `Sort` barrier.
  - Binary/NUL file through `cat FILE | grep PATTERN` with plain-grep fallback matches
    the host pipeline stdout (including binary-file message) and status, proving pipe
    topology is preserved.
  - Fallback pipelines are ineligible for parallel execution: large-input test shows
    serial reason `fallback present`, no workers, and matches host reference.
  - Whole fallback tests for `&&`, redirection, `$(...)`, malformed quote/syntax; output
    and exit status match direct `sh -c`.
  - Locale gate tests: `LC_ALL=C` overrides non-C `LANG` and fuses; empty `LC_ALL` falls
    through to category/LANG; non-C `LC_ALL=C.UTF-8`, `LANG=en_US.UTF-8`, non-C
    `LC_COLLATE`, and non-C `LC_NUMERIC` each take whole-pipeline `/bin/sh -c`; stdout/
    status match direct `sh -c` under the same env; `--explain` shows
    `Whole-pipeline fallback (non-C locale)` + `Parallel: serial (reason=fallback
    present)` with no stage rows/counts and no cache/JIT/input-probe side effects.
  - **Gate:** `just check` + fallback integration tests.

### PJ-024 — Cranelift numeric kernel compiler (3 SP)

- **Depends on:** PJ-001
- **Owner:** orchestrator (systems-architect review)
- **Scope:**
  - `pipejoin-jit`: compile a pure running-sum kernel
    `extern "C" fn(acc: f64, values: *const f64, len: usize) -> f64` using Cranelift
    (`cranelift`, `cranelift-jit`, `cranelift-module`); host target setup; declare/call
    typed fn pointer safely with documented safety boundary. Kernel adds each value to
    `acc` sequentially in slice order without reassociation/vector reduction; empty
    slice returns `acc` unchanged.
  - Typed `JitError` for init/compile/finalize/execute-precondition failures; no panics;
    if target unsupported, return error so runtime can fall back to OS pipes.
  - In-memory compilation and execution only; no disk cache yet.
- **Acceptance:**
  - Unit tests compile and execute sum for empty slice (returns passed acc), single
    value, mixed positives/negatives, large slice; multi-batch calls carrying the
    returned accumulator match strict left-to-right sum on order-sensitive values
    (where independent batch sums would differ, e.g., `[1.0, 1e16, 1.0, -1e16]` with a
    batch split after the first value); repeated calls reuse module.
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
    forms) go to existing adapters or opaque. Properties: Tier 2, `chunk_safe = false`,
    `requires_nul_free_input = true`, `can_introduce_nul = false`; without NUL-free
    proof (`apply_input_profile`) the stage lowers to opaque host `awk` fallback.
  - Runtime splits default whitespace fields, parses POSIX awk numeric prefix
    (non-numeric/missing → 0), batches f64 values in a reusable buffer, calls JIT sum
    with a running accumulator (`0.0` initial; pass returned value into next batch so
    addition order equals serial left-to-right), formats via host C `%.6g`/awk OFMT path
    in C locale; emits result + newline at finish.
  - Explain marks `Tier 2 (Cranelift)` and serial plan (`chunk_safe = false`, no chunked
    prefix if it is first) because floating-point reduction order affects byte parity.
    If JIT compile/cache/init fails, stage becomes opaque and runs host awk through
    hybrid fallback without failing the pipeline.
- **Acceptance:**
  - Differential parity vs host awk on NUL-free regular inputs: integers, decimals,
    negatives, zero, empty input, non-numeric fields, missing fields, multiple spaces/
    tabs, missing trailing newline, and large/order-sensitive value streams across batch
    boundaries; matches output bytes and exit status.
  - NUL/binary and streamed inputs lower to host awk fallback and match host stdout/
    status (including host NUL truncation behavior).
  - Forced JIT failure test hook verifies same output/status via host awk; `--explain`
    shows Tier 2 and serial plan; default execution uses cache on second run.
- **Gate:** `just check` + awk sum parity/fallback tests.

---

## Phase 4 — Shell activation (8 SP)

Starts after Phase 3 delivers all pipeline functionality. Installation alone does not
activate pj; hooks are opt-in per interactive shell, wrappers are opt-in per caller.

### PJ-027 — Shell eligibility probe and pj-aware wrappers (3 SP)

- **Depends on:** PJ-003, PJ-004, PJ-006, PJ-020, PJ-023
- **Owner:** orchestrator (systems-architect + QA review)
- **Scope:**
  - `pipejoin-cli`: add `pj shell-eligible [--] '<pipeline>'` using static lexing and
    adapters only. Exit 0 and print one stage command name per line iff the pipeline
    parses as a simple pipeline (not whole fallback) with at least two stages, every
    stage is statically supported, and zero stages are statically opaque. Statically
    supported includes plain `grep`, `awk` print-field, `awk` sum, and `jq -r` whose
    input-profile lowering may still fall back at runtime. Otherwise exit 1 with no
    stdout. Usage errors (missing/extra arg, empty/whitespace or non-UTF-8 pipeline)
    exit 2. Never probes input, reads files, spawns processes/workers, compiles JIT,
    touches the cache, or executes stages. Expose the same pure helper for wrappers and
    hooks.
  - `pj-sh` and `pj-bash` symlinks to `pj`: dispatch on `argv[0]` file name before
    normal CLI parsing; normal `pj` dispatch unchanged. Only exact `argv = [pj-sh,
    "-c", pipeline]` or `[pj-bash, "-c", pipeline]` (argc == 3) attempts pj dispatch.
    Checks guards, runs the static eligibility helper; eligible pipelines execute
    through the normal pj pipeline path with inherited stdio/env and pj exit status.
    All other invocations (any other option such as `-e`/`-lc`, extra args, script
    file, interactive, empty/non-UTF-8 pipeline, ineligible pipeline) `exec` the real
    host shell by absolute path (`/bin/sh` for `pj-sh`, `/bin/bash` for `pj-bash`) with
    original argv unchanged, never PATH lookup.
  - Guards: non-empty `PJ_DISABLE` passes through; `pj-bash` also passes through when
    `SHELLOPTS` contains `pipefail`, `BASH_ENV` is set non-empty, or any eligible stage
    command has an exported function entry `BASH_FUNC_<name>%%` in the environment.
    Explicit `pj` is unaffected by `PJ_DISABLE`.
  - Update `--help` usage for the new entry points.
- **Acceptance:**
  - Table tests for `shell-eligible`: multi-stage supported pipelines exit 0 with exact
    stage command names; plain grep/awk/jq accepted; one stage, unknown command,
    unsupported flag, shell syntax/redirect/control/variable/glob, malformed quote or
    pipe exit 1 with no stdout; empty/whitespace/non-UTF-8/missing/extra args exit 2;
    no side effects (missing files not opened, no child processes, no cache files).
  - Symlink dispatch tests: eligible wrapper calls match explicit `pj` and live host
    `/bin/sh -c` stdout/status under `LC_ALL=C`; every non-exact/ineligible form passes
    through preserving original argv, stdio, env, and exit status; guards (`PJ_DISABLE`,
    `SHELLOPTS=pipefail`, `BASH_ENV`, exported `BASH_FUNC_<stage>%%`) pass through to
    real bash; wrapper under non-C locale delegates to host `/bin/sh -c` and matches
    host; PATH shadowing cannot recurse; normal `pj` dispatch and help unchanged.
- **Gate:** `just check` + eligibility/wrapper tests.

### PJ-028 — `pj init` interactive hooks for zsh, bash >= 4, fish (3 SP)

- **Depends on:** PJ-027
- **Owner:** orchestrator (product-designer review)
- **Scope:**
  - `pj init zsh|bash|fish` prints one embedded hook script to stdout and exits 0;
    missing/unknown shell is usage exit 2; never edits or writes rc files. Scripts are
    string constants shipped in `pipejoin-cli`; no new dependency.
  - Implement line-accept hooks: zsh 5.x ZLE widget, bash >= 4.0 Readline `bind -x`
    handler using `READLINE_LINE`/`READLINE_POINT`, fish binding. Hooks install only in
    interactive shells with line editing. Bash hook checks `BASH_VERSINFO[0] >= 4` and
    no-ops with one startup diagnostic on older bash (including macOS `/bin/bash` 3.2).
  - Hook behavior on Enter: blank/whitespace-only lines run normally without probing.
    Otherwise get exact raw line; call `pj shell-eligible -- "$line"` with stdout and
    stderr captured/suppressed. If exit != 0 or `PJ_DISABLE` is non-empty, run line
    normally. If exit 0, verify default pipeline status options (no pipefail) and that
    every stage command name resolves in the current shell to an external command
    (alias, function, builtin, keyword, or non-external → run line normally). If all
    pass, execute `pj -- '<line>'` using a single-quote escape helper (exact raw line as
    one argument), inheriting stdio and foreground job control; add no extra output;
    return pj exit status; leave shell options, aliases, functions, variables, and jobs
    unchanged; persist the user's typed line in history, not a synthetic `pj -- ...`
    rewrite.
- **Acceptance:**
  - `pj init` output passes `zsh -n`, `bash -n`, `fish -n`; unknown/missing shell exits
    2; command never creates/modifies rc files (test with isolated `HOME`).
  - Quoting helper tests: single quotes, embedded `'`, newlines, empty, unicode.
  - PTY tests for zsh, bash >= 4, fish: eligible line invokes pj with exact raw
    pipeline argv (logging `pj` shim forwarding to real binary) and stdout/status match
    host; blank/whitespace/ineligible/one-stage/unsupported line runs normally and pj
    is not invoked; shell alias/function/builtin shadowing a stage command runs in
    shell; pipefail enabled passes through; `PJ_DISABLE=1` passes through; history shows
    original line (no synthetic `pj` entry); bash < 4 reports one diagnostic and does
    not bind.
  - Shells absent locally skip with a clear message; CI installs all shells and runs
    with zero skips (PJ-029).
- **Gate:** `just check` + `pj init` syntax + hook PTY tests.

### PJ-029 — Shell activation safety matrix, parity, and CI shells (2 SP)

- **Depends on:** PJ-027, PJ-028
- **Owner:** qa-engineer / orchestrator
- **Scope:**
  - End-to-end matrix over hooks (zsh, bash >= 4, fish via PTY) and wrappers
    (`pj-sh`, `pj-bash`): multi-stage fused pipelines, fallback-prone pipelines (plain
    `grep`/`awk` on NUL/streamed or leading `cat FILE` fallback), last-stage exit
    status (grep no-match 1 vs downstream success), early `head` stop, `LC_ALL=C`
    parity vs live `/bin/sh -c` host oracle stdout/status; non-C locale route/hook
    execution delegates to host `/bin/sh -c` and matches host output/status.
  - Wrapper safety matrix: exact `-c` only; extra args, `-ec`/`-lc`, script file, stdin
    script, non-UTF-8 `-c`; passthrough preserves argv/env/PWD/stdio/status; guards with
    `SHELLOPTS=pipefail`, `BASH_ENV` defining a `grep` function, exported
    `BASH_FUNC_grep%%`, `PJ_DISABLE`; shell state unchanged after hook passthrough and
    routing; absolute `/bin/sh` invocation is not intercepted (documented limit).
  - Update `.github/workflows/ci.yml`: install zsh, fish, bash >= 4 on Linux; install
    bash and fish via Homebrew on macOS (zsh preinstalled); record shell versions; run
    shell activation tests with no skipped shells; keep jq 1.7.1 pinned; `just verify`
    includes these tests via `cargo test`.
- **Acceptance:**
  - Matrix is deterministic on macOS and Linux CI for all three shells and both
    wrappers; no skipped shell tests in CI; wrapper guards/passthrough preserve argv,
    stdio, env, and status; hooks leave shell state unchanged; hook/wrapper fallback
    and non-C locale outputs match host oracle bytes and status.
  - Local runs report a clear skip only when the shell is unavailable.
- **Gate:** `just check` + CI green with shell matrix.

---

## Phase 5 — Verification, launch, and release (15 SP)

### PJ-030 — Differential parity harness and jobs matrix (3 SP)

- **Depends on:** PJ-009..PJ-023, PJ-026, PJ-027..PJ-029
- **Owner:** qa-engineer / orchestrator
- **Scope:**
  - `just parity` runs a deterministic, offline, seeded differential suite (public,
    reproducible; case count via env, modest for `just verify`, larger for
    `just parity-full`). Oracle: live host `/bin/sh -c '<pipeline>'` under `LC_ALL=C`
    on the same raw input bytes. Candidate: `pj` (and wrapper smoke for `pj-sh -c` /
    `pj-bash -c`). Compare stdout bytes and exit status only; stderr is diagnostic.
    Print seed, pipeline, input identifier, escaped byte diff, and statuses on failure.
  - Random inputs cover text, binary/NUL, invalid UTF-8, CRLF, missing trailing
    newline, long lines, empty input, multiple files, JSON value streams (JSONL,
    concatenated, pretty-printed multi-line, malformed), numeric sort fields,
    tail/tr/sed edge inputs. Every differential case runs with both regular-file input
    and pipe input.
  - Random supported pipelines cover every operator (`tail`, `tr`, `sed -n`,
    `jq -r`), fused chains, profile-lowered fallback (plain `grep`/`awk` on
    binary/streamed, NUL-introducing `tr`/`jq`), partial fallback, whole fallback, and
    Tier 2 `awk` sum (including order-sensitive multi-batch values).
  - Jobs matrix for fully supported pipelines: `--jobs 1`, default, and `--jobs 4`;
    all must match each other and the host reference. Include at least one
    deterministic fixture at or above the 8 MiB threshold for each chunk-safe prefix
    family (`grep` plain and `-a`, `cut`, `awk` print, `tr` translate/`-d`) and for
    parallel sort (including first-stage sort with `prefix=none`); include serial `jq`
    stream and `grep | jq` ordered-prefix pipelines under the jobs matrix.
    Unit/integration tests keep small-threshold coverage.
  - Path assertions via `--explain`: verify fused stages, tier, fallback boundary or
    whole fallback, explain counts, `Parallel: enabled` (with prefix and
    `prefix=none`+sort) and each `Parallel: serial (reason=...)` in precedence order;
    add non-C locale cases (`LC_ALL=C.UTF-8`, `LANG=en_US.UTF-8`, non-C `LC_COLLATE`/
    `LC_NUMERIC`) showing `Whole-pipeline fallback (non-C locale)` and host-equal
    stdout/status, plus `LC_ALL=C` overriding non-C `LANG` and fusing.
  - No pj-generated golden files. Add/confirm `just verify` (check + parity smoke +
    release build); CI runs offline parity smoke on macOS+Linux, pins jq 1.7.1,
    installs required shells, and prints host tool versions.
- **Acceptance:**
  - `just verify` passes locally and in CI on macOS + Linux; repeated runs are
    deterministic; deliberate operator bug fails the suite; no network dependency;
    regular-file and pipe inputs, jobs matrix, fallback paths, Tier 2, and explain
    assertions all covered; a deliberately silent fallback fails the explain check.
- **Gate:** `just verify` + deterministic repeated runs.

### PJ-031 — Upstream parity corpus adaptation and `parity-full` lane (3 SP)

- **Depends on:** PJ-030
- **Owner:** qa-engineer / orchestrator
- **Scope:**
  - Manifest pinning each upstream source to an immutable commit/tag and SHA-256:
    GNU coreutils tests (`cut`, `tr`, `sort`, `head`, `tail`, `uniq`, `wc`, `cat`),
    GNU grep tests, one-true-awk `testdir` / GNU awk tests, jq 1.7.1 tests
    (`tests/jq.test`, `tests/shtest`), and JSONTestSuite (`nst/JSONTestSuite`).
  - `just parity-full` fetches pinned snapshots into gitignored `target/corpus/`,
    verifies checksums before use, and fails closed on mismatch/missing archive.
    Snapshots are never committed (GPL/upstream files stay out of the repo).
  - Adaptors extract in-scope input bytes and supported pipeline forms from snapshots
    and compare each case against the live host `/bin/sh -c` oracle under `LC_ALL=C`
    on the same bytes (stdout bytes + exit status only; stderr diagnostic). Upstream
    expected output files are not used as oracles. Record provenance (suite, ref,
    file/case id), document skip lists for out-of-scope flags/GNU-hardcoded/
    non-host-portable cases, and keep no pj-generated goldens.
  - Offline smoke stays in `just parity`/CI: small self-authored cases with provenance
    notes, no network or upstream copies. `just parity-full` runs the larger
    differential count plus all adapted corpus cases and reports per-suite case/skip
    counts and host tool versions; failures identify suite, case, pipeline, input
    identifier, and escaped diff.
- **Acceptance:**
  - `just parity-full` on a clean checkout fetches pinned snapshots, checksum-verifies,
    runs adapted cases from every listed suite, reports per-suite totals/skips, and
    fails on checksum mismatch or an injected corpus regression.
  - `git status` stays clean after runs (`target/corpus/` ignored); offline `just
    parity` has smoke cases and performs no network access; repeated runs deterministic;
    failure output shows provenance; manifest/docs record licenses and adaptation rules.
- **Gate:** `just check` + offline `just parity` + `just parity-full` (network allowed
  for fetch) + checksum failure test.

### PJ-032 — Benchmarks, fixture generator, and demo command (2 SP)

- **Depends on:** PJ-010, PJ-012, PJ-013, PJ-014, PJ-015, PJ-017, PJ-019, PJ-021, PJ-022, PJ-026, PJ-028
- **Owner:** orchestrator / qa-engineer
- **Scope:**
  - `scripts/bench.sh` (or Rust helper) generates deterministic `access.log` and
    `events.jsonl` fixtures under `target/fixtures/` (never committed), runs canonical
    pipelines via `pj` (default jobs and `--jobs 1`) and `/bin/sh -c` with `LC_ALL=C`,
    verifies all stdout outputs are identical, measures median wall time, and prints
    hardware/OS, core count, effective jobs, run count, ms, shell speedup, and parallel
    scaling (serial ms / parallel ms). Timings include input-profile probing/NUL scan.
  - `just bench` builds release then runs it; `just demo` prints `--explain` (including
    the `Parallel` line), activation commands (`eval "$(pj init zsh)"` and alternatives
    plus a `pj-sh -c` wrapper example), runs the demo pipeline, and prints measured
    speedups. Include a 1 MiB cold-start check (below parallel threshold, so it measures
    serial startup). Report the JSONL pipeline as a serial fused speedup because serial
    `jq -r` leads it; do not report parallel scaling for it.
- **Acceptance:**
  - Output parity assertion hard-fails if shell, serial `pj`, and default-jobs `pj`
    differ.
  - Benchmark script runs from clean clone with only Rust + just + standard shell
    tools; no `hyperfine` dependency; all pj/oracle runs set `LC_ALL=C` (measured
    speedups are not taken under a non-C locale where pj delegates to the host shell).
  - Measured numbers recorded for README draft, including serial and parallel runs;
    no hardcoded performance or scaling claims; JSONL reported without parallel scaling.
- **Gate:** `just check` + `just bench` run verified on local macOS; CI smoke for script
  fixture/parity (short mode).

### PJ-033 — README, launch narrative, install script (2 SP)

- **Depends on:** PJ-003, PJ-027, PJ-028, PJ-029, PJ-030, PJ-031, PJ-032
- **Owner:** developer-writer / orchestrator
- **Scope:**
  - README: one-sentence pitch, 60-second demo with copy-paste commands and real
    `--explain` output (including `Parallel` line), install via release script,
    activation section (`eval "$(pj init zsh)"`, `bash` >= 4, `fish`; `pj-sh -c` /
    `pj-bash -c` for agents/scripts and `$SHELL` setup; wrappers need symlinks; install
    script and Homebrew create `pj-sh`/`pj-bash` symlinks, cargo install docs give the
    `ln -s` step), static eligibility, alias/function/builtin/pipefail passthrough,
    `PJ_DISABLE`, supported shells/limits (macOS `/bin/bash` 3.2 has no interactive
    hook; wrappers handle only exact single-pipeline `-c`; absolute `/bin/sh` and
    multi-command scripts are not intercepted; hooks never edit rc files), supported
    command/flags table (including `tail`, `tr`, `sed -n`), fallback contract (including
    plain `grep`/`awk` NUL-free proof and host fallback), parity validation section
    (live host `/bin/sh -c` oracle under `LC_ALL=C`, stdout bytes + exit status only,
    regular-file and pipe inputs, jobs matrix 1/default/4, `--explain` path assertions,
    no pj-generated goldens, offline `just parity` smoke, `just parity-full` pinned
    checksummed upstream corpus fetched to `target/corpus/`, adapted suites and
    provenance), locale gate (C/POSIX envelope; non-C delegates to host shell),
    `--jobs` and parallel eligibility (fully supported + single regular NUL-free input
    ≥ 8 MiB)/threshold/serial reasons, serial `jq` streams, in-memory sort,
    running-accumulator `awk` sum, agent/subagent workflow examples, actual benchmark
    table with serial vs parallel scaling and reproduction commands (JSONL marked
    serial), architecture link, contributing pointer, honest limitations/roadmap,
    license.
  - `scripts/install.sh`: detect OS/arch, download matching GitHub Release tarball +
    checksum, verify SHA-256, install `pj` to `${PJ_INSTALL_DIR:-$HOME/.local/bin}`,
    create `pj-sh` and `pj-bash` symlinks to `pj`, print PATH and activation next
    steps without editing rc files; test with a local fake release layout.
  - `CHANGELOG.md` v0.1.0 entry.
- **Acceptance:**
  - Every README command runs verbatim on a clean macOS/Linux machine (checked by
    execution, not inspection); activation commands work in zsh, bash >= 4, fish;
    supported table matches code/explain; no unmeasured claims; install script verifies
    checksum, creates wrapper symlinks, and fails cleanly on bad hash/missing asset.
- **Gate:** `just check` + README commands verified + install script test.

### PJ-034 — Homebrew tap and cargo install verification (2 SP)

- **Depends on:** PJ-002, PJ-033
- **Owner:** orchestrator
- **Scope:**
  - Add a Homebrew formula (tap repo `cyrusradfar/homebrew-tap` or in-repo formula per
    user preference) for `pipejoin` using the published macOS release tarballs; support
    both arm64 and x86_64 bottles/source install; install `pj` plus `pj-sh` and
    `pj-bash` symlinks; `brew audit --strict` and local install smoke.
  - Verify `cargo install --git https://github.com/cyrusradfar/pipejoin pipejoin-cli --bin pj`
    works at launch (requires public repo); verify documented symlink step for
    `pj-sh`/`pj-bash`; document crates.io publication as post-MVP.
  - **Gate:** creating a public tap repo or publishing anything requires explicit user
    go-ahead at release time (structural gate; flagged in burndown).
- **Acceptance:**
  - Formula installs `pj`, `pj-sh`, `pj-bash`; `pj --version` prints version; `pj init
    zsh|bash|fish` output is syntax-valid; wrapper symlink smoke (`pj-sh -c`) passes;
    README install section includes verified commands; tap creation recorded in
    checkpoint.
- **Gate:** `just check` + brew install smoke (public go-ahead required).

### PJ-035 — Release v0.1.0 checkpoint and launch package (3 SP)

- **Depends on:** PJ-001 through PJ-034
- **Owner:** orchestrator (user go-ahead required)
- **Scope:**
  - Run full `just verify`, `just bench`, CI green on release commit, artifact smoke on
    Linux/macOS release binaries (including wrapper symlinks and activation smoke).
  - Write `docs/checkpoint/v0.1.0.md` with date (`date '+%Y-%m-%d'`), commit, what
    landed, verification, measured numbers, known issues. Bump version to 0.1.0; tag
    `v0.1.0`; push; create GitHub Release with 4 artifacts + checksums.
  - `docs/launch/v0.1.0-hn.md`: title, URL, first comment draft, demo commands
    (including activation `eval "$(pj init zsh)"` then normal pipelines, `pj-sh -c`
    wrapper example, `--explain`, and `--jobs`), benchmark table with serial/parallel
    numbers, parity validation summary (live host oracle, jobs matrix, pinned corpus
    lane), FAQ/limitations (C/POSIX locale gate and host fallback outside it, in-memory
    and parallel sort, parallel eligibility: fully supported pipeline + single regular
    NUL-free input ≥ 8 MiB, serial fallback for small/streamed/binary/multiple-file/
    fallback inputs, plain `grep`/`awk` host fallback without NUL-free proof, serial
    `jq` streams, `awk` sum stays serial with running accumulator, unsupported flags
    fall back, Tier 2 scope, shell support zsh/bash>=4/fish, bash 3.2/absolute
    `/bin/sh`/multi-command script limits, `PJ_DISABLE`, no rc-file edits, agent
    command table, repo just went public), and a final checklist.
  - **Public visibility switch and Homebrew tap creation require explicit user
    confirmation before execution.**
- **Acceptance:**
  - Checkpoint committed and tagged; release artifacts downloadable and verified by
    install script; README links resolve; launch doc ready; user confirms go/no-go.
- **Gate:** full `just verify` + CI green + artifact smoke; no unreviewed public action.
