# Launch MVP Design: Pipejoin v0.1.0

* **Status:** Approved (2026-12-26; user sign-off recorded in §9)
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

The launch must show these things in a one-minute demo:

1. **A real speedup on a real pipeline.** A multi-stage log or JSONL pipeline runs
   10x+ faster than the equivalent shell pipeline on one core. Its chunk-safe prefix
   scales across cores with `--jobs` (default: auto) on large NUL-free regular inputs
   without changing output bytes.
2. **Trust.** stdout and exit status match the host platform's reference utilities
   byte-for-byte for the supported subset. Tests compare against a live host shell
   oracle and a pinned well-known upstream corpus lane. Unsupported commands, flags,
   or unproven binary/streamed inputs fall back to OS pipes; they never fail the
   user's pipeline.
3. **Glass-box behavior.** `pj --explain '<pipeline>'` shows each stage, which stages
   fused, the selected tier, eliminated forks/pipe copies, parallel plan, and fallback
   boundaries.
4. **No new command to type.** An active interactive shell hook (zsh, bash >= 4, fish)
   routes normal statically supported pipelines through pj. The `pj-sh`/`pj-bash`
   wrapper does the same for single-pipeline `-c` commands from agents and scripts.
   Explicit `pj` remains for `--explain`, `--jobs`, tests, and direct use.

This is an **MVP**, not the full vision. It proves the core promise with a narrow,
well-tested command surface. Core operator functionality, parity verification, and
transparent shell activation are separate phases so shell integration lands only after
the pipeline engine is complete. The architecture leaves room for community-added
operators, passes, and Tier 2 expressions without rewriting the core.

### Why Hacker News will care

- No compiler, linker, or LLVM install. One binary, instant startup.
- Not an "AI wrapper". A low-level systems tool with reproducible benchmarks.
- Honest scope: a documented supported table, real parity tests, and graceful fallback.
- Uses available CPU cores on large NUL-free regular files without changing one output byte.
- Easy to try: install, activate the shell hook (or point an agent at the wrapper), and
  type normal `|` pipelines. `pj --explain` is available for inspection.

---

## 2. Requirements and CLI UX

### 2.1 CLI contract

```text
pj [--jobs N] [--] '<pipeline>'             Execute a simple pipeline explicitly.
pj --explain [--jobs N] [--] '<pipeline>'   Print the plan and exit 0. Do not execute.
pj init zsh|bash|fish                       Print shell hook code to stdout; exit 0.
pj shell-eligible [--] '<pipeline>'         Static hook probe: exit 0 + stage commands, else 1.
pj-sh -c '<pipeline>'                       pj-aware POSIX sh wrapper (argv[0] symlink).
pj-bash -c '<pipeline>'                     pj-aware bash wrapper (argv[0] symlink).
pj --help                                   Print usage, options, exit codes; exit 0.
pj init --help                              Print init usage and exit 0.
pj shell-eligible --help                    Print shell-eligible usage and exit 0.
pj --version                                Print "pj <version>" and exit 0.
```

- `pj --help` prints usage, options, and exit codes. `pj init --help` and
  `pj shell-eligible --help` print subcommand usage and exit 0.
- The pipeline is exactly one UTF-8 positional argument. Explicit invocation quotes it.
- `--explain` prints to stdout. Data output stays clean when not explaining.
- `--jobs N` must be an integer in `1..=256`. `1` forces the serial path. Default is
  `available_parallelism` capped at 32. `0`, negatives, values above 256, or
  non-integers are usage errors (exit 2). `--jobs` may be combined with `--explain` to
  preview the plan.
- Unknown flags or missing pipeline: diagnostic to stderr, exit 2.
- Empty/whitespace-only pipeline: usage error, exit 2.
- `--` ends flag parsing; the next argument is the pipeline. Subcommands also accept
  `--` before their pipeline argument so hooks can pass arbitrary text safely.
- Non-UTF-8 pipeline argument: diagnostic to stderr, exit 2.
- `pj init <shell>` prints activation code for zsh (5.x), bash (>= 4.0), or fish to
  stdout and exits 0. It never edits rc files. An unknown shell is a usage error
  (exit 2). The bash hook no-ops with a startup diagnostic on bash < 4.0.
- `pj shell-eligible [--] '<pipeline>'` runs static lexing and command adapters only.
  It exits 0 and prints one stage command name per line when the pipeline parses as a
  simple pipeline (not whole fallback) with at least two stages, every stage is
  statically supported, and zero stages are statically opaque. Statically supported
  includes forms that require a runtime NUL-free profile check (plain `grep`, `awk`
  print-field, `awk` sum); those may still lower to host fallback after input probing.
  Otherwise it exits 1 with no stdout. Usage errors (missing/extra args, empty or
  non-UTF-8 pipeline) exit 2. It never probes input, reads files, spawns processes or
  workers, compiles JIT code, touches the cache, or executes stages.
- `pj-sh` and `pj-bash` are symlinks to the same binary; dispatch uses `argv[0]`.
  Normal `pj` CLI dispatch is unchanged. Only the exact form
  `pj-sh -c '<pipeline>'` or `pj-bash -c '<pipeline>'` (no other options or arguments)
  attempts pj dispatch; all other invocations exec the real host shell with original
  argv. See §2.7 for wrapper rules.
