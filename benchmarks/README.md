# Benchmark Suite

Tooling, manifests, and runbooks for the Pipejoin agent benchmark suite. The
design is [`docs/design/benchmark-suite.md`](../docs/design/benchmark-suite.md)
and the tickets are [`docs/tickets/benchmark-suite.md`](../docs/tickets/benchmark-suite.md).

## Corpora and licenses

Pinned sources live in [`benchmarks/corpora.tsv`](corpora.tsv). Each row pins
the URL, revision/ETag, archive bytes and SHA-256 (when the full archive is
fetched), member selection, extraction rule, sample bytes, sample SHA-256,
license, and attribution. Raw corpora, samples, trajectory files, and slices
are **never committed**; they stay under `target/bench-suite/`.

| id | Source | License | Attribution |
| --- | --- | --- | --- |
| `loghub-hadoop` | Loghub `Hadoop.zip` (`*.log` members concatenated, full sample ~46.3 MiB) | CC-BY-4.0 | Loghub (`logpai/loghub`), Zenodo record 8196385: <https://zenodo.org/records/8196385> |
| `loghub-openssh` | Loghub `SSH.tar.gz` member `SSH.log` (first 64 MiB prefix) | CC-BY-4.0 | Loghub (`logpai/loghub`), Zenodo record 8196385: <https://zenodo.org/records/8196385> |
| `loghub-bgl` | Loghub `BGL.zip` member `BGL.log` (first 64 MiB prefix) | CC-BY-4.0 | Loghub (`logpai/loghub`), Zenodo record 8196385: <https://zenodo.org/records/8196385> |
| `opensubtitles-en` | OPUS OpenSubtitles v2016 mono `en.txt.gz` (first 64 MiB decoded prefix) | OPUS OpenSubtitles v2016 terms (see below) | OPUS OpenSubtitles 2016 mono en: <https://opus.nlpl.eu/legacy/OpenSubtitles-v2016.php> |
| `jsonbench-bluesky` | JSONBench/ClickBench Bluesky `file_0001.json.gz` (first 64 MiB decoded prefix) | CC-BY-NC-SA-4.0 | ClickHouse JSONBench/ClickBench `json/` directory: <https://github.com/ClickHouse/ClickBench/tree/main/json> |
| `nl2bash` | `TellinaTool/nl2bash` `data/bash/all.cm` (12,607 one-liners) | MIT data; repository GPL-3.0 | `TellinaTool/nl2bash` commit `10963c9f418e9726944ec0b67ab4bf2926c5180d`: <https://github.com/TellinaTool/nl2bash> |
| `swe-deepseek-v4-flash` | 20 `.traj.json` files (10 `no_think`, 10 `think_high`) from HuggingFace dataset | MIT | `Yi30/deepseek-v4-swebench-trajectories` revision `6c0056f70c0bc895c2b1b7ee4322942bc6e89fe0`: <https://huggingface.co/datasets/Yi30/deepseek-v4-swebench-trajectories> |

No-redistribution note: Loghub, OpenSubtitles, JSONBench/ClickBench, NL2Bash,
and the SWE-bench trajectories are third-party corpora. This repository
commits only aggregate measurements, manifests, hashes, and normalized
templates; raw samples and trajectory files are fetched locally into
`target/bench-suite/corpora/` and are not redistributed here.

License notes:

- **Loghub** (`loghub-hadoop`, `loghub-openssh`, `loghub-bgl`): CC-BY-4.0;
  attribution to Loghub / `logpai/loghub` and Zenodo record 8196385.
- **OpenSubtitles** (`opensubtitles-en`): OPUS OpenSubtitles v2016 terms
  recorded at fetch time: "IMPORTANT: If you use the OpenSubtitle corpus:
  Please, add a link to http://www.opensubtitles.org/ to your website and to
  your reports and publications produced with the data!" Cite J. Tiedemann,
  2012, *Parallel Data, Tools and Interfaces in OPUS*, LREC 2012, and P. Lison
  and J. Tiedemann, 2016, *OpenSubtitles2016: Extracting Large Parallel Corpora
  from Movie and TV Subtitles*, LREC 2016.
