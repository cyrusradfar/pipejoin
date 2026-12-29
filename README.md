# Pipejoin

`pj` runs supported Unix pipelines as one fused Rust process. It targets data-heavy shell work: filtering logs, counting matches, projecting JSONL fields, sorting, grouping, and summing multi-megabyte files. Output bytes and exit codes match `/bin/sh -c` under `LC_ALL=C`; stderr is diagnostic-only and not byte-parity guaranteed. Unsupported work falls back to the host shell. Here, "zero-copy" means no OS-pipe copies between fused stages: inputs are `mmap`'d or streamed, pass-through records use shared input spans, and transforming stages use in-memory buffers.

Installing `pj` is additive. It does not change how `|` works in your shell, and it does not edit your rc files. Transparent routing is opt-in: see [Full activation](#full-activation) for install-specific PATH, `LC_ALL=C`, and hook commands. See [Interactive shell hooks](#interactive-shell-hooks) for hook behavior and limits.

Pipejoin is source-available under the [MIT + NO CLAUDE license (MITNC-1.0)](LICENSE-MITNC), not OSI open source. Commercial use is allowed for all non-Excluded Parties. To help extend coverage, pick a PR-sized mission from the [mission board](docs/missions.md).

## Results at a glance

All rows are measured snapshots from committed records. Hosts, methods, and inputs differ, so the rows are never pooled. Speedups depend on host, pipeline, input size, and JIT cache state.

| Pipeline | Host and input | Shell | `pj` | Speedup |
| --- | --- | ---: | ---: | ---: |
| `cat access.log \| tr a-z A-Z \| grep ' 500 ' \| wc -l` | Apple M4 Max, 16 MiB launch fixture, default jobs | 520.14 ms | 6.38 ms | 81.55x |
| `cat file \| awk '{s += $2} END {print s}'` | Apple M4 Max, 64 MiB OpenSSH slice, warm JIT cache, default jobs | 1012.30 ms | 27.55 ms | 36.24x |
| `cat file \| awk '{print $3}' \| sort \| uniq -c \| sort -nr \| head -n 10` | Apple M4 Max, 46.3 MiB Hadoop slice, default jobs | 763.96 ms | 36.13 ms | 21.27x |
| `cat file \| grep -Fv 'ERROR' \| wc -l` | Apple M4 Max, 64 MiB BGL slice, default jobs | 326.62 ms | 19.19 ms | 17.14x |
| `cat file \| awk '{s += $2} END {print s}'` | Linux aarch64 Docker, 4 vCPU / 4 GiB, 16 MiB OpenSSH slice, warm JIT cache, default jobs | 23.47 ms | 6.91 ms | 3.39x |
| `cat file \| grep -Fv 'ERROR' \| wc -l` | Linux aarch64 Docker, 4 vCPU / 4 GiB, 16 MiB BGL slice, default jobs | 11.83 ms | 4.23 ms | 2.80x |
| `cat file \| jq -r '.commit.collection' \| sort \| uniq -c \| sort -nr \| head -n 10` | Linux aarch64 Docker, 4 vCPU / 4 GiB, 64 MiB Bluesky JSONL slice, serial `jq`, default jobs | 574.73 ms | 499.51 ms | 1.15x |

Values are rounded. Launch fixture speedups are shell median divided by `pj` median; suite speedups are pair-medians (the median of per-round paired shell/`pj` ratios, not the ratio of median times) from the report.

The committed 2026-12-29 corpus suite checked 44 headline cells × 3 `pj` arms (`pj_serial`, `pj_j4`, `pj_default`) = 132 `pj` headline rows plus 44 shell baseline rows per host. Linux aarch64 Docker is the primary host (native `linux/arm64`, 4 vCPU / 4 GiB): 115 `pj` headline rows were faster, 17 regression, 0 inconclusive; `pj_default` rows: 40 faster, 4 regression. macOS arm64 local is the secondary host: 128 faster, 3 regression, 1 inconclusive; `pj_default` rows: 42 faster, 1 inconclusive, 1 regression. x86_64 is covered by CI parity/smoke only; this snapshot has no x86_64 timing lane and makes no x86_64 timing claim. The [benchmark report](docs/reports/benchmark-suite.md) lists every row with its 95% CI, CPU ratio, regression, and raw sample. The [benchmark runbook](benchmarks/README.md) documents the Docker lane, pinned corpora, and data provenance.

`pj` is one self-contained binary for macOS and Linux on arm64 and x86_64: Linux builds are static musl; macOS builds link system libraries and are ad-hoc signed, so Gatekeeper may require approval on first run. It requires no `gcc`, `clang`, LLVM, or FTLC install at build, install, or run time (`cargo install` still needs Rust). Cranelift compiles Tier 2 `awk` sum kernels in-process and caches them under `~/.cache/pipejoin/` or `PIPEJOIN_CACHE_DIR`.

## Why Pipejoin

The wins come from removing process launch and pipe copies from pipelines that already have a simple shape. `pj` runs supported stages in one process, passes bytes in memory, and on large regular NUL-free files splits chunk-safe prefix stages and `sort` across workers. `pj --explain` prints every fused stage, eliminated fork and OS-pipe copy, parallel plan, and fallback boundary.

### Data and search work

The target workloads are log search, line counts, JSONL projections, and sort/uniq/head aggregations over files large enough for process startup to matter. Supported shapes include literal `grep` and `grep -Fv`, `cut`, `awk` print-field and numeric sum, `jq -r` simple paths, `sort`, `uniq`, `wc -l`, `head`, `tail`, `tr`, and `sed -n` line ranges. On a fully supported pipeline with a single regular NUL-free input of 8 MiB or more, chunk-safe prefix stages and `sort` run in parallel across worker threads. Smaller, streamed, binary, multiple-file, and fallback inputs stay serial. If those pipelines are part of your daily work, `pj` removes the per-stage process cost without changing the pipeline text. [Supported pipelines](#supported-pipelines-v01) lists every form and fallback condition.

### Agents and subagents

Recommended for bash agents: point the shell runner at `pj-bash` with `export SHELL=/full/path/to/pj-bash` and scope `LC_ALL=C` to the agent or command (for example `LC_ALL=C pj-bash -c '<pipeline>'`). `pj-sh` is `/bin/sh`, which is dash on Ubuntu; use it only for POSIX-shell callers. Calls shaped like `$SHELL -c '<pipeline>'` use `pj` only when every stage is statically supported. Every other call, flag, locale, or input profile runs the real `/bin/sh` or `/bin/bash` with the original arguments. The 7-stage demo pipeline below runs as 1 process instead of 7; `--explain` reports 6 forks eliminated and 6 OS-pipe copies eliminated.

### Interactive shells

Hooks for zsh 5.x, bash 4.0 or newer, and fish route eligible lines through `pj` while preserving history, pipefail/errexit guards, and safe aliases. Safe aliases are same-command `--color=auto`/`--colour=auto`/`--color=never`/`--colour=never` forms: `auto` aliases fuse only on non-final stages (piped output), and final-stage `auto` aliases skip. Unsafe aliases, functions, builtins, keywords, and missing commands skip with one concise stderr reason after `pj shell-eligible` succeeds; blank or ineligible lines stay silent. macOS `/bin/bash` 3.2 has no interactive hook; use a newer bash, the wrappers, or explicit `pj`. Hooks and installers never edit rc files.

Pipejoin does not speed up arbitrary shell syntax, regex `grep`, `sed` substitutions, complex `jq` filters, or other `awk` programs; those go to the host shell or host tools. Small, streamed, binary, and multiple-file inputs run serial or fall back. In the pinned 20-trajectory SWE-bench coding-agent snapshot, 0 of 722 commands were statically eligible. Read the [benchmark report](docs/reports/benchmark-suite.md) before treating `pj` as a general coding-agent speedup.

## 60-second demo

These commands work after [installing](#install) `pj`. They create a 9.6 MB (9.17 MiB) regular log file, show the plan, run the pipeline, and compare with the shell. Expect roughly 4x wall-clock speedup on the demo pipeline (host-dependent; the 16-core launch snapshot shows ~11x with default jobs). The demo uses the C locale envelope (`LC_ALL=C`); scope it to the commands if you do not want `LC_ALL=C` to affect other tools in the shell; see [Locale gate](#locale-gate) and [Full activation](#full-activation).

```sh
LC_ALL=C awk 'BEGIN { for (i = 1; i <= 250000; i++) print "10.0.0." (i % 250) " GET /api/orders/" (i % 100) " 200 1024" }' > /tmp/pj-demo.log

LC_ALL=C pj --explain --jobs 4 -- "cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 5"

LC_ALL=C pj --jobs 4 -- "cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 5"

time LC_ALL=C sh -c "cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 5"
```

Real `--explain` output for that command on macOS (Darwin 25.6.0 arm64):

```text
Pipeline: cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 5
Stage 1: source | cat /tmp/pj-demo.log | op=cat-source | Tier 1 | group=none
Stage 2: supported | grep '/api/orders' | op=grep | Tier 1 | group=1
Stage 3: supported | cut -d' ' -f1 | op=cut | Tier 1 | group=1
Stage 4: supported | sort | op=sort | Tier 1 | group=2 | barrier
Stage 5: supported | uniq -c | op=uniq | Tier 1 | group=3
Stage 6: supported | sort -nr | op=sort | Tier 1 | group=4 | barrier
Stage 7: supported | head -n 5 | op=head | Tier 1 | group=5
Summary:
  Supported stages: 6
  Fusion groups: 5
  Tier 1 stages: 6
  Tier 2 stages: 0
  Opaque runs: 0
  Processes spawned by Pipejoin: 1
  Forks eliminated: 6
  OS-pipe copies eliminated: 6
  Fallback boundaries: 0
Parallel: enabled (jobs=4, prefix=stages 2-3, parallel_sort=stages 4,6, thresholds=prefix>=8388608,sort>=8388608)
```

`Parallel: enabled` requires a fully supported pipeline with a single regular NUL-free input of at least 8 MiB. Smaller, streamed, binary, multiple-file, or fallback pipelines stay serial and `--explain` prints the exact serial reason.

## Install

### Release install script

Install `curl` first if it is missing (for example `sudo apt-get update && sudo apt-get install -y curl` on Ubuntu/Debian), then run:

```sh
curl -fsSL https://raw.githubusercontent.com/cyrusradfar/pipejoin/main/scripts/install.sh | sh
```

The script detects macOS/Linux and arm64/x86_64, downloads the matching `pipejoin-0.1.2-<target>.tar.gz` and its `.sha256` from the GitHub Release, verifies SHA-256, installs `pj` to `${PJ_INSTALL_DIR:-$HOME/.local/bin}`, and creates `pj-sh` and `pj-bash` symlinks to `pj`. It never edits rc files. It prints the PATH and activation next steps. Add `~/.local/bin` to `PATH` before using `pj`, `pj-sh`, or `pj-bash`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Environment overrides:

- `PJ_INSTALL_DIR` target directory (default `$HOME/.local/bin`).
- `PJ_VERSION` release version (default `0.1.2`).
- `PJ_RELEASE_BASE_URL` release download base URL (default `https://github.com/cyrusradfar/pipejoin/releases/download/v$PJ_VERSION`). A `file://` URL to a local fake release layout is also supported for offline testing.

### Homebrew (in-repo formula)

Pipejoin ships its formula in this repository at `Formula/pipejoin.rb`. Tap this repository and install:

```sh
brew tap cyrusradfar/pipejoin https://github.com/cyrusradfar/pipejoin
brew trust --formula cyrusradfar/pipejoin/pipejoin
brew install cyrusradfar/pipejoin/pipejoin
```

Homebrew 7 requires trusting a non-official tap formula before installing it.

The formula downloads the published macOS arm64/x86_64 or Linux arm64/x86_64 release tarball, verifies SHA-256, installs `pj`, and creates `pj-sh` / `pj-bash` symlinks. It is verified with `brew audit --strict` and an install smoke test.

### Cargo install

```sh
cargo install --git https://github.com/cyrusradfar/pipejoin pipejoin-cli --bin pj
ln -s "$(command -v pj)" "$HOME/.local/bin/pj-sh"
ln -s "$(command -v pj)" "$HOME/.local/bin/pj-bash"
```

`cargo install` only installs `pj`; the two `ln -s` commands create the wrapper symlinks. crates.io publication is post-MVP.

## Full activation

Installation installs `pj`, `pj-sh`, and `pj-bash`; it does not change your shell. Use one of these full-activation recipes so the shell or agent finds the binaries, fuses in the C locale envelope, and routes eligible lines through the hook.

**curl install (Ubuntu/Debian prerequisite: `sudo apt-get update && sudo apt-get install -y curl` if curl is missing):**

```sh
curl -fsSL https://raw.githubusercontent.com/cyrusradfar/pipejoin/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"

# C locale is required for fusion. Side effects: LC_ALL=C also changes
# collation/date/number behavior of other tools in this shell. Keep it scoped
# with `LC_ALL=C pj -- '...'` if you do not want a shell-wide locale.
export LC_ALL=C

# Interactive hook (choose zsh, bash >= 4, or fish)
eval "$(pj init zsh)"
# eval "$(pj init bash)"
# pj init fish | source
```

The matching wrapper paths are `~/.local/bin/pj-sh` and `~/.local/bin/pj-bash` (prefix with `LC_ALL=C` when calling without exporting it). `pj-bash` is recommended for bash agents; `pj-sh` is `/bin/sh` (dash on Ubuntu).

**Homebrew install:**

```sh
brew tap cyrusradfar/pipejoin https://github.com/cyrusradfar/pipejoin
brew trust --formula cyrusradfar/pipejoin/pipejoin
brew install cyrusradfar/pipejoin/pipejoin
export PATH="$(brew --prefix)/bin:$PATH"   # Apple Silicon is often /opt/homebrew/bin
export LC_ALL=C                           # see side-effect note above
eval "$(pj init zsh)"                     # or bash/fish variants
```

**PATH + hook without a shell-wide `LC_ALL=C`:** install as above, add `~/.local/bin` or `$(brew --prefix)/bin` to `PATH`, and add the hook line. The hook stays unfused until a C/POSIX locale is active (`export LC_ALL=C` or per-command `LC_ALL=C pj -- '...'`); in other locales, `pj` delegates the whole pipeline to `/bin/sh -c` for host parity.

Scoped C-locale examples (no shell-wide side effects):

```sh
LC_ALL=C pj -- "cat /tmp/pj-demo.log | grep '/api/orders' | wc -l"
LC_ALL=C pj-bash -c "cat /tmp/pj-demo.log | grep '/api/orders' | wc -l"
LC_ALL=C pj --explain -- "cat /tmp/pj-demo.log | sort | uniq -c"
```

## Transparent activation

Installation alone does not change your shell. Activation is opt-in per shell session (hook) or per caller (wrapper). Both surfaces route only pipelines that pass the static `pj shell-eligible` probe; everything else runs in the real shell unchanged. For ready-to-run setup, see [Full activation](#full-activation).

### Interactive shell hooks

Add one line to your shell startup:

```sh
# zsh 5.x
eval "$(pj init zsh)"

# bash >= 4.0
eval "$(pj init bash)"

# fish
pj init fish | source
```

`pj init` prints hook code only. It never edits rc files. Hooks install only in interactive shells with line editing. On macOS `/bin/bash` 3.2 the bash hook prints one startup diagnostic and does not bind; use a newer bash (for example Homebrew bash) or the wrappers. Hooks fuse only inside the C/POSIX locale envelope; add `export LC_ALL=C` to the shell startup file to enable fused routing, otherwise the hook runs the host shell unchanged.

On Enter, hooks:

1. Let blank/whitespace-only lines run normally without probing.
2. Call `pj shell-eligible -- "$line"` with stdout/stderr captured and suppressed.
3. Run the line normally if `PJ_DISABLE` is set to a non-empty value other than `0`, the probe fails, pipefail/errexit is enabled, or a stage command resolves to an unsafe shadow (function, builtin, keyword, missing command, or an alias outside the safe color-flag allowlist).
4. Safe same-command color aliases (`--color=auto`/`--colour=auto`/`--color=never`/`--colour=never`) may fuse: `auto` only on non-final stages (piped output), final-stage TTY `auto` skips, and `never` forms fuse without the color flag. Unsafe stages skip with one concise stderr reason (for example `pj: skipped fusion: grep is an alias; run \`type grep\``) only after the probe succeeds; blank or ineligible lines stay silent.
5. Otherwise execute `pj -- '<line>'` with the exact raw line as one argument, preserving stdio, foreground job control, and pj's exit status.
6. Keep your typed line in history, not a synthetic `pj -- ...` rewrite.

### Wrappers for agents and scripts

`pj-sh` and `pj-bash` are symlinks to `pj` and dispatch on `argv[0]`. `pj-bash` is recommended for bash agents; `pj-sh` is `/bin/sh` (dash on Ubuntu) and is intended for POSIX-shell callers.

```sh
LC_ALL=C pj-bash -c "cat access.log | grep '/api/orders' | wc -l"
LC_ALL=C pj-bash -c "cat events.jsonl | jq -r '.user' | wc -l"
```

Only the exact forms `pj-sh -c '<pipeline>'` and `pj-bash -c '<pipeline>'` (three arguments total) attempt pj dispatch. Every other form (for example `-e`, `-lc`, extra arguments, script files, interactive shells, empty or non-UTF-8 pipelines, or ineligible pipelines) executes the real host shell by absolute path (`/bin/sh` or `/bin/bash`) with the original arguments and never uses PATH lookup. `pj-bash` also passes through when `SHELLOPTS` contains `pipefail`, `BASH_ENV` is non-empty, or an eligible stage command has an exported `BASH_FUNC_<name>%%` environment entry. `PJ_DISABLE` disables hook/wrapper routing when set to any non-empty value other than `0`; unset, empty, or `0` keeps routing enabled. Explicit `pj` is unaffected.

To make bash-based tools that spawn `$SHELL -c` use the wrapper:

```sh
export SHELL=/full/path/to/pj-bash
```

### Static eligibility and limits

- `pj shell-eligible [--] '<pipeline>'` uses static lexing and adapters only. It exits 0 and prints one stage command name per line only for a simple pipeline (not whole fallback) with at least two stages, every stage statically supported, and zero statically opaque stages. Otherwise it exits 1 with no stdout, including empty or whitespace-only pipelines. Usage errors exit 2. It never probes input, reads files, spawns processes or workers, compiles JIT code, touches the cache, or executes stages.
- Statically supported includes plain `grep`, `awk` print-field, `awk` sum, and `jq -r`; input-profile lowering may still fall back at runtime.
- Aliases, functions, builtins, keywords, pipefail, and errexit stay authoritative in interactive shells. Safe same-command color aliases follow the allowlist in [Interactive shell hooks](#interactive-shell-hooks).
- macOS `/bin/bash` 3.2 has no interactive hook. Wrappers handle only exact single-pipeline `-c`. Absolute `/bin/sh` calls, multi-command scripts, and interactive shells are not intercepted. Hooks never edit rc files.
- `PJ_DISABLE` disables hook/wrapper routing when set to any non-empty value other than `0`; unset, empty, or `0` routes normally. Explicit `pj` still runs.

## Supported pipelines (v0.1)

The host-native reference is the target. On macOS this is BSD/coreutils-compatible system tools; on Linux this is GNU coreutils. Output layout that differs by OS (`uniq -c` width, `wc -l` padding, `head -n 0` status) follows the host reference. `jq` reference is 1.7.1. Tests and benchmarks run under `LC_ALL=C`.

| Stage | Supported form | Tier | Falls back when |
| --- | --- | --- | --- |
| `cat` | `cat [FILE...]` as first stage; bare `cat` as identity anywhere | 1 | flags, file args outside first stage |
| `grep` | `grep [-aFv] PATTERN` (stdin; combined flags allowed; `-a` raw bytes; `-F` fixed; `-v` invert) | 1 | BRE metacharacters without `-F`, other flags, file args; plain `grep` without NUL-free proof goes to host fallback |
| `cut` | `cut [-d C] -f LIST` (single-byte delimiter, default tab; `LIST` = `N`, `N-M`, comma list) | 1 | other flags, multi-byte delimiter, `-s`, `-c`, file args |
| `awk` (project) | `awk '{print $N[, $M...]}'` (`N >= 1`, default whitespace fields) | 1 | `$0`, `-F`, variables, expressions, other programs; no NUL-free proof goes to host fallback |
| `awk` (sum) | `awk '{VAR += $N} END {print VAR}'` (`VAR` identifier, `N >= 1`, no flags) | 2 | any other program; no NUL-free proof goes to host awk fallback; JIT unavailable goes to OS-pipe fallback |
| `jq` | `jq -r '.name'` or `jq -r '.a.b'` simple identifier path | 1 | other flags, filters, pipes, literals, indexing, functions |
| `sort` | `sort [-nru]` (combined flags allowed; in-memory) | 1 | `-k`, `-t`, files, other flags |
| `uniq` | `uniq` or `uniq -c` (stdin) | 1 | other flags, file args |
| `wc` | `wc -l` (stdin) | 1 | other flags, file args |
| `head` | `head`, `head -n N`, `head -nN` (non-negative N) | 1 | negative N, `-c`, files |
| `tail` | `tail`, `tail -n N`, `tail -nN` (positive N, default 10; stdin) | 1 | non-positive N, negative/`+N`, `-c`, files, other flags |
| `tr` | `tr SET1 SET2`, `tr -d SET1`, `tr -s SET1` (literal bytes, escapes, ranges) | 1 | classes, `[c*]` repeats, `-c`/`-C`/`-t`, combined `-ds`, other flags |
| `sed` | `sed -n 'Np'` or `sed -n 'N,Mp'` (stdin; 1-based inclusive line range, `1 <= N <= M`) | 1 | `N > M`, substitution, regex, `$`, file args, other flags |
| anything else | n/a | fallback | run through OS pipes (`/bin/sh -c` or host shell in hybrid) |

Literal-safe `grep` pattern rule without `-F`: the pattern is fused as a literal only when it contains none of `. [ ] \ * ^ $` and does not start with `-`. All other patterns go to host `grep` for regex semantics.

### Fallback contract

- Unsupported commands, flags, or shell syntax fall back to the host shell. A partial fallback runs opaque runs over OS pipes; whole syntax fallback runs the original pipeline with `/bin/sh -c`. The user's pipeline never fails because a stage is unsupported.
- Plain `grep` and `awk` (print and sum) need a proven NUL-free single regular input. Binary, streamed, multiple-file, or missing inputs lower those stages to host fallback (`fallback=profile fallback` in `--explain`) while supported neighbors stay fused.
- `jq -r` and NUL-producing `tr` set `can_introduce_nul`; a downstream plain `grep` or `awk` lowers to host fallback instead of fusing.
- NUL/binary and streamed inputs match host fallback output bytes and exit status, including host NUL handling.
- `tr` classes, repeats, `-c`/`-C`/`-t`, and combined flags fall back to host `tr`.
- Unsupported flags on supported commands fall back; pj never silently ignores a flag.
- `pj --explain` shows every stage, tier, fusion group, eliminated forks/OS-pipe copies, fallback boundary, and the parallel plan. Empty pipelines report `Whole-pipeline fallback (empty pipeline)`; non-regular inputs report `Whole-pipeline fallback (non-regular input)`.
- `--explain` never opens non-regular paths, so FIFOs and directories return promptly; execution rechecks opened inputs safely and delegates non-regular sources to the host shell.
- Stderr is diagnostic-only: stdout bytes and exit status are the parity contract; missing-file and jq diagnostics are formatted for humans, not guaranteed byte-identical to host stderr.

### Locale gate

pj fuses only under an effective C/POSIX locale for `LC_CTYPE`, `LC_COLLATE`, and `LC_NUMERIC` (`LC_ALL` if non-empty, else the category variable, else `LANG`). Only unset/empty, `C`, or `POSIX` qualifies. `C.UTF-8` and all other locales are non-C.

In a non-C locale, explicit `pj`, hooks, and wrappers delegate the whole original pipeline to `/bin/sh -c` and preserve host stdout and exit status. `--explain` reports `Whole-pipeline fallback (non-C locale; hint: export LC_ALL=C to fuse)`. Benchmarks and parity tests set `LC_ALL=C`; measured speedups apply only inside the C/POSIX envelope.

`LC_ALL=C` has side effects: it also changes collation, date/number formatting, and message language of other tools in that shell. Prefer `LC_ALL=C pj -- '<pipeline>'` or `LC_ALL=C pj-bash -c '<pipeline>'` when you only want to scope fusion to one command; in CI or agents, set `LC_ALL=C` in the agent environment.

### Edge-case contract

- **Non-regular inputs:** directories, FIFOs, devices, sockets, and symlinks to non-regular files, plus stdin redirected from a directory, route the whole pipeline to the host shell. `--explain` returns promptly without opening them and reports `Whole-pipeline fallback (non-regular input)`. Missing files keep host stdout, exit status, and missing-file diagnostics.
- **jq 1.7.1 parity:** strip one leading UTF-8 BOM only at absolute stream start (BOM-only input exits 0 with empty output; later BOMs are parse errors); decode raw invalid UTF-8 string bytes with jq 1.7.1 replacement rules (not Rust `from_utf8_lossy`); accept case-insensitive `nan`/`inf`/`infinity` with optional sign and NaN trailing digits, preserving numeric special semantics and lowercase infinity formatting (`NaN` -> `null`, `±Infinity` -> `±1.7976931348623157e+308`); enforce host jq's 256-slot parser depth limit in both parser and streaming scanner with rc 5 and prefix output preserved.
- **Standard streams:** closed stdin routes stdin-backed pipelines to the host shell (`wc -l` rc 1; `wc -l | cat` matches host) while file-backed pipelines still fuse; closed or non-writable stdout fails with `EBADF` only on actual output (empty output rc 0, nonempty rc 1, input untouched); closed stderr is harmless; stdout `EPIPE` exits 141 with no stderr (pipelines and CLI stdout subcommands; `--help`, `--version`, `init`, `shell-eligible`, `--explain`); internal hybrid child-pipe `EPIPE` and fused `head`/`tail` early stop keep host status.
- **Empty pipelines:** `pj -- ''` and whitespace-only pipelines run `/bin/sh -c` and exit 0 with empty stdout; `--explain` reports `Whole-pipeline fallback (empty pipeline)` under any locale; `pj shell-eligible ''` exits 1 with empty stdout.
- **Diagnostics:** stderr is diagnostic-only and not byte-parity guaranteed; stdout bytes and exit status are the parity contract. Missing-file `cat` diagnostics use `cat: <path>: No such file or directory` (no `(os error N)` suffix); jq parse/path failures propagate once to stderr with rc 5.

### Parallelism and `--jobs`

- `--jobs N` accepts an integer in `1..=256`. `1` forces the serial path. Default is `available_parallelism` capped at 32.
- Parallel execution needs a fully supported pipeline with a single regular NUL-free input of at least 8 MiB (default thresholds, prefix and sort). Smaller, streamed, multiple-file, binary, or fallback-present pipelines run serial.
- Serial reason precedence in `--explain`: `fallback present`, `jobs=1`, `multiple files`, `streamed input`, `small input`, `binary input`, `no chunk-safe leading stage or sort stage`.
- Chunk-safe prefix stages: fused `grep` (including `-a`), `cut`, `awk` print-field, and `tr` translate/delete. The leading contiguous run of these stages is split into ordered chunks across workers; pass-through output uses zero-copy spans into shared input data, while transforming stages copy converted records into a batch-local owned arena.
- Serial stages: `jq -r` streams, `tr -s`, `uniq`, `wc -l`, `head`, `tail`, `sed -n`, and `awk` sum. They run after the parallel prefix in order and never reorder bytes.
- `sort` has a parallel chunk-sort and ordered k-way merge path independent of the prefix, including first-stage sort (`prefix=none`). Sort is in-memory for v0.1.
- `awk` sum stays serial and uses a running `f64` accumulator across batches so addition order matches serial left-to-right. Formatting is host-pinned in the C locale: macOS uses BSD awk `%.30g` for integral finite values; Linux uses GNU awk `%.0f` for integral finite values and `+inf`/`-inf`/`+nan`/`-nan` for non-finite values; both use `%.6g` for fractional values. Tier 2 kernels compile with Cranelift and cache under `~/.cache/pipejoin/` (or `PIPEJOIN_CACHE_DIR`). JIT failure falls back to host `awk` without failing the pipeline.
- `jq -r` value streams are serial Tier 1. A pipeline led by `jq -r` gets no parallel prefix; its JSONL benchmark is reported as a serial fused speedup, not parallel scaling.

## Agent and subagent workflows

Agents and subagents usually call `$SHELL -c` or a wrapper directly. Use `pj-bash` for bash-based agents; `pj-sh` is `/bin/sh` (dash on Ubuntu), so use it only when the caller is POSIX-sh shaped. Scope the C locale to the command when possible:

```sh
# Recommended bash-agent shell runner setup (example)
export SHELL=/full/path/to/pj-bash
export LC_ALL=C

# Log search and aggregation
LC_ALL=C pj-bash -c "cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 10"

# JSONL projection (serial jq stream)
printf '{"user":"a"}\n{"user":"b"}\n' > /tmp/pj-events.jsonl
LC_ALL=C pj-bash -c "cat /tmp/pj-events.jsonl | jq -r '.user' | wc -l"

# Inspect before running, with explicit jobs
LC_ALL=C pj --explain --jobs 4 -- "cat /tmp/pj-demo.log | grep '/api/orders' | wc -l"

# Temporary bypass for one caller (0, unset, or empty keeps routing enabled)
PJ_DISABLE=1 pj-bash -c "cat /tmp/pj-demo.log | grep '/api/orders' | wc -l"
```

`pj-bash`/`pj-sh` pass any non-exact or ineligible invocation to the real `/bin/bash`/`/bin/sh`. Hooks add the same routing to interactive shells. Both honor `PJ_DISABLE`, and neither edits rc files.

## Benchmarks

Two records are committed: the launch fixture benchmark below (`just bench`) and the pinned-corpus agent benchmark suite. Both compare against live `/bin/sh -c` under `LC_ALL=C` and check stdout bytes and exit status on every timed run.

### Launch fixture benchmark

Measured on 2026-12-29 on Apple M4 Max, macOS Darwin 25.6.0 arm64, 16 logical cores, effective jobs 16, 5 runs per median, release build (`pj 0.1.2`). Fixtures are deterministic and gitignored under `target/fixtures/`: `access.log` 16,777,257 B, `events.jsonl` 12,582,978 B, `cold.log` 1,048,576 B (1 MiB). Timings include process startup and input-profile probing/NUL scanning.

| Pipeline | shell ms | serial ms (`--jobs 1`) | parallel ms (default) | shell speedup | parallel scaling | Plan |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `orders-by-ip`: `cat access.log \| grep '/api/orders' \| cut -d' ' -f1 \| sort \| uniq -c \| sort -nr \| head -n 10` | 113.18 | 19.40 | 10.29 | 11.00x | 1.88x | enabled (prefix grep+cut, parallel sort) |
| `status-500-upper`: `cat access.log \| tr a-z A-Z \| grep ' 500 ' \| wc -l` | 520.14 | 19.15 | 6.38 | 81.55x | 3.00x | enabled (prefix tr+grep) |
| `awk-print-sort-unique`: `cat access.log \| awk '{print $1}' \| sort -u \| wc -l` | 278.29 | 25.04 | 17.90 | 15.54x | 1.40x | enabled (prefix awk print, parallel sort) |
| `sort-unique-count`: `cat access.log \| sort -u \| wc -l` | 71.16 | 31.37 | 35.66 | 2.00x | 0.88x | enabled (prefix none, parallel sort) |
| `jsonl-user-count`: `cat events.jsonl \| jq -r '.user' \| wc -l` | 144.57 | 124.99 | 123.75 | 1.17x | not reported (serial `jq -r`) | serial: no chunk-safe leading stage or sort stage |
| `cold-1mib-orders`: `cat cold.log \| grep '/api/orders' \| wc -l` | 11.11 | 2.47 | 2.44 | 4.55x | not reported (below 8 MiB threshold) | serial: small input |

Notes:

- These are one measured snapshot, not a guarantee. Numbers vary by host, thermal state, and load. No performance or scaling claim is hardcoded; run the commands below for your machine.
- The JSONL pipeline is a serial fused speedup because serial `jq -r` leads it; parallel scaling is deliberately not reported.
- Parallel sort scaling on the 16 MiB `sort-unique-count` sample was below 1.0 due to sort/merge overhead; the table reports it honestly.
- The 1 MiB cold-start check measures serial startup below the 8 MiB parallel threshold.
- Full measurement record and methodology: [`docs/benchmarks.md`](docs/benchmarks.md).

### Pinned-corpus benchmark suite

The agent benchmark suite measures pinned external corpora (Loghub Hadoop/OpenSSH/BGL, OPUS OpenSubtitles, JSONBench Bluesky) with 7 timed rounds, 2 warmups, paired ratios, and 95% bootstrap CIs. The committed 2026-12-29 snapshot has two hosts, never pooled:

| Host | Run | Role | Headline `pj` rows | Faster | Regression | Inconclusive |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Linux aarch64 Docker (native `linux/arm64`, 4 vCPU / 4 GiB, Ubuntu 24.04 snapshot) | `docker-20261229T194352Z` | primary | 132 | 115 | 17 | 0 |
| Darwin arm64 local (Apple M4 Max, 16 cores) | `local-20261229t194130` | secondary | 132 | 128 | 3 | 1 |

Host disclosure: Linux aarch64 Docker is the primary host (native `linux/arm64`); macOS arm64 local is the secondary host; x86_64 is covered by CI parity/smoke only. This snapshot has no x86_64 timing lane and makes no x86_64 timing claim. Per host, the 132 `pj` headline rows are 44 headline cells × 3 `pj` arms (`pj_serial`, `pj_j4`, `pj_default`), plus 44 shell baseline rows; `pj_default` has 44 rows per host (Linux: 40 faster, 4 regression; macOS: 42 faster, 1 inconclusive, 1 regression). Ratios are pair-medians (the median of per-round paired shell/`pj` ratios, not the ratio of median times).

The Linux Docker run is primary because it pins the OS snapshot, package versions, GNU tools, 4 vCPU, 4 GiB memory, network isolation, and container-local inputs. The macOS run is a secondary host and produces larger ratios: BSD tools and per-process startup are slower than the Linux GNU baseline.

The report lists regressions under "Where pj does not help". The main clusters on Docker are rare literal `grep` on subtitles (`search-text-rare`, 0.48x to 0.80x), serial `search-log-topk` (0.73x to 0.75x) and `analysis-distinct` (0.71x to 0.76x) on larger slices, cold Tier 2 `analysis-sum` at 16 KiB, and `search-log-count` serial on the 64 MiB slice (0.90x). macOS regressions are cold Tier 2 `analysis-sum` at 16 KiB; `analysis-jsonl-distinct` on the 64 MiB slice with `pj_default` is inconclusive. The 16 MiB Linux BGL `grep -Fv ERROR | wc -l` row improved to 4.23 ms default (2.80x shell) versus 5.39 ms `--jobs 1` (2.22x shell), reflecting the v0.1.2 zero-copy span batch path.

The report also gives a modeled coding-agent lane. Measured per 1,000 eligible calls, `pj_serial` saves a median 0.50 s wall and 2.53 s CPU; `pj_j4` saves 0.91 s wall and 2.53 s CPU. The pinned 20-trajectory SWE-bench snapshot had 0 statically eligible commands (0/722), so the live A/B stop rule is stop and modeled 1,000-task savings are negative. No token or LLM cost savings are claimed.

Links and reproduction:

- Full report with per-host tables, CIs, fallback and self-test views, workload provenance, and methodology: [`docs/reports/benchmark-suite.md`](docs/reports/benchmark-suite.md).
- Raw runs and aggregates: [`benchmarks/results/`](benchmarks/results/) (`docker-20261229T194352Z`, `local-20261229t194130`, `census-2026-12-27`, `replay-2026-12-29`, `calc-2026-12-29`).
- Chart-ready export: [`manifest.json`](benchmarks/exports/export-d3066068247a/manifest.json), [`DATA_DICTIONARY.md`](benchmarks/exports/export-d3066068247a/DATA_DICTIONARY.md), [`charts.json`](benchmarks/exports/export-d3066068247a/charts.json).
- Runbook, Docker lane, and corpus licenses: [`benchmarks/README.md`](benchmarks/README.md).

Reproduce:

```sh
just bench                    # release build + launch fixture benchmark table
just demo                     # explain, activation commands, demo pipeline, wrapper smoke, measured speedups
./scripts/bench.sh --smoke    # short fixture/parity smoke used in CI
just bench-suite-smoke        # offline benchmark-suite smoke
just bench-suite-report --check
just bench-suite-export --check
```

## Parity validation

The reference is the live host `/bin/sh -c '<pipeline>'` oracle under `LC_ALL=C` on the same raw input bytes. Comparison is stdout bytes plus exit status only; stderr is diagnostic-only and not byte-parity guaranteed. No pj-generated golden files are used.

- Every differential case runs with both regular-file input and pipe (streamed stdin) input.
- Random inputs cover text, binary/NUL, invalid UTF-8, CRLF, missing trailing newline, long lines, empty input, multiple files, JSON value streams (JSONL, concatenated, pretty-printed, malformed, BOM, invalid UTF-8, special literals, depth boundaries), numeric sort fields, and tail/tr/sed edge inputs.
- Random supported pipelines cover every operator (`tail`, `tr`, `sed -n`, `jq -r`), fused chains, profile-lowered fallback, partial fallback, whole fallback, and Tier 2 `awk` sum including order-sensitive multi-batch values.
- Jobs matrix: fully supported pipelines run with `--jobs 1`, default, and `--jobs 4`; all must match each other and the host. Deterministic fixtures at or above 8 MiB cover `grep` plain and `-a`, `cut`, `awk` print, `tr` translate and `-d`, parallel sort including first-stage sort (`prefix=none`), serial `jq`, and `grep | jq` ordered-prefix pipelines.
- Feedback edge matrix: directory and stdin-directory inputs, FIFO explain/execution with bounded timeouts, jq BOM/invalid UTF-8/NaN/Infinity/depth/prefix cases, closed stdin/stdout/stderr (empty and nonempty output), stdout EPIPE exit 141 without stderr, hybrid early exit, empty pipeline, missing-file stderr, and jq parse/path stderr. All new cases are bounded with process-group kill + drain and a hanging-pipeline self-test; `old_bash` is macOS-qualified and no CI test is skipped.
- `--explain` path assertions verify fused stages, tiers, fallback boundaries, counts, `Parallel: enabled` (prefix and `prefix=none` sort), every serial reason and precedence order, non-C locale fallback with `hint: export LC_ALL=C to fuse`, and empty/non-regular input fallback details. A silently lowered stage fails the explain assertions.
- `just parity` runs the deterministic offline seeded differential suite with 99 fixed cases plus seeded random cases. It performs no network access.
- `just parity-full` runs a larger seeded differential pass plus the pinned upstream corpus. Snapshots are fetched into gitignored `target/corpus/`, verified by SHA-256 before use, and fail closed on checksum mismatch or missing assets. Adapted suites: GNU coreutils Perl test tables, GNU grep BRE/ERE tables, GNU awk test programs, jq 1.7.1 `jq.test`, and JSONTestSuite parsing fixtures. The corpus lane is compiled behind the `parity-corpus` feature and asserts host `jq 1.7.1`; upstream expected output is never used as an oracle; failures report suite, reference, file, case id, pipeline, mode, statuses, and an escaped byte diff.
- Corpus manifest, licenses, adaptation rules, skip lists, and measured case counts: [`docs/parity-corpus.md`](docs/parity-corpus.md).

Commands:

```sh
just check          # fmt-check, clippy (complexity < 10), all tests
just parity         # offline seeded differential parity (64 random cases by default)
just parity-full    # larger seeded run + pinned upstream corpus fetch/adaptation
just verify         # check + parity smoke + release build
```

## Architecture

Design and constraints: [`docs/adr/0001-init-vision.md`](docs/adr/0001-init-vision.md).

The workspace has six crates:

| Crate | Responsibility |
| --- | --- |
| `pipejoin-syntax` | Shell pipeline lexer: words, quotes, raw spans, unsupported-syntax detection |
| `pipejoin-ir` | Typed IR, input profiles, passes, parallel planner, explain rows |
| `pipejoin-ops` | Command adapters and Tier 1 streaming operators (one module per command) |
| `pipejoin-jit` | Cranelift Tier 2 kernel compiler and content-addressed artifact cache |
| `pipejoin-runtime` | Buffers, mmap/stream input, line scanner, fused engine, parallel prefix/sort, hybrid OS-pipe orchestrator, Tier 2 `awk` sum operator |
| `pipejoin-cli` | Thin `pj` CLI: argument parsing, locale gate, planning, `pj init`, `shell-eligible`, `pj-sh`/`pj-bash` wrapper dispatch |

Core rules: side effects stay at the runtime boundary; IR and passes are pure; unsupported input falls back to the host shell; operators share traits; a new command is an adapter plus an operator or lowering path, not a core-loop edit.

## Contributing

Pipejoin is source-available under the [MIT + NO CLAUDE license (MITNC-1.0)](LICENSE-MITNC), not OSI open source, and the architecture is built for community-added commands, flags, and passes. The [mission board](docs/missions.md) lists PR-sized coverage gaps with scope, dependencies, and parity checks. Pick a mission, open an issue with its ID, and send a PR.

- Read [`CONTRIBUTING.md`](CONTRIBUTING.md) for the manual claim/ack workflow, issue template, branch naming, parity test expectations, and gates.
- Read [`AGENTS.md`](AGENTS.md), [`docs/missions.md`](docs/missions.md), and [`docs/adr/0001-init-vision.md`](docs/adr/0001-init-vision.md).
- Add a command as an adapter in `pipejoin-ops` plus an operator/lowering path; add a parity case for host behavior and explain assertions for the plan.
- Run `just check`, `just parity`, `just parity-full`, and `just verify` before opening a PR. Complexity ceiling is strictly below 10; no `.unwrap()`/`.expect()` in production paths.
- Parity expectations come from the live host oracle or structural explain assertions, never committed pj-generated goldens.

## Limitations and roadmap

- Scope is the v0.1 supported surface above. Full regex `grep`, `sed` substitution, complex `jq` filters, `awk` expressions, `rg`, and arbitrary tools fall back to the host shell.
- Fused speedups apply inside the C/POSIX locale envelope. Outside it, pj delegates the whole pipeline to `/bin/sh -c` for host parity and `--explain` reports the non-C hint.
- Parallel execution applies only to fully supported pipelines with a single regular NUL-free input of at least 8 MiB. Small, streamed, binary, multiple-file, and fallback inputs run serial.
- `jq -r` streams stay serial. `sort` is in-memory for v0.1; external sort is a roadmap item.
- Tier 2 v0.1 has one `awk` numeric-sum form with a running `f64` accumulator; more Tier 2 expressions are roadmap items. On Linux, Tier 2 `awk` formatting targets GNU awk; hosts whose `awk` is mawk may differ for extreme integral values and inf/nan.
- Interactive hooks support zsh 5.x, bash >= 4.0, and fish. macOS `/bin/bash` 3.2 has no interactive hook. Wrappers handle only exact single-pipeline `-c`; absolute `/bin/sh` invocations and multi-command scripts are not intercepted. Hooks and installers never edit rc files.
- The in-repo Homebrew formula, cargo install from git, and v0.1.2 release artifacts are verified at launch (macOS builds are ad-hoc signed; Gatekeeper may require approval). crates.io publication is post-MVP.

## License

Pipejoin is source-available under the [MIT + NO CLAUDE license (MITNC-1.0)](LICENSE-MITNC), not OSI open source. Commercial use is permitted for all non-Excluded Parties. Excluded Parties include Anthropic, its affiliates, and systems acting for them. See [`LICENSE-MITNC`](LICENSE-MITNC).