- `PJ_DISABLE` set to a non-empty value makes interactive hooks skip routing and
  wrappers exec the real host shell; explicit `pj` is unaffected.
- Launch binary name is `pj`, built from package `pipejoin-cli`. Explicit `pj` stays
  for explain, jobs control, tests, and direct use; transparent activation (§2.7) must
  not require users or agents to type `pj` for normal pipelines.

### 2.2 Supported pipeline surface (v0.1)

The host-native reference is the target. On macOS this is BSD/coreutils-compatible
system tools; on Linux this is GNU coreutils. Tests run references with `LC_ALL=C`.
Output layout that differs by OS (for example `uniq -c` count width and `wc -l`
padding) follows the **host** reference. `jq` reference is **1.7.1**.

**Locale gate:** pj fuses only under an effective C/POSIX locale for the categories
that affect supported output: `LC_CTYPE`, `LC_COLLATE`, and `LC_NUMERIC`. The effective
value is `LC_ALL` if non-empty, else the category variable if non-empty, else `LANG`
if non-empty, else `C`. Only unset/empty, `C`, or `POSIX` qualifies; `C.UTF-8` and all
other locales are non-C. If any of those three effective values is non-C, explicit,
hook, and wrapper execution all run the original pipeline through `/bin/sh -c`
(whole-pipeline host fallback), preserving host bytes and exit status; `--explain`
reports it (§2.5). Fused execution and speedups apply only under C/POSIX (tests run
`LC_ALL=C`).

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

Four fallback layers, in order:

1. **Locale gate.** If any effective locale category in §2.2 is not C/POSIX, execute
   the original pipeline with `/bin/sh -c` (whole-pipeline fallback; `--explain`
   labels it `Whole-pipeline fallback (non-C locale)`). No stage parsing, planning, or
   fusion happens.
2. **Whole-pipeline fallback.** If the pipeline uses shell syntax outside the v0.1
   simple pipeline grammar (redirection, `&&`, `||`, `;`, command substitution,
   variable expansion, globs, subshells, background `&`, unquoted tilde prefixes,
   comments, newlines/line continuations, reserved words or compound commands), execute
   the original string with `/bin/sh -c`. `--explain` labels it `Whole-pipeline fallback`.
3. **Stage/run fallback.** If a stage is unknown, uses unsupported flags, or loses its
   NUL-free proof (plain `grep`, `awk` print, `awk` sum), execute contiguous opaque
   stages with `/bin/sh -c` and connect them to fused supported runs with standard OS
   pipes. The host child keeps the original pipe/file topology. Never rewrite a piped
   plain `grep` into a file-operand `grep` when it falls back.
4. **Tier 2 fallback.** If Cranelift compilation or cache loading fails for a Tier 2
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
- **Locale:** C/POSIX locale is the parity envelope. Under a non-C effective locale,
  pj delegates the whole pipeline to the host shell (§2.2, §2.3), so host locale
  behavior and exit status are preserved by delegation.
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
`Whole-pipeline fallback` (or `Whole-pipeline fallback (non-C locale)` when the locale
gate fired), and `Parallel: serial (reason=fallback present)`; it does not compute
stage, fusion, or fork counts because `/bin/sh -c` owns the whole pipeline. Under a
non-C locale, `--explain` stops at the locale gate and prints that fallback shape
without parsing stages or probing input.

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

### 2.7 Transparent shell activation

Transparent activation lets a person or agent type normal `a | b | c` instead of
`pj '...'`. It is Phase 4 and lands after all pipeline functionality (Phases 0–3).
Installation alone changes nothing: activation is opt-in per shell session (hook) or
per caller (wrapper). Both surfaces route only pipelines that pass the static
`pj shell-eligible` probe; everything else executes in the real shell with unchanged
state. A non-empty `PJ_DISABLE` disables hook and wrapper routing.

**Interactive shell hooks (`pj init zsh|bash|fish`, Phase 4)**

- Activation: the user adds the output of `pj init zsh` (or `bash`, `fish`) to shell
  startup (for example `eval "$(pj init zsh)"` in `~/.zshrc`). `pj init` prints code
  only; install scripts and `pj init` never edit rc files. Supported shells: zsh 5.x,
  bash >= 4.0, fish. macOS `/bin/bash` 3.2 is not supported for interactive hooks.
  Hooks install only in interactive shells with line editing and expect `pj` on PATH.
- On Enter, blank/whitespace-only lines run normally without probing. For any other
  line, the hook passes the exact raw line to `pj shell-eligible -- "$line"` (probe
  stdout and stderr captured and suppressed). If exit status is not 0, the shell
  executes the line normally. If exit 0:
  - The hook requires default pipeline-status options (no `pipefail` or other option
    that changes pipeline exit status); otherwise run normally.
  - For every stage command name printed by `shell-eligible`, the hook checks the
    shell's own command resolution. If the word is an alias, function, builtin, or
    reserved word (or otherwise not external), run normally. User aliases, functions,
    and builtins therefore stay authoritative.
  - Otherwise the hook executes `pj -- '<line>'` with the exact original line as one
    argument (single-quote shell escaping for the rewrite), inheriting stdin/stdout/
    stderr and foreground job control. It adds no stdout/stderr lines of its own and
    returns pj's exit status. It leaves shell options, aliases, functions, variables,
    and jobs unchanged. It does not record a synthetic `pj -- ...` line in history;
    the user's typed pipeline is what history shows.
