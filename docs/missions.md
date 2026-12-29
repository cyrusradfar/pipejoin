# Pipejoin Missions

Pipejoin is a source-available project. v0.1.2 proves the core idea on a deliberately
narrow surface: 12 commands in specific forms under `LC_ALL=C`. Everything else
falls back to the host shell. This board is the path from that MVP to broad,
trustworthy coverage of data-heavy and search-heavy Unix pipelines.

Every mission is one self-contained, PR-sized piece. Pick a mission, open an
issue with its ID, and send a PR. Unsupported forms stay on host fallback until
a mission lands, so coverage grows without making existing pipelines less safe.

- Architecture and constraints: [`AGENTS.md`](../AGENTS.md) and
  [`docs/adr/0001-init-vision.md`](adr/0001-init-vision.md)
- How to contribute: [`CONTRIBUTING.md`](../CONTRIBUTING.md)
- Current supported surface: [`README.md`](../README.md#supported-pipelines-v01)
- Benchmark evidence: [`docs/reports/benchmark-suite.md`](reports/benchmark-suite.md)
- Design decisions: durable decisions become ADRs under [`docs/adr/`](adr/); local design notes under `docs/design/` are ephemeral and gitignored
- Last reviewed: 2026-12-29

## Where we are

| Area | Supported in v0.1.2 | Main gap |
| --- | --- | --- |
| Search | literal `grep`, `-a`, `-F`, `-v` | more flags, regex, file operands |
| Text transforms | `cut -d/-f`, literal `tr`, `sed -n 'Np'` ranges | `cut -c/-s`, `tr` classes and complement, `sed` substitution |
| Fields and JSON | `awk` print-field and sum, `jq -r` simple identifier paths | `awk -F` and expressions, `jq` indexes, iteration, compact output |
| Windows and aggregates | `sort -nru`, `uniq [-c]`, `wc -l`, `head`/`tail -n`, `cat` | `sort` keys, `uniq` filters, `wc -c/-w`, `head`/`tail -c`, `+N`/`-N` |
| Scale | serial in-memory sort, parallel prefix and sort, Tier 2 sum | parallel reductions, external sort, limit pushdown, file operands |
| Reach | simple pipelines, wrappers, zsh/bash 4+/fish hooks | multi-command scripts, `rg` subset, multi-input commands |

The target is broader coverage in five areas:

1. **Core flag parity** for commands v0.1.2 already supports.
2. **Expressive filters and arithmetic** through reviewed regex and Tier 2 designs.
3. **Scale** through parallel reductions, external merge sort, and limit pushdown.
4. **New data shapes** such as file operands, `rg`, and multi-input commands.
5. **Shell reach** through reviewed routing beyond simple single pipelines.

## How to claim a mission and open a PR

1. Pick a mission below. Starter missions have no dependencies and touch one
   operator or adapter. Check the `Depends on` line first.
2. Open a GitHub issue titled `Mission M-xx: <title>`, or comment on the existing
   issue for that ID, and state that you are taking it. For design missions,
   agree on the design before writing implementation code.
3. Branch from `main` as `mission/m-xx-short-name`. Read `AGENTS.md`, the linked
   ADRs, the mission issue, and the existing operator tests before editing.
4. Write the failing test first, implement the smallest change, then run the
   gates. Keep the PR scoped to one mission; if it grows past 3 SP, split it and
   add follow-up rows here or in the issue.
5. Open the PR with title `M-xx: <title>` and `Closes #<issue>`. Include the
   parity evidence, fallback cases, and any `--explain` change in the body.
6. Update the supported table in `README.md` and `CHANGELOG.md` under
   `Unreleased`. Add an ADR when the change alters architecture or constraints.
   Add benchmark-suite cases only when the new form changes a measured pipeline or plan.

Story points (SP) match the repo convention: 1 SP is a small isolated flag or
test, 3 SP is one focused PR. Story points are not time estimates.

### M-01 walkthrough

M-01 (`grep -x`) is a 1 SP starter that shows the full contribution loop:

1. Claim M-01 in an issue titled `Mission M-01: grep -x`, or comment on the existing M-01 issue. Branch as `mission/m-01-grep-x`.
2. Read [`AGENTS.md`](../AGENTS.md), the grep adapter in `crates/pipejoin-ops/src/grep.rs`, the operator traits, and the existing grep parity tests.
3. Write failing tests first: parity with host `grep -x` for empty lines, missing trailing newline, CRLF, binary with and without `-a`, and `-x -v`; add `--explain` assertions for the new form.
4. Implement `-x` in the grep adapter and filter operator through `can_introduce_nul` and fallback checks. Keep unsupported flags on host fallback.
5. Run `just check`, `just parity`, `just parity-full`, and `just verify`.
6. Update the supported table in `README.md`, `CHANGELOG.md` under `Unreleased`, and this board entry. Open a PR titled `M-01: grep -x` with `Closes #<issue>`, parity evidence, fallback cases, and `--explain` output.

### Definition of done for every mission

- Test first: the new test fails before the implementation and passes after.
- Differential parity against live `/bin/sh -c` under `LC_ALL=C`: stdout bytes
  and exit status match on both macOS and Linux CI, for regular-file and
  streamed-stdin input where the stage accepts both.
- Edge coverage: empty input, missing trailing newline, binary/NUL bytes where
  the reference tool accepts them, no-match exit status, and combined flags.
- `--jobs 1`, default, and `--jobs 4` match the host and each other where the
  pipeline is parallel; `--explain` assertions cover tier, fallback boundaries,
  and serial reasons.
- Unsupported flags and inputs still fall back with exact host bytes and exit
  status. A supported form never silently changes a flag or drops an error.
- `just check`, `just parity`, and `just parity-full` pass. `just verify` passes
  before merge. No `.unwrap()` or `.expect()` in production paths; cognitive
  complexity stays below 10; public items have rustdoc; no external compiler is
  required at build, install, or run time.
- Update `README.md` supported table, the matching design doc, and
  `CHANGELOG.md`. Add or update a benchmark-suite row when the new form changes
  a headline pipeline or plan.

## Wave 1: widen the current surface

These missions fit the current IR and operator model. Most add one flag or one
bounded operator form.

### Search and filtering

#### M-01 - `grep -x` whole-line match

- Size: 1 SP (Starter). Depends on: none.
- Build: extend the `grep` adapter and filter operator to select a line only
  when the whole line equals the pattern. Support `-x` with existing `-a`,
  `-F`, and `-v` combinations.
- Prove: parity with host `grep -x` for empty lines, missing trailing newline,
  CRLF, binary with and without `-a`, and `-x -v`. Keep other flags on fallback.
- Start: `crates/pipejoin-ops/src/grep.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-02 - `grep -c` count matching lines

- Size: 2 SP (Starter). Depends on: none.
- Build: support `grep -c` with the existing filter flags. Emit one count line
  per input and keep the stage output a normal record stream so downstream
  stages still compose.
- Prove: match host bytes and exit status for match, no match, `-c -v`, empty
  input, missing trailing newline, and binary/`-a` combinations. Check status is
  0 when at least one line is selected and 1 when none is selected.
- Start: `crates/pipejoin-ops/src/grep.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-03 - `grep -i` case-insensitive match

- Size: 2 SP (Starter). Depends on: none.
- Build: parse `-i` and compare bytes case-insensitively inside the C/POSIX
  envelope. Keep the existing literal-safe pattern rule and `-F`/`-v`/`-a`
  combinations.
- Prove: parity with host `grep -i` for ASCII case folding, non-ASCII bytes,
  mixed flags, empty input, and no-match exit status. Pin host behavior for
  bytes above 127 under `LC_ALL=C`; fall back if a byte range cannot be matched
  exactly.
- Start: `crates/pipejoin-ops/src/grep.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-04 - `grep -w` word-boundary match

- Size: 2 SP (Starter). Depends on: none.
- Build: add `-w` with the existing filter flags. Match only when the pattern
  is bounded by non-word bytes on both sides.
- Prove: parity with host `grep -w` for underscores, digits, punctuation, line
  edges, repeated matches, and `-w -v`. Keep other flags on fallback.
- Start: `crates/pipejoin-ops/src/grep.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-05 - `grep -e` repeatable patterns

- Size: 2 SP (Starter). Depends on: none.
- Build: parse one or more `-e PATTERN` options and select a line when any
  pattern matches. Keep the literal-safe rule per pattern and support existing
  `-F`/`-v`/`-a` flags.
- Prove: parity with host `grep` for multiple patterns, duplicate patterns,
  empty pattern, `-e` with `-F`/`-v`, and a positional pattern (which stays on
  fallback). Check match/no-match exit status.
- Start: `crates/pipejoin-ops/src/grep.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-06 - `grep -n` line-number prefixes

- Size: 3 SP (Core). Depends on: none.
- Build: prefix each selected line with its 1-based line number and `:`.
  Support `-n` with existing filter flags. Either define chunk-offset support
  in the parallel planner or lower `-n` to serial with an explicit
  `--explain` serial reason; never misnumber a chunked prefix.
- Prove: parity for match numbers, `-n -v`, empty input, missing trailing
  newline, and binary/`-a`. Add `--explain` and `--jobs 1/default/4` tests for
  the chosen plan.
- Start: `crates/pipejoin-ops/src/grep.rs`, `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-ir/src/parallel.rs`.

#### M-07 - `grep -o` print matched strings

- Size: 3 SP (Core). Depends on: none.
- Build: for non-empty literal patterns and `-F`, emit each non-overlapping
  match on its own line. Keep `-a`, `-v`, and other flag combinations on
  fallback until their host behavior is pinned by tests.
- Prove: parity for multiple matches per line, adjacent matches, no matches,
  missing trailing newline, binary/`-a`, and exit status. Assert the explain
  plan and fallback boundary.
- Start: `crates/pipejoin-ops/src/grep.rs`, `crates/pipejoin-ir/src/lib.rs`.

### Text transforms

#### M-08 - `cut -s` suppress undelimited lines

- Size: 1 SP (Starter). Depends on: none.
- Build: add `-s` to the existing `cut -d/-f` adapter and operator. Suppress
  lines that contain no delimiter.
- Prove: parity for lines without a delimiter, empty lines, missing trailing
  newline, `-s` with the default tab delimiter and explicit `-d`, and invalid
  flag combinations on fallback.
- Start: `crates/pipejoin-ops/src/cut.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-09 - `cut -c LIST` byte column selection

- Size: 2 SP (Starter). Depends on: none.
- Build: support `cut -c LIST` with the same list forms as `-f` and no
  delimiter. Under `LC_ALL=C`, character positions are byte positions. Reject
  `-s` with `-c` and other unsupported flags through fallback.
- Prove: parity for `N`, `N-M`, comma lists, repeated or overlapping positions,
  lines shorter than the range, empty input, and missing trailing newline.
- Start: `crates/pipejoin-ops/src/cut.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-10 - `tr` character classes

- Size: 2 SP (Core). Depends on: none.
- Build: expand POSIX classes (`[:alnum:]`, `[:alpha:]`, `[:blank:]`,
  `[:cntrl:]`, `[:digit:]`, `[:graph:]`, `[:lower:]`, `[:print:]`, `[:punct:]`,
  `[:space:]`, `[:upper:]`, `[:xdigit:]`) in SET1 and SET2 under the C locale.
- Prove: parity for every class in translate, delete, and squeeze forms,
  class ordering, repeated classes, bytes above 127, and invalid class names on
  fallback. Keep `-c`, `-t`, and repeats on fallback unless already supported.
- Start: `crates/pipejoin-ops/src/tr.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-11 - `tr -c` and `tr -C` complement

- Size: 2 SP (Core). Depends on: none.
- Build: support complement selection for translate and delete modes first.
  Keep squeeze or combined forms on fallback unless their host behavior is
  covered by tests. Update `can_introduce_nul` and downstream fallback rules if
  the output set can contain NUL.
- Prove: parity for complement with translate and delete, NUL and high bytes in
  the 256-byte C-locale set, empty sets, and downstream plain `grep`/`awk`
  falling back when NUL can be introduced.
- Start: `crates/pipejoin-ops/src/tr.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-12 - `tr -t` truncation and `[x*]` repeats

- Size: 2 SP (Core). Depends on: none.
- Build: support `tr -t SET1 SET2` and POSIX `[x*]` repeats inside SET1/SET2.
  Reject `-t` with delete or squeeze through fallback.
- Prove: parity for truncated SET1, SET1 longer than SET2, repeats at different
  positions, literal brackets, and empty sets. Check `can_introduce_nul` stays
  accurate.
- Start: `crates/pipejoin-ops/src/tr.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-13 - `tr` combined short flags

- Size: 2 SP (Core). Depends on: M-11, M-12.
- Build: parse combined clusters such as `-ds`, `-cs`, `-ts` where the host
  accepts them. Keep conflicting combinations on fallback.
- Prove: parity for each supported cluster, repeated flags, and unsupported
  clusters. Check explain mode names and `can_introduce_nul` remain correct.
- Start: `crates/pipejoin-ops/src/tr.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-14 - `sed` line-range delete

- Size: 2 SP (Core). Depends on: none.
- Build: support `sed 'Nd'` and `sed 'N,Md'` without `-n`: print every other
  line. Keep substitution and regex scripts on fallback.
- Prove: parity for deleting a single line, deleting a range at the start,
  middle, and end, out-of-range ranges, empty input, and missing trailing
  newline. Pin host behavior for `sed -n 'N,Md'` or keep it on fallback.
- Start: `crates/pipejoin-ops/src/sed.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-15 - `sed` last-line ranges

- Size: 2 SP (Core). Depends on: none.
- Build: add `sed -n '$p'` and `sed -n 'N,$p'` to the range adapter. Stream
  from line `N` when the range is open-ended; handle `$` at EOF.
- Prove: parity for single-line input, selecting only the last line, open
  ranges, ranges beyond EOF, empty input, and missing trailing newline. Check
  the range operator reports the correct plan tier.
- Start: `crates/pipejoin-ops/src/sed.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-16 - `sed` literal substitution

- Size: 3 SP (Core). Depends on: none.
- Build: support `sed 's/pat/repl/'` with a literal non-empty pattern and
  literal replacement, first match per line, default print. Keep `&`, `\`,
  alternate delimiters, flags, and `-n` on fallback in this mission.
- Prove: parity for one match, multiple matches per line (first one replaced),
  empty lines, no match, missing trailing newline, and binary bytes. Assert
  unsupported scripts stay on fallback.
- Start: `crates/pipejoin-ops/src/sed.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-17 - `sed` global substitution

- Size: 2 SP (Core). Depends on: M-16.
- Build: support the `g` flag on literal `s/pat/repl/g`, replacing every
  non-overlapping match per line.
- Prove: parity for repeated patterns, adjacent matches, matches at line edges,
  no match, empty lines, and missing trailing newline. Keep empty pattern and
  metacharacter replacements on fallback.
- Start: `crates/pipejoin-ops/src/sed.rs`, `crates/pipejoin-ir/src/lib.rs`.

### JSON and awk fields

#### M-18 - `awk '{print $0}'` pass-through

- Size: 1 SP (Starter). Depends on: none.
- Build: support `awk '{print $0}'` as a Tier 1 pass-through stage with host
  record and ORS semantics. Note that host awk adds a final newline when input
  lacks one; match that behavior and do not treat this as a bare `cat`.
- Prove: parity for empty input, blank lines, missing trailing newline, text
  and binary-free bytes, and combined with existing `grep`/`sort` stages.
- Start: `crates/pipejoin-ops/src/awk_print.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-19 - `awk -F` single-character delimiter

- Size: 3 SP (Core). Depends on: none.
- Build: parse `-F` followed by a single non-space literal byte (and `-F` with
  `\t`) for both print-field and sum forms. Keep regex, multi-byte, and special
  space delimiters on fallback.
- Prove: parity for comma/tab/colon fields, missing trailing newline, empty
  lines, fields beyond the line, and both print and sum forms. Keep NUL-free
  proof and downstream fallback rules intact.
- Start: `crates/pipejoin-ops/src/awk_print.rs`, `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-runtime/src/tier2.rs`.

#### M-20 - `jq -c` compact output

- Size: 2 SP (Starter). Depends on: none.
- Build: support `jq -c` with the existing simple path filters, alone and with
  `-r` where host jq accepts the order. Preserve the existing `jq` 1.7.1
  formatting parity.
- Prove: parity for objects, arrays, strings, numbers, booleans, null, and
  multiple JSON values; missing trailing newline; parse errors; and exit
  status. Keep other flags on fallback.
- Start: `crates/pipejoin-ops/src/jq.rs`, `crates/pipejoin-ops/src/jq_json.rs`.

#### M-21 - `jq -r` quoted field names

- Size: 2 SP (Starter). Depends on: none.
- Build: accept simple paths with quoted identifiers such as `."foo-bar"` and
  `."a-b".c`, including JSON string escape decoding in the key.
- Prove: parity for keys with hyphens, spaces, quotes, backslashes, dots, and
  Unicode escapes; missing keys; and partial stdout before runtime errors. Keep
  complex filters on fallback.
- Start: `crates/pipejoin-ops/src/jq.rs`, `crates/pipejoin-ops/src/jq_json.rs`.

#### M-22 - `jq -r` array index

- Size: 2 SP (Core). Depends on: none.
- Build: extend simple path filters with one array index such as `.items[0]`
  or `.items[-1]`, chained after identifier segments. Keep slices, iteration,
  and expressions on fallback.
- Prove: parity for positive and negative indexes, out-of-range indexes,
  non-array values, missing keys, `-r` string/object formatting, and parse
  errors. Keep `can_introduce_nul` true for `jq` paths.
- Start: `crates/pipejoin-ops/src/jq.rs`, `crates/pipejoin-ops/src/jq_json.rs`,
  `crates/pipejoin-ir/src/lib.rs`.

#### M-23 - `jq -r` array iteration

- Size: 3 SP (Core). Depends on: none.
- Build: support `.[]` and `.field[]` for arrays and objects, emitting one
  output value per element in input order. Keep filters, pipes, and slices on
  fallback.
- Prove: parity for arrays, objects, empty arrays/objects, null and non-array
  values, multiple JSON values, missing trailing newline, and raw string/object
  formatting. Assert error-order parity and NUL propagation.
- Start: `crates/pipejoin-ops/src/jq.rs`, `crates/pipejoin-ops/src/jq_json.rs`,
  `crates/pipejoin-ir/src/lib.rs`.

### Windows, aggregates, and sort

#### M-24 - `head -c N` byte count

- Size: 2 SP (Starter). Depends on: none.
- Build: support non-negative `head -c N` on stdin, including 0 bytes and
  no added newline. Keep negative and other flag forms on fallback.
- Prove: parity for N shorter than, equal to, and longer than input; empty
  input; missing trailing newline; binary bytes; and downstream stages.
- Start: `crates/pipejoin-ops/src/head.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-25 - `head -n -N` all but last N lines

- Size: 2 SP (Core). Depends on: none.
- Build: support positive `head -n -N` by buffering the last N lines and
  emitting earlier lines in order. Keep `-0` and unsupported forms on fallback
  unless host parity is pinned.
- Prove: parity for N = 1, N larger than line count, empty input, missing
  trailing newline, and binary-free bytes. Check plan tier and streaming
  behavior.
- Start: `crates/pipejoin-ops/src/head.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-26 - `tail -n +N` start at line N

- Size: 2 SP (Starter). Depends on: none.
- Build: support positive `tail -n +N` on stdin, emitting from line N through
  EOF. Keep `N = 0`, negatives, and other flags on fallback unless pinned by
  host tests.
- Prove: parity for N = 1, N at and past EOF, empty input, missing trailing
  newline, and downstream stages.
- Start: `crates/pipejoin-ops/src/tail.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-27 - `tail -c N` last N bytes

- Size: 2 SP (Core). Depends on: none.
- Build: support non-negative `tail -c N` by retaining the last N bytes with
  no newline changes. Keep `+N` on fallback until M-28.
- Prove: parity for N = 0, N shorter/equal/longer than input, empty input,
  missing trailing newline, and binary bytes.
- Start: `crates/pipejoin-ops/src/tail.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-28 - `tail -c +N` start at byte N

- Size: 2 SP (Core). Depends on: none.
- Build: support positive `tail -c +N` on stdin, emitting from byte N onward
  (1-based). Keep `+0`, negatives, and other flags on fallback unless pinned by
  host tests.
- Prove: parity for N = 1, N at and past EOF, empty input, missing trailing
  newline, and binary bytes.
- Start: `crates/pipejoin-ops/src/tail.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-29 - `uniq -d` and `uniq -u`

- Size: 2 SP (Starter). Depends on: none.
- Build: support duplicate-only (`-d`) and unique-only (`-u`) output on stdin,
  alone and with existing `-c`. Keep other flags on fallback.
- Prove: parity for repeated runs, alternating duplicates and singles, `-c`
  combinations, empty input, missing trailing newline, and unsupported combo
  behavior.
- Start: `crates/pipejoin-ops/src/uniq.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-30 - `uniq -i` case-insensitive compare

- Size: 2 SP (Core). Depends on: none.
- Build: support `-i` under the C locale with existing `-c` and `-d`/`-u` when
  those land. Keep the first line's bytes in output, matching host behavior.
- Prove: parity for ASCII case variants, non-ASCII bytes, `-ic`, `-id`/`-iu`
  if present, empty input, and missing trailing newline.
- Start: `crates/pipejoin-ops/src/uniq.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-31 - `uniq -f`, `-s`, and `-w`

- Size: 3 SP (Core). Depends on: none.
- Build: support skipping N fields (`-f`), skipping N bytes (`-s`), and
  comparing at most N bytes (`-w`), including combinations with `-c`. Keep
  unsupported combinations on fallback until host behavior is pinned.
- Prove: parity for field boundaries with blanks, overlapping skip options,
  zero values, short lines, missing trailing newline, and `-c` combinations.
- Start: `crates/pipejoin-ops/src/uniq.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-32 - `wc -c` and `wc -w`

- Size: 2 SP (Starter). Depends on: none.
- Build: support single-flag `wc -c` and `wc -w` on stdin, matching host
  output formatting. Keep combined flags for M-33.
- Prove: parity for empty input, whitespace runs, tabs/newlines, missing
  trailing newline, binary bytes, and byte counts above small values.
- Start: `crates/pipejoin-ops/src/wc.rs`, `crates/pipejoin-ir/src/lib.rs`.

#### M-33 - `wc` combined flags and output layout

- Size: 2 SP (Core). Depends on: M-32.
- Build: support combinations of `-l`, `-w`, and `-c` (separate or clustered)
  and match host column padding and field order on both BSD and GNU hosts.
- Prove: parity for all non-empty flag combinations, clustered flags, empty
  input, missing trailing newline, and host-specific spacing. Check explain
  op-kind labels stay stable or update assertions.
- Start: `crates/pipejoin-ops/src/wc.rs`, `crates/pipejoin-ops/src/count_format.rs`,
  `crates/pipejoin-ir/src/lib.rs`.

#### M-34 - `sort -k N` with `-t`

- Size: 3 SP (Core). Depends on: none.
- Build: support one field key `-k N` with optional single-byte delimiter
  `-t`, combined with existing `-n`, `-r`, and `-u`. Keep multi-key, character
  offsets, and other key modifiers on fallback.
- Prove: parity for key-to-end-of-line comparison, missing fields, blank
  fields, delimiter not present, `-k` with `-n`/`-r`/`-u`, missing trailing
  newline, and last-resort tie-break/`-u` retention across serial and parallel
  sort.
- Start: `crates/pipejoin-ops/src/sort.rs`, `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-runtime/src/parallel_sort.rs`.

#### M-35 - `sort` multiple keys

- Size: 3 SP (Core). Depends on: M-34.
- Build: support repeated `-k A -k B` keys compared in order, with existing
  flags. Keep per-key offsets and unsupported modifiers on fallback.
- Prove: parity for ties on the first key, reverse/numeric modifiers per key
  if accepted by the design, `-u` retention, and parallel sort parity.
- Start: `crates/pipejoin-ops/src/sort.rs`, `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-runtime/src/parallel_sort.rs`.

#### M-36 - `sort -s` stable

- Size: 2 SP (Core). Depends on: M-34.
- Build: support `-s` with keyed sorts so equal keys keep input order and the
  last-resort whole-line compare is disabled. Keep `-s` without keys on
  fallback or match host behavior in tests.
- Prove: parity for equal keys with distinct bytes, `-s` with `-u`, `-n`/`-r`,
  and parallel sort. Update explain assertions for the comparator plan.
- Start: `crates/pipejoin-ops/src/sort.rs`, `crates/pipejoin-ir/src/lib.rs`.

### New small commands

#### M-37 - new operator `nl`

- Size: 2 SP (Starter). Depends on: none.
- Build: add an adapter and Tier 1 operator for bare `nl`: number non-empty
  lines using the host's default width, separator, and blank-line handling.
  Keep flags and file operands on fallback.
- Prove: parity for empty input, blank lines, tabs, long line counts, missing
  trailing newline, and piping into `head`/`tail`. Add the command to the
  registry and supported table.
- Start: new module in `crates/pipejoin-ops/src/`, `crates/pipejoin-ops/src/adapter.rs`,
  `crates/pipejoin-ir/src/lib.rs`, `crates/pipejoin-ops/src/operator_build.rs`.

#### M-38 - new operator `rev`

- Size: 2 SP (Starter). Depends on: none.
- Build: add an adapter and Tier 1 operator for `rev` on stdin: reverse the
  bytes of each line under `LC_ALL=C` and preserve line terminators. Keep flags
  and file operands on fallback. Confirm the host reference tool exists in
  macOS and Linux CI before merge.
- Prove: parity for empty lines, missing trailing newline, embedded spaces,
  binary-free bytes, and downstream stages. Add registry, explain, and
  supported-table entries.
- Start: new module in `crates/pipejoin-ops/src/`, `crates/pipejoin-ops/src/adapter.rs`,
  `crates/pipejoin-ir/src/lib.rs`, `crates/pipejoin-ops/src/operator_build.rs`.

## Wave 2: design first, then implement

These missions need a short design PR or a runtime change before code. Start
with the design mission, record the decision in the issue (and in an ADR under
`docs/adr/` when it changes architecture or constraints), then split
implementation into the follow-up missions below.

### Regex and expressions

#### M-39 - design BRE/ERE regex strategy for `grep`

- Size: 2 SP (Design lead). Depends on: none.
- Build: write a design note covering supported BRE/ERE forms, matching
  semantics under `LC_ALL=C`, binary/NUL handling, dependency policy, cache or
  fallback boundaries, and how unsupported patterns stay on host `grep`.
- Prove: list the first implementation slice and its parity corpus; include
  non-goals (for example backreferences or locale classes if you exclude them).
  Get maintainer agreement in the issue before M-40.
- Start: `crates/pipejoin-ops/src/grep.rs`,
  `crates/pipejoin-ir/src/lib.rs`.

#### M-40 - implement the first reviewed `grep` regex slice

- Size: 3 SP (Core). Depends on: M-39.
- Build: implement only the first slice agreed in M-39. Every pattern outside
  that slice must still fall back to host `grep` with exact bytes and status.
- Prove: parity against host `grep` on both macOS and Linux for the accepted
  slice, empty input, missing trailing newline, binary/`-a`, and exit status.
  Add explain assertions and mark the plan tier honestly (Tier 1 or Tier 2).
- Start: `crates/pipejoin-ops/src/grep.rs`, `crates/pipejoin-ir/src/lib.rs`,
  the JIT crate if the design selects Tier 2.

#### M-41 - design `sed` regex substitution

- Size: 2 SP (Design lead). Depends on: M-39.
- Build: extend the regex decision to `sed` substitution: BRE patterns,
  replacement escapes and `&`, `g` and `p` flags, delimiter escapes, NUL and
  binary behavior, and the host fallback boundary.
- Prove: define the first implementation slice, parity cases, and non-goals.
  Reuse the engine decision from M-39 instead of introducing a second regex
  policy.
- Start: `crates/pipejoin-ops/src/sed.rs`.

#### M-42 - design Tier 2 arithmetic expression IR

- Size: 2 SP (Design lead). Depends on: none.
- Build: specify the expression grammar (fields, constants, operators,
  parentheses, accumulators), Cranelift lowering boundary, evaluation order,
  batching, host-pinned formatting, cache key, and JIT failure fallback.
- Prove: define the first implementation slice, parity cases across macOS BSD
  awk and Linux GNU awk, and non-goals. Include cold/warm cache tests in the
  plan.
- Start: `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-jit/src/`, `crates/pipejoin-runtime/src/tier2.rs`.

#### M-43 - implement the first Tier 2 arithmetic slice

- Size: 3 SP (Core). Depends on: M-42.
- Build: implement only the first expression form accepted in M-42. Keep the
  running `f64` order and host formatting parity; keep all other programs on
  host fallback.
- Prove: parity for fractional and integral results, multiple batches,
  non-finite values where host tools emit them, cold and warm JIT cache modes,
  and forced JIT failure fallback. Update explain tier assertions.
- Start: `crates/pipejoin-ops/src/awk_print.rs`, `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-jit/src/`, `crates/pipejoin-runtime/src/tier2.rs`.

### Scale, parallelism, and file operands

#### M-44 - limit pushdown for `head -n N`

- Size: 3 SP (Core). Depends on: none.
- Build: stop pulling records from upstream once `head -n N` has emitted its N
  lines. Preserve output bytes and final exit status, including N = 0, missing
  trailing newline, and pipelines with barriers before the head. Include a
  short plan note in the issue because this changes the runtime loop contract
  and `--explain`.
- Prove: parity against host for supported chains with `head` in the middle
  and at the end, N = 0, N larger than input, missing trailing newline, and
  upstream fallback boundaries. Show plan output and measure the effect only
  through the existing benchmark suite.
- Start: `crates/pipejoin-runtime/src/engine.rs`, `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-cli/src/explain.rs`.

#### M-45 - parallel `wc -l`

- Size: 3 SP (Core). Depends on: none.
- Build: extend the parallel planner and runtime to count newline bytes across
  chunks for fully supported input of at least the default threshold. Add the
  plan reason and explain output. Keep streamed, small, multi-file, binary, and
  fallback inputs on the existing serial/fallback path.
- Prove: parity for missing trailing newline, empty input, exact chunk
  boundaries, and large files; `--jobs 1`, default, and `--jobs 4` match host
  and each other. Add explain assertions for the new parallel plan.
- Start: `crates/pipejoin-ir/src/parallel.rs`, `crates/pipejoin-runtime/src/parallel.rs`,
  `crates/pipejoin-runtime/src/engine.rs`.

#### M-46 - design fixed-order parallel `awk` sum

- Size: 2 SP (Design lead). Depends on: none.
- Build: decide whether exact host-parity `f64` addition can be parallelized
  without changing left-to-right rounding. If it cannot, document the
  fixed-order limit and recommend the safe alternative.
- Prove: a design note with rounding analysis, host formatting constraints,
  candidate plan shapes, and parity tests. Do not change the serial sum path
  until a design is accepted.
- Start: `crates/pipejoin-jit/src/sum.rs`,
  `crates/pipejoin-ir/src/parallel.rs`.

#### M-47 - design external merge sort

- Size: 2 SP (Design lead). Depends on: none.
- Build: design spill format, chunk sizing and threshold configuration,
  temporary directory and cleanup, merge arity, stability/`-u` retention,
  explain output, and error handling. Include how host output stays exact.
- Prove: a design note in the issue and agreement on the split into M-48,
  M-49, and M-50 before implementation starts.
- Start: `crates/pipejoin-ops/src/sort.rs`,
  `crates/pipejoin-runtime/src/parallel_sort.rs`.

#### M-48 - implement sort spill writer

- Size: 3 SP (Core). Depends on: M-47.
- Build: sorted run writer for `sort` using the approved spill format and
  existing comparator. Use an injected small threshold in unit tests and clean
  up on success and failure.
- Prove: unit tests for run boundaries, `-n`/`-r`/`-u`, binary-safe records,
  temp-file cleanup, and error paths. No end-user behavior changes until M-50
  wires the path.
- Start: `crates/pipejoin-runtime/src/`, `crates/pipejoin-ops/src/sort.rs`.

#### M-49 - implement k-way merge

- Size: 3 SP (Core). Depends on: M-47.
- Build: ordered k-way merge over sorted runs using the exact comparator,
  tie-break, and `-u` retention rule. Keep it testable with in-memory or small
  on-disk runs.
- Prove: merge tests against the serial comparator for equal keys, reverse and
  numeric order, `-u`, empty runs, and single-run inputs. Match host bytes.
- Start: `crates/pipejoin-runtime/src/`, `crates/pipejoin-ops/src/sort.rs`.

#### M-50 - wire external sort with cleanup and explain

- Size: 3 SP (Core). Depends on: M-48, M-49.
- Build: route `sort` inputs that exceed the approved in-memory threshold to
  spill and merge, clean up temporary files on all exits, and report the
  external plan in `--explain`. Keep regular files, stdin, and fallback inputs
  on the same output bytes and exit status.
- Prove: parity with host `sort` across flags, large generated inputs, broken
  pipe/error cleanup, and memory-threshold unit tests. Check serial and
  parallel sort plans stay truthful.
- Start: `crates/pipejoin-runtime/src/engine.rs`, `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-cli/src/explain.rs`.

#### M-51 - design file operands for single-input stages

- Size: 2 SP (Design lead). Depends on: none.
- Build: design how a first stage with file operands (`grep PATTERN FILE`,
  `wc -l FILE`, `sort FILE`, and similar) becomes a pipeline source. Cover
  single vs multiple files, input profiles, locale gates, explain rows, and the
  exact host fallback topology.
- Prove: a design note in the issue with a first-stage list and parity cases. Keep
  multiple files and multi-input commands out of the first slice unless the
  design agrees.
- Start: `crates/pipejoin-ops/src/build.rs`,
  `crates/pipejoin-ir/src/lib.rs`.

#### M-52 - implement file operands for `wc -l FILE`

- Size: 3 SP (Core). Depends on: M-51.
- Build: implement the first reviewed file-operand slice for `wc -l` with one
  regular file, matching host bytes, exit status, and errors. Keep multiple
  files, flags, and other commands on fallback until separate missions land.
- Prove: parity for existing, missing, directory, empty, and symlink inputs;
  regular-file and stdin paths; NUL/binary handling; and explain output.
- Start: `crates/pipejoin-ops/src/wc.rs`, `crates/pipejoin-ops/src/build.rs`,
  `crates/pipejoin-ir/src/lib.rs`.

### New command shapes and shell reach

#### M-53 - design literal `rg` subset

- Size: 2 SP (Design lead). Depends on: none.
- Build: define a small `rg` subset with explicit flags, output format, ignore
  rules, parallel behavior, and fallback boundary. State whether parity uses a
  pinned `rg` binary in tests or a documented host version.
- Prove: a design note in the issue with scope, non-goals, test strategy, and a
  decision on recursive vs single-file input. Do not ship partial `rg` behavior
  before the design is agreed.
- Start: `crates/pipejoin-ops/src/adapter.rs`,
  `crates/pipejoin-cli/tests/parity.rs`.

#### M-54 - implement literal `rg` subset

- Size: 3 SP (Core). Depends on: M-53.
- Build: implement the first reviewed `rg` subset. Everything outside the
  subset stays on `rg`/shell fallback with exact host output and exit status.
- Prove: parity with the pinned reference, output layout, color disabled when
  piped, exit codes, binary files, and unsupported flags. Add explain and
  supported-table entries.
- Start: new operator module in `crates/pipejoin-ops/src/`,
  `crates/pipejoin-ir/src/lib.rs`, `crates/pipejoin-cli/tests/parity.rs`.

#### M-55 - design multi-command shell routing

- Size: 2 SP (Design lead). Depends on: none.
- Build: design how wrappers and hooks recognize multi-command shell strings
  (`a | b; c`, `a && b`, redirects) safely, what pj may optimize, and when the
  whole string goes to the real shell. Cover exit status, pipefail, and shell
  features that must stay authoritative.
- Prove: a design note in the issue with a decision, threat cases, fallback rules,
  and test matrix. No hook or wrapper code changes until the design is agreed.
- Start: `crates/pipejoin-cli/src/wrapper.rs`,
  `crates/pipejoin-cli/src/hooks.rs`, `crates/pipejoin-cli/src/shell.rs`.

#### M-56 - design multi-input pipeline IR

- Size: 2 SP (Design lead). Depends on: M-51.
- Build: explore IR and runtime changes needed for two-input commands such as
  `paste`, `comm`, and `join`. Cover source ownership, ordering, memory
  behavior, fallback bridges, and explain output.
- Prove: a design note in the issue with go/no-go criteria and a first command
  proposal. Implementation follows only after the design is accepted and
  split into 3 SP missions.
- Start: `crates/pipejoin-ir/src/lib.rs`,
  `crates/pipejoin-runtime/src/`.

## Starter missions

If this is your first Pipejoin PR, pick one of these:

- M-01 `grep -x`
- M-02 `grep -c`
- M-08 `cut -s`
- M-09 `cut -c`
- M-18 `awk '{print $0}'`
- M-20 `jq -c`
- M-21 `jq -r` quoted field names
- M-24 `head -c`
- M-26 `tail -n +N`
- M-29 `uniq -d` / `-u`
- M-32 `wc -c` / `-w`
- M-37 `nl`
- M-38 `rev`

## Maintainer notes

- Keep each mission at 3 SP or less. If a design reveals more work, split it
  into new 1-3 SP missions on this board instead of expanding one PR.
- Do not merge a coverage mission that weakens parity, silently ignores a
  flag, or adds a compiler dependency. Host fallback is always allowed for
  forms outside the mission's scope.
- Update this board when a mission lands: replace the mission entry with a
  checked line and the release or PR link, or move completed items to a
  `Completed` section at the bottom. Keep the supported table in `README.md`
  as the source of truth for what ships today.