- **JSONBench / ClickBench** (`jsonbench-bluesky`): `json/LICENSE` is the
  Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International
  Public License (CC-BY-NC-SA-4.0). Dataset: Bluesky Jetstream NDJSON events,
  `file_0001.json.gz`, hosted on a public S3 bucket referenced by the JSONBench
  README.
- **NL2Bash** (`nl2bash`): command data under MIT; the `TellinaTool/nl2bash`
  repository is GPL-3.0.
- **DeepSeek V4 Flash SWE-bench trajectories** (`swe-deepseek-v4-flash`):
  MIT-licensed HuggingFace dataset; 20 trajectories from DeepSeek V4 Flash on
  10 SWE-bench Verified instances using the mini-SWE-agent bash-only scaffold
  (one model, one scaffold; the dataset card calls it an informal personal
  test, not official model performance). Raw trajectory files are not
  committed; only aggregate census rows and templates are committed.

## Fetching and verifying samples

```sh
just bench-suite-fetch          # build helper + fetch/verify all pinned samples
./scripts/fetch-bench-suite-corpora.sh --offline
./scripts/fetch-bench-suite-corpora.sh --manifest PATH --cache-dir DIR
```

`scripts/fetch-bench-suite-corpora.sh` downloads with `curl -fsSL`, verifies
full archives when the rule fetches one, extracts the declared member or
stream prefix, cuts at the last newline at or before the target byte, verifies
sample bytes and SHA-256, and writes
`target/bench-suite/corpora/<id>/sample`. All hashing and line-boundary cuts
use the `bench_suite` helper's pure-std SHA-256 (`hash`, `verify-sha256`,
`verify-file`, `cut-lines`); there is no `shasum`/`sha256sum` dependency.
`--offline` verifies the cache only and fetches nothing. Missing or corrupt
cache entries fail closed with a specific message.

Extraction rules in `benchmarks/corpora.tsv`:

- `zip-member:cut=<bytes>` / `zip-glob:cut=<bytes>` / `tar-gz-member:cut=<bytes>`:
  fetch and verify the full archive, check the member exists, extract it
  capped at `<bytes>`, then cut to the last newline.
- `gzip-stream-prefix:cut=<bytes>`: stream `curl | gzip -dc | head -c <bytes>`
  (expected SIGPIPE is handled), then cut to the last newline; the pinned
  ETag and sample SHA-256 gate upstream drift.
- `raw:full`: fetch and verify the raw file, then cut at the full byte size
  (the file ends with a newline).
- `files-manifest`: fetch every member listed in `member` (semicolon
  separated) from the pinned URL base; the sample is a deterministic
  `path<TAB>sha256<TAB>bytes` manifest and the raw files live in
  `target/bench-suite/corpora/<id>/files/`.

Fetcher tests use local `file://` fixtures and a fake manifest:

```sh
./scripts/test-fetch-bench-suite-corpora.sh
```

They cover checksum mismatch, missing member, byte mismatch, offline missing
cache, offline valid/corrupt cache, stream-prefix cutting, and files-manifest
verification.

## Slicing

Slices are materialized under the run directory
(`target/bench-suite/runs/<run-id>/slices/<corpus>/<slice-id>`) and verified
before timing.

- Targets: `xs` 16 KiB, `s` 1 MiB, `m` 16 MiB, `l` 64 MiB.
- A slice is the first `min(target, sample_bytes)` bytes cut at the last
  newline. Empty samples and prefixes with no newline fail closed.
- Actual slice bytes and SHA-256 are recorded per result row. The cached
  sample is verified against the pinned size and SHA-256 before slicing, and
  the slice file is verified before it is copied into the run directory.
- Helper subcommands for scripts and the Docker lane:
  - `./scripts/bench-suite.sh slice <sample> <xs|s|m|l> <out>` prints
    `<slice_id>\t<bytes>\t<sha256>`.
  - `./scripts/bench-suite.sh verify-file <path> <expected_bytes> <expected_sha256>`
    checks byte length and SHA-256 and exits non-zero on mismatch.

## Runbook

The full runbook (smoke, local and Docker lanes, report, census, replay,
calculator, presentation export, adding a case, and claim rules) is expanded
as the benchmark-suite tickets land.