- A statically eligible hook line is always safe to hand to pj: `pj` self-guards the
  locale (§2.2), lowers NUL-sensitive stages on unproven/binary/streamed input to host
  fallback (§2.3), and unsupported shell syntax never passes `shell-eligible`.
- Hook code is shipped inside `pj`; no shell plugin framework, daemon, or rc-file
  editing is added.

**pj-aware wrappers (`pj-sh`, `pj-bash`, Phase 4)**

- `pj-sh` and `pj-bash` are symlinks to the `pj` binary and dispatch on `argv[0]`.
  They are a pj-aware front end for single-pipeline non-interactive commands from
  agents, scripts, and CI (for example configure an agent shell runner as
  `pj-sh -c '<pipeline>'`, or point `SHELL` at the wrapper where the tool runs
  `$SHELL -c`).
- Only the exact invocation `pj-sh -c '<pipeline>'` or `pj-bash -c '<pipeline>'`
  (argc == 3, `argv[1] == "-c"`, no extra args or options) attempts pj dispatch. The
  wrapper runs the same static eligibility probe as hooks. If eligible and no guard
  fires, it executes the pipeline in-process as `pj -- '<pipeline>'`, inheriting
  stdio/environment and returning pj's exit status.
- Wrapper guards: non-empty `PJ_DISABLE`, ineligible/empty/non-UTF-8 pipeline, or any
  invocation other than the exact `-c` form (options such as `-e` or `-lc`, script
  files, interactive shells, extra positional args) exec the real host shell
  (`/bin/sh` for `pj-sh`, `/bin/bash` for `pj-bash`) with the original argv unchanged.
  `pj-bash` also executes the real bash when `SHELLOPTS` enables `pipefail`, when
  `BASH_ENV` is set non-empty (bash would source it), or when any eligible stage
  command has an exported function in the environment (`BASH_FUNC_<name>%%`). The real
  shell is exec'd by absolute path, never PATH lookup, so PATH shims cannot recurse.
- Wrappers do not intercept pipelines typed in an interactive shell, pipelines inside
  multi-command scripts (the whole script passes through to the real shell), or tools
  that call `/bin/sh` or `/bin/bash` by absolute path. Those keep normal shell
  behavior; interactive hooks cover the terminal case.
- `pj`'s locale gate still applies inside wrappers: under a non-C locale the wrapper's
  pj dispatch delegates the pipeline to `/bin/sh -c` and matches host stdout/status.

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
| `pipejoin-cli` | Thin `pj` binary: argument parsing, locale gate, planning, `--explain`, execution dispatch, embedded shell hooks (`pj init`), static `shell-eligible`, `pj-sh`/`pj-bash` wrapper dispatch | `syntax`, `ir`, `ops`, `runtime` |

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
shell hook / pj-sh wrapper / explicit pj (or pj-sh/pj-bash passthrough to real shell)
  → locale gate (effective LC_CTYPE/LC_COLLATE/LC_NUMERIC C/POSIX; else /bin/sh -c)
  → pipeline string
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

The locale gate runs before lexing: a non-C/POSIX effective locale sends the original
pipeline directly to `/bin/sh -c` (no parse, probe, plan, or cache). `--explain` stops
after planning and formats the grouped plan; under the locale gate it formats the
whole-pipeline fallback shape without parsing stages.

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

- **Locale gate:** `pipejoin-cli` reads the locale environment at the edge and calls a
  pure helper implementing §2.2 (`LC_ALL` if non-empty, else category variable if
  non-empty, else `LANG` if non-empty, else `C`; check `LC_CTYPE`, `LC_COLLATE`,
  `LC_NUMERIC`; only unset/empty, `C`, `POSIX` pass). A failing gate uses the existing
  whole-pipeline host fallback (`/bin/sh -c <raw pipeline>`, inherited stdio/env, last
  exit status) and never invokes the lexer, adapters, probe, JIT, or cache. `--explain`
  prints the whole-fallback (non-C locale) shape from §2.5.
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
  text and the original pipe/file topology. The non-C-locale gate reuses the same
  whole-pipeline `/bin/sh -c <raw pipeline>` path with inherited stdio.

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
  change the formatted result and break byte parity. It stays serial, and its Tier 2
  kernel keeps a running accumulator across batches (§3.8).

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
- Result is formatted with host-pinned C-locale formatting verified against host `awk`
  with differential tests: `%.6g` for fractional values; integral finite values use
  `%.30g` on macOS (BSD awk) and GNU awk `%.0f` on Linux; Linux non-finite values use
  `+inf`, `-inf`, `+nan`, or `-nan`.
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

### 3.10 Shell activation implementation (`pipejoin-cli`)

