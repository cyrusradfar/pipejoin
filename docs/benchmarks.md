# Measured Benchmarks (Launch MVP)

This is the launch fixture benchmark record for Pipejoin v0.1.2 on one host. It is a snapshot, not a guarantee; no performance or scaling claim is hardcoded in the code or docs beyond this measurement record. Re-run `just bench` on your host for current numbers.

For the pinned-corpus agent benchmark suite (Linux Docker primary lane, macOS local secondary, raw runs, deterministic report, and chart-ready export), see [`benchmarks/README.md`](../benchmarks/README.md), [`docs/reports/benchmark-suite.md`](reports/benchmark-suite.md), and [`benchmarks/exports/export-d3066068247a/`](../benchmarks/exports/export-d3066068247a/manifest.json).

## Headline numbers

- `status-500-upper` (`cat access.log | tr a-z A-Z | grep ' 500 ' | wc -l`): 520.14 ms shell to 6.38 ms `pj` (default jobs), 81.55x speedup; 3.00x parallel scaling over `--jobs 1`.
- `awk-print-sort-unique`: 278.29 ms to 17.90 ms, 15.54x.
- `orders-by-ip`: 113.18 ms to 10.29 ms, 11.00x.
- `cold-1mib-orders`: 11.11 ms to 2.44 ms, 4.55x (serial, below the 8 MiB parallel threshold).
- `jsonl-user-count`: 144.57 ms to 123.75 ms, 1.17x (serial `jq -r`).
- `sort-unique-count`: 71.16 ms to 35.66 ms, 2.00x; parallel scaling is 0.88x on the 16 MiB sample.

## Method

- Date: 2026-12-29.
- Host: Apple M4 Max, macOS Darwin 25.6.0 arm64, 16 logical cores, effective jobs 16 (default cap 32).
- Release binary: `target/release/pj` (`pj 0.1.2`), built with `cargo build --release --locked`.
- Runs: 5 per measurement (median wall time). Every timed run is checked for byte-identical stdout and equal exit status against live `/bin/sh -c` under `LC_ALL=C`; any mismatch hard-fails the script.
- Timings include process startup and input-profile probing/NUL scanning.
- Deterministic fixtures under `target/fixtures/` (gitignored): `access.log` 16,777,257 B, `events.jsonl` 12,582,978 B, `cold.log` 1,048,576 B (exactly 1 MiB, below the 8 MiB parallel threshold).
- `shell_speedup` = shell median ÷ default-jobs pj median. `parallel_scaling` = `--jobs 1` median ÷ default-jobs pj median; reported only for parallel-eligible access-log pipelines.

## Measured Results

| Pipeline | shell ms | serial ms (`--jobs 1`) | parallel ms (default) | shell speedup | parallel scaling | Plan |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `orders-by-ip` (`cat access.log \| grep '/api/orders' \| cut -d' ' -f1 \| sort \| uniq -c \| sort -nr \| head -n 10`) | 113.18 | 19.40 | 10.29 | 11.00x | 1.88x | enabled (prefix grep+cut, parallel sort) |
| `status-500-upper` (`cat access.log \| tr a-z A-Z \| grep ' 500 ' \| wc -l`) | 520.14 | 19.15 | 6.38 | 81.55x | 3.00x | enabled (prefix tr+grep) |
| `awk-print-sort-unique` (`cat access.log \| awk '{print $1}' \| sort -u \| wc -l`) | 278.29 | 25.04 | 17.90 | 15.54x | 1.40x | enabled (prefix awk print, parallel sort) |
| `sort-unique-count` (`cat access.log \| sort -u \| wc -l`) | 71.16 | 31.37 | 35.66 | 2.00x | 0.88x | enabled (prefix none, parallel sort) |
| `jsonl-user-count` (`cat events.jsonl \| jq -r '.user' \| wc -l`) | 144.57 | 124.99 | 123.75 | 1.17x | not reported (serial `jq -r`) | serial: no chunk-safe leading stage or sort stage |
| `cold-1mib-orders` (`cat cold.log \| grep '/api/orders' \| wc -l`) | 11.11 | 2.47 | 2.44 | 4.55x | not reported (below 8 MiB threshold) | serial: small input |

Notes:

- The JSONL pipeline is reported as a serial fused speedup because serial `jq -r` leads it; parallel scaling is deliberately not reported.
- `sort-unique-count` parallel scaling was below 1.0 on this 16 MiB fixture sample (parallel sort/merge overhead); the table reports the measurement honestly.
- The 1 MiB cold-start check measures serial startup below the 8 MiB parallel threshold (4.55x shell speedup in this run).

## Agent benchmark suite snapshot (2026-12-29)

The pinned-corpus suite is a separate, multi-host record: 7 timed rounds, 2
warmups, paired ratios, 95% bootstrap CIs, byte-for-byte parity checks, and
never-pooled hosts. See [`docs/reports/benchmark-suite.md`](reports/benchmark-suite.md)
for every table, regression, and caveat.

Host disclosure: Linux aarch64 Docker is the primary host (native `linux/arm64`,
4 vCPU, 4 GiB, Ubuntu 24.04 snapshot, pinned GNU tools); macOS arm64 local is
the secondary host (Apple M4 Max, 16 logical cores); x86_64 is covered by CI
parity/smoke only. This snapshot has no x86_64 timing lane and makes no x86_64
timing claim.

- Linux aarch64 Docker primary: 115 of 132 `pj` headline rows faster, 17
  regression, 0 inconclusive (44 headline cells × 3 `pj` arms: `pj_serial`,
  `pj_j4`, `pj_default`; shell baseline rows 44; `pj_default` rows 44:
  40 faster, 4 regression); top speedup 3.41x (`analysis-sum`, 16 MiB,
  `pj_serial`).
- Darwin arm64 local secondary: 128 of 132 `pj` headline rows faster, 3
  regression, 1 inconclusive (`pj_default` rows 44: 42 faster, 1 inconclusive,
  1 regression); top speedup 36.87x (`analysis-sum`, 64 MiB, `pj_j4`).
- Linux Docker 16 MiB `loghub-bgl` `grep -Fv ERROR | wc -l`: `pj_default`
  4.23 ms median (2.80x shell) vs `pj_serial` 5.39 ms median (2.22x shell),
  confirming the v0.1.2 zero-copy span batch path.
- Coding-agent lane: 0 statically eligible commands of 722 in the pinned
  20-trajectory SWE-bench snapshot; live A/B stop rule is stop and modeled
  1,000-task savings are negative.

Ratios in the suite report are pair-medians: the median of per-round paired
shell/arm ratios, not the ratio of the two median times. Hosts, slices, and
cache modes are never pooled.

## Reproduce

```sh
just bench      # release build + full benchmark table
just demo       # explain output, activation commands, demo pipeline, wrapper smoke, measured speedups
./scripts/bench.sh --smoke   # short fixture/parity smoke used in CI
```
