# Measured Benchmarks (Launch MVP)

For the agent benchmark suite (pinned external corpora, Docker primary lane, multi-host report), see [`benchmarks/README.md`](../benchmarks/README.md). The generated snapshot is [`docs/reports/benchmark-suite.md`](reports/benchmark-suite.md) with chart-ready data in [`benchmarks/exports/export-218940442df1/`](../benchmarks/exports/export-218940442df1/manifest.json). The launch benchmark below remains the reproducible on-host baseline record.

These are locally measured numbers for the README draft. They are a snapshot, not a guarantee; no performance or scaling claim is hardcoded in the code or docs beyond this measurement record. Re-run `just bench` on your host for current numbers.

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

## Reproduce

```sh
just bench      # release build + full benchmark table
just demo       # explain output, activation commands, demo pipeline, wrapper smoke, measured speedups
./scripts/bench.sh --smoke   # short fixture/parity smoke used in CI
```