- **Static eligibility:** a pure helper in `pipejoin-cli` reuses `pipejoin-syntax::lex`
  and the `pipejoin-ops` registry/adapter parse outcomes. It returns stage command names
  only when the outcome is `Parsed` with at least two stages, every stage parsed to a
  supported stage (no `Unsupported`, no statically opaque marker), and no input probe is
  run. `pj shell-eligible` prints those names one per line on exit 0; all other valid
  pipelines exit 1 with no stdout; CLI usage errors exit 2. No file, input, or process
  side effects. Wrappers and hooks reuse this helper.
- **Wrapper dispatch:** before normal CLI parsing, an `argv[0]` file name of `pj-sh` or
  `pj-bash` enters wrapper mode. Exact-form check (argc == 3, `argv[1] == "-c"`), guard
  checks (non-empty `PJ_DISABLE`, `pipefail` in `SHELLOPTS`, non-empty `BASH_ENV`,
  `BASH_FUNC_<stage>%%` env keys for `pj-bash`), then eligibility. An eligible pipeline
  runs through the normal pj execution path with unchanged stdio/env/status. Anything
  else uses absolute-path `exec` of `/bin/sh` or `/bin/bash` with original argv (no PATH
  lookup, no fork-and-wait shell). Dispatch and guards are small pure helpers with unit
  tests.
- **Hook scripts:** `pj init <shell>` prints one embedded script per shell (zsh, bash,
  fish) stored as string constants in the binary; no generated files at runtime. Hook
  logic: capture the line, call `pj shell-eligible --`, suppress probe output, check
  status; verify no pipefail option and that every stage command name resolves to an
  external command with shell-native checks; shell-quote the exact line (single-quote
  escape helper unit-tested for `'`, newlines, empty) and invoke `pj --`. The hook
  restores line-editor state and keeps the typed line in history (no synthetic `pj`
  line persisted). The bash hook checks `BASH_VERSINFO[0] >= 4` and no-ops with one
  startup diagnostic on older bash.
- **Tests:** unit tests for eligibility, quoting, and guards; non-interactive syntax
  checks (`zsh -n`, `bash -n`, `fish -n`) for generated scripts; PTY integration tests
  using the existing `libc` crate (no new dependency) drive zsh, bash >= 4, and fish:
  an eligible line routes to pj with the exact raw argv, ineligible lines run in the
  shell, alias/function/builtin/pipefail/`PJ_DISABLE` pass through, exit status matches
  host; wrapper tests cover exact `-c` dispatch, passthrough preserving argv/stdio/
  status, locale fallback, and no PATH recursion. CI installs zsh, fish, and bash >= 4
  on Linux and Homebrew bash/fish on macOS (zsh preinstalled).
- No new crates, no shell-parsing dependency, no background service, no rc-file writes.

---

## 4. Correctness and Parity Plan

### 4.1 Reference baseline

- **Live host oracle:** the reference for every parity case is the same pipeline run
  on the same host by `/bin/sh -c '<pipeline>'` under `LC_ALL=C`, fed the same raw
  input bytes. Tests never use pj-generated golden outputs; hand-written structural
  assertions are limited to `--explain` plan fields and small unit tests.
- **What is compared:** candidate `pj` stdout bytes and exit status must equal the host
  oracle's. Stderr is diagnostic only and not byte-pinned.
- **Input modes:** each differential case is exercised as a regular-file input (leading
  `cat FILE` source or regular redirected stdin) and as a pipe input (stdin fed through
  a pipe from a producer), so streamed paths and host fallback topology are covered,
  including NUL/binary, invalid UTF-8, CRLF, missing trailing newline, long lines, empty
  input, and multiple files.
- **Jobs matrix:** fully supported pipelines run with `--jobs 1`, default jobs, and
  `--jobs 4`; every run must match the other runs and the host oracle.
- **Expected path is asserted:** each case checks `--explain` (and small-threshold
  integration tests) to confirm the intended path actually ran: fused stages, selected
  tier, profile-lowered or syntax fallback boundaries, whole-pipeline fallback, and
  `Parallel: enabled` / `Parallel: serial (reason=...)`. Parity cannot pass by silently
  taking a fallback when fusion was claimed.
- **Host-native layout:** output layout differences (for example `uniq -c` width and
  `wc -l` padding) follow the host reference; CI runs both macOS and Linux and records
  host OS/tool versions with results. `jq` reference is 1.7.1 (macOS Apple jq 1.7.1 and
  pinned Linux jq 1.7.1; CI installs pinned 1.7.1 if the runner differs). awk reference
  is host `awk` (BSD awk on macOS, GNU awk or mawk-compatible default on Linux); numeric
  sum tests cover integer, decimal, negative, zero, non-numeric, and missing fields.
- **Locale:** the C/POSIX locale is the parity envelope. The parity suite runs under
  `LC_ALL=C`; a dedicated non-C locale case verifies the locale gate delegates the whole
  pipeline to `/bin/sh -c`, preserves stdout/status, and explains the non-C fallback.

### 4.2 Differential test layers

1. **Unit tests** in each crate for lexer, locale gate, profile lowering, passes,
   operators, errors, cache, shell eligibility/quoting/guards.
2. **Golden edge cases** per operator: empty input, no trailing newline, CRLF, NUL and
   invalid UTF-8 (non-JSON), very long lines, empty pattern, zero limit, sort ties,
   missing file, malformed JSON, JSON value streams (JSONL, concatenated, pretty-printed
   multi-line), and `jq` numeric/object formatting. Expectations come from the live host
   oracle, not stored pj outputs.
