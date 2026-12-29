# Parity Corpus and `parity-full` Lane

`just parity` is the offline, deterministic smoke lane (also run by `just check` / `just verify` and CI). It performs no network access and uses only self-authored inputs plus the live host `/bin/sh -c` oracle.

`just parity-full` adds two lanes:

1. A larger seeded differential run (`PJ_PARITY_CASES`, default 256; deterministic given `PJ_PARITY_SEED`).
2. Pinned upstream corpus adaptation after fetching checksum-verified snapshots into `target/corpus/` (gitignored, never committed).

## Manifest and fetch behavior

- Manifest: `scripts/parity-corpus.manifest` (`suite|kind|reference|url|sha256|dest|license`).
- Fetcher: `scripts/fetch-parity-corpus.sh [manifest] [dest-root]`.
- On every run the fetcher verifies SHA-256 of cached or newly downloaded files and fails closed on missing archive, download failure, or checksum mismatch. Archives are extracted into `target/corpus/src/`; selected JSONTestSuite files go to `target/corpus/raw/JSONTestSuite/test_parsing/`.
- Upstream snapshots are not committed. Licenses are recorded in the manifest: GNU coreutils, GNU grep, and GNU awk are GPL-3.0-or-later; jq and JSONTestSuite are MIT.
- `git status` stays clean after `just parity-full` because `target/` is ignored.

### Pinned sources

| Suite | Source | Reference | License |
| --- | --- | --- | --- |
| coreutils | GNU coreutils 9.5 tarball (`ftp.gnu.org`) | coreutils-9.5.tar.xz, SHA-256 `cd328edeac92f6a665de9f323c93b712af1858bc2e0d88f3f7100469470a1b8a` | GPL-3.0-or-later |
| grep | GNU grep 3.11 tarball (`ftp.gnu.org`) | grep-3.11.tar.xz, SHA-256 `1db2aedde89d0dea42b16d9528f894c8d15dae4e190b59aecc78f5a951276eab` | GPL-3.0-or-later |
| gawk | GNU awk 5.3.1 tarball (`ftp.gnu.org`) | gawk-5.3.1.tar.xz, SHA-256 `694db764812a6236423d4ff40ceb7b6c4c441301b72ad502bb5c27e00cd56f78` | GPL-3.0-or-later |
| jq | jq 1.7.1 source tarball (commit `71c2ab509a8628dbbad4bc7b3f98a64aa90d3297`) | jq-1.7.1.tar.gz, SHA-256 `eeef5d733152158e735a3c2024bd0d74c5c8a55696e5ee71cfd31a46381f709d` | MIT |
| jsonsuite | JSONTestSuite (commit `1ef36fa01286573e846ac449e8683f8833c5b26a`) | 23 selected `test_parsing` files, each pinned by SHA-256 in the manifest | MIT |

## Adaptation rules

All adapted cases compare `pj` stdout bytes + exit status against the live host `/bin/sh -c '<pipeline>'` under `LC_ALL=C` on the same raw input bytes in both regular-file and pipe input modes. Upstream expected-output files are never used as oracles; failures report suite, reference, upstream file, case id, pipeline, mode, statuses, and an escaped byte diff.

- **coreutils**: parse literal rows from the Perl `@Tests` tables (`cut.pl`, `tr.pl`, `sort.pl`, `head.pl`, `uniq.pl`, `wc.pl`) and the `@tv` table (`tail.pl`). Rows with literal `IN`/`IN_PIPE` bytes and arguments that statically parse as supported v0.1 adapters are adapted. `ENV`, `PRE`/`POST`, file-input hashes, variables, and non-literal input expressions are skipped; obsolete/directive flags and unsupported options/forms are skipped. `cat` shell tests (`tests/cat/*.sh`) are skipped because they use unsupported flags, fifos, `/proc`, or self-overwriting redirects outside the stdin-only v0.1 `cat` surface.
- **grep**: parse the `bre.tests` and `spencer1.tests` tables (`status@pattern@subject`). Rows with status 0 or 1 are adapted to the supported literal `grep -F '<pattern>'` pipeline with subject bytes + newline as input. Shell regression tests for ERE/PCRE, options, pattern files, devices, locales, and multibyte behavior are out of scope.
- **gawk**: scan `test/*.awk`. Comments/blank lines are removed and whitespace is collapsed; programs that reduce to supported `awk '{print $N[, $M]}'` or `awk '{VAR += $N} END {print VAR}'` forms with a matching `.in` fixture are adapted. All other awk programs (arrays, functions, regexes, BEGIN/FS/FIELDWIDTHS/FPAT, multi-action scripts, missing `.in`) are skipped.
- **jq**: parse `tests/jq.test` lines. Only simple `.identifier` / `.a.b` path filters are adapted to `jq -r '<path>'` with the following input line + newline. `tests/shtest` (CLI flags, sequence mode, raw input, error injection, debug disassembly) and non-path filters are skipped.
- **jsonsuite**: the manifest pins 23 curated `y_`/`n_` parsing fixtures covering valid/invalid objects, arrays, strings, numbers, Unicode escapes, UTF-8 errors, and structural errors. Each is adapted to the supported `jq -r '.a'` pipeline. Implementation-defined `i_` fixtures and large structural stress files are deliberately not fetched.

## Skip and case accounting

The corpus test prints one `corpus suite=<name> cases=<n> skipped=<m>` line per suite plus notes and per-table coreutils counts. `skipped` counts skipped upstream rows/files/candidates as described above, not an exhaustive count of upstream test assertions.

Observed pinned-snapshot totals: coreutils 51 cases (cut 12, tr 12, sort 11, head 9, tail 1, uniq 2, wc 4; cat shell tests skipped), grep 182, gawk 1, jq 3, jsonsuite 23 — 260 adapted cases total. The larger seeded differential lane adds 256 random cases by default plus 99 fixed cases. The corpus lane test is gated by the `parity-corpus` feature and only runs via `just parity-full`.

## Failure tests

- `corpus_fetch_script_fails_closed` (normal `cargo test`, offline): verifies checksum mismatch fails closed, a valid local `file://` manifest succeeds, and a missing archive fails closed.
- `explain_assertions_detect_silent_fallback` and `harness_detects_deliberate_mismatch`: verify that mismatched stdout/status and a silent fallback missing `fallback=profile fallback` fail the suite.
