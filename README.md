# Pipejoin

`pj` runs supported Unix pipelines as one fused, zero-copy Rust process. It targets data-heavy shell work: filtering logs, counting matches, projecting JSONL fields, sorting, grouping, and summing multi-megabyte files. Output bytes and exit codes match `/bin/sh -c` under `LC_ALL=C`. Unsupported work falls back to the host shell.

Installing `pj` is additive. It does not change how `|` works in your shell, and it does not edit your rc files. Transparent routing is opt-in: add one line to your bash or zsh profile (`eval "$(pj init bash)"` or `eval "$(pj init zsh)"`, or `pj init fish | source` for fish). See [Interactive shell hooks](#interactive-shell-hooks) for directions and limits.

Pipejoin is source-available under the MIT + NO CLAUDE license (MITNC-1.0). Commercial use is allowed for all non-Excluded Parties. To help extend coverage, pick a PR-sized mission from the [mission board](docs/missions.md).

## Results at a glance

All rows are measured snapshots from committed records. Hosts, methods, and inputs differ, so the rows are never pooled. Speedups depend on host, pipeline, input size, and JIT cache state.

| Pipeline | Host and input | Shell | `pj` | Speedup |
| --- | --- | ---: | ---: | ---: |
| `cat access.log \| tr a-z A-Z \| grep ' 500 ' \| wc -l` | Apple M4 Max, 16 MiB launch fixture, default jobs | 500.63 ms | 6.45 ms | 77.65x |
| `cat file \| awk '{s += $2} END {print s}'` | Apple M4 Max, 64 MiB OpenSSH slice, warm JIT cache, default jobs | 969.17 ms | 26.75 ms | 36.40x |
| `cat file \| awk '{print $3}' \| sort \| uniq -c \| sort -nr \| head -n 10` | Apple M4 Max, 46.3 MiB Hadoop slice, default jobs | 821.25 ms | 35.12 ms | 22.94x |
| `cat file \| grep -Fv 'ERROR' \| wc -l` | Apple M4 Max, 64 MiB BGL slice, default jobs | 334.46 ms | 20.19 ms | 16.71x |
| `cat file \| awk '{s += $2} END {print s}'` | Linux Docker, 4 vCPU / 4 GiB, 16 MiB OpenSSH slice, warm JIT cache, default jobs | 23.85 ms | 6.77 ms | 3.48x |
| `cat file \| grep -Fv 'ERROR' \| wc -l` | Linux Docker, 4 vCPU / 4 GiB, 16 MiB BGL slice, default jobs | 12.19 ms | 4.53 ms | 2.67x |
| `cat file \| jq -r '.commit.collection' \| sort \| uniq -c \| sort -nr \| head -n 10` | Linux Docker, 4 vCPU / 4 GiB, 64 MiB Bluesky JSONL slice, serial `jq`, default jobs | 567.70 ms | 374.80 ms | 1.51x |

Values are rounded. Launch fixture speedups are shell median divided by `pj` median; suite speedups are median paired shell/`pj` ratios from the report.

The committed corpus suite checked 44 headline cells per `pj` mode (9 pipelines across 4 input sizes, plus `analysis-sum` at 4 sizes in cold and warm JIT cache modes) on two hosts. On Linux Docker, 114 of 132 `pj` headline rows were faster than `/bin/sh -c`, 17 were slower, and 1 was inconclusive. On macOS local, 129 were faster and 3 were slower. The [benchmark report](docs/reports/benchmark-suite.md) lists every row with its 95% CI, CPU ratio, regression, and raw sample. The [benchmark runbook](benchmarks/README.md) documents the Docker lane, pinned corpora, and data provenance.

`pj` is one static binary for macOS and Linux on arm64 and x86_64. It requires no `gcc`, `clang`, LLVM, or FTLC install at build, install, or run time (`cargo install` still needs Rust). Cranelift compiles Tier 2 `awk` sum kernels in-process and caches them under `~/.cache/pipejoin/` or `PIPEJOIN_CACHE_DIR`.

## Why Pipejoin

The wins come from removing process launch and pipe copies from pipelines that already have a simple shape. `pj` runs supported stages in one process, passes bytes in memory, and on large regular NUL-free files splits chunk-safe prefix stages and `sort` across workers. `pj --explain` prints every fused stage, eliminated fork and OS-pipe copy, parallel plan, and fallback boundary.

### Data and search work

The target workloads are log search, line counts, JSONL projections, and sort/uniq/head aggregations over files large enough for process startup to matter. Supported shapes include literal `grep` and `grep -Fv`, `cut`, `awk` print-field and numeric sum, `jq -r` simple paths, `sort`, `uniq`, `wc -l`, `head`, `tail`, `tr`, and `sed -n` line ranges. On a fully supported pipeline with a single regular NUL-free input of 8 MiB or more, chunk-safe prefix stages and `sort` run in parallel across worker threads. Smaller, streamed, binary, multiple-file, and fallback inputs stay serial. If those pipelines are part of your daily work, `pj` removes the per-stage process cost without changing the pipeline text. [Supported pipelines](#supported-pipelines-v01) lists every form and fallback condition.

### Agents and subagents

Point the agent shell runner at `pj-sh` or `pj-bash` with `export SHELL=/full/path/to/pj-sh` and `export LC_ALL=C`. Calls shaped like `$SHELL -c '<pipeline>'` use `pj` only when every stage is statically supported. Every other call, flag, locale, or input profile runs the real `/bin/sh` or `/bin/bash` with the original arguments. The 7-stage demo pipeline below runs as 1 process instead of 7; `--explain` reports 6 forks eliminated and 6 OS-pipe copies eliminated.

### Interactive shells

Hooks for zsh 5.x, bash 4.0 or newer, and fish route eligible lines through `pj` while preserving aliases, functions, builtins, keywords, and pipefail semantics. macOS `/bin/bash` 3.2 has no interactive hook; use a newer bash, the wrappers, or explicit `pj`. Hooks and installers never edit rc files.

Pipejoin does not speed up arbitrary shell syntax, regex `grep`, `sed` substitutions, complex `jq` filters, or other `awk` programs; those go to the host shell or host tools. Small, streamed, binary, and multiple-file inputs run serial or fall back. In the pinned 20-trajectory SWE-bench coding-agent snapshot, 0 of 722 commands were statically eligible. Read the [benchmark report](docs/reports/benchmark-suite.md) before treating `pj` as a general coding-agent speedup.

## 60-second demo

These commands work after [installing](#install) `pj`. They create a ~9.6 MiB regular log file, show the plan, run the pipeline, and compare with the shell. The demo uses the C locale envelope (`LC_ALL=C`); see [Locale gate](#locale-gate).

```sh
export LC_ALL=C

awk 'BEGIN { for (i = 1; i <= 250000; i++) print "10.0.0." (i % 250) " GET /api/orders/" (i % 100) " 200 1024" }' > /tmp/pj-demo.log

pj --explain --jobs 4 -- "cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 5"

pj --jobs 4 -- "cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 5"

time sh -c "cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 5"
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

```sh
curl -fsSL https://raw.githubusercontent.com/cyrusradfar/pipejoin/main/scripts/install.sh | sh
```

The script detects macOS/Linux and arm64/x86_64, downloads the matching `pipejoin-0.1.1-<target>.tar.gz` and its `.sha256` from the GitHub Release, verifies SHA-256, installs `pj` to `${PJ_INSTALL_DIR:-$HOME/.local/bin}`, and creates `pj-sh` and `pj-bash` symlinks to `pj`. It never edits rc files. It prints the PATH and activation next steps.

If `~/.local/bin` is not in `PATH`, add it before using `pj` or the shell hook:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Environment overrides:

- `PJ_INSTALL_DIR` target directory (default `$HOME/.local/bin`).
- `PJ_VERSION` release version (default `0.1.1`).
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

## Transparent activation

Installation alone does not change your shell. Activation is opt-in per shell session (hook) or per caller (wrapper). Both surfaces route only pipelines that pass the static `pj shell-eligible` probe; everything else runs in the real shell unchanged.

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
3. Run the line normally if `PJ_DISABLE` is non-empty, the probe fails, pipefail/errexit is enabled, or any stage command resolves to an alias, function, builtin, reserved word, or non-external command in the current shell.
4. Otherwise execute `pj -- '<line>'` with the exact raw line as one argument, preserving stdio, foreground job control, and pj's exit status.
5. Keep your typed line in history, not a synthetic `pj -- ...` rewrite.

### Wrappers for agents and scripts

`pj-sh` and `pj-bash` are symlinks to `pj` and dispatch on `argv[0]`.

```sh
pj-sh -c "cat access.log | grep '/api/orders' | wc -l"
pj-bash -c "cat events.jsonl | jq -r '.user' | wc -l"
```

Only the exact forms `pj-sh -c '<pipeline>'` and `pj-bash -c '<pipeline>'` (three arguments total) attempt pj dispatch. Every other form (for example `-e`, `-lc`, extra arguments, script files, interactive shells, empty or non-UTF-8 pipelines, or ineligible pipelines) executes the real host shell by absolute path (`/bin/sh` or `/bin/bash`) with the original arguments and never uses PATH lookup. `pj-bash` also passes through when `SHELLOPTS` contains `pipefail`, `BASH_ENV` is non-empty, or an eligible stage command has an exported `BASH_FUNC_<name>%%` environment entry. Use `PJ_DISABLE=1` to turn off hook and wrapper routing for a session; explicit `pj` is unaffected.

To make tools that spawn `$SHELL -c` use the wrapper:

```sh
export SHELL=/full/path/to/pj-sh
```

### Static eligibility and limits

- `pj shell-eligible [--] '<pipeline>'` uses static lexing and adapters only. It exits 0 and prints one stage command name per line only for a simple pipeline (not whole fallback) with at least two stages, every stage statically supported, and zero statically opaque stages. Otherwise it exits 1 with no stdout. Usage errors exit 2. It never probes input, reads files, spawns processes or workers, compiles JIT code, touches the cache, or executes stages.
- Statically supported includes plain `grep`, `awk` print-field, `awk` sum, and `jq -r`; input-profile lowering may still fall back at runtime.
- Aliases, functions, builtins, keywords, and pipefail stay authoritative in interactive shells.
- macOS `/bin/bash` 3.2 has no interactive hook. Wrappers handle only exact single-pipeline `-c`. Absolute `/bin/sh` calls, multi-command scripts, and interactive shells are not intercepted. Hooks never edit rc files.
- `PJ_DISABLE` non-empty disables hook/wrapper routing. Explicit `pj` still runs.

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

Literal-safe `grep` pattern rule without `-F`: the pattern is fused as a literal only when it contains none of `. [ \ * ^ $` and does not start with `-`. All other patterns go to host `grep` for regex semantics.

### Fallback contract

- Unsupported commands, flags, or shell syntax fall back to the host shell. A partial fallback runs opaque runs over OS pipes; whole syntax fallback runs the original pipeline with `/bin/sh -c`. The user's pipeline never fails because a stage is unsupported.
- Plain `grep` and `awk` (print and sum) need a proven NUL-free single regular input. Binary, streamed, multiple-file, or missing inputs lower those stages to host fallback (`fallback=profile fallback` in `--explain`) while supported neighbors stay fused.
- `jq -r` and NUL-producing `tr` set `can_introduce_nul`; a downstream plain `grep` or `awk` lowers to host fallback instead of fusing.
- NUL/binary and streamed inputs match host fallback output bytes and exit status, including host NUL handling.
- `tr` classes, repeats, `-c`/`-C`/`-t`, and combined flags fall back to host `tr`.
- Unsupported flags on supported commands fall back; pj never silently ignores a flag.
- `pj --explain` shows every stage, tier, fusion group, eliminated forks/OS-pipe copies, fallback boundary, and the parallel plan.

### Locale gate

pj fuses only under an effective C/POSIX locale for `LC_CTYPE`, `LC_COLLATE`, and `LC_NUMERIC` (`LC_ALL` if non-empty, else the category variable, else `LANG`). Only unset/empty, `C`, or `POSIX` qualifies. `C.UTF-8` and all other locales are non-C.

In a non-C locale, explicit `pj`, hooks, and wrappers delegate the whole original pipeline to `/bin/sh -c` and preserve host stdout and exit status. `--explain` reports `Whole-pipeline fallback (non-C locale)`. Benchmarks and parity tests set `LC_ALL=C`; measured speedups apply only inside the C/POSIX envelope.

### Parallelism and `--jobs`

- `--jobs N` accepts an integer in `1..=256`. `1` forces the serial path. Default is `available_parallelism` capped at 32.
- Parallel execution needs a fully supported pipeline with a single regular NUL-free input of at least 8 MiB (default thresholds, prefix and sort). Smaller, streamed, multiple-file, binary, or fallback-present pipelines run serial.
- Serial reason precedence in `--explain`: `fallback present`, `jobs=1`, `multiple files`, `streamed input`, `small input`, `binary input`, `no chunk-safe leading stage or sort stage`.
- Chunk-safe prefix stages: fused `grep` (including `-a`), `cut`, `awk` print-field, and `tr` translate/delete. The leading contiguous run of these stages is split into ordered chunks across workers.
- Serial stages: `jq -r` streams, `tr -s`, `uniq`, `wc -l`, `head`, `tail`, `sed -n`, and `awk` sum. They run after the parallel prefix in order and never reorder bytes.
- `sort` has a parallel chunk-sort and ordered k-way merge path independent of the prefix, including first-stage sort (`prefix=none`). Sort is in-memory for v0.1.
- `awk` sum stays serial and uses a running `f64` accumulator across batches so addition order matches serial left-to-right. Formatting is host-pinned in the C locale: macOS uses BSD awk `%.30g` for integral finite values; Linux uses GNU awk `%.0f` for integral finite values and `+inf`/`-inf`/`+nan`/`-nan` for non-finite values; both use `%.6g` for fractional values. Tier 2 kernels compile with Cranelift and cache under `~/.cache/pipejoin/` (or `PIPEJOIN_CACHE_DIR`). JIT failure falls back to host `awk` without failing the pipeline.
- `jq -r` value streams are serial Tier 1. A pipeline led by `jq -r` gets no parallel prefix; its JSONL benchmark is reported as a serial fused speedup, not parallel scaling.

## Agent and subagent workflows

Agents and subagents usually call `$SHELL -c` or a wrapper directly. Point the agent shell runner at `pj-sh` or `pj-bash`:

```sh
# Agent shell runner setup (example)
export SHELL=/full/path/to/pj-sh
export LC_ALL=C

# Log search and aggregation
pj-sh -c "cat /tmp/pj-demo.log | grep '/api/orders' | cut -d' ' -f1 | sort | uniq -c | sort -nr | head -n 10"

# JSONL projection (serial jq stream)
printf '{"user":"a"}\n{"user":"b"}\n' > /tmp/pj-events.jsonl
pj-bash -c "cat /tmp/pj-events.jsonl | jq -r '.user' | wc -l"

# Inspect before running, with explicit jobs
pj --explain --jobs 4 -- "cat /tmp/pj-demo.log | grep '/api/orders' | wc -l"

# Temporary bypass for one caller
PJ_DISABLE=1 pj-sh -c "cat /tmp/pj-demo.log | grep '/api/orders' | wc -l"
```

`pj-sh`/`pj-bash` pass any non-exact or ineligible invocation to the real `/bin/sh`/`/bin/bash`. Hooks add the same routing to interactive shells. Both honor `PJ_DISABLE`, and neither edits rc files.

## Benchmarks

Two records are committed: the launch fixture benchmark below (`just bench`) and the pinned-corpus agent benchmark suite. Both compare against live `/bin/sh -c` under `LC_ALL=C` and check stdout bytes and exit status on every timed run.

### Launch fixture benchmark

Measured on 2026-12-26 on Apple M4 Max, macOS Darwin 25.6.0 arm64, 16 logical cores, effective jobs 16, 5 runs per median, release build. Fixtures are deterministic and gitignored under `target/fixtures/`: `access.log` 16,777,257 B, `events.jsonl` 12,582,978 B, `cold.log` 1,048,576 B (1 MiB). Timings include process startup and input-profile probing/NUL scanning.

| Pipeline | shell ms | serial ms (`--jobs 1`) | parallel ms (default) | shell speedup | parallel scaling | Plan |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `orders-by-ip`: `cat access.log \| grep '/api/orders' \| cut -d' ' -f1 \| sort \| uniq -c \| sort -nr \| head -n 10` | 109.48 | 18.20 | 10.15 | 10.78x | 1.79x | enabled (prefix grep+cut, parallel sort) |
| `status-500-upper`: `cat access.log \| tr a-z A-Z \| grep ' 500 ' \| wc -l` | 500.63 | 19.68 | 6.45 | 77.65x | 3.05x | enabled (prefix tr+grep) |
| `awk-print-sort-unique`: `cat access.log \| awk '{print $1}' \| sort -u \| wc -l` | 265.16 | 24.04 | 18.07 | 14.67x | 1.33x | enabled (prefix awk print, parallel sort) |
| `sort-unique-count`: `cat access.log \| sort -u \| wc -l` | 69.78 | 32.31 | 35.51 | 1.97x | 0.91x | enabled (prefix none, parallel sort) |
| `jsonl-user-count`: `cat events.jsonl \| jq -r '.user' \| wc -l` | 142.63 | 96.67 | 96.30 | 1.48x | not reported (serial `jq -r`) | serial: no chunk-safe leading stage or sort stage |
| `cold-1mib-orders`: `cat cold.log \| grep '/api/orders' \| wc -l` | 10.91 | 2.56 | 2.49 | 4.39x | not reported (below 8 MiB threshold) | serial: small input |

Notes:

- These are one measured snapshot, not a guarantee. Numbers vary by host, thermal state, and load. No performance or scaling claim is hardcoded; run the commands below for your machine.
- The JSONL pipeline is a serial fused speedup because serial `jq -r` leads it; parallel scaling is deliberately not reported.
- Parallel sort scaling on the 16 MiB `sort-unique-count` sample was below 1.0 due to sort/merge overhead; the table reports it honestly.
- The 1 MiB cold-start check measures serial startup below the 8 MiB parallel threshold.
- Full measurement record and methodology: [`docs/benchmarks.md`](docs/benchmarks.md).

### Pinned-corpus benchmark suite

The agent benchmark suite measures pinned external corpora (Loghub Hadoop/OpenSSH/BGL, OPUS OpenSubtitles, JSONBench Bluesky) with 7 timed rounds, 2 warmups, paired ratios, and 95% bootstrap CIs. The committed 2026-12-27 snapshot has two hosts, never pooled:

| Host | Run | Role | Headline `pj` rows | Faster | Regression | Inconclusive |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Linux aarch64 Docker (4 vCPU / 4 GiB, Ubuntu 24.04 snapshot) | `docker-20261227T092411Z` | primary | 132 | 114 | 17 | 1 |
| Darwin arm64 local (Apple M4 Max, 16 cores) | `local-20261227t092528` | secondary | 132 | 129 | 3 | 0 |

The Linux Docker run is primary because it pins the OS snapshot, package versions, GNU tools, 4 vCPU, 4 GiB memory, network isolation, and container-local inputs. The macOS run is a secondary host and produces larger ratios: BSD tools and per-process startup are slower than the Linux GNU baseline.

The report lists regressions under "Where pj does not help". The main clusters are rare literal `grep` on subtitles (`search-text-rare`, 0.48x to 0.81x on Docker), serial `search-log-topk` and `analysis-distinct` (0.74x to 0.79x on Docker), cold Tier 2 `analysis-sum` at 16 KiB, and `search-log-count` serial on the 64 MiB slice (0.90x).

The report also gives a modeled coding-agent lane. Measured per 1,000 eligible calls, `pj_serial` saves a median 0.52 s wall and 2.48 s CPU; `pj_j4` saves 0.94 s wall and 2.46 s CPU. The pinned 20-trajectory SWE-bench snapshot had 0 statically eligible commands (0/722), so the live A/B stop rule is stop and modeled 1,000-task savings are negative. No token or LLM cost savings are claimed.

Links and reproduction:

- Full report with per-host tables, CIs, fallback and self-test views, workload provenance, and methodology: [`docs/reports/benchmark-suite.md`](docs/reports/benchmark-suite.md).
- Raw runs and aggregates: [`benchmarks/results/`](benchmarks/results/) (`docker-20261227T092411Z`, `local-20261227t092528`, `census-2026-12-27`, `replay-2026-12-27`, `calc-2026-12-27`).
- Chart-ready export: [`manifest.json`](benchmarks/exports/export-218940442df1/manifest.json), [`DATA_DICTIONARY.md`](benchmarks/exports/export-218940442df1/DATA_DICTIONARY.md), [`charts.json`](benchmarks/exports/export-218940442df1/charts.json).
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
- Random inputs cover text, binary/NUL, invalid UTF-8, CRLF, missing trailing newline, long lines, empty input, multiple files, JSON value streams (JSONL, concatenated, pretty-printed, malformed), numeric sort fields, and tail/tr/sed edge inputs.
- Random supported pipelines cover every operator (`tail`, `tr`, `sed -n`, `jq -r`), fused chains, profile-lowered fallback, partial fallback, whole fallback, and Tier 2 `awk` sum including order-sensitive multi-batch values.
- Jobs matrix: fully supported pipelines run with `--jobs 1`, default, and `--jobs 4`; all must match each other and the host. Deterministic fixtures at or above 8 MiB cover `grep` plain and `-a`, `cut`, `awk` print, `tr` translate and `-d`, parallel sort including first-stage sort (`prefix=none`), serial `jq`, and `grep | jq` ordered-prefix pipelines.
- `--explain` path assertions verify fused stages, tiers, fallback boundaries, counts, `Parallel: enabled` (prefix and `prefix=none` sort), every serial reason and precedence order, and non-C locale fallback. A silently lowered stage fails the explain assertions.
- `just parity` runs the deterministic offline seeded differential suite. It performs no network access.
- `just parity-full` runs a larger seeded differential pass plus the pinned upstream corpus. Snapshots are fetched into gitignored `target/corpus/`, verified by SHA-256 before use, and fail closed on checksum mismatch or missing assets. Adapted suites: GNU coreutils Perl test tables, GNU grep BRE/ERE tables, GNU awk test programs, jq 1.7.1 `jq.test`, and JSONTestSuite parsing fixtures. Upstream expected output is never used as an oracle; failures report suite, reference, file, case id, pipeline, mode, statuses, and an escaped byte diff.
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

Pipejoin is source-available under the MIT + NO CLAUDE license (MITNC-1.0), and the architecture is built for community-added commands, flags, and passes. The [mission board](docs/missions.md) lists PR-sized coverage gaps with scope, dependencies, and parity checks. Pick a mission, open an issue with its ID, and send a PR.

- Read [`CONTRIBUTING.md`](CONTRIBUTING.md) for the manual claim/ack workflow, issue template, branch naming, parity test expectations, and gates.
- Read [`AGENTS.md`](AGENTS.md), [`docs/missions.md`](docs/missions.md), and [`docs/adr/0001-init-vision.md`](docs/adr/0001-init-vision.md).
- Add a command as an adapter in `pipejoin-ops` plus an operator/lowering path; add a parity case for host behavior and explain assertions for the plan.
- Run `just check`, `just parity`, `just parity-full`, and `just verify` before opening a PR. Complexity ceiling is strictly below 10; no `.unwrap()`/`.expect()` in production paths.
- Parity expectations come from the live host oracle or structural explain assertions, never committed pj-generated goldens.

## Limitations and roadmap

- Scope is the v0.1 supported surface above. Full regex `grep`, `sed` substitution, complex `jq` filters, `awk` expressions, `rg`, and arbitrary tools fall back to the host shell.
- Fused speedups apply inside the C/POSIX locale envelope. Outside it, pj delegates the whole pipeline to `/bin/sh -c` for host parity.
- Parallel execution applies only to fully supported pipelines with a single regular NUL-free input of at least 8 MiB. Small, streamed, binary, multiple-file, and fallback inputs run serial.
- `jq -r` streams stay serial. `sort` is in-memory for v0.1; external sort is a roadmap item.
- Tier 2 v0.1 has one `awk` numeric-sum form with a running `f64` accumulator; more Tier 2 expressions are roadmap items. On Linux, Tier 2 `awk` formatting targets GNU awk; hosts whose `awk` is mawk may differ for extreme integral values and inf/nan.
- Interactive hooks support zsh 5.x, bash >= 4.0, and fish. macOS `/bin/bash` 3.2 has no interactive hook. Wrappers handle only exact single-pipeline `-c`; absolute `/bin/sh` invocations and multi-command scripts are not intercepted. Hooks and installers never edit rc files.
- The in-repo Homebrew formula, cargo install from git, and v0.1.1 release artifacts are verified at launch. crates.io publication is post-MVP.

## License

Licensed under the canonical [MIT + NO CLAUDE license (MITNC-1.0)](LICENSE-MITNC). Commercial use is permitted for all non-Excluded Parties. Excluded Parties include Anthropic, its affiliates, and systems acting for them. See [`LICENSE-MITNC`](LICENSE-MITNC).