3. **Differential parity suite** (`just parity`): deterministic seeded PRNG generates
   random raw inputs and random supported pipelines covering every operator including
   `tail`, `tr`, `sed -n`, `jq -r`, profile-lowered fallbacks, partial/whole fallback,
   Tier 2 `awk` sum, and chunk-safe prefixes; runs `pj` and the live `/bin/sh -c` oracle
   under `LC_ALL=C`; compares stdout bytes and exit status; prints seed, pipeline, input
   and escaped byte diff on failure. Covers both input modes and the jobs matrix
   (`--jobs 1`, default, `--jobs 4`) for fully supported pipelines. Includes at least one
   deterministic fixture at or above the 8 MiB threshold for each chunk-safe prefix
   family (`grep` plain and `-a`, `cut`, `awk` print, `tr` translate/`-d`) and for
   parallel sort (including first-stage sort with `prefix=none`), plus serial `jq` stream
   and `grep | jq` ordered-prefix pipelines under the jobs matrix. Emits `--explain`
   checks for paths and counts. Offline and self-contained; default modest case count
   for `just verify`, larger for `just parity-full`.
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
   (timeout), plain `grep` on a NUL file/pipe matching host binary behavior, leading
   `cat FILE` fallback streaming through an OS pipe (not a file operand rewrite), and
   locale gate fallback for non-C `LC_ALL`/`LC_COLLATE`/`LC_CTYPE`/`LC_NUMERIC`/`LANG`
   values (while `LC_ALL=C` overrides `LANG`).
6. **Cache tests:** hit, miss, corrupt file, wrong target header, read-only dir,
   concurrent writers, `PIPEJOIN_CACHE_DIR` override.
7. **Shell activation tests (Phase 4):** `pj shell-eligible` static/no-side-effect
   tables; `pj init` syntax checks and PTY tests across zsh, bash >= 4, and fish
   (eligible routes with exact raw pipeline; ineligible syntax, aliases/functions/
   builtins, pipefail, `PJ_DISABLE` pass through; exit status; history keeps typed
   line); wrappers `pj-sh`/`pj-bash` exact `-c` dispatch/passthrough, guards
   (`PJ_DISABLE`, `SHELLOPTS` pipefail, `BASH_ENV`, exported functions), locale fallback,
   no PATH recursion, and parity vs host oracle.
8. **CI:** Linux and macOS run fmt + clippy + tests + offline parity smoke + release
   build; CI installs/pins `jq` 1.7.1 and installs zsh, fish, bash >= 4 for shell
   integration tests.

### 4.3 Upstream corpus adaptation and `parity-full`

- **Source suites (adapted, with provenance):** GNU coreutils tests (`cut`, `tr`,
  `sort`, `head`, `tail`, `uniq`, `wc`, `cat`), GNU grep tests, one-true-awk `testdir`
  / GNU awk tests, jq 1.7.1 tests (`tests/jq.test`, `tests/shtest`), and JSONTestSuite
  (`nst/JSONTestSuite`).
- **Why adaptation:** upstream suites cannot run unmodified. They exercise out-of-scope
  flags/features and often hardcode GNU or upstream expected output, while the parity
  target is the live host-native reference. Adaptation selects in-scope cases, extracts
  their input bytes and supported pipeline form, and compares `pj` stdout/status against
  the live `/bin/sh -c` host oracle under `LC_ALL=C` on the same bytes. Upstream expected
  output files are not used as oracles. A documented skip list records out-of-scope or
  non-host-portable cases.
- **Pinned fetch lane (`just parity-full`):** the extended lane requires network only to
  fetch snapshots. A manifest pins each upstream source to an immutable commit/tag and
  SHA-256; snapshots are downloaded into gitignored `target/corpus/`, checksum-verified
  before use, and never committed. Checksum mismatch or missing archive fails closed.
  This keeps GPL upstream test files out of the repository and avoids redistributing
  them.
- **Offline smoke:** `just parity` (and CI/merges) stays offline with the seeded
  differential suite plus a small self-authored smoke corpus; it never requires
  fetching upstream snapshots. `parity-full` runs the same differential suite with the
  larger case count plus all adapted upstream cases and reports per-suite case/skip
  counts plus host tool versions.
- **Reporting:** failures identify suite, case id/source, pipeline, input identifier,
  and stdout/status diff; no pj-generated golden files are produced.

### 4.4 Edge cases that must be pinned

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
  explain counts and whole-fallback shape match §2.5 (including
  `Whole-pipeline fallback (non-C locale)`).
- locale gate: non-C effective `LC_ALL`/`LC_COLLATE`/`LC_CTYPE`/`LC_NUMERIC`/`LANG`
  (including `C.UTF-8`) runs whole-pipeline `/bin/sh -c` and matches host stdout/status;
  `LC_ALL=C` overrides a non-C `LANG`; unset/empty/`C`/`POSIX` qualify.
- shell eligibility: one stage, unknown command, unsupported flag, shell syntax return 1
  with no stdout; plain `grep`/`awk` and `jq -r` are statically eligible (runtime
  lowering handles NUL/streams); malformed quotes/pipes return 1; usage errors exit 2;
  probe never probes input or spawns processes.
