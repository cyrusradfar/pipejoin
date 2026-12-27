# Measured Benchmarks (Launch MVP)

This is the launch fixture benchmark record for Pipejoin v0.1.0 on one host. It is a snapshot, not a guarantee; no performance or scaling claim is hardcoded in the code or docs beyond this measurement record. Re-run `just bench` on your host for current numbers.

For the pinned-corpus agent benchmark suite (Linux Docker primary lane, macOS local secondary, raw runs, deterministic report, and chart-ready export), see [`benchmarks/README.md`](../benchmarks/README.md), [`docs/reports/benchmark-suite.md`](reports/benchmark-suite.md), and [`benchmarks/exports/export-218940442df1/`](../benchmarks/exports/export-218940442df1/manifest.json).

## Headline numbers

- `status-500-upper` (`cat access.log | tr a-z A-Z | grep ' 500 ' | wc -l`): 500.63 ms shell to 6.45 ms `pj` (default jobs), 77.65x speedup; 3.05x parallel scaling over `--jobs 1`.
- `awk-print-sort-unique`: 265.16 ms to 18.07 ms, 14.67x.
- `orders-by-ip`: 109.48 ms to 10.15 ms, 10.78x.
- `cold-1mib-orders`: 10.91 ms to 2.49 ms, 4.39x (serial, below the 8 MiB parallel threshold).
- `jsonl-user-count`: 142.63 ms to 96.30 ms, 1.48x (serial `jq -r`).
- `sort-unique-count`: 69.78 ms to 35.51 ms, 1.97x; parallel scaling is 0.91x on the 16 MiB sample.

## Method

- Date: 2026-12-26.
- Host: Apple M4 Max, macOS Darwin 25.6.0 arm64, 16 logical cores, effective jobs 16 (default cap 32).
- Release binary: `target/release/pj` (`pj 0.1.0`), built with `cargo build --release --locked`.
- Runs: 5 per measurement (median wall time). Every timed run is checked for byte-identical stdout and equal exit status against live `/bin/sh -c` under `LC_ALL=C`; any mismatch hard-fails the script.
- Timings include process startup and input-profile probing/NUL scanning.
- Deterministic fixtures under `target/fixtures/` (gitignored): `access.log` 16,777,257 B, `events.jsonl` 12,582,978 B, `cold.log` 1,048,576 B (exactly 1 MiB, below the 8 MiB parallel threshold).
- `shell_speedup` = shell median ÷ default-jobs pj median. `parallel_scaling` = `--jobs 1` median ÷ default-jobs pj median; reported only for parallel-eligible access-log pipelines.

## Measured Results

| Pipeline | shell ms | serial ms (`--jobs 1`) | parallel ms (default) | shell speedup | parallel scaling | Plan |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `orders-by-ip` (`cat access.log \| grep '/api/orders' \| cut -d' ' -f1 \| sort \| uniq -c \| sort -nr \| head -n 10`) | 109.48 | 18.20 | 10.15 | 10.78x | 1.79x | enabled (prefix grep+cut, parallel sort) |
| `status-500-upper` (`cat access.log \| tr a-z A-Z \| grep ' 500 ' \| wc -l`) | 500.63 | 19.68 | 6.45 | 77.65x | 3.05x | enabled (prefix tr+grep) |
| `awk-print-sort-unique` (`cat access.log \| awk '{print $1}' \| sort -u \| wc -l`) | 265.16 | 24.04 | 18.07 | 14.67x | 1.33x | enabled (prefix awk print, parallel sort) |
| `sort-unique-count` (`cat access.log \| sort -u \| wc -l`) | 69.78 | 32.31 | 35.51 | 1.97x | 0.91x | enabled (prefix none, parallel sort) |
| `jsonl-user-count` (`cat events.jsonl \| jq -r '.user' \| wc -l`) | 142.63 | 96.67 | 96.30 | 1.48x | not reported (serial `jq -r`) | serial: no chunk-safe leading stage or sort stage |
| `cold-1mib-orders` (`cat cold.log \| grep '/api/orders' \| wc -l`) | 10.91 | 2.56 | 2.49 | 4.39x | not reported (below 8 MiB threshold) | serial: small input |

Notes:

- The JSONL pipeline is reported as a serial fused speedup because serial `jq -r` leads it; parallel scaling is deliberately not reported.
- `sort-unique-count` parallel scaling was below 1.0 on this 16 MiB fixture sample (parallel sort/merge overhead); the table reports the measurement honestly.
- The 1 MiB cold-start check measures serial startup below the 8 MiB parallel threshold (4.39x shell speedup in this run).

## Agent benchmark suite snapshot (2026-12-27)

The pinned-corpus suite is a separate, multi-host record: 7 timed rounds, 2
warmups, paired ratios, 95% bootstrap CIs, byte-for-byte parity checks, and
never-pooled hosts. See [`docs/reports/benchmark-suite.md`](reports/benchmark-suite.md)
for every table, regression, and caveat.

- Linux aarch64 Docker primary (4 vCPU, 4 GiB, Ubuntu 24.04 snapshot, pinned
  GNU tools): 114 of 132 `pj` headline rows faster, 17 regression, 1
  inconclusive; top speedup 3.48x (`analysis-sum`, 16 MiB, warm JIT cache,
  default jobs).
- Darwin arm64 local secondary (Apple M4 Max, 16 logical cores): 129 of 132
  `pj` headline rows faster, 3 regression; top speedup 36.40x (`analysis-sum`,
  64 MiB, warm JIT cache, default jobs).
- Coding-agent lane: 0 statically eligible commands of 722 in the pinned
  20-trajectory SWE-bench snapshot; live A/B stop rule is stop and modeled
  1,000-task savings are negative.

## Reproduce

```sh
just bench      # release build + full benchmark table
just demo       # explain output, activation commands, demo pipeline, wrapper smoke, measured speedups
./scripts/bench.sh --smoke   # short fixture/parity smoke used in CI
```