- shell activation: eligible hook/wrapper lines route the exact raw pipeline to pj;
  aliases, functions, builtins, reserved words, pipefail, ineligible syntax, non-exact
  wrapper forms, and `PJ_DISABLE` pass through with host stdout/status; `pj-bash` guards
  (`SHELLOPTS=pipefail`, `BASH_ENV`, exported `BASH_FUNC_*`); non-C locale through
  hook/wrapper delegates to host; no PATH recursion; history shows the typed line, not a
  synthetic `pj` rewrite; bash < 4 hook no-ops with diagnostic.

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
  scan for large regular inputs). Every pj and oracle run sets `LC_ALL=C`; outside
  C/POSIX the locale gate deliberately delegates to the host shell and no fusion
  speedup is claimed. `just demo` also prints the activation line (`pj init`) and a
  wrapper example, while measured runs use explicit `pj`.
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
| Parity bugs on newline/exit/padding edge cases | Pin every edge case in differential tests against the live host oracle per host; CI on macOS + Linux; fallback when unsupported. |
| Parity validation only checks stored or pj-generated examples | Oracle is live `/bin/sh -c` under `LC_ALL=C` on same raw bytes; compare stdout bytes + exit status; both regular-file and pipe inputs; jobs matrix 1/default/4; assert paths via `--explain`; seeded differential fuzzer; adapted upstream corpora with provenance. |
| Upstream corpus is GPL, unportable, or unavailable offline | Adapt in-scope cases and compare to live host oracle (not upstream goldens); fetch pinned checksummed snapshots into gitignored `target/corpus/` only in `just parity-full`; `just parity` and CI stay offline; skip list; no committed upstream files. |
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
| Locale differences | C/POSIX locale (`LC_CTYPE`, `LC_COLLATE`, `LC_NUMERIC`, with `LC_ALL` > category > `LANG`) is the fusion envelope; effective non-C locale takes whole-pipeline `/bin/sh -c` fallback (§2.2) with explain label; tests cover precedence and non-C fallback; bench runs with `LC_ALL=C`. |
| Transparent hook or wrapper misroutes and changes shell semantics | Route only static `shell-eligible` pipelines; hooks skip when pipefail is on or any stage name resolves to alias/function/builtin/keyword; wrappers accept only exact `-c` with guards (`PJ_DISABLE`, `SHELLOPTS` pipefail, `BASH_ENV`, exported functions); passthrough execs absolute real shell; locale gate protects non-C; PTY + wrapper parity/safety tests. |
| Shell activation has blind spots (interactive bash 3.2, absolute `/bin/sh`, multi-command scripts) | Scope docs/README state supported shells (zsh 5.x, bash >= 4.0, fish) and wrapper single-`-c` limit; no claim to replace shell or intercept absolute-path calls; explicit `pj` and normal shell behavior remain; PTY tests for all supported hooks and passthrough. |
| Wrapper recursion or PATH shadowing | Wrappers dispatch only on `argv[0]` names `pj-sh`/`pj-bash`; passthrough uses absolute-path `exec` `/bin/sh` or `/bin/bash`, never PATH lookup; tests shadow PATH and verify original argv/status preserved. |
| Pedantic Clippy + complexity < 10 slows work | Set lints and thresholds in first ticket; small modules; centralized documented allow list only for noisy pedantic lints. |
| Performance target missed | Measure early with bench ticket; optimize hot scans via `memchr`/`memmem`, scratch reuse, and buffered I/O before launch. |
| Launch claims become stale | README numbers come from `just bench`; link exact hardware and commands; limitations listed clearly. |

---

## 7. INQUIRE Review (Explicit Evaluation)

No specialized subagent files exist yet in `.opencode/agent/`; the plan was reviewed
from each required perspective explicitly. After the first review, the user accepted the
parity validation model and required transparent native pipeline use (both interactive
hooks and a pj-aware wrapper), phased in after all pipeline functionality; the revised
design was re-reviewed on 2026-12-26:

- **Product designer:** The one-minute demo is clear. Keep scope to log + JSONL
  pipelines, `--explain`, and a Phase 4 activation step that lets people type normal `|`
  instead of `pj`. Users must never need `pj` for normal pipelines once a hook or wrapper
  is active; explicit `pj` remains for explain, jobs control, tests, and direct use.
  Static eligibility, shell alias/function/builtin/pipefail checks, and `PJ_DISABLE`
  keep activation non-surprising; bash 3.2, absolute `/bin/sh`, and multi-command script
  limits are stated honestly. Parallelism is invisible by default: bytes first, `--jobs`
  for control, `--explain` shows the plan and serial reason. `jq` streams are serial and
  honest about it; README shows copy-paste commands, activation instructions, the 8 MiB
  NUL-free C-locale eligibility rule, and limitations. No website. **Accepted.**
- **Systems architect / engineering manager:** The crate boundaries match ADR-0001.
  Tier 2 is deliberately reduced to one awk sum form so Cranelift does not delay
  launch; future expressions extend the same JIT contract. Pure `apply_input_profile`
  lowers NUL-sensitive stages before fusion; `StageProperties` carries `chunk_safe`,
  `requires_nul_free_input`, and `can_introduce_nul` without name checks. A CLI-edge
  locale gate (pure check over `LC_ALL` > category > `LANG` for `LC_CTYPE`,
  `LC_COLLATE`, `LC_NUMERIC`) delegates non-C sessions to `/bin/sh -c` before parsing, so
  hooks and wrappers never change non-C bytes. Shell activation stays in `pipejoin-cli`:
  embedded hook scripts, static `shell-eligible` reusing the lexer/adapters, and
  `pj-sh`/`pj-bash` argv[0] wrappers that exec the real shell by absolute path on any
  non-exact/non-eligible invocation. No new crates or dependencies; PTY tests reuse
  `libc`. Parallelism uses a pure planner, scoped threads with bounded ordered channels,
  and a parallel sort merge independent of the prefix with the exact serial comparator
  and `-u` retention rule. Floating-point `awk` sum stays serial and passes a running
  `f64` accumulator across batches to preserve addition order. Supported runs execute
  in-process with no OS pipes across group barriers; only opaque boundaries use OS
  pipes. 35 tickets, 84 SP, no ticket above 3 SP. **Accepted with these refinements.**
- **QA engineer:** The parity model is written into §4 and the tickets. The oracle is a
  live host `/bin/sh -c` pipeline under `LC_ALL=C` on the same raw input bytes; only
  stdout bytes and exit status are compared; stderr is diagnostic. Every differential
  case runs as both regular-file and pipe input; fully supported pipelines run the jobs
  matrix (`--jobs 1` / default / `--jobs 4`) and must all match host. `--explain`
  assertions prove the intended path (fusion, tier, fallback, parallel/serial reason)
  instead of passing via silent fallback. No pj-generated goldens. The seeded fuzzer
  covers all operators, thresholds, and error cases; adapted upstream corpora (GNU
  coreutils tests, GNU grep tests, one-true-awk/GNU awk tests, jq 1.7.1 `jq.test`/
  `shtest`, JSONTestSuite) compare in-scope extracted cases against the live host oracle
  (not upstream goldens); GPL snapshots are pinned/checksum-verified into gitignored
  `target/corpus/` for `just parity-full`, with offline smoke for merges/CI. Shell
  activation has PTY tests for zsh, bash >= 4, and fish plus wrapper guard/passthrough/
  recursion tests; CI installs those shells and pins jq 1.7.1. **Accepted.**
- **User intent:** Private GitHub repo `cyrusradfar/pipejoin`, then public launch later.
  Launch deliverable includes README, reproducible benchmark, release binaries, and a
  checkpoint. User requested the data-parallel fast path, an audit of common agent and
  subagent commands, and accepted the parity validation model. User required native `|`
  to work without typing `pj` for users and agents: both interactive hooks (A) and
  pj-aware wrappers (B) are in scope, phased in after all pipeline functionality
  (Phase 4, PJ-027..PJ-029). Making the repo/release public and creating a public
  Homebrew tap require explicit go-ahead at release time. **Aligned.**

### REFINE decisions (80/20)

- **In:** Tier 1 operator set including `tail`, `tr`, and `sed -n`; hybrid fallback;
  `--explain` with parallel plan/counts and whole-fallback shapes; `--jobs`; NUL-free
  profile lowering and host fallback for plain `grep`/`awk`; serial streaming `jq -r`
  for JSON value streams; data-parallel fused chunk executor for large NUL-free regular
  inputs; parallel sort merge (including first-stage sort); one Tier 2 awk sum with
  running accumulator and content-addressed cache; transparency phase after all
  functionality (static `shell-eligible`, `pj-sh`/`pj-bash` wrappers, `pj init` hooks
  for zsh 5.x, bash >= 4.0, fish); C/POSIX locale gate with whole-pipeline host
  fallback; live-oracle differential fuzz harness with jobs matrix and path assertions;
  adapted upstream corpus lane (`just parity-full`); benchmark demo with parallel
  scaling; release artifacts; Homebrew tap ticket.
- **Deferred:** multi-command script or whole-shell interception beyond wrappers'
  single `-c` pipeline, interactive support for bash 3.2 or other shells, hook-driven
  cache pre-warming, projection pruning and predicate pushdown passes, regex grep,
  `-i`, full awk/jq, `jq -c`, `rg` supported subset, `sed` substitution, other coreutils
  commands, locale-aware collation (non-C locales delegate to host), external sort,
  parallel reductions for `wc` and `awk` sum, Windows, crates.io publishing, website.
- **Cut from launch-critical:** any feature that does not strengthen the 60-second HN
  demo or the trust story.

### Open questions / structural gates

- Design review blockers are resolved (§9) and the user approved the revised design on
  2026-12-26. Execution proceeds with `/orchestrate-execute launch-mvp`.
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
- Broader transparent shell integration: multi-command script interception, more shells
  and older bash, hook-driven cache pre-warming.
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
6. **Dependency/alias consistency.** Added `just parity-full` recipe, fixed benchmark
   ticket dependencies (`sort`, `head`), renamed PJ-005 for profile lowering, and
   aligned the tickets/burndown with this design.

### Re-review: transparent shell activation and parity validation — 2026-12-26

Scope added after the first review at the user's direction:

7. **Transparent shell activation added, phased after functionality.** The user
   requires normal `|` pipelines to route without typing `pj` for both users (A:
   interactive hooks) and agents/scripts (B: pj-aware wrappers). Added Phase 4
   (PJ-027..PJ-029), after Phases 0–3 deliver all pipeline functionality. Static
   `pj shell-eligible` reuses lexer/adapters; `pj-sh`/`pj-bash` argv[0] wrappers accept
   only exact `-c`, check env guards, and exec the absolute real shell for everything
   else; `pj init` prints embedded hooks for zsh 5.x, bash >= 4.0, and fish that route
   only statically eligible lines after checking pipefail and shell-native alias/
   function/builtin resolution; `PJ_DISABLE` bypasses routing. PTY and wrapper tests
   are specified; absent coverage (absolute `/bin/sh`, multi-command scripts, bash 3.2
   interactive) is documented as a limit, not claimed.
8. **Locale gate protects transparent routing and explicit use.** Since hooks route
   normal shell pipelines, a C-only implementation could silently change non-C locale
   output. Added a CLI-edge locale gate: effective `LC_CTYPE`, `LC_COLLATE`,
   `LC_NUMERIC` (LC_ALL > category > LANG) must be C/POSIX; otherwise pj and any
   hook/wrapper pipeline execute the original pipeline via `/bin/sh -c` and `--explain`
   prints `Whole-pipeline fallback (non-C locale)`. Bench/parity run under `LC_ALL=C`.
9. **Parity validation model written into design and tickets.** Oracle is the live
   host `/bin/sh -c` pipeline under `LC_ALL=C` on the same raw input bytes; compare
   stdout bytes and exit status only (stderr diagnostic); test both regular-file and
   pipe input; runners cover `--jobs 1`, default, and `--jobs 4` matching host; assert
   execution path via `--explain` and threshold-injected unit tests; no pj-generated
   goldens. Well-known suites (GNU coreutils/grep tests, one-true-awk/GNU awk tests,
   jq 1.7.1 `jq.test`/`shtest`, JSONTestSuite) are adapted to extract in-scope cases
   and compared against the live host oracle, because unmodified suites use
   out-of-scope features or GNU-hardcoded outputs. GPL snapshots are pinned and
   checksum-verified into gitignored `target/corpus/` for `just parity-full`; offline
   smoke stays in `just parity`/CI.
10. **Ticket and burndown consistency.** Split differential harness (PJ-030) from
    upstream corpus lane (PJ-031) to keep tickets <= 3 SP; inserted Phase 4
    (PJ-027..PJ-029); renumbered launch tickets to PJ-035; totals now 35 tickets and
    84 SP. Updated dependencies, AGENTS.md, roadmap, and burndown.

| Perspective | Decision | Date | Conditions |
| --- | --- | --- | --- |
| Engineering manager | ✅ Approved | 2026-12-26 | 35 tickets/84 SP, no ticket > 3 SP; complexity threshold 9; Phase 4 shell activation only after Phase 0–3 functionality; no new crates/dependencies; NUL-free fallback, running-accumulator sum, and locale gate preserve parity; wrapper/hook passthrough for guards; no website. |
| Systems architect | ✅ Approved | 2026-12-26 | Pure `apply_input_profile` and `plan_parallelism` in `pipejoin-ir`; CLI-edge locale gate before parsing (LC_ALL > category > LANG for CTYPE/COLLATE/NUMERIC) delegating non-C to whole host fallback; shell activation in `pipejoin-cli` with embedded hooks, static eligibility reuse, argv[0] wrappers and absolute-path `exec` passthrough; no new crates/deps; properties drive lowering/fusion/parallelism; FP sum in input order. |
| Product designer | ✅ Approved | 2026-12-26 | Once a hook or wrapper is active, normal `|` needs no `pj`; explicit `pj` stays for explain/jobs/tests; shell safety checks and `PJ_DISABLE`; supported shells (zsh 5.x, bash >= 4.0, fish) and limits (bash 3.2, absolute `/bin/sh`, multi-command scripts) documented; `--explain` reports enabled plan or exact serial reason and locale fallback; README states C-locale envelope, 8 MiB NUL-free rule, serial `jq`, in-memory sort, activation steps, honest benchmark numbers; no site. |
| QA engineer | ✅ Approved | 2026-12-26 | Live host `/bin/sh -c` oracle under `LC_ALL=C` on same bytes; stdout bytes + exit status; regular-file and pipe input; jobs matrix 1/default/4 must match host; `--explain` path/count/reason assertions; no pj-generated goldens; seeded differential suite; adapted upstream corpora with pinned checksummed snapshots fetched only to gitignored `target/corpus/` for `just parity-full`, offline smoke in CI; PTY hook tests (zsh, bash >= 4, fish) and wrapper guard/passthrough/recursion tests; CI macOS+Linux installs shells and pins jq 1.7.1. |
| User sign-off | ✅ Approved | 2026-12-26 | Explicit user approval ("signing off") of revised design: 35 tickets, 84 SP, Phase 4 shell activation after functionality, locale gate, live-oracle parity + adapted upstream corpus lane. Allows `/orchestrate-execute launch-mvp`; public repo switch and Homebrew tap still need explicit go-ahead at release time. |
