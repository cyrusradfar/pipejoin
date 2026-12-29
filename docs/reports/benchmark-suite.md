# Pipejoin Agent Benchmark Report

*Deterministic output from `bench_suite report` over 2 validated run dataset(s) using the shared validated model. Raw samples, hashes, and environment metadata are linked under Raw inputs.*

## Bottom line

**Measured (`evidence_class=measured`, per host, never pooled):**
- Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`, run `docker-20261229T194352Z`): 115 faster and 17 regression headline rows (faster=115, inconclusive=0, regression=17, baseline=44).
- Darwin arm64 (local) (`local-darwin-arm64`, run `local-20261229t194130`): 128 faster and 3 regression headline rows (faster=128, inconclusive=1, regression=3, baseline=44).

**Modeled (`evidence_class=modeled`, coding-agent lane):**
- Routing share from the pinned NL2Bash corpus and SWE-bench trajectory snapshot: static-eligible share 0.000000 (0/722 commands); snapshot Wilson 95% interval [0.000000, 0.005293], not a population CI; n_tasks=20 (20 trajectories, 1 model, 1 scaffold; `LC_ALL=C` required).
- Modeled per-1,000-task range (`evidence_class=modeled`): `pj_serial` wall_saved_s low/base/high = -9.1300/-9.1300/-9.1300 s; `pj_serial` container_usd low/base/high = -0.0000/-0.0003/-0.0020 USD; `pj_j4` wall_saved_s low/base/high = -8.9200/-8.9200/-8.9200 s; `pj_j4` container_usd low/base/high = -0.0000/-0.0002/-0.0020 USD.
- One-way sensitivity: see "How much does this save agents?".
- Live LLM A/B: deferred (`observed` evidence lane).

**Host disclosure:** Linux aarch64 Docker is the primary host (native `linux/arm64`, 4 vCPU / 4 GiB); macOS arm64 local is the secondary host; x86_64 is covered by CI parity/smoke only. This snapshot has no x86_64 timing lane and makes no x86_64 timing claim.

**Per-arm disclosure:**
- `docker-linux-aarch64` (`Linux aarch64 (docker, linux/arm64)`): 44 headline cells × 3 `pj` arms = 132 `pj` headline rows; `shell` baseline rows=44; `pj_default` rows=44 (headline-eligible=44: faster=40, inconclusive=0, regression=4).
- `local-darwin-arm64` (`Darwin arm64 (local)`): 44 headline cells × 3 `pj` arms = 132 `pj` headline rows; `shell` baseline rows=44; `pj_default` rows=44 (headline-eligible=44: faster=42, inconclusive=1, regression=1).

## How much does this save agents?

**Measured — seconds saved per 1,000 eligible pipeline calls** (`evidence_class=measured`, per host/segment/size; never pooled):

| Arm | Segment | Size | Metric | Value | Unit |
| --- | --- | --- | --- | ---: | --- |
| pj_j4 | analysis_aggregation | m | wall_saved_s | 12.960750 | s |
| pj_j4 | analysis_aggregation | m | cpu_saved_s | 16.329000 | s |
| pj_serial | analysis_aggregation | m | wall_saved_s | 6.263750 | s |
| pj_serial | analysis_aggregation | m | cpu_saved_s | 18.070000 | s |
| pj_j4 | analysis_aggregation | s | wall_saved_s | 1.159667 | s |
| pj_j4 | analysis_aggregation | s | cpu_saved_s | 3.466000 | s |
| pj_serial | analysis_aggregation | s | wall_saved_s | 1.164459 | s |
| pj_serial | analysis_aggregation | s | cpu_saved_s | 3.463000 | s |
| pj_j4 | analysis_aggregation | xs | wall_saved_s | 0.666917 | s |
| pj_j4 | analysis_aggregation | xs | cpu_saved_s | 1.587000 | s |
| pj_serial | analysis_aggregation | xs | wall_saved_s | 0.649876 | s |
| pj_serial | analysis_aggregation | xs | cpu_saved_s | 1.595000 | s |
| pj_j4 | search_extraction | m | wall_saved_s | 3.232292 | s |
| pj_j4 | search_extraction | m | cpu_saved_s | 4.330000 | s |
| pj_serial | search_extraction | m | wall_saved_s | -0.662791 | s |
| pj_serial | search_extraction | m | cpu_saved_s | 4.459000 | s |
| pj_j4 | search_extraction | s | wall_saved_s | 0.355937 | s |
| pj_j4 | search_extraction | s | cpu_saved_s | 1.309500 | s |
| pj_serial | search_extraction | s | wall_saved_s | 0.349499 | s |
| pj_serial | search_extraction | s | cpu_saved_s | 1.301000 | s |
| pj_j4 | search_extraction | xs | wall_saved_s | 0.282855 | s |
| pj_j4 | search_extraction | xs | cpu_saved_s | 0.716500 | s |
| pj_serial | search_extraction | xs | wall_saved_s | 0.273312 | s |
| pj_serial | search_extraction | xs | cpu_saved_s | 0.710500 | s |

Headline measured: `pj_serial` median wall saved 0.50 s (CPU 2.53 s) per 1,000 eligible calls; `pj_j4` median wall saved 0.91 s (CPU 2.53 s) per 1,000 eligible calls.

**Measured — snapshot routing share** (`evidence_class=measured`, snapshot interval):

- Static-eligible share of extracted commands: 0.000000 (0/722 commands); snapshot Wilson 95% interval [0.000000, 0.005293], not a population CI; n_tasks=20. Snapshot caveat: 20 trajectories, 1 model, 1 scaffold, 10 SWE-bench Verified instances — not a population estimate. `LC_ALL=C` is required; non-C locale falls back and is not folded into the counts.

**Modeled — per 1,000 coding tasks** (`evidence_class=modeled`, not headline, no observed rows):

| Arm | Scenario | Size | vCPU-hour USD | vCPUs | Critical path | Metric | Value | Unit |
| --- | --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | wall_saved_s | -9.130000 | s |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | cpu_saved_s | -5.307000 | s |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | agent_wall_saved_s | -2.282500 | s |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | container_vcpu_saved_s | -4.565000 | s |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | container_usd | -0.000025 | USD |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | shared_cpu_usd | -0.000029 | USD |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | llm_cost_delta_usd | 0.000000 | USD |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | wall_saved_s | -8.920000 | s |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | cpu_saved_s | -5.108000 | s |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | agent_wall_saved_s | -2.230000 | s |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | container_vcpu_saved_s | -4.460000 | s |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | container_usd | -0.000025 | USD |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | shared_cpu_usd | -0.000028 | USD |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | llm_cost_delta_usd | 0.000000 | USD |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | wall_saved_s | -9.130000 | s |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | cpu_saved_s | -5.307000 | s |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | agent_wall_saved_s | -4.565000 | s |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | container_vcpu_saved_s | -18.260000 | s |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | container_usd | -0.000254 | USD |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | shared_cpu_usd | -0.000074 | USD |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | llm_cost_delta_usd | 0.000000 | USD |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | wall_saved_s | -8.920000 | s |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | cpu_saved_s | -5.108000 | s |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | agent_wall_saved_s | -4.460000 | s |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | container_vcpu_saved_s | -17.840000 | s |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | container_usd | -0.000248 | USD |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | shared_cpu_usd | -0.000071 | USD |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | llm_cost_delta_usd | 0.000000 | USD |
| pj_serial | high | m | 0.100000 | 8 | 1 | wall_saved_s | -9.130000 | s |
| pj_serial | high | m | 0.100000 | 8 | 1 | cpu_saved_s | -5.307000 | s |
| pj_serial | high | m | 0.100000 | 8 | 1 | agent_wall_saved_s | -9.130000 | s |
| pj_serial | high | m | 0.100000 | 8 | 1 | container_vcpu_saved_s | -73.040000 | s |
| pj_serial | high | m | 0.100000 | 8 | 1 | container_usd | -0.002029 | USD |
| pj_serial | high | m | 0.100000 | 8 | 1 | shared_cpu_usd | -0.000147 | USD |
| pj_serial | high | m | 0.100000 | 8 | 1 | llm_cost_delta_usd | 0.000000 | USD |
| pj_j4 | high | m | 0.100000 | 8 | 1 | wall_saved_s | -8.920000 | s |
| pj_j4 | high | m | 0.100000 | 8 | 1 | cpu_saved_s | -5.108000 | s |
| pj_j4 | high | m | 0.100000 | 8 | 1 | agent_wall_saved_s | -8.920000 | s |
| pj_j4 | high | m | 0.100000 | 8 | 1 | container_vcpu_saved_s | -71.360000 | s |
| pj_j4 | high | m | 0.100000 | 8 | 1 | container_usd | -0.001982 | USD |
| pj_j4 | high | m | 0.100000 | 8 | 1 | shared_cpu_usd | -0.000142 | USD |
| pj_j4 | high | m | 0.100000 | 8 | 1 | llm_cost_delta_usd | 0.000000 | USD |

Headline modeled range: `pj_serial` wall_saved_s low/base/high = -9.1300/-9.1300/-9.1300 s; `pj_serial` container_usd low/base/high = -0.0000/-0.0003/-0.0020 USD; `pj_j4` wall_saved_s low/base/high = -8.9200/-8.9200/-8.9200 s; `pj_j4` container_usd low/base/high = -0.0000/-0.0002/-0.0020 USD.

**Formula (`calc_v1`):**

- `wall_saved_s` (per 1,000 tasks) = replay mean net wall saved seconds per task × 1000
- `agent_wall_saved_s` = `wall_saved_s` × `critical_path`
- `container_vcpu_saved_s` = `wall_saved_s` × `critical_path` × `vcpus`
- `container_usd` = `container_vcpu_saved_s` × `vcpu_hour_usd` / 3600
- `shared_cpu_usd` = `cpu_saved_s` × `vcpu_hour_usd` / 3600 (may be negative)
- `llm_cost_delta_usd` = 0 (assumption: `pj` output is byte-identical so token use is assumed unchanged; live token check deferred; no token-cost savings claimed)

**Assumptions:** base inputs `vcpu_hour_usd=0.050000`, `vcpus=4`, `critical_path=0.500000`, `size=s`; all lever values are recorded per row (low/base/high scenarios). Only `pj_serial` and `pj_j4` enter pricing; `pj_default` is host-specific and never priced. Replay net savings include measured fallback overhead × ineligible commands. Snapshot routing share uses n=20 trajectories (one model, one scaffold).

**One-way sensitivity (tornado data, other levers at base):**

| Arm | Lever | Low input | Base input | High input | Metric | Low | Base | High | Unit |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- |
| pj_serial | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | container_usd | -0.000101 | -0.000254 | -0.000507 | USD |
| pj_serial | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | wall_saved_s | -9.130000 | -9.130000 | -9.130000 | s |
| pj_serial | vcpus | 2 | 4 | 8 | container_usd | -0.000127 | -0.000254 | -0.000507 | USD |
| pj_serial | vcpus | 2 | 4 | 8 | wall_saved_s | -9.130000 | -9.130000 | -9.130000 | s |
| pj_serial | critical_path | 0.250000 | 0.500000 | 1 | container_usd | -0.000127 | -0.000254 | -0.000507 | USD |
| pj_serial | critical_path | 0.250000 | 0.500000 | 1 | wall_saved_s | -9.130000 | -9.130000 | -9.130000 | s |
| pj_serial | size_class | xs | s | m | container_usd | -0.000254 | -0.000254 | -0.000254 | USD |
| pj_serial | size_class | xs | s | m | wall_saved_s | -9.130000 | -9.130000 | -9.130000 | s |
| pj_j4 | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | container_usd | -0.000099 | -0.000248 | -0.000496 | USD |
| pj_j4 | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | wall_saved_s | -8.920000 | -8.920000 | -8.920000 | s |
| pj_j4 | vcpus | 2 | 4 | 8 | container_usd | -0.000124 | -0.000248 | -0.000496 | USD |
| pj_j4 | vcpus | 2 | 4 | 8 | wall_saved_s | -8.920000 | -8.920000 | -8.920000 | s |
| pj_j4 | critical_path | 0.250000 | 0.500000 | 1 | container_usd | -0.000124 | -0.000248 | -0.000496 | USD |
| pj_j4 | critical_path | 0.250000 | 0.500000 | 1 | wall_saved_s | -8.920000 | -8.920000 | -8.920000 | s |
| pj_j4 | size_class | xs | s | m | container_usd | -0.000248 | -0.000248 | -0.000248 | USD |
| pj_j4 | size_class | xs | s | m | wall_saved_s | -8.920000 | -8.920000 | -8.920000 | s |

## Hosts and run metadata

### Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`, run `docker-20261229T194352Z`)

- Role: primary (native Linux Docker); host headline eligible: `1`
- OS: Linux 6.10.14-linuxkit; arch `aarch64`; platform `linux/arm64`; emulated `0`
- CPU: aarch64; logical CPUs 4; cgroup cpu.max `400000 100000`; cpuset `0-15`; memory.max `4294967296`; max load 8.0
- Source: git commit `ce5d4c189ba72714bcef5bb010dea693c9887f09`; dirty `0`; manifest sha256 `ba11591c7843269eb0f79afc1cb38415f7cb08ab50c7952cc237d83f2252e303`
- Binaries: `pj 0.1.2` sha256 `7edf6030dc14aa0913134367428259d848f7000890a7e942c009977e582247a7`; generator sha256 `7204feab227e9505f98438289495d4d7982fd95012b504e61f8eb92ac3b281c3`
- Environment: pinned PATH `/usr/local/bin:/usr/bin:/bin`; shell `/usr/bin/sh` (`unknown`)
- Resolved tool paths: `sh=/usr/bin/sh;grep=/usr/bin/grep;cut=/usr/bin/cut;awk=/usr/bin/awk;sort=/usr/bin/sort;uniq=/usr/bin/uniq;wc=/usr/bin/wc;head=/usr/bin/head;tail=/usr/bin/tail;tr=/usr/bin/tr;sed=/usr/bin/sed;jq=/usr/local/bin/jq;gawk=/usr/bin/gawk;dash=/usr/bin/dash`
- Resolved tool versions: `sh=unknown;grep=grep (GNU grep) 3.11;cut=cut (GNU coreutils) 9.4;awk=GNU Awk 5.2.1, API 3.2, PMA Avon 8-g1, (GNU MPFR 4.2.1, GNU MP 6.3.0);sort=sort (GNU coreutils) 9.4;uniq=uniq (GNU coreutils) 9.4;wc=wc (GNU coreutils) 9.4;head=head (GNU coreutils) 9.4;tail=tail (GNU coreutils) 9.4;tr=tr (GNU coreutils) 9.4;sed=/usr/bin/sed (GNU sed) 4.9;jq=jq-1.7.1;gawk=GNU Awk 5.2.1, API 3.2, PMA Avon 8-g1, (GNU MPFR 4.2.1, GNU MP 6.3.0);dash=unknown`
- Container: image `sha256:be9dccd9efd42a3cf342c7c0006f47d3d14704c03fa17ea0ec0a6488d16f646d`; base `sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09`; apt snapshot `https://snapshot.ubuntu.com/ubuntu/20261227T000000Z/ date=2026-12-27`; packages `base-files=13ubuntu10.5;ca-certificates=20261130ubuntu0.24.04.1;coreutils=9.4-3ubuntu6.3;dash=0.5.12-6ubuntu5;gawk=1:5.2.1-2ubuntu0.1;grep=3.11-4build1;gzip=1.12-1ubuntu3.2;libc-bin=2.39-0ubuntu8.14;libc6=2.39-0ubuntu8.14;locales=2.39-0ubuntu8.14;sed=4.9-2ubuntu0.24.04.1;tar=1.35+dfsg-3ubuntu0.5`; packages lock sha256 `6ea27d7b84002740d34a8b86aca45d56d7d4445407cfff9b171478505d7b867e`
- Protocol: runs 7; warmups 2; min_claim_runs 5; bootstrap seed `0x504a5355495445`; slice targets `xs=16384;s=1048576;m=16777216;l=67108864`; raw sample rows 1862
- UTC: started `2026-12-29T19:43:55Z`; finished `2026-12-29T19:45:16Z`

### Darwin arm64 (local) (`local-darwin-arm64`, run `local-20261229t194130`)

- Role: secondary; host headline eligible: `1`
- OS: Darwin 25.6.0; arch `arm64`; platform `arm64`; emulated `0`
- CPU: Apple M4 Max; logical CPUs 16; cgroup cpu.max `—`; cpuset `—`; memory.max `—`; max load 32.0
- Source: git commit `ce5d4c189ba72714bcef5bb010dea693c9887f09`; dirty `0`; manifest sha256 `9c3dcfacc2b779b5aae556a55b1f7f470eea65c7611541f3bf3f792c6365f00b`
- Binaries: `pj 0.1.2` sha256 `2723a5fabe212b395857648022c93e1130467956ccd9ca65768e9fa7a965c6bd`; generator sha256 `67785cac0368a0e4dca56965e3cb5ef4fa22504052911104671b4727ac4a8f76`
- Environment: pinned PATH `/usr/local/bin:/usr/bin:/bin`; shell `/bin/sh` (`GNU bash, version 3.2.57(1)-release (arm64-apple-darwin25)`)
- Resolved tool paths: `sh=/bin/sh;grep=/usr/bin/grep;cut=/usr/bin/cut;awk=/usr/bin/awk;sort=/usr/bin/sort;uniq=/usr/bin/uniq;wc=/usr/bin/wc;head=/usr/bin/head;tail=/usr/bin/tail;tr=/usr/bin/tr;sed=/usr/bin/sed;jq=/usr/bin/jq;dash=/bin/dash`
- Resolved tool versions: `sh=GNU bash, version 3.2.57(1)-release (arm64-apple-darwin25);grep=grep (BSD grep, GNU compatible) 2.6.0-FreeBSD;cut=unknown;awk=awk version 20200816;sort=2.3-Apple (199);uniq=unknown;wc=unknown;head=unknown;tail=unknown;tr=unknown;sed=unknown;jq=jq-1.7.1-apple;dash=unknown`
- Container: n/a (local host)
- Protocol: runs 7; warmups 2; min_claim_runs 5; bootstrap seed `0x504a5355495445`; slice targets `xs=16384;s=1048576;m=16777216;l=67108864`; raw sample rows 1862
- UTC: started `2026-12-29T19:41:30Z`; finished `2026-12-29T19:43:31Z`

## Measured results

Each table is per host and segment; hosts, slices, and cache modes are never pooled. Ratios are the pair-median (the median of per-round paired shell / arm ratios, not the ratio of median times; higher means `pj` is faster); CI is the 95% paired percentile bootstrap interval over per-round paired ratios. `—` means blank or not applicable.

### Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`)

#### Search & Extraction (`search_extraction`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| search-log-count | l | none | shell | — | 7 | 21.29 | 21.29 | 0.25 | 1.00 [1.00, 1.00] | 30.24 | 30.24 | 0.75 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | l | none | pj_serial | 1 | 7 | 21.29 | 23.78 | 0.05 | 0.90 [0.88, 0.91] | 30.24 | 23.68 | 0.05 | 1.30 [1.27, 1.33] | 7.06 [6.32, 7.93] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-log-count | l | none | pj_j4 | 4 | 7 | 21.29 | 12.53 | 0.15 | 1.69 [1.64, 1.77] | 30.24 | 27.00 | 0.47 | 1.13 [1.11, 1.15] | 3.50 [2.96, 4.19] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | l | none | pj_default | 4 | 7 | 21.29 | 12.52 | 0.03 | 1.71 [1.68, 1.72] | 30.24 | 27.06 | 0.48 | 1.12 [1.09, 1.17] | 3.42 [2.39, 4.60] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | shell | — | 7 | 8.15 | 8.15 | 0.21 | 1.00 [1.00, 1.00] | 12.16 | 12.16 | 0.57 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | m | none | pj_serial | 1 | 7 | 8.15 | 6.78 | 0.10 | 1.21 [1.20, 1.22] | 12.16 | 6.72 | 0.11 | 1.81 [1.77, 1.84] | 5.44 [5.00, 5.89] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | pj_j4 | 4 | 7 | 8.15 | 3.97 | 0.04 | 2.11 [2.05, 2.18] | 12.16 | 6.83 | 0.55 | 1.91 [1.62, 2.23] | 6.23 [4.42, 6.89] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | pj_default | 4 | 7 | 8.15 | 3.86 | 0.07 | 2.12 [2.06, 2.20] | 12.16 | 7.37 | 0.40 | 1.62 [1.44, 1.87] | 4.66 [3.70, 6.06] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | shell | — | 7 | 1.01 | 1.01 | 0.01 | 1.00 [1.00, 1.00] | 1.64 | 1.64 | 0.08 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | s | none | pj_serial | 1 | 7 | 1.01 | 0.65 | 0.01 | 1.56 [1.54, 1.61] | 1.64 | 0.61 | 0.01 | 2.77 [2.63, 2.81] | 1.06 [1.00, 1.13] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | pj_j4 | 4 | 7 | 1.01 | 0.65 | 0.01 | 1.61 [1.54, 1.68] | 1.64 | 0.60 | 0.01 | 2.81 [2.68, 2.93] | 1.03 [1.01, 1.16] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | pj_default | 4 | 7 | 1.01 | 0.65 | 0.00 | 1.57 [1.55, 1.59] | 1.64 | 0.60 | 0.01 | 2.75 [2.64, 2.86] | 1.04 [0.98, 1.16] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | shell | — | 7 | 0.56 | 0.56 | 0.01 | 1.00 [1.00, 1.00] | 0.95 | 0.95 | 0.01 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | xs | none | pj_serial | 1 | 7 | 0.56 | 0.30 | 0.02 | 1.92 [1.85, 2.15] | 0.95 | 0.26 | 0.02 | 3.78 [3.66, 4.25] | 0.70 [0.69, 0.93] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | pj_j4 | 4 | 7 | 0.56 | 0.30 | 0.01 | 1.92 [1.90, 1.97] | 0.95 | 0.26 | 0.01 | 3.79 [3.70, 4.11] | 0.70 [0.69, 0.91] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | pj_default | 4 | 7 | 0.56 | 0.30 | 0.01 | 1.84 [1.74, 1.87] | 0.95 | 0.26 | 0.01 | 3.60 [3.42, 3.74] | 0.69 [0.68, 0.85] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | shell | — | 7 | 44.88 | 44.88 | 0.11 | 1.00 [1.00, 1.00] | 74.19 | 74.19 | 0.52 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | l | none | pj_serial | 1 | 7 | 44.88 | 20.12 | 0.21 | 2.22 [2.18, 2.26] | 74.19 | 20.02 | 0.23 | 3.70 [3.60, 3.75] | 53.99 [53.20, 55.23] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | pj_j4 | 4 | 7 | 44.88 | 22.42 | 0.14 | 2.01 [1.99, 2.11] | 74.19 | 29.37 | 0.66 | 2.52 [2.51, 2.68] | 45.70 [44.62, 47.13] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | pj_default | 4 | 7 | 44.88 | 22.16 | 0.47 | 2.04 [1.98, 2.07] | 74.19 | 28.91 | 0.92 | 2.64 [2.44, 2.67] | 46.51 [43.63, 47.14] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | shell | — | 7 | 11.83 | 11.83 | 0.06 | 1.00 [1.00, 1.00] | 19.12 | 19.12 | 0.19 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | m | none | pj_serial | 1 | 7 | 11.83 | 5.39 | 0.02 | 2.22 [2.18, 2.23] | 19.12 | 5.32 | 0.03 | 3.62 [3.56, 3.65] | 13.80 [13.61, 14.14] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | pj_j4 | 4 | 7 | 11.83 | 4.33 | 0.04 | 2.76 [2.72, 2.78] | 19.12 | 7.99 | 0.01 | 2.42 [2.38, 2.44] | 11.11 [11.01, 11.49] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | pj_default | 4 | 7 | 11.83 | 4.23 | 0.07 | 2.80 [2.77, 2.84] | 19.12 | 7.83 | 0.07 | 2.44 [2.40, 2.46] | 11.23 [11.04, 11.50] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | shell | — | 7 | 1.24 | 1.24 | 0.04 | 1.00 [1.00, 1.00] | 2.10 | 2.10 | 0.04 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | s | none | pj_serial | 1 | 7 | 1.24 | 0.57 | 0.01 | 2.20 [2.13, 2.38] | 2.10 | 0.53 | 0.01 | 4.05 [3.92, 4.32] | 1.56 [1.55, 1.80] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | pj_j4 | 4 | 7 | 1.24 | 0.57 | 0.01 | 2.15 [2.10, 2.47] | 2.10 | 0.52 | 0.01 | 3.98 [3.90, 4.58] | 1.56 [1.54, 1.84] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | pj_default | 4 | 7 | 1.24 | 0.58 | 0.01 | 2.20 [2.13, 2.37] | 2.10 | 0.53 | 0.01 | 4.01 [3.94, 4.39] | 1.56 [1.55, 1.79] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | shell | — | 7 | 0.57 | 0.57 | 0.01 | 1.00 [1.00, 1.00] | 0.98 | 0.98 | 0.04 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | xs | none | pj_serial | 1 | 7 | 0.57 | 0.30 | 0.01 | 1.97 [1.90, 2.12] | 0.98 | 0.25 | 0.01 | 4.07 [3.86, 4.22] | 0.75 [0.70, 0.78] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | pj_j4 | 4 | 7 | 0.57 | 0.28 | 0.00 | 2.04 [1.85, 2.11] | 0.98 | 0.24 | 0.01 | 4.12 [3.60, 4.44] | 0.74 [0.70, 0.80] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | pj_default | 4 | 7 | 0.57 | 0.29 | 0.01 | 2.03 [1.94, 2.11] | 0.98 | 0.25 | 0.01 | 4.04 [3.87, 4.44] | 0.74 [0.70, 0.80] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | shell | — | 7 | 29.65 | 29.65 | 0.20 | 1.00 [1.00, 1.00] | 46.22 | 46.22 | 0.34 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | l | none | pj_serial | 1 | 7 | 29.65 | 41.27 | 0.45 | 0.73 [0.72, 0.74] | 46.22 | 41.14 | 0.48 | 1.13 [1.12, 1.15] | 5.51 [4.83, 6.24] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-log-topk | l | none | pj_j4 | 4 | 7 | 29.65 | 20.42 | 0.11 | 1.46 [1.45, 1.48] | 46.22 | 46.16 | 0.53 | 1.00 [0.99, 1.03] | 0.20 [-0.47, 1.28] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | pj_default | 4 | 7 | 29.65 | 20.48 | 0.15 | 1.45 [1.44, 1.48] | 46.22 | 46.22 | 0.08 | 0.99 [0.99, 1.00] | -0.24 [-0.42, 0.14] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | shell | — | 7 | 7.98 | 7.98 | 0.19 | 1.00 [1.00, 1.00] | 14.07 | 14.07 | 0.52 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | m | none | pj_serial | 1 | 7 | 7.98 | 10.68 | 0.07 | 0.75 [0.74, 0.81] | 14.07 | 10.59 | 0.08 | 1.32 [1.28, 1.39] | 3.40 [2.95, 4.15] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-log-topk | m | none | pj_j4 | 4 | 7 | 7.98 | 5.70 | 0.15 | 1.40 [1.40, 1.44] | 14.07 | 10.74 | 0.37 | 1.32 [1.27, 1.42] | 3.59 [2.89, 3.97] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | pj_default | 4 | 7 | 7.98 | 5.67 | 0.11 | 1.40 [1.38, 1.44] | 14.07 | 10.30 | 0.55 | 1.39 [1.30, 1.46] | 3.92 [3.22, 4.30] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | shell | — | 7 | 1.28 | 1.28 | 0.08 | 1.00 [1.00, 1.00] | 3.82 | 3.82 | 0.35 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | s | none | pj_serial | 1 | 7 | 1.28 | 0.94 | 0.01 | 1.39 [1.35, 1.44] | 3.82 | 0.89 | 0.01 | 4.15 [3.92, 4.45] | 2.93 [2.59, 3.13] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | pj_j4 | 4 | 7 | 1.28 | 0.93 | 0.02 | 1.43 [1.28, 1.50] | 3.82 | 0.88 | 0.02 | 4.36 [3.83, 4.52] | 2.97 [2.56, 3.13] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | pj_default | 4 | 7 | 1.28 | 0.96 | 0.02 | 1.39 [1.26, 1.44] | 3.82 | 0.90 | 0.03 | 4.00 [3.73, 4.74] | 2.87 [2.54, 3.18] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | shell | — | 7 | 0.92 | 0.92 | 0.02 | 1.00 [1.00, 1.00] | 2.72 | 2.72 | 0.10 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | xs | none | pj_serial | 1 | 7 | 0.92 | 0.30 | 0.01 | 3.18 [2.96, 3.21] | 2.72 | 0.26 | 0.01 | 11.05 [10.16, 11.47] | 2.45 [2.35, 2.73] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | pj_j4 | 4 | 7 | 0.92 | 0.31 | 0.02 | 2.93 [2.81, 3.34] | 2.72 | 0.27 | 0.02 | 10.45 [9.76, 11.75] | 2.48 [2.35, 2.67] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | pj_default | 4 | 7 | 0.92 | 0.32 | 0.02 | 2.94 [2.57, 3.37] | 2.72 | 0.27 | 0.01 | 9.89 [9.07, 11.21] | 2.44 [2.32, 2.73] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | l | none | shell | — | 7 | 32.71 | 32.71 | 0.37 | 1.00 [1.00, 1.00] | 45.71 | 45.71 | 1.19 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | l | none | pj_serial | 1 | 7 | 32.71 | 68.16 | 0.44 | 0.48 [0.47, 0.48] | 45.71 | 68.05 | 0.40 | 0.68 [0.65, 0.68] | -22.57 [-24.31, -21.76] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | l | none | pj_j4 | 4 | 7 | 32.71 | 45.29 | 0.30 | 0.71 [0.71, 0.74] | 45.71 | 93.96 | 0.98 | 0.48 [0.48, 0.49] | -48.29 [-49.57, -47.19] | Tier 1; enabled; opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | l | none | pj_default | 4 | 7 | 32.71 | 45.16 | 0.11 | 0.73 [0.71, 0.74] | 45.71 | 93.85 | 0.21 | 0.49 [0.47, 0.50] | -48.15 [-49.49, -46.31] | Tier 1; enabled; opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | m | none | shell | — | 7 | 8.79 | 8.79 | 0.14 | 1.00 [1.00, 1.00] | 12.55 | 12.55 | 0.18 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | m | none | pj_serial | 1 | 7 | 8.79 | 17.08 | 0.15 | 0.52 [0.51, 0.53] | 12.55 | 16.99 | 0.16 | 0.75 [0.73, 0.78] | -4.29 [-4.67, -3.81] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | m | none | pj_j4 | 4 | 7 | 8.79 | 11.70 | 0.23 | 0.78 [0.73, 0.78] | 12.55 | 22.47 | 0.76 | 0.56 [0.54, 0.59] | -9.67 [-10.75, -9.17] | Tier 1; enabled; opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | m | none | pj_default | 4 | 7 | 8.79 | 11.45 | 0.11 | 0.77 [0.77, 0.79] | 12.55 | 22.26 | 0.50 | 0.57 [0.56, 0.59] | -9.39 [-9.91, -8.56] | Tier 1; enabled; opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | s | none | shell | — | 7 | 1.11 | 1.11 | 0.05 | 1.00 [1.00, 1.00] | 1.75 | 1.75 | 0.05 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | s | none | pj_serial | 1 | 7 | 1.11 | 1.37 | 0.01 | 0.80 [0.77, 0.86] | 1.75 | 1.33 | 0.01 | 1.36 [1.30, 1.46] | 0.47 [0.40, 0.59] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | s | none | pj_j4 | 4 | 7 | 1.11 | 1.35 | 0.01 | 0.80 [0.78, 0.89] | 1.75 | 1.30 | 0.01 | 1.34 [1.32, 1.52] | 0.45 [0.42, 0.65] | Tier 1; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | s | none | pj_default | 4 | 7 | 1.11 | 1.36 | 0.03 | 0.78 [0.76, 0.88] | 1.75 | 1.30 | 0.02 | 1.32 [1.28, 1.47] | 0.43 [0.38, 0.60] | Tier 1; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | xs | none | shell | — | 7 | 0.57 | 0.57 | 0.03 | 1.00 [1.00, 1.00] | 0.93 | 0.93 | 0.04 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | xs | none | pj_serial | 1 | 7 | 0.57 | 0.30 | 0.01 | 1.83 [1.70, 2.02] | 0.93 | 0.26 | 0.01 | 3.78 [3.30, 3.84] | 0.69 [0.63, 0.74] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | pj_j4 | 4 | 7 | 0.57 | 0.29 | 0.01 | 2.00 [1.80, 2.04] | 0.93 | 0.25 | 0.01 | 3.86 [3.48, 4.13] | 0.70 [0.64, 0.77] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | pj_default | 4 | 7 | 0.57 | 0.30 | 0.01 | 1.81 [1.75, 2.15] | 0.93 | 0.25 | 0.01 | 3.65 [3.46, 4.10] | 0.69 [0.64, 0.73] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |

#### Analysis & Aggregation (`analysis_aggregation`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| analysis-distinct | l | none | shell | — | 7 | 28.70 | 28.70 | 0.29 | 1.00 [1.00, 1.00] | 43.69 | 43.69 | 1.03 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | l | none | pj_serial | 1 | 7 | 28.70 | 40.19 | 0.81 | 0.71 [0.70, 0.77] | 43.69 | 40.09 | 0.82 | 1.10 [1.05, 1.21] | 3.92 [2.09, 8.14] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| analysis-distinct | l | none | pj_j4 | 4 | 7 | 28.70 | 19.93 | 0.17 | 1.46 [1.41, 1.52] | 43.69 | 45.94 | 0.19 | 0.96 [0.93, 1.02] | -1.77 [-3.09, 0.83] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | l | none | pj_default | 4 | 7 | 28.70 | 20.04 | 0.29 | 1.45 [1.42, 1.47] | 43.69 | 45.94 | 0.60 | 0.96 [0.95, 1.02] | -1.95 [-2.44, 1.02] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | shell | — | 7 | 7.84 | 7.84 | 0.15 | 1.00 [1.00, 1.00] | 13.36 | 13.36 | 0.70 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | m | none | pj_serial | 1 | 7 | 7.84 | 10.37 | 0.15 | 0.76 [0.72, 0.77] | 13.36 | 10.29 | 0.15 | 1.31 [1.19, 1.32] | 3.16 [1.99, 3.23] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| analysis-distinct | m | none | pj_j4 | 4 | 7 | 7.84 | 5.59 | 0.08 | 1.40 [1.34, 1.43] | 13.36 | 10.37 | 0.66 | 1.29 [1.20, 1.29] | 2.79 [2.39, 3.02] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | pj_default | 4 | 7 | 7.84 | 5.48 | 0.08 | 1.41 [1.37, 1.45] | 13.36 | 10.75 | 0.38 | 1.24 [1.20, 1.32] | 2.56 [2.00, 3.06] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | shell | — | 7 | 1.23 | 1.23 | 0.06 | 1.00 [1.00, 1.00] | 2.85 | 2.85 | 0.11 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | s | none | pj_serial | 1 | 7 | 1.23 | 0.89 | 0.01 | 1.38 [1.25, 1.46] | 2.85 | 0.84 | 0.01 | 3.21 [3.01, 3.40] | 1.97 [1.71, 2.03] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | pj_j4 | 4 | 7 | 1.23 | 0.91 | 0.03 | 1.35 [1.25, 1.40] | 2.85 | 0.87 | 0.03 | 3.25 [2.95, 3.26] | 1.97 [1.69, 2.01] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | pj_default | 4 | 7 | 1.23 | 0.90 | 0.01 | 1.38 [1.27, 1.40] | 2.85 | 0.86 | 0.01 | 3.24 [3.09, 3.36] | 1.98 [1.73, 2.02] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | shell | — | 7 | 0.78 | 0.78 | 0.03 | 1.00 [1.00, 1.00] | 1.85 | 1.85 | 0.09 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | xs | none | pj_serial | 1 | 7 | 0.78 | 0.30 | 0.02 | 2.69 [2.47, 2.82] | 1.85 | 0.26 | 0.02 | 7.03 [6.86, 7.69] | 1.59 [1.55, 1.72] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | pj_j4 | 4 | 7 | 0.78 | 0.31 | 0.01 | 2.72 [2.29, 2.98] | 1.85 | 0.27 | 0.01 | 7.03 [6.71, 8.27] | 1.58 [1.51, 1.74] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | pj_default | 4 | 7 | 0.78 | 0.31 | 0.01 | 2.48 [2.44, 2.66] | 1.85 | 0.27 | 0.01 | 7.20 [6.61, 7.35] | 1.57 [1.53, 1.70] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | shell | — | 7 | 569.73 | 569.73 | 0.93 | 1.00 [1.00, 1.00] | 653.73 | 653.73 | 1.23 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | l | none | pj_serial | 1 | 7 | 569.73 | 473.20 | 2.98 | 1.21 [1.18, 1.21] | 653.73 | 473.07 | 3.03 | 1.38 [1.36, 1.39] | 181.75 [171.62, 185.16] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | pj_j4 | 4 | 7 | 569.73 | 480.69 | 4.95 | 1.18 [1.15, 1.20] | 653.73 | 480.52 | 4.95 | 1.35 [1.32, 1.38] | 168.74 [159.92, 179.32] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | pj_default | 4 | 7 | 569.73 | 479.01 | 3.31 | 1.19 [1.18, 1.19] | 653.73 | 478.84 | 3.28 | 1.36 [1.35, 1.37] | 173.00 [170.80, 177.10] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | shell | — | 7 | 144.98 | 144.98 | 0.32 | 1.00 [1.00, 1.00] | 165.09 | 165.09 | 0.43 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | m | none | pj_serial | 1 | 7 | 144.98 | 116.53 | 0.15 | 1.24 [1.24, 1.25] | 165.09 | 116.42 | 0.15 | 1.42 [1.41, 1.43] | 48.55 [48.09, 50.36] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | pj_j4 | 4 | 7 | 144.98 | 118.03 | 0.55 | 1.23 [1.22, 1.23] | 165.09 | 117.90 | 0.57 | 1.40 [1.39, 1.40] | 47.31 [46.48, 47.68] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | pj_default | 4 | 7 | 144.98 | 117.73 | 0.59 | 1.23 [1.21, 1.24] | 165.09 | 117.61 | 0.59 | 1.40 [1.39, 1.41] | 47.34 [46.06, 47.84] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | shell | — | 7 | 10.05 | 10.05 | 0.06 | 1.00 [1.00, 1.00] | 12.28 | 12.28 | 0.11 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | s | none | pj_serial | 1 | 7 | 10.05 | 7.38 | 0.08 | 1.37 [1.33, 1.38] | 12.28 | 7.32 | 0.07 | 1.66 [1.66, 1.72] | 4.92 [4.73, 5.17] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | pj_j4 | 4 | 7 | 10.05 | 7.50 | 0.11 | 1.35 [1.31, 1.39] | 12.28 | 7.45 | 0.10 | 1.69 [1.59, 1.71] | 5.08 [4.45, 5.13] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | pj_default | 4 | 7 | 10.05 | 7.42 | 0.07 | 1.36 [1.34, 1.38] | 12.28 | 7.36 | 0.07 | 1.66 [1.66, 1.69] | 4.92 [4.74, 5.04] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | shell | — | 7 | 1.10 | 1.10 | 0.04 | 1.00 [1.00, 1.00] | 1.92 | 1.92 | 0.10 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | xs | none | pj_serial | 1 | 7 | 1.10 | 0.40 | 0.02 | 2.69 [2.66, 2.82] | 1.92 | 0.36 | 0.01 | 5.28 [5.18, 5.40] | 1.51 [1.48, 1.69] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | pj_j4 | 4 | 7 | 1.10 | 0.40 | 0.02 | 2.83 [2.78, 2.90] | 1.92 | 0.35 | 0.02 | 5.62 [5.55, 5.65] | 1.57 [1.50, 1.70] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | pj_default | 4 | 7 | 1.10 | 0.41 | 0.01 | 2.70 [2.54, 2.83] | 1.92 | 0.37 | 0.01 | 5.14 [4.99, 5.40] | 1.55 [1.46, 1.67] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | shell | — | 7 | 574.73 | 574.73 | 1.39 | 1.00 [1.00, 1.00] | 661.36 | 661.36 | 0.98 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | l | none | pj_serial | 1 | 7 | 574.73 | 482.50 | 0.76 | 1.19 [1.16, 1.20] | 661.36 | 482.27 | 0.69 | 1.37 [1.33, 1.38] | 180.23 [162.58, 182.17] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | pj_j4 | 4 | 7 | 574.73 | 496.80 | 4.34 | 1.16 [1.14, 1.17] | 661.36 | 496.65 | 4.31 | 1.33 [1.31, 1.35] | 164.32 [156.09, 173.22] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | pj_default | 4 | 7 | 574.73 | 499.51 | 1.60 | 1.15 [1.14, 1.16] | 661.36 | 499.38 | 1.63 | 1.33 [1.32, 1.33] | 162.96 [160.07, 164.62] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | shell | — | 7 | 145.52 | 145.52 | 0.30 | 1.00 [1.00, 1.00] | 166.54 | 166.54 | 0.57 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | m | none | pj_serial | 1 | 7 | 145.52 | 122.11 | 1.42 | 1.19 [1.18, 1.21] | 166.54 | 122.00 | 1.41 | 1.37 [1.35, 1.39] | 45.58 [43.35, 46.69] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | pj_j4 | 4 | 7 | 145.52 | 121.87 | 0.84 | 1.20 [1.18, 1.20] | 166.54 | 121.74 | 0.83 | 1.37 [1.36, 1.38] | 45.22 [44.01, 45.55] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | pj_default | 4 | 7 | 145.52 | 121.66 | 0.50 | 1.20 [1.19, 1.20] | 166.54 | 121.50 | 0.46 | 1.37 [1.37, 1.38] | 45.32 [44.46, 45.78] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | shell | — | 7 | 10.42 | 10.42 | 0.06 | 1.00 [1.00, 1.00] | 13.75 | 13.75 | 0.14 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | s | none | pj_serial | 1 | 7 | 10.42 | 8.05 | 0.10 | 1.30 [1.27, 1.31] | 13.75 | 7.97 | 0.09 | 1.72 [1.67, 1.78] | 5.72 [5.50, 6.18] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | pj_j4 | 4 | 7 | 10.42 | 8.08 | 0.07 | 1.29 [1.26, 1.30] | 13.75 | 7.96 | 0.09 | 1.72 [1.70, 1.79] | 5.70 [5.58, 6.06] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | pj_default | 4 | 7 | 10.42 | 7.99 | 0.13 | 1.31 [1.29, 1.32] | 13.75 | 7.93 | 0.14 | 1.75 [1.72, 1.77] | 5.84 [5.74, 6.15] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | shell | — | 7 | 1.19 | 1.19 | 0.01 | 1.00 [1.00, 1.00] | 2.86 | 2.86 | 0.10 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | xs | none | pj_serial | 1 | 7 | 1.19 | 0.40 | 0.02 | 2.98 [2.62, 3.08] | 2.86 | 0.36 | 0.01 | 7.78 [7.54, 8.01] | 2.48 [2.38, 2.58] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | pj_j4 | 4 | 7 | 1.19 | 0.40 | 0.01 | 2.94 [2.78, 2.97] | 2.86 | 0.36 | 0.01 | 8.23 [7.62, 8.39] | 2.51 [2.40, 2.60] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | pj_default | 4 | 7 | 1.19 | 0.41 | 0.02 | 2.82 [2.77, 3.01] | 2.86 | 0.37 | 0.02 | 7.58 [7.49, 8.05] | 2.50 [2.37, 2.57] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | shell | — | 7 | 19.15 | 19.15 | 0.93 | 1.00 [1.00, 1.00] | 23.87 | 23.87 | 0.65 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | l | none | pj_serial | 1 | 7 | 19.15 | 9.60 | 0.32 | 2.00 [1.91, 2.11] | 23.87 | 9.51 | 0.31 | 2.47 [2.34, 2.66] | 14.40 [12.80, 14.88] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | pj_j4 | 4 | 7 | 19.15 | 9.12 | 0.14 | 2.10 [1.92, 2.24] | 23.87 | 9.04 | 0.15 | 2.64 [2.36, 2.76] | 14.83 [12.87, 15.63] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | pj_default | 4 | 7 | 19.15 | 9.17 | 0.21 | 2.11 [2.00, 2.19] | 23.87 | 9.10 | 0.21 | 2.63 [2.51, 2.73] | 14.84 [13.44, 15.55] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | shell | — | 7 | 7.51 | 7.51 | 0.26 | 1.00 [1.00, 1.00] | 9.61 | 9.61 | 0.40 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | m | none | pj_serial | 1 | 7 | 7.51 | 3.28 | 0.01 | 2.29 [2.25, 2.58] | 9.61 | 3.22 | 0.01 | 2.98 [2.85, 3.27] | 6.39 [5.99, 7.06] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | pj_j4 | 4 | 7 | 7.51 | 3.23 | 0.14 | 2.41 [2.17, 2.52] | 9.61 | 3.18 | 0.15 | 3.09 [2.84, 3.26] | 6.37 [6.03, 7.39] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | pj_default | 4 | 7 | 7.51 | 3.09 | 0.13 | 2.52 [2.41, 2.54] | 9.61 | 3.04 | 0.12 | 3.22 [3.05, 3.27] | 6.58 [6.19, 7.18] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | shell | — | 7 | 0.95 | 0.95 | 0.03 | 1.00 [1.00, 1.00] | 1.15 | 1.15 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | s | none | pj_serial | 1 | 7 | 0.95 | 0.44 | 0.02 | 2.08 [1.97, 2.32] | 1.15 | 0.40 | 0.02 | 2.94 [2.79, 3.11] | 0.77 [0.75, 0.81] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | pj_j4 | 4 | 7 | 0.95 | 0.43 | 0.01 | 2.15 [1.98, 2.29] | 1.15 | 0.39 | 0.01 | 2.99 [2.88, 3.25] | 0.76 [0.74, 0.83] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | pj_default | 4 | 7 | 0.95 | 0.46 | 0.02 | 1.87 [1.86, 2.19] | 1.15 | 0.42 | 0.02 | 2.70 [2.60, 3.10] | 0.71 [0.71, 0.82] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | shell | — | 7 | 0.49 | 0.49 | 0.02 | 1.00 [1.00, 1.00] | 0.64 | 0.64 | 0.01 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | xs | none | pj_serial | 1 | 7 | 0.49 | 0.28 | 0.00 | 1.78 [1.71, 1.92] | 0.64 | 0.23 | 0.01 | 2.80 [2.70, 3.10] | 0.41 [0.40, 0.46] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | pj_j4 | 4 | 7 | 0.49 | 0.27 | 0.00 | 1.84 [1.77, 1.94] | 0.64 | 0.22 | 0.00 | 2.88 [2.77, 3.10] | 0.41 [0.40, 0.46] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | pj_default | 4 | 7 | 0.49 | 0.27 | 0.01 | 1.84 [1.68, 1.87] | 0.64 | 0.23 | 0.01 | 2.90 [2.62, 2.97] | 0.42 [0.39, 0.45] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | shell | — | 7 | 83.43 | 83.43 | 0.89 | 1.00 [1.00, 1.00] | 110.03 | 110.03 | 0.97 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | l | warm | pj_serial | 1 | 7 | 83.43 | 25.63 | 0.28 | 3.25 [3.20, 3.33] | 110.03 | 25.54 | 0.28 | 4.29 [4.26, 4.40] | 84.39 [83.69, 86.51] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | pj_j4 | 4 | 7 | 83.43 | 25.41 | 0.13 | 3.26 [3.25, 3.32] | 110.03 | 25.32 | 0.15 | 4.33 [4.30, 4.40] | 84.85 [83.62, 86.07] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | pj_default | 4 | 7 | 83.43 | 25.40 | 0.28 | 3.28 [3.24, 3.36] | 110.03 | 25.32 | 0.28 | 4.34 [4.28, 4.45] | 84.79 [83.07, 86.36] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | shell | — | 7 | 81.66 | 81.66 | 0.15 | 1.00 [1.00, 1.00] | 108.93 | 108.93 | 0.52 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | l | cold | pj_serial | 1 | 7 | 81.66 | 27.26 | 0.64 | 3.00 [2.97, 3.07] | 108.93 | 26.29 | 0.20 | 4.16 [4.10, 4.18] | 82.59 [82.17, 84.50] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | pj_j4 | 4 | 7 | 81.66 | 26.54 | 0.03 | 3.08 [3.00, 3.15] | 108.93 | 25.93 | 0.12 | 4.21 [4.12, 4.29] | 83.15 [82.50, 84.70] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | pj_default | 4 | 7 | 81.66 | 26.69 | 0.34 | 3.03 [3.02, 3.14] | 108.93 | 25.97 | 0.39 | 4.14 [4.11, 4.30] | 82.75 [82.16, 85.00] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | shell | — | 7 | 23.47 | 23.47 | 0.25 | 1.00 [1.00, 1.00] | 31.15 | 31.15 | 0.26 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | m | warm | pj_serial | 1 | 7 | 23.47 | 7.06 | 0.10 | 3.41 [3.28, 3.48] | 31.15 | 6.96 | 0.11 | 4.57 [4.43, 4.67] | 24.35 [23.88, 24.45] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | pj_j4 | 4 | 7 | 23.47 | 6.91 | 0.07 | 3.36 [3.35, 3.55] | 31.15 | 6.83 | 0.08 | 4.53 [4.49, 4.79] | 24.39 [23.82, 24.92] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | pj_default | 4 | 7 | 23.47 | 6.91 | 0.09 | 3.39 [3.35, 3.45] | 31.15 | 6.82 | 0.07 | 4.58 [4.49, 4.62] | 24.47 [23.78, 24.59] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | shell | — | 7 | 23.05 | 23.05 | 0.47 | 1.00 [1.00, 1.00] | 29.52 | 29.52 | 0.86 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | m | cold | pj_serial | 1 | 7 | 23.05 | 7.63 | 0.06 | 2.91 [2.78, 3.04] | 29.52 | 7.13 | 0.18 | 4.02 [4.01, 4.25] | 22.57 [21.53, 22.86] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | pj_j4 | 4 | 7 | 23.05 | 7.64 | 0.03 | 3.01 [2.95, 3.08] | 29.52 | 7.02 | 0.14 | 4.20 [4.09, 4.34] | 22.49 [21.78, 23.42] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | pj_default | 4 | 7 | 23.05 | 7.46 | 0.21 | 3.04 [3.01, 3.09] | 29.52 | 6.88 | 0.18 | 4.24 [4.22, 4.29] | 22.64 [21.89, 23.26] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | shell | — | 7 | 2.01 | 2.01 | 0.09 | 1.00 [1.00, 1.00] | 2.58 | 2.58 | 0.15 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | s | warm | pj_serial | 1 | 7 | 2.01 | 0.72 | 0.01 | 2.78 [2.62, 2.99] | 2.58 | 0.68 | 0.01 | 3.81 [3.56, 4.04] | 1.93 [1.80, 2.08] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | pj_j4 | 4 | 7 | 2.01 | 0.72 | 0.01 | 2.94 [2.64, 2.95] | 2.58 | 0.67 | 0.02 | 4.01 [3.59, 4.14] | 1.93 [1.77, 2.11] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | pj_default | 4 | 7 | 2.01 | 0.72 | 0.03 | 2.76 [2.60, 3.03] | 2.58 | 0.67 | 0.03 | 3.74 [3.53, 4.25] | 1.93 [1.76, 2.12] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | shell | — | 7 | 2.15 | 2.15 | 0.16 | 1.00 [1.00, 1.00] | 2.74 | 2.74 | 0.23 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | s | cold | pj_serial | 1 | 7 | 2.15 | 1.36 | 0.07 | 1.59 [1.37, 1.85] | 2.74 | 0.89 | 0.01 | 3.04 [2.85, 3.64] | 1.84 [1.63, 2.29] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | pj_j4 | 4 | 7 | 2.15 | 1.35 | 0.07 | 1.67 [1.47, 1.76] | 2.74 | 0.88 | 0.02 | 3.10 [2.95, 3.56] | 1.85 [1.68, 2.27] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | pj_default | 4 | 7 | 2.15 | 1.36 | 0.06 | 1.66 [1.61, 1.84] | 2.74 | 0.87 | 0.01 | 3.04 [2.95, 3.66] | 1.84 [1.73, 2.31] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | shell | — | 7 | 0.70 | 0.70 | 0.02 | 1.00 [1.00, 1.00] | 0.85 | 0.85 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | xs | warm | pj_serial | 1 | 7 | 0.70 | 0.35 | 0.02 | 2.04 [1.94, 2.29] | 0.85 | 0.29 | 0.02 | 2.82 [2.76, 3.16] | 0.56 [0.53, 0.59] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | pj_j4 | 4 | 7 | 0.70 | 0.33 | 0.00 | 2.12 [2.05, 2.22] | 0.85 | 0.29 | 0.01 | 3.02 [2.79, 3.05] | 0.57 [0.52, 0.59] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | pj_default | 4 | 7 | 0.70 | 0.35 | 0.01 | 2.00 [1.97, 2.01] | 0.85 | 0.31 | 0.02 | 2.75 [2.64, 2.94] | 0.55 [0.53, 0.56] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | cold | shell | — | 7 | 0.88 | 0.88 | 0.05 | 1.00 [1.00, 1.00] | 1.05 | 1.05 | 0.06 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | xs | cold | pj_serial | 1 | 7 | 0.88 | 1.12 | 0.07 | 0.78 [0.73, 0.86] | 1.05 | 0.54 | 0.06 | 1.94 [1.89, 2.01] | 0.52 [0.48, 0.56] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| analysis-sum | xs | cold | pj_j4 | 4 | 7 | 0.88 | 1.29 | 0.16 | 0.77 [0.52, 0.77] | 1.05 | 0.50 | 0.02 | 1.86 [1.66, 2.20] | 0.47 [0.41, 0.57] | Tier 2; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| analysis-sum | xs | cold | pj_default | 4 | 7 | 0.88 | 1.16 | 0.10 | 0.76 [0.62, 0.85] | 1.05 | 0.58 | 0.08 | 1.81 [1.73, 1.96] | 0.49 [0.45, 0.50] | Tier 2; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| analysis-wordcount | l | none | shell | — | 7 | 95.27 | 95.27 | 0.28 | 1.00 [1.00, 1.00] | 136.47 | 136.47 | 0.57 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | l | none | pj_serial | 1 | 7 | 95.27 | 56.91 | 0.43 | 1.67 [1.62, 1.69] | 136.47 | 56.80 | 0.43 | 2.40 [2.34, 2.45] | 79.67 [78.75, 81.62] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | l | none | pj_j4 | 4 | 7 | 95.27 | 40.55 | 1.01 | 2.35 [2.30, 2.40] | 136.47 | 66.68 | 1.10 | 2.07 [2.01, 2.09] | 70.88 [69.60, 71.36] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | l | none | pj_default | 4 | 7 | 95.27 | 40.71 | 0.12 | 2.33 [2.32, 2.35] | 136.47 | 66.93 | 1.36 | 2.04 [2.01, 2.07] | 69.72 [68.97, 70.47] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | shell | — | 7 | 25.28 | 25.28 | 0.14 | 1.00 [1.00, 1.00] | 36.97 | 36.97 | 0.78 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | m | none | pj_serial | 1 | 7 | 25.28 | 19.01 | 0.79 | 1.36 [1.28, 1.42] | 36.97 | 18.90 | 0.80 | 2.01 [1.84, 2.08] | 19.10 [16.50, 19.15] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | pj_j4 | 4 | 7 | 25.28 | 12.32 | 0.19 | 2.09 [1.99, 2.11] | 36.97 | 20.64 | 1.07 | 1.84 [1.76, 1.94] | 17.19 [15.73, 17.88] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | pj_default | 4 | 7 | 25.28 | 12.07 | 0.25 | 2.09 [1.99, 2.14] | 36.97 | 20.15 | 0.39 | 1.87 [1.78, 1.94] | 17.59 [15.95, 18.36] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | shell | — | 7 | 2.48 | 2.48 | 0.07 | 1.00 [1.00, 1.00] | 4.72 | 4.72 | 0.22 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | s | none | pj_serial | 1 | 7 | 2.48 | 1.31 | 0.02 | 1.88 [1.86, 2.04] | 4.72 | 1.26 | 0.01 | 3.64 [3.60, 3.88] | 3.46 [3.15, 3.65] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | pj_j4 | 4 | 7 | 2.48 | 1.32 | 0.02 | 1.86 [1.80, 2.01] | 4.72 | 1.26 | 0.03 | 3.72 [3.51, 3.86] | 3.45 [3.22, 3.66] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | pj_default | 4 | 7 | 2.48 | 1.33 | 0.07 | 1.92 [1.82, 2.02] | 4.72 | 1.25 | 0.04 | 3.62 [3.55, 3.96] | 3.44 [3.19, 3.57] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | shell | — | 7 | 0.96 | 0.96 | 0.04 | 1.00 [1.00, 1.00] | 2.60 | 2.60 | 0.10 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | xs | none | pj_serial | 1 | 7 | 0.96 | 0.31 | 0.03 | 3.03 [2.77, 3.16] | 2.60 | 0.26 | 0.02 | 10.00 [8.66, 10.20] | 2.34 [2.15, 2.63] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | pj_j4 | 4 | 7 | 0.96 | 0.29 | 0.01 | 3.25 [3.05, 3.38] | 2.60 | 0.25 | 0.01 | 10.10 [9.74, 10.61] | 2.35 [2.25, 2.63] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | pj_default | 4 | 7 | 0.96 | 0.31 | 0.02 | 3.04 [2.80, 3.45] | 2.60 | 0.27 | 0.01 | 9.60 [8.69, 10.91] | 2.33 [2.24, 2.65] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |

### Darwin arm64 (local) (`local-darwin-arm64`)

#### Search & Extraction (`search_extraction`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| search-log-count | l | none | shell | — | 7 | 111.64 | 111.64 | 1.00 | 1.00 [1.00, 1.00] | 123.03 | 123.03 | 2.68 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | l | none | pj_serial | 1 | 7 | 111.64 | 27.07 | 0.24 | 4.13 [4.05, 5.50] | 123.03 | 26.14 | 0.18 | 4.72 [4.57, 6.12] | 96.98 [94.76, 125.84] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | l | none | pj_j4 | 4 | 7 | 111.64 | 16.07 | 0.26 | 7.12 [6.73, 8.62] | 123.03 | 30.80 | 0.23 | 4.05 [3.93, 4.85] | 92.23 [90.97, 119.40] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | l | none | pj_default | 16 | 7 | 111.64 | 12.96 | 0.17 | 8.61 [8.53, 11.02] | 123.03 | 34.51 | 0.26 | 3.59 [3.50, 4.37] | 87.83 [87.19, 116.00] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | shell | — | 7 | 43.81 | 43.81 | 1.07 | 1.00 [1.00, 1.00] | 47.48 | 47.48 | 1.38 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | m | none | pj_serial | 1 | 7 | 43.81 | 9.19 | 0.39 | 4.76 [4.46, 5.53] | 47.48 | 8.32 | 0.40 | 5.61 [5.31, 6.62] | 38.67 [37.82, 41.53] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | pj_j4 | 4 | 7 | 43.81 | 6.49 | 0.33 | 6.79 [6.61, 7.64] | 47.48 | 10.16 | 0.22 | 4.68 [4.59, 5.12] | 37.10 [36.64, 39.36] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | pj_default | 16 | 7 | 43.81 | 6.11 | 0.25 | 7.68 [7.10, 8.24] | 47.48 | 11.95 | 0.35 | 3.98 [3.89, 4.19] | 35.18 [35.01, 37.25] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | shell | — | 7 | 7.01 | 7.01 | 0.09 | 1.00 [1.00, 1.00] | 7.72 | 7.72 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | s | none | pj_serial | 1 | 7 | 7.01 | 2.42 | 0.15 | 2.90 [2.75, 3.06] | 7.72 | 1.79 | 0.07 | 4.20 [4.09, 4.40] | 5.82 [5.76, 5.95] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | pj_j4 | 4 | 7 | 7.01 | 2.25 | 0.07 | 3.15 [2.87, 3.26] | 7.72 | 1.68 | 0.07 | 4.59 [4.39, 4.69] | 6.05 [5.87, 6.14] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | pj_default | 16 | 7 | 7.01 | 2.34 | 0.03 | 2.95 [2.89, 3.09] | 7.72 | 1.76 | 0.03 | 4.38 [4.25, 4.61] | 5.96 [5.72, 6.12] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | shell | — | 7 | 5.23 | 5.23 | 0.16 | 1.00 [1.00, 1.00] | 5.61 | 5.61 | 0.22 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | xs | none | pj_serial | 1 | 7 | 5.23 | 1.92 | 0.04 | 2.72 [2.59, 2.92] | 5.61 | 1.34 | 0.03 | 4.19 [3.94, 4.58] | 4.35 [4.02, 4.79] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | pj_j4 | 4 | 7 | 5.23 | 1.87 | 0.04 | 2.80 [2.75, 2.86] | 5.61 | 1.30 | 0.03 | 4.33 [4.22, 4.72] | 4.31 [4.07, 4.83] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | pj_default | 16 | 7 | 5.23 | 1.86 | 0.04 | 2.79 [2.54, 2.93] | 5.61 | 1.27 | 0.04 | 4.29 [3.83, 4.88] | 4.19 [4.13, 4.87] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | shell | — | 7 | 326.62 | 326.62 | 2.30 | 1.00 [1.00, 1.00] | 409.96 | 409.96 | 3.91 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | l | none | pj_serial | 1 | 7 | 326.62 | 24.58 | 0.53 | 13.30 [12.66, 13.63] | 409.96 | 23.55 | 0.49 | 16.92 [16.56, 17.77] | 385.21 [374.91, 390.80] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | pj_j4 | 4 | 7 | 326.62 | 25.01 | 0.12 | 13.00 [12.68, 13.37] | 409.96 | 31.70 | 0.22 | 12.57 [12.44, 12.97] | 377.01 [366.76, 381.65] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | pj_default | 16 | 7 | 326.62 | 19.19 | 0.27 | 17.14 [16.68, 17.53] | 409.96 | 35.10 | 0.21 | 11.71 [11.46, 11.86] | 374.56 [363.69, 378.98] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | shell | — | 7 | 55.70 | 55.70 | 0.53 | 1.00 [1.00, 1.00] | 76.27 | 76.27 | 1.05 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | m | none | pj_serial | 1 | 7 | 55.70 | 7.80 | 0.38 | 7.22 [6.76, 7.51] | 76.27 | 6.94 | 0.28 | 11.16 [10.46, 11.46] | 69.61 [68.47, 70.84] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | pj_j4 | 4 | 7 | 55.70 | 6.21 | 0.24 | 8.89 [8.61, 9.53] | 76.27 | 9.01 | 0.22 | 8.42 [8.24, 8.61] | 67.27 [65.80, 68.53] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | pj_default | 16 | 7 | 55.70 | 6.06 | 0.20 | 9.25 [8.43, 9.57] | 76.27 | 11.35 | 1.17 | 6.72 [6.09, 7.66] | 64.92 [63.80, 67.34] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | shell | — | 7 | 8.19 | 8.19 | 0.35 | 1.00 [1.00, 1.00] | 9.92 | 9.92 | 0.47 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | s | none | pj_serial | 1 | 7 | 8.19 | 2.06 | 0.09 | 3.88 [3.75, 4.26] | 9.92 | 1.50 | 0.06 | 6.38 [6.20, 7.34] | 8.36 [8.02, 9.80] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | pj_j4 | 4 | 7 | 8.19 | 2.13 | 0.05 | 3.85 [3.65, 4.91] | 9.92 | 1.55 | 0.07 | 6.63 [5.98, 7.93] | 8.47 [7.99, 10.21] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | pj_default | 16 | 7 | 8.19 | 2.13 | 0.06 | 3.99 [3.75, 4.80] | 9.92 | 1.48 | 0.04 | 6.59 [6.08, 8.05] | 8.29 [8.09, 10.23] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | shell | — | 7 | 4.89 | 4.89 | 0.07 | 1.00 [1.00, 1.00] | 5.42 | 5.42 | 0.08 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | xs | none | pj_serial | 1 | 7 | 4.89 | 1.85 | 0.07 | 2.70 [2.54, 2.74] | 5.42 | 1.31 | 0.06 | 4.16 [4.11, 4.54] | 4.14 [4.11, 4.26] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | pj_j4 | 4 | 7 | 4.89 | 1.78 | 0.07 | 2.86 [2.70, 2.91] | 5.42 | 1.20 | 0.03 | 4.59 [4.33, 4.62] | 4.22 [4.17, 4.39] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | pj_default | 16 | 7 | 4.89 | 1.81 | 0.06 | 2.78 [2.62, 2.92] | 5.42 | 1.24 | 0.04 | 4.44 [4.31, 4.60] | 4.21 [4.15, 4.45] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | shell | — | 7 | 56.19 | 56.19 | 1.20 | 1.00 [1.00, 1.00] | 81.73 | 81.73 | 0.45 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | l | none | pj_serial | 1 | 7 | 56.19 | 43.33 | 0.46 | 1.28 [1.27, 1.33] | 81.73 | 42.38 | 0.51 | 1.93 [1.91, 1.96] | 39.05 [38.47, 40.06] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | pj_j4 | 4 | 7 | 56.19 | 24.70 | 0.75 | 2.23 [2.18, 2.45] | 81.73 | 50.71 | 1.20 | 1.61 [1.56, 1.68] | 31.09 [29.15, 33.23] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | pj_default | 16 | 7 | 56.19 | 18.98 | 0.40 | 2.92 [2.83, 3.17] | 81.73 | 55.41 | 0.95 | 1.48 [1.45, 1.51] | 26.35 [25.27, 27.88] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | shell | — | 7 | 18.14 | 18.14 | 0.60 | 1.00 [1.00, 1.00] | 29.21 | 29.21 | 1.16 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | m | none | pj_serial | 1 | 7 | 18.14 | 13.08 | 0.35 | 1.36 [1.32, 1.44] | 29.21 | 12.20 | 0.42 | 2.37 [2.27, 2.56] | 16.61 [15.54, 18.24] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | pj_j4 | 4 | 7 | 18.14 | 8.25 | 0.07 | 2.16 [2.13, 2.28] | 29.21 | 14.07 | 0.22 | 2.06 [2.01, 2.18] | 15.40 [13.95, 16.49] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | pj_default | 16 | 7 | 18.14 | 6.78 | 0.43 | 2.71 [2.52, 2.75] | 29.21 | 16.58 | 0.29 | 1.77 [1.70, 1.82] | 12.63 [11.83, 13.49] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | shell | — | 7 | 6.35 | 6.35 | 0.14 | 1.00 [1.00, 1.00] | 12.94 | 12.94 | 0.49 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | s | none | pj_serial | 1 | 7 | 6.35 | 2.45 | 0.14 | 2.51 [2.40, 2.65] | 12.94 | 1.91 | 0.10 | 6.63 [6.51, 7.03] | 11.14 [10.57, 11.52] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | pj_j4 | 4 | 7 | 6.35 | 2.46 | 0.08 | 2.56 [2.53, 2.74] | 12.94 | 1.90 | 0.05 | 6.94 [6.61, 7.24] | 11.10 [10.72, 11.62] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | pj_default | 16 | 7 | 6.35 | 2.33 | 0.05 | 2.73 [2.61, 2.77] | 12.94 | 1.82 | 0.04 | 7.19 [7.04, 7.32] | 11.16 [10.72, 11.65] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | shell | — | 7 | 6.19 | 6.19 | 0.13 | 1.00 [1.00, 1.00] | 11.90 | 11.90 | 0.33 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | xs | none | pj_serial | 1 | 7 | 6.19 | 1.75 | 0.05 | 3.64 [3.49, 3.77] | 11.90 | 1.25 | 0.05 | 9.31 [9.14, 9.95] | 10.70 [10.08, 10.97] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | pj_j4 | 4 | 7 | 6.19 | 1.67 | 0.04 | 3.63 [3.49, 3.75] | 11.90 | 1.23 | 0.05 | 9.60 [8.86, 10.13] | 10.66 [10.13, 11.01] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | pj_default | 16 | 7 | 6.19 | 1.67 | 0.06 | 3.68 [3.47, 4.04] | 11.90 | 1.18 | 0.01 | 10.08 [8.96, 10.59] | 10.72 [10.19, 11.07] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | l | none | shell | — | 7 | 182.38 | 182.38 | 2.63 | 1.00 [1.00, 1.00] | 196.59 | 196.59 | 2.89 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | l | none | pj_serial | 1 | 7 | 182.38 | 71.01 | 0.20 | 2.55 [2.54, 2.58] | 196.59 | 69.91 | 0.27 | 2.81 [2.76, 2.84] | 126.24 [123.16, 130.52] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | l | none | pj_j4 | 4 | 7 | 182.38 | 49.50 | 0.08 | 3.67 [3.63, 3.74] | 196.59 | 97.35 | 0.27 | 2.02 [1.98, 2.05] | 99.50 [95.95, 103.38] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | l | none | pj_default | 16 | 7 | 182.38 | 40.37 | 0.37 | 4.53 [4.45, 4.58] | 196.59 | 106.52 | 0.80 | 1.85 [1.82, 1.89] | 90.07 [86.97, 93.07] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | m | none | shell | — | 7 | 50.27 | 50.27 | 0.68 | 1.00 [1.00, 1.00] | 53.96 | 53.96 | 0.51 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | m | none | pj_serial | 1 | 7 | 50.27 | 19.43 | 0.12 | 2.59 [2.54, 2.66] | 53.96 | 18.43 | 0.09 | 2.93 [2.91, 3.02] | 35.53 [35.06, 37.82] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | m | none | pj_j4 | 4 | 7 | 50.27 | 14.28 | 0.04 | 3.54 [3.46, 3.69] | 53.96 | 25.61 | 0.07 | 2.10 [2.09, 2.23] | 28.23 [28.00, 31.38] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | m | none | pj_default | 16 | 7 | 50.27 | 11.70 | 0.30 | 4.36 [4.05, 4.50] | 53.96 | 29.02 | 0.40 | 1.88 [1.82, 1.95] | 25.04 [24.02, 27.57] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | s | none | shell | — | 7 | 8.95 | 8.95 | 0.16 | 1.00 [1.00, 1.00] | 9.52 | 9.52 | 0.22 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | s | none | pj_serial | 1 | 7 | 8.95 | 3.27 | 0.10 | 2.73 [2.61, 2.85] | 9.52 | 2.48 | 0.08 | 3.84 [3.71, 3.92] | 7.04 [6.84, 7.40] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | s | none | pj_j4 | 4 | 7 | 8.95 | 3.11 | 0.02 | 2.87 [2.75, 2.89] | 9.52 | 2.43 | 0.04 | 3.94 [3.79, 4.00] | 7.09 [6.81, 7.27] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | s | none | pj_default | 16 | 7 | 8.95 | 3.16 | 0.03 | 2.88 [2.73, 2.92] | 9.52 | 2.41 | 0.02 | 3.94 [3.80, 4.09] | 7.09 [6.80, 7.33] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | shell | — | 7 | 6.02 | 6.02 | 0.13 | 1.00 [1.00, 1.00] | 6.35 | 6.35 | 0.23 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | xs | none | pj_serial | 1 | 7 | 6.02 | 2.14 | 0.07 | 2.75 [2.60, 2.85] | 6.35 | 1.43 | 0.03 | 4.45 [4.30, 4.90] | 4.96 [4.55, 5.29] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | pj_j4 | 4 | 7 | 6.02 | 2.05 | 0.04 | 2.95 [2.81, 3.08] | 6.35 | 1.34 | 0.03 | 4.73 [4.46, 5.02] | 5.01 [4.58, 5.27] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | pj_default | 16 | 7 | 6.02 | 2.12 | 0.12 | 2.77 [2.63, 3.00] | 6.35 | 1.39 | 0.07 | 4.51 [4.26, 5.05] | 4.95 [4.55, 5.12] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |

#### Analysis & Aggregation (`analysis_aggregation`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| analysis-distinct | l | none | shell | — | 7 | 55.78 | 55.78 | 1.20 | 1.00 [1.00, 1.00] | 77.82 | 77.82 | 0.57 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | l | none | pj_serial | 1 | 7 | 55.78 | 44.47 | 0.62 | 1.26 [1.21, 1.35] | 77.82 | 43.44 | 0.63 | 1.79 [1.74, 1.91] | 34.38 [32.90, 39.17] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | l | none | pj_j4 | 4 | 7 | 55.78 | 24.94 | 0.09 | 2.27 [2.19, 2.35] | 77.82 | 50.77 | 0.54 | 1.55 [1.53, 1.61] | 27.28 [27.02, 31.21] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | l | none | pj_default | 16 | 7 | 55.78 | 19.03 | 0.14 | 2.95 [2.87, 3.04] | 77.82 | 55.98 | 0.25 | 1.39 [1.37, 1.45] | 21.88 [21.09, 25.52] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | shell | — | 7 | 17.35 | 17.35 | 0.46 | 1.00 [1.00, 1.00] | 25.05 | 25.05 | 0.86 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | m | none | pj_serial | 1 | 7 | 17.35 | 12.93 | 0.18 | 1.34 [1.31, 1.37] | 25.05 | 12.05 | 0.14 | 2.05 [1.97, 2.14] | 13.00 [11.73, 13.52] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | pj_j4 | 4 | 7 | 17.35 | 8.04 | 0.13 | 2.18 [2.09, 2.18] | 25.05 | 13.89 | 0.17 | 1.80 [1.72, 1.86] | 11.19 [10.13, 11.74] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | pj_default | 16 | 7 | 17.35 | 6.99 | 0.38 | 2.49 [2.47, 2.74] | 25.05 | 16.88 | 0.38 | 1.47 [1.46, 1.52] | 8.07 [7.53, 9.00] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | shell | — | 7 | 6.56 | 6.56 | 0.11 | 1.00 [1.00, 1.00] | 10.17 | 10.17 | 0.41 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | s | none | pj_serial | 1 | 7 | 6.56 | 2.77 | 0.04 | 2.37 [2.32, 2.39] | 10.17 | 2.07 | 0.04 | 4.78 [4.67, 4.99] | 8.03 [7.42, 8.32] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | pj_j4 | 4 | 7 | 6.56 | 2.80 | 0.08 | 2.28 [2.26, 2.41] | 10.17 | 2.06 | 0.06 | 4.74 [4.47, 5.14] | 8.03 [7.34, 8.35] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | pj_default | 16 | 7 | 6.56 | 2.77 | 0.02 | 2.39 [2.31, 2.42] | 10.17 | 2.02 | 0.02 | 5.03 [4.75, 5.06] | 8.15 [7.46, 8.35] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | shell | — | 7 | 6.00 | 6.00 | 0.18 | 1.00 [1.00, 1.00] | 8.97 | 8.97 | 0.03 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | xs | none | pj_serial | 1 | 7 | 6.00 | 2.02 | 0.06 | 3.06 [2.88, 3.12] | 8.97 | 1.34 | 0.04 | 6.85 [5.90, 6.99] | 7.64 [7.55, 7.73] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | pj_j4 | 4 | 7 | 6.00 | 1.98 | 0.08 | 3.08 [2.94, 3.17] | 8.97 | 1.31 | 0.04 | 6.84 [6.51, 7.06] | 7.67 [7.57, 7.86] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | pj_default | 16 | 7 | 6.00 | 1.94 | 0.04 | 3.08 [3.05, 3.10] | 8.97 | 1.30 | 0.03 | 6.90 [6.53, 7.18] | 7.65 [7.59, 7.85] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | shell | — | 7 | 515.27 | 515.27 | 3.46 | 1.00 [1.00, 1.00] | 536.81 | 536.81 | 3.57 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | l | none | pj_serial | 1 | 7 | 515.27 | 508.42 | 4.03 | 1.01 [1.00, 1.03] | 536.81 | 507.36 | 3.78 | 1.06 [1.05, 1.08] | 28.58 [25.32, 39.91] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | pj_j4 | 4 | 7 | 515.27 | 512.08 | 1.71 | 1.01 [1.01, 1.03] | 536.81 | 510.66 | 1.62 | 1.06 [1.05, 1.07] | 30.37 [26.15, 36.18] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | pj_default | 16 | 7 | 515.27 | 514.39 | 3.78 | 1.00 [1.00, 1.02] | 536.81 | 512.93 | 3.98 | 1.05 [1.04, 1.06] | 25.10 [22.86, 32.24] | Tier 1; enabled; opaque=0; boundaries=0 | inconclusive | — | — |
| analysis-jsonl-distinct | m | none | shell | — | 7 | 137.35 | 137.35 | 0.48 | 1.00 [1.00, 1.00] | 144.53 | 144.53 | 0.58 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | m | none | pj_serial | 1 | 7 | 137.35 | 132.14 | 0.33 | 1.04 [1.02, 1.07] | 144.53 | 130.96 | 0.35 | 1.10 [1.08, 1.13] | 13.09 [10.63, 17.18] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | pj_j4 | 4 | 7 | 137.35 | 133.68 | 0.52 | 1.03 [1.01, 1.05] | 144.53 | 132.58 | 0.55 | 1.09 [1.08, 1.12] | 12.31 [10.31, 15.30] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | pj_default | 16 | 7 | 137.35 | 133.10 | 1.87 | 1.04 [1.01, 1.06] | 144.53 | 131.97 | 1.92 | 1.11 [1.07, 1.13] | 14.07 [9.86, 16.73] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | shell | — | 7 | 14.35 | 14.35 | 0.12 | 1.00 [1.00, 1.00] | 16.51 | 16.51 | 0.13 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | s | none | pj_serial | 1 | 7 | 14.35 | 10.80 | 0.11 | 1.33 [1.31, 1.36] | 16.51 | 9.96 | 0.13 | 1.65 [1.59, 1.67] | 6.51 [6.08, 6.66] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | pj_j4 | 4 | 7 | 14.35 | 10.64 | 0.08 | 1.35 [1.34, 1.36] | 16.51 | 9.89 | 0.09 | 1.67 [1.64, 1.68] | 6.65 [6.36, 6.76] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | pj_default | 16 | 7 | 14.35 | 10.53 | 0.06 | 1.37 [1.34, 1.38] | 16.51 | 9.81 | 0.03 | 1.69 [1.67, 1.69] | 6.74 [6.55, 6.79] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | shell | — | 7 | 5.89 | 5.89 | 0.14 | 1.00 [1.00, 1.00] | 7.80 | 7.80 | 0.07 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | xs | none | pj_serial | 1 | 7 | 5.89 | 2.06 | 0.05 | 2.92 [2.82, 3.03] | 7.80 | 1.45 | 0.03 | 5.37 [5.29, 5.53] | 6.34 [6.25, 6.68] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | pj_j4 | 4 | 7 | 5.89 | 2.02 | 0.03 | 2.95 [2.84, 3.08] | 7.80 | 1.45 | 0.01 | 5.37 [5.32, 5.63] | 6.30 [6.28, 6.65] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | pj_default | 16 | 7 | 5.89 | 2.02 | 0.01 | 2.90 [2.84, 3.07] | 7.80 | 1.43 | 0.02 | 5.50 [5.39, 5.63] | 6.34 [6.30, 6.64] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | shell | — | 7 | 530.48 | 530.48 | 4.43 | 1.00 [1.00, 1.00] | 556.98 | 556.98 | 3.23 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | l | none | pj_serial | 1 | 7 | 530.48 | 506.41 | 1.73 | 1.05 [1.04, 1.05] | 556.98 | 505.22 | 1.65 | 1.10 [1.10, 1.11] | 51.93 [49.93, 53.50] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | pj_j4 | 4 | 7 | 530.48 | 509.33 | 7.82 | 1.05 [1.02, 1.06] | 556.98 | 508.06 | 7.88 | 1.11 [1.08, 1.12] | 53.47 [40.61, 59.84] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | pj_default | 16 | 7 | 530.48 | 509.21 | 1.04 | 1.04 [1.04, 1.06] | 556.98 | 507.38 | 1.60 | 1.10 [1.09, 1.12] | 49.68 [45.78, 60.22] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | shell | — | 7 | 140.56 | 140.56 | 2.64 | 1.00 [1.00, 1.00] | 151.83 | 151.83 | 3.13 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | m | none | pj_serial | 1 | 7 | 140.56 | 129.90 | 1.19 | 1.09 [1.05, 1.10] | 151.83 | 128.84 | 1.07 | 1.18 [1.14, 1.19] | 23.91 [18.60, 24.75] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | pj_j4 | 4 | 7 | 140.56 | 130.29 | 0.78 | 1.08 [1.06, 1.12] | 151.83 | 129.21 | 0.73 | 1.17 [1.15, 1.21] | 22.27 [19.49, 27.26] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | pj_default | 16 | 7 | 140.56 | 129.17 | 1.03 | 1.07 [1.06, 1.14] | 151.83 | 128.10 | 1.00 | 1.17 [1.15, 1.24] | 22.22 [19.45, 29.98] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | shell | — | 7 | 15.11 | 15.11 | 0.03 | 1.00 [1.00, 1.00] | 20.20 | 20.20 | 0.13 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | s | none | pj_serial | 1 | 7 | 15.11 | 10.66 | 0.12 | 1.41 [1.38, 1.43] | 20.20 | 9.88 | 0.08 | 2.05 [2.03, 2.07] | 10.28 [10.20, 10.61] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | pj_j4 | 4 | 7 | 15.11 | 10.74 | 0.06 | 1.41 [1.38, 1.42] | 20.20 | 9.92 | 0.06 | 2.04 [2.01, 2.07] | 10.24 [10.10, 10.61] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | pj_default | 16 | 7 | 15.11 | 10.70 | 0.08 | 1.42 [1.40, 1.43] | 20.20 | 9.84 | 0.09 | 2.05 [2.02, 2.12] | 10.28 [10.12, 10.84] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | shell | — | 7 | 6.63 | 6.63 | 0.11 | 1.00 [1.00, 1.00] | 11.40 | 11.40 | 0.35 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | xs | none | pj_serial | 1 | 7 | 6.63 | 2.25 | 0.06 | 2.90 [2.88, 2.99] | 11.40 | 1.54 | 0.02 | 7.54 [7.06, 7.60] | 9.65 [9.45, 10.21] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | pj_j4 | 4 | 7 | 6.63 | 2.14 | 0.03 | 3.09 [2.93, 3.13] | 11.40 | 1.46 | 0.03 | 7.65 [7.41, 8.06] | 9.95 [9.53, 10.30] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | pj_default | 16 | 7 | 6.63 | 2.17 | 0.04 | 2.96 [2.94, 3.12] | 11.40 | 1.50 | 0.01 | 7.60 [7.21, 8.10] | 9.90 [9.48, 10.30] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | shell | — | 7 | 43.85 | 43.85 | 0.13 | 1.00 [1.00, 1.00] | 49.14 | 49.14 | 0.08 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | l | none | pj_serial | 1 | 7 | 43.85 | 12.62 | 0.29 | 3.51 [3.36, 3.58] | 49.14 | 11.69 | 0.30 | 4.25 [4.07, 4.35] | 37.56 [36.91, 37.92] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | pj_j4 | 4 | 7 | 43.85 | 12.60 | 0.12 | 3.51 [3.46, 3.56] | 49.14 | 11.70 | 0.17 | 4.23 [4.15, 4.30] | 37.48 [37.29, 37.77] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | pj_default | 16 | 7 | 43.85 | 12.79 | 0.30 | 3.52 [3.34, 3.53] | 49.14 | 11.86 | 0.28 | 4.23 [4.02, 4.29] | 37.47 [36.64, 37.76] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | shell | — | 7 | 18.65 | 18.65 | 0.25 | 1.00 [1.00, 1.00] | 19.67 | 19.67 | 0.17 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | m | none | pj_serial | 1 | 7 | 18.65 | 5.75 | 0.10 | 3.29 [3.26, 3.43] | 19.67 | 4.87 | 0.16 | 4.17 [4.04, 4.26] | 14.98 [14.75, 15.06] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | pj_j4 | 4 | 7 | 18.65 | 5.65 | 0.33 | 3.30 [3.07, 3.58] | 19.67 | 4.83 | 0.23 | 4.06 [3.85, 4.50] | 14.82 [14.38, 15.44] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | pj_default | 16 | 7 | 18.65 | 5.38 | 0.07 | 3.49 [3.42, 3.54] | 19.67 | 4.53 | 0.10 | 4.28 [4.25, 4.40] | 15.10 [14.96, 15.32] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | shell | — | 7 | 5.60 | 5.60 | 0.20 | 1.00 [1.00, 1.00] | 4.93 | 4.93 | 0.05 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | s | none | pj_serial | 1 | 7 | 5.60 | 1.93 | 0.07 | 2.90 [2.77, 2.92] | 4.93 | 1.36 | 0.04 | 3.60 [3.46, 3.72] | 3.56 [3.52, 3.64] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | pj_j4 | 4 | 7 | 5.60 | 1.88 | 0.11 | 2.86 [2.55, 2.97] | 4.93 | 1.35 | 0.06 | 3.60 [3.18, 3.75] | 3.58 [3.36, 3.60] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | pj_default | 16 | 7 | 5.60 | 1.84 | 0.04 | 2.93 [2.84, 3.10] | 4.93 | 1.30 | 0.02 | 3.72 [3.64, 3.93] | 3.58 [3.56, 3.73] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | shell | — | 7 | 4.45 | 4.45 | 0.07 | 1.00 [1.00, 1.00] | 3.94 | 3.94 | 0.05 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | xs | none | pj_serial | 1 | 7 | 4.45 | 1.68 | 0.02 | 2.65 [2.48, 2.75] | 3.94 | 1.15 | 0.04 | 3.34 [3.27, 3.55] | 2.74 [2.69, 2.84] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | pj_j4 | 4 | 7 | 4.45 | 1.66 | 0.03 | 2.64 [2.61, 2.79] | 3.94 | 1.13 | 0.03 | 3.49 [3.44, 3.64] | 2.80 [2.74, 2.87] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | pj_default | 16 | 7 | 4.45 | 1.68 | 0.01 | 2.71 [2.59, 2.75] | 3.94 | 1.13 | 0.05 | 3.43 [3.31, 3.58] | 2.76 [2.75, 2.86] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | shell | — | 7 | 1012.30 | 1012.30 | 4.72 | 1.00 [1.00, 1.00] | 1020.96 | 1020.96 | 5.87 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | l | warm | pj_serial | 1 | 7 | 1012.30 | 27.53 | 0.26 | 36.83 [35.94, 37.26] | 1020.96 | 26.50 | 0.23 | 38.53 [37.80, 39.08] | 994.46 [988.98, 1012.98] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | pj_j4 | 4 | 7 | 1012.30 | 27.87 | 0.39 | 36.87 [35.57, 37.34] | 1020.96 | 26.78 | 0.32 | 38.70 [37.18, 39.13] | 994.87 [987.78, 1012.72] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | pj_default | 16 | 7 | 1012.30 | 27.55 | 0.41 | 36.24 [35.73, 37.70] | 1020.96 | 26.48 | 0.43 | 38.13 [37.52, 39.36] | 994.68 [988.03, 1013.17] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | shell | — | 7 | 1007.36 | 1007.36 | 9.77 | 1.00 [1.00, 1.00] | 1016.53 | 1016.53 | 9.57 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | l | cold | pj_serial | 1 | 7 | 1007.36 | 33.97 | 0.84 | 29.82 [28.76, 30.65] | 1016.53 | 27.35 | 0.37 | 36.94 [36.35, 37.42] | 988.26 [979.60, 1002.41] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | pj_j4 | 4 | 7 | 1007.36 | 32.83 | 0.64 | 30.68 [29.87, 31.15] | 1016.53 | 27.31 | 0.30 | 37.12 [36.58, 37.74] | 989.08 [980.18, 1003.45] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | pj_default | 16 | 7 | 1007.36 | 32.47 | 0.43 | 31.02 [30.24, 31.37] | 1016.53 | 27.18 | 0.30 | 37.90 [36.94, 38.25] | 990.04 [980.08, 1003.57] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | shell | — | 7 | 254.83 | 254.83 | 1.92 | 1.00 [1.00, 1.00] | 256.48 | 256.48 | 2.03 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | m | warm | pj_serial | 1 | 7 | 254.83 | 8.87 | 0.15 | 29.15 [28.23, 30.07] | 256.48 | 7.81 | 0.09 | 33.20 [32.45, 34.16] | 248.75 [246.09, 250.94] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | pj_j4 | 4 | 7 | 254.83 | 8.88 | 0.17 | 29.19 [28.51, 30.02] | 256.48 | 7.85 | 0.13 | 32.70 [32.37, 33.66] | 248.74 [246.07, 250.52] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | pj_default | 16 | 7 | 254.83 | 8.59 | 0.23 | 30.46 [28.78, 31.15] | 256.48 | 7.64 | 0.15 | 33.98 [32.92, 34.79] | 248.93 [246.06, 251.07] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | shell | — | 7 | 256.12 | 256.12 | 2.06 | 1.00 [1.00, 1.00] | 257.56 | 257.56 | 2.82 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | m | cold | pj_serial | 1 | 7 | 256.12 | 14.36 | 1.15 | 18.46 [16.43, 19.61] | 257.56 | 8.27 | 0.35 | 31.06 [28.62, 33.14] | 249.64 [243.91, 251.40] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | pj_j4 | 4 | 7 | 256.12 | 13.28 | 0.32 | 19.17 [17.86, 20.70] | 257.56 | 7.91 | 0.26 | 31.86 [31.30, 33.56] | 249.38 [244.11, 251.50] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | pj_default | 16 | 7 | 256.12 | 12.75 | 0.44 | 19.59 [18.25, 20.88] | 257.56 | 7.80 | 0.36 | 32.21 [30.28, 34.05] | 249.92 [243.69, 252.22] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | shell | — | 7 | 20.58 | 20.58 | 0.25 | 1.00 [1.00, 1.00] | 19.87 | 19.87 | 0.12 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | s | warm | pj_serial | 1 | 7 | 20.58 | 2.70 | 0.13 | 7.45 [6.92, 7.89] | 19.87 | 1.89 | 0.04 | 10.46 [9.83, 10.78] | 17.93 [17.86, 18.05] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | pj_j4 | 4 | 7 | 20.58 | 2.49 | 0.10 | 8.17 [7.46, 8.45] | 19.87 | 1.73 | 0.05 | 11.38 [10.82, 11.67] | 18.06 [17.97, 18.24] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | pj_default | 16 | 7 | 20.58 | 2.45 | 0.13 | 8.43 [7.79, 8.67] | 19.87 | 1.68 | 0.09 | 11.76 [10.99, 12.29] | 18.09 [18.06, 18.34] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | shell | — | 7 | 20.62 | 20.62 | 0.25 | 1.00 [1.00, 1.00] | 20.04 | 20.04 | 0.22 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | s | cold | pj_serial | 1 | 7 | 20.62 | 7.60 | 0.33 | 2.71 [2.54, 2.84] | 20.04 | 2.40 | 0.07 | 8.44 [8.20, 8.53] | 17.64 [17.36, 17.81] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | pj_j4 | 4 | 7 | 20.62 | 7.46 | 0.10 | 2.75 [2.70, 2.89] | 20.04 | 2.33 | 0.14 | 8.61 [7.95, 9.14] | 17.71 [17.17, 17.86] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | pj_default | 16 | 7 | 20.62 | 7.48 | 0.67 | 2.73 [2.54, 3.05] | 20.04 | 2.25 | 0.05 | 8.91 [7.97, 9.18] | 17.57 [17.45, 18.01] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | shell | — | 7 | 5.29 | 5.29 | 0.16 | 1.00 [1.00, 1.00] | 4.84 | 4.84 | 0.18 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | xs | warm | pj_serial | 1 | 7 | 5.29 | 1.94 | 0.09 | 2.61 [2.34, 2.82] | 4.84 | 1.39 | 0.15 | 3.49 [3.00, 3.71] | 3.45 [2.97, 3.69] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | pj_j4 | 4 | 7 | 5.29 | 2.07 | 0.08 | 2.45 [2.44, 2.73] | 4.84 | 1.42 | 0.06 | 3.23 [3.11, 3.51] | 3.40 [3.21, 3.46] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | pj_default | 16 | 7 | 5.29 | 2.13 | 0.14 | 2.53 [2.46, 2.65] | 4.84 | 1.50 | 0.11 | 3.28 [3.16, 3.51] | 3.42 [2.99, 3.52] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | cold | shell | — | 7 | 5.52 | 5.52 | 0.27 | 1.00 [1.00, 1.00] | 4.82 | 4.82 | 0.24 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | xs | cold | pj_serial | 1 | 7 | 5.52 | 6.93 | 0.18 | 0.76 [0.73, 0.90] | 4.82 | 1.75 | 0.04 | 2.70 [2.56, 2.84] | 2.95 [2.72, 3.25] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| analysis-sum | xs | cold | pj_j4 | 4 | 7 | 5.52 | 6.69 | 0.38 | 0.84 [0.78, 0.86] | 4.82 | 1.78 | 0.13 | 2.71 [2.44, 2.82] | 2.90 [2.85, 3.13] | Tier 2; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| analysis-sum | xs | cold | pj_default | 16 | 7 | 5.52 | 6.68 | 0.18 | 0.81 [0.79, 0.83] | 4.82 | 1.80 | 0.11 | 2.61 [2.40, 2.75] | 2.87 [2.79, 3.02] | Tier 2; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| analysis-wordcount | l | none | shell | — | 7 | 763.96 | 763.96 | 25.01 | 1.00 [1.00, 1.00] | 802.87 | 802.87 | 25.60 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | l | none | pj_serial | 1 | 7 | 763.96 | 57.63 | 0.72 | 13.52 [13.24, 13.97] | 802.87 | 56.44 | 0.69 | 14.50 [14.21, 14.98] | 746.38 [725.64, 788.99] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | l | none | pj_j4 | 4 | 7 | 763.96 | 38.66 | 0.35 | 19.76 [19.04, 21.02] | 802.87 | 63.60 | 0.76 | 12.56 [12.40, 13.45] | 738.12 [719.25, 782.58] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | l | none | pj_default | 16 | 7 | 763.96 | 36.13 | 0.15 | 21.27 [20.61, 22.29] | 802.87 | 78.59 | 1.13 | 10.54 [9.74, 10.76] | 720.05 [708.40, 766.82] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | shell | — | 7 | 262.84 | 262.84 | 3.03 | 1.00 [1.00, 1.00] | 276.42 | 276.42 | 3.28 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | m | none | pj_serial | 1 | 7 | 262.84 | 19.90 | 0.22 | 13.18 [13.06, 13.85] | 276.42 | 18.83 | 0.12 | 14.76 [14.57, 15.35] | 257.61 [254.65, 262.48] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | pj_j4 | 4 | 7 | 262.84 | 13.22 | 0.18 | 19.83 [19.12, 20.01] | 276.42 | 21.01 | 0.33 | 13.11 [12.76, 13.51] | 255.29 [251.62, 260.55] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | pj_default | 16 | 7 | 262.84 | 12.90 | 0.20 | 20.38 [20.32, 21.09] | 276.42 | 26.91 | 1.01 | 10.20 [9.98, 10.55] | 248.87 [247.25, 253.07] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | shell | — | 7 | 21.87 | 21.87 | 0.18 | 1.00 [1.00, 1.00] | 26.98 | 26.98 | 0.23 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | s | none | pj_serial | 1 | 7 | 21.87 | 3.32 | 0.15 | 6.49 [6.34, 6.82] | 26.98 | 2.57 | 0.07 | 10.50 [10.35, 11.18] | 24.44 [24.06, 24.68] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | pj_j4 | 4 | 7 | 21.87 | 3.08 | 0.06 | 7.04 [6.55, 7.17] | 26.98 | 2.31 | 0.00 | 11.42 [10.90, 11.66] | 24.60 [24.11, 24.69] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | pj_default | 16 | 7 | 21.87 | 3.06 | 0.06 | 7.17 [6.86, 7.25] | 26.98 | 2.34 | 0.04 | 11.64 [11.34, 11.81] | 24.64 [24.16, 24.88] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | shell | — | 7 | 6.49 | 6.49 | 0.11 | 1.00 [1.00, 1.00] | 11.09 | 11.09 | 0.54 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | xs | none | pj_serial | 1 | 7 | 6.49 | 2.01 | 0.03 | 3.24 [3.16, 3.31] | 11.09 | 1.42 | 0.02 | 8.12 [7.27, 8.38] | 9.73 [8.96, 9.86] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | pj_j4 | 4 | 7 | 6.49 | 2.00 | 0.05 | 3.23 [3.15, 3.28] | 11.09 | 1.39 | 0.01 | 7.64 [7.36, 8.00] | 9.71 [8.99, 9.81] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | pj_default | 16 | 7 | 6.49 | 2.09 | 0.19 | 3.02 [2.82, 3.47] | 11.09 | 1.49 | 0.17 | 7.31 [6.80, 8.56] | 9.53 [8.88, 9.85] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |

## Fallback and wrapper rows (`case_class=fallback`)

Fallback, wrapper, locale, profile, and JIT-failure rows live in `results.tsv` and are never headline claims; skipped rows are explicit with blank metrics and a reason.

### Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`)

| Case | Slice | Cache | Arm | Status | Skip reason | Shell wall ms | Wall ms | Wall ratio [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- | --- | --- |
| fallback-jit-fail | s | warm | shell | ok | — | 2.07 | 2.07 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-jit-fail | s | warm | pj_serial | ok | — | 2.07 | 6.01 | 0.36 [0.34, 0.38] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | s | warm | pj_j4 | ok | — | 2.07 | 6.09 | 0.35 [0.34, 0.37] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | s | warm | pj_default | ok | — | 2.07 | 5.94 | 0.35 [0.34, 0.38] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | shell | ok | — | 0.73 | 0.73 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-jit-fail | xs | warm | pj_serial | ok | — | 0.73 | 0.94 | 0.79 [0.73, 0.83] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | pj_j4 | ok | — | 0.73 | 0.96 | 0.79 [0.70, 0.82] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | pj_default | ok | — | 0.73 | 0.93 | 0.78 [0.76, 0.83] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-locale | s | none | shell | ok | — | 1.07 | 1.07 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_serial | ok | — | 1.07 | 1.37 | 0.76 [0.75, 0.82] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_j4 | ok | — | 1.07 | 1.42 | 0.76 [0.71, 0.81] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_default | ok | — | 1.07 | 1.34 | 0.80 [0.77, 0.82] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | shell | ok | — | 0.58 | 0.58 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_serial | ok | — | 0.58 | 0.86 | 0.68 [0.59, 0.74] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_j4 | ok | — | 0.58 | 0.83 | 0.70 [0.68, 0.72] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_default | ok | — | 0.58 | 0.84 | 0.68 [0.67, 0.70] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-partial-flag | s | none | shell | ok | — | 1.06 | 1.06 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_serial | ok | — | 1.06 | 4.01 | 0.26 [0.26, 0.27] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_j4 | ok | — | 1.06 | 4.07 | 0.26 [0.26, 0.27] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_default | ok | — | 1.06 | 4.05 | 0.26 [0.26, 0.27] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | shell | ok | — | 0.58 | 0.58 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_serial | ok | — | 0.58 | 0.80 | 0.74 [0.73, 0.78] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_j4 | ok | — | 0.58 | 0.79 | 0.73 [0.72, 0.84] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_default | ok | — | 0.58 | 0.79 | 0.71 [0.71, 0.83] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | shell | ok | — | 10.41 | 10.41 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_serial | ok | — | 10.41 | 10.79 | 0.97 [0.95, 0.99] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_j4 | ok | — | 10.41 | 10.96 | 0.96 [0.94, 0.97] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_default | ok | — | 10.41 | 10.80 | 0.97 [0.96, 1.00] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | shell | ok | — | 0.97 | 0.97 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_serial | ok | — | 0.97 | 1.26 | 0.79 [0.75, 0.82] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_j4 | ok | — | 0.97 | 1.22 | 0.77 [0.74, 0.83] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_default | ok | — | 0.97 | 1.30 | 0.76 [0.73, 0.81] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | shell | ok | — | 1.38 | 1.38 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_serial | ok | — | 1.38 | 4.46 | 0.31 [0.30, 0.31] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_j4 | ok | — | 1.38 | 4.49 | 0.30 [0.30, 0.30] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_default | ok | — | 1.38 | 4.45 | 0.31 [0.31, 0.31] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | shell | ok | — | 0.57 | 0.57 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_serial | ok | — | 0.57 | 0.76 | 0.74 [0.71, 0.80] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_j4 | ok | — | 0.57 | 0.76 | 0.75 [0.73, 0.83] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_default | ok | — | 0.57 | 0.76 | 0.71 [0.70, 0.84] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | shell | ok | — | 0.57 | 0.57 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_serial | ok | — | 0.57 | 0.80 | 0.72 [0.67, 0.91] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_j4 | ok | — | 0.57 | 0.82 | 0.73 [0.66, 0.85] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_default | ok | — | 0.57 | 0.79 | 0.75 [0.70, 0.77] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | shell | ok | — | 0.42 | 0.42 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_serial | ok | — | 0.42 | 0.70 | 0.57 [0.56, 0.73] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_j4 | ok | — | 0.42 | 0.67 | 0.63 [0.55, 0.75] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_default | ok | — | 0.42 | 0.74 | 0.59 [0.55, 0.66] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| wrapper-overhead | s | none | shell | ok | — | 1.14 | 1.14 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_serial | ok | — | 1.14 | 0.69 | 1.69 [1.49, 1.77] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_j4 | ok | — | 1.14 | 0.70 | 1.56 [1.49, 1.68] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_default | ok | — | 1.14 | 0.70 | 1.60 [1.48, 1.66] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_sh | ok | — | 1.14 | 0.72 | 1.59 [1.50, 1.64] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | shell | ok | — | 0.72 | 0.72 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_serial | ok | — | 0.72 | 0.30 | 2.14 [2.06, 2.37] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_j4 | ok | — | 0.72 | 0.32 | 2.14 [1.95, 2.38] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_default | ok | — | 0.72 | 0.34 | 2.14 [1.87, 2.36] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_sh | ok | — | 0.72 | 0.33 | 2.08 [1.87, 2.36] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |

### Darwin arm64 (local) (`local-darwin-arm64`)

| Case | Slice | Cache | Arm | Status | Skip reason | Shell wall ms | Wall ms | Wall ratio [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- | --- | --- |
| fallback-jit-fail | s | warm | shell | ok | — | 20.70 | 20.70 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-jit-fail | s | warm | pj_serial | ok | — | 20.70 | 21.75 | 0.94 [0.93, 0.96] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | s | warm | pj_j4 | ok | — | 20.70 | 22.02 | 0.92 [0.91, 0.96] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | s | warm | pj_default | ok | — | 20.70 | 21.55 | 0.94 [0.94, 0.95] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | shell | ok | — | 4.86 | 4.86 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-jit-fail | xs | warm | pj_serial | ok | — | 4.86 | 5.70 | 0.86 [0.83, 0.92] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | pj_j4 | ok | — | 4.86 | 5.95 | 0.83 [0.75, 0.91] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | pj_default | ok | — | 4.86 | 5.72 | 0.88 [0.80, 0.93] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-locale | s | none | shell | ok | — | 8.23 | 8.23 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_serial | ok | — | 8.23 | 10.33 | 0.82 [0.79, 0.85] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_j4 | ok | — | 8.23 | 10.13 | 0.82 [0.76, 0.86] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_default | ok | — | 8.23 | 10.13 | 0.81 [0.78, 0.85] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | shell | ok | — | 5.48 | 5.48 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_serial | ok | — | 5.48 | 7.13 | 0.77 [0.70, 0.83] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_j4 | ok | — | 5.48 | 7.11 | 0.77 [0.73, 0.80] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_default | ok | — | 5.48 | 7.21 | 0.75 [0.72, 0.78] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-partial-flag | s | none | shell | ok | — | 26.97 | 26.97 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_serial | ok | — | 26.97 | 20.81 | 1.31 [0.96, 1.36] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_j4 | ok | — | 26.97 | 21.97 | 1.01 [0.87, 1.33] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_default | ok | — | 26.97 | 22.59 | 0.98 [0.90, 1.34] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | shell | ok | — | 5.45 | 5.45 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_serial | ok | — | 5.45 | 6.32 | 0.86 [0.82, 0.88] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_j4 | ok | — | 5.45 | 6.44 | 0.85 [0.82, 0.85] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_default | ok | — | 5.45 | 6.20 | 0.87 [0.84, 0.90] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | shell | ok | — | 13.96 | 13.96 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_serial | ok | — | 13.96 | 14.90 | 0.94 [0.90, 0.96] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_j4 | ok | — | 13.96 | 14.79 | 0.94 [0.93, 0.96] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_default | ok | — | 13.96 | 14.97 | 0.93 [0.92, 0.95] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | shell | ok | — | 5.47 | 5.47 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_serial | ok | — | 5.47 | 6.38 | 0.88 [0.84, 0.90] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_j4 | ok | — | 5.47 | 6.32 | 0.89 [0.86, 0.91] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_default | ok | — | 5.47 | 6.37 | 0.89 [0.85, 0.90] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | shell | ok | — | 7.88 | 7.88 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_serial | ok | — | 7.88 | 9.07 | 0.87 [0.80, 0.93] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_j4 | ok | — | 7.88 | 9.15 | 0.86 [0.80, 0.88] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_default | ok | — | 7.88 | 8.87 | 0.86 [0.85, 0.94] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | shell | ok | — | 4.88 | 4.88 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_serial | ok | — | 4.88 | 5.54 | 0.88 [0.85, 0.91] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_j4 | ok | — | 4.88 | 5.58 | 0.87 [0.85, 0.92] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_default | ok | — | 4.88 | 5.51 | 0.88 [0.87, 0.90] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | shell | ok | — | 4.79 | 4.79 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_serial | ok | — | 4.79 | 5.47 | 0.89 [0.84, 0.91] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_j4 | ok | — | 4.79 | 5.50 | 0.87 [0.84, 0.89] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_default | ok | — | 4.79 | 5.42 | 0.89 [0.86, 0.93] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | shell | ok | — | 4.63 | 4.63 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_serial | ok | — | 4.63 | 6.74 | 0.69 [0.68, 0.76] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_j4 | ok | — | 4.63 | 6.64 | 0.72 [0.56, 0.76] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_default | ok | — | 4.63 | 6.46 | 0.73 [0.66, 0.77] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| wrapper-overhead | s | none | shell | ok | — | 6.82 | 6.82 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_serial | ok | — | 6.82 | 2.20 | 3.25 [3.02, 3.45] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_j4 | ok | — | 6.82 | 2.10 | 3.21 [3.11, 3.69] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_default | ok | — | 6.82 | 2.10 | 3.23 [3.07, 3.70] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_sh | ok | — | 6.82 | 2.12 | 3.15 [3.07, 3.58] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | shell | ok | — | 4.90 | 4.90 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_serial | ok | — | 4.90 | 1.68 | 2.83 [2.78, 2.93] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_j4 | ok | — | 4.90 | 1.70 | 2.78 [2.71, 2.93] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_default | ok | — | 4.90 | 1.70 | 2.84 [2.83, 2.92] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_sh | ok | — | 4.90 | 1.68 | 2.90 [2.84, 2.94] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |

## Self-test rows (`case_class=self_test`)

Edge self-tests assert parity and plans only; they never appear as headline claims.

### Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`)

| Case | Slice | Cache | Arm | Status | Skip reason | Parity | Output bytes | Exit | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | --- | --- | ---: | ---: | ---: | --- | --- | --- | --- |
| self-test-binary-nul | xs | none | shell | ok | — | 1 | 2 | 0 | n/a | not_applicable | self_test | — |
| self-test-binary-nul | xs | none | pj_serial | ok | — | 1 | 2 | 0 | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | self_test | — |
| self-test-binary-nul | xs | none | pj_j4 | ok | — | 1 | 2 | 0 | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | self_test | — |
| self-test-binary-nul | xs | none | pj_default | ok | — | 1 | 2 | 0 | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | self_test | — |
| self-test-empty | xs | none | shell | ok | — | 1 | 2 | 0 | n/a | not_applicable | self_test | — |
| self-test-empty | xs | none | pj_serial | ok | — | 1 | 2 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-empty | xs | none | pj_j4 | ok | — | 1 | 2 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-empty | xs | none | pj_default | ok | — | 1 | 2 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-multiple-files | xs | none | shell | ok | — | 1 | 2 | 0 | n/a | not_applicable | self_test | — |
| self-test-multiple-files | xs | none | pj_serial | ok | — | 1 | 2 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-multiple-files | xs | none | pj_j4 | ok | — | 1 | 2 | 0 | Tier 1; serial (multiple files); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-multiple-files | xs | none | pj_default | ok | — | 1 | 2 | 0 | Tier 1; serial (multiple files); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-no-newline | xs | none | shell | ok | — | 1 | 2 | 0 | n/a | not_applicable | self_test | — |
| self-test-no-newline | xs | none | pj_serial | ok | — | 1 | 2 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-no-newline | xs | none | pj_j4 | ok | — | 1 | 2 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-no-newline | xs | none | pj_default | ok | — | 1 | 2 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-non-c-locale | xs | none | shell | ok | — | 1 | 4 | 0 | n/a | not_applicable | self_test | — |
| self-test-non-c-locale | xs | none | pj_serial | ok | — | 1 | 4 | 0 | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | self_test | — |
| self-test-non-c-locale | xs | none | pj_j4 | ok | — | 1 | 4 | 0 | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | self_test | — |
| self-test-non-c-locale | xs | none | pj_default | ok | — | 1 | 4 | 0 | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | self_test | — |
| self-test-nonzero-exit | xs | none | shell | ok | — | 1 | 0 | 1 | n/a | not_applicable | self_test | — |
| self-test-nonzero-exit | xs | none | pj_serial | ok | — | 1 | 0 | 1 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-nonzero-exit | xs | none | pj_j4 | ok | — | 1 | 0 | 1 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-nonzero-exit | xs | none | pj_default | ok | — | 1 | 0 | 1 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-stdin-pipe | xs | none | shell | ok | — | 1 | 4 | 0 | n/a | not_applicable | self_test | — |
| self-test-stdin-pipe | xs | none | pj_serial | ok | — | 1 | 4 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-stdin-pipe | xs | none | pj_j4 | ok | — | 1 | 4 | 0 | Tier 1; serial (streamed input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-stdin-pipe | xs | none | pj_default | ok | — | 1 | 4 | 0 | Tier 1; serial (streamed input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-symlink-input | xs | none | shell | ok | — | 1 | 4 | 0 | n/a | not_applicable | self_test | — |
| self-test-symlink-input | xs | none | pj_serial | ok | — | 1 | 4 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-symlink-input | xs | none | pj_j4 | ok | — | 1 | 4 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-symlink-input | xs | none | pj_default | ok | — | 1 | 4 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | zero_cpu_baseline |

### Darwin arm64 (local) (`local-darwin-arm64`)

| Case | Slice | Cache | Arm | Status | Skip reason | Parity | Output bytes | Exit | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | --- | --- | ---: | ---: | ---: | --- | --- | --- | --- |
| self-test-binary-nul | xs | none | shell | ok | — | 1 | 9 | 0 | n/a | not_applicable | self_test | — |
| self-test-binary-nul | xs | none | pj_serial | ok | — | 1 | 9 | 0 | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | self_test | — |
| self-test-binary-nul | xs | none | pj_j4 | ok | — | 1 | 9 | 0 | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | self_test | — |
| self-test-binary-nul | xs | none | pj_default | ok | — | 1 | 9 | 0 | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | self_test | — |
| self-test-empty | xs | none | shell | ok | — | 1 | 9 | 0 | n/a | not_applicable | self_test | — |
| self-test-empty | xs | none | pj_serial | ok | — | 1 | 9 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-empty | xs | none | pj_j4 | ok | — | 1 | 9 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-empty | xs | none | pj_default | ok | — | 1 | 9 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-multiple-files | xs | none | shell | ok | — | 1 | 9 | 0 | n/a | not_applicable | self_test | — |
| self-test-multiple-files | xs | none | pj_serial | ok | — | 1 | 9 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-multiple-files | xs | none | pj_j4 | ok | — | 1 | 9 | 0 | Tier 1; serial (multiple files); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-multiple-files | xs | none | pj_default | ok | — | 1 | 9 | 0 | Tier 1; serial (multiple files); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-no-newline | xs | none | shell | ok | — | 1 | 9 | 0 | n/a | not_applicable | self_test | — |
| self-test-no-newline | xs | none | pj_serial | ok | — | 1 | 9 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-no-newline | xs | none | pj_j4 | ok | — | 1 | 9 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-no-newline | xs | none | pj_default | ok | — | 1 | 9 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-non-c-locale | xs | none | shell | ok | — | 1 | 9 | 0 | n/a | not_applicable | self_test | — |
| self-test-non-c-locale | xs | none | pj_serial | ok | — | 1 | 9 | 0 | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | self_test | — |
| self-test-non-c-locale | xs | none | pj_j4 | ok | — | 1 | 9 | 0 | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | self_test | — |
| self-test-non-c-locale | xs | none | pj_default | ok | — | 1 | 9 | 0 | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | self_test | — |
| self-test-nonzero-exit | xs | none | shell | ok | — | 1 | 0 | 1 | n/a | not_applicable | self_test | — |
| self-test-nonzero-exit | xs | none | pj_serial | ok | — | 1 | 0 | 1 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-nonzero-exit | xs | none | pj_j4 | ok | — | 1 | 0 | 1 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-nonzero-exit | xs | none | pj_default | ok | — | 1 | 0 | 1 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-stdin-pipe | xs | none | shell | ok | — | 1 | 9 | 0 | n/a | not_applicable | self_test | — |
| self-test-stdin-pipe | xs | none | pj_serial | ok | — | 1 | 9 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-stdin-pipe | xs | none | pj_j4 | ok | — | 1 | 9 | 0 | Tier 1; serial (streamed input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-stdin-pipe | xs | none | pj_default | ok | — | 1 | 9 | 0 | Tier 1; serial (streamed input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-symlink-input | xs | none | shell | ok | — | 1 | 9 | 0 | n/a | not_applicable | self_test | — |
| self-test-symlink-input | xs | none | pj_serial | ok | — | 1 | 9 | 0 | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-symlink-input | xs | none | pj_j4 | ok | — | 1 | 9 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |
| self-test-symlink-input | xs | none | pj_default | ok | — | 1 | 9 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |

## Where pj does not help

Inconclusive (95% CI spans 1.0 or n < min_claim_runs) is not a win; fallback, skipped, noisy, emulated, dirty, and self-test rows carry no speedup claim.

### Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`)

- Regression headline rows: search-log-count / l / none / pj_serial, search-log-topk / m / none / pj_serial, search-log-topk / l / none / pj_serial, search-text-rare / s / none / pj_serial, search-text-rare / s / none / pj_j4, search-text-rare / s / none / pj_default, search-text-rare / m / none / pj_serial, search-text-rare / m / none / pj_j4, search-text-rare / m / none / pj_default, search-text-rare / l / none / pj_serial, search-text-rare / l / none / pj_j4, search-text-rare / l / none / pj_default, analysis-distinct / m / none / pj_serial, analysis-distinct / l / none / pj_serial, analysis-sum / xs / cold / pj_serial, analysis-sum / xs / cold / pj_j4, analysis-sum / xs / cold / pj_default.
- Inconclusive headline rows: none.
- Rows excluded from headline claims: fallback=58, self_test=32; explicit skipped rows: 0.

### Darwin arm64 (local) (`local-darwin-arm64`)

- Regression headline rows: analysis-sum / xs / cold / pj_serial, analysis-sum / xs / cold / pj_j4, analysis-sum / xs / cold / pj_default.
- Inconclusive headline rows: analysis-jsonl-distinct / l / none / pj_default.
- Rows excluded from headline claims: fallback=58, self_test=32; explicit skipped rows: 0.

## Workloads, licenses, and provenance

| Case | Segment | Class | Corpus | License | Attribution | Provenance |
| --- | --- | --- | --- | --- | --- | --- |
| analysis-distinct | analysis_aggregation | headline | loghub-openssh | CC-BY-4.0 | Loghub OpenSSH (logpai/loghub, Zenodo record 8196385) | ClickBench Q5/Q6 COUNT(DISTINCT) shape adapted; grep -F Invalid user then cut field 8 username |
| analysis-jsonl-distinct | analysis_aggregation | headline | jsonbench-bluesky | CC-BY-NC-SA-4.0 | ClickHouse JSONBench/ClickBench Bluesky file_0001.json.gz (1M NDJSON events) | JSONBench + ClickBench Q5 distinct shape adapted; jq -r '.did' |
| analysis-jsonl-topk | analysis_aggregation | headline | jsonbench-bluesky | CC-BY-NC-SA-4.0 | ClickHouse JSONBench/ClickBench Bluesky file_0001.json.gz (1M NDJSON events) | JSONBench + ClickBench Q9/Q13 group-by top-K shape adapted; jq -r '.commit.collection' |
| analysis-line-count | analysis_aggregation | headline | loghub-hadoop | CC-BY-4.0 | Loghub Hadoop (logpai/loghub, Zenodo record 8196385) | uawk-bench / DevBench line-count shape adapted; matches eligible census template cat <arg> \| wc -l on Loghub Hadoop |
| analysis-sum | analysis_aggregation | headline | loghub-openssh | CC-BY-4.0 | Loghub OpenSSH (logpai/loghub, Zenodo record 8196385) | uawk-bench sum shape adapted; awk '{s += $2}' sums day-of-month field with nonzero sum on every slice |
| analysis-wordcount | analysis_aggregation | headline | loghub-hadoop | CC-BY-4.0 | Loghub Hadoop (logpai/loghub, Zenodo record 8196385) | uawk-bench wordcount/groupby + DevBench sort 500k lines shapes adapted; awk '{print $3}' extracts log level |
| fallback-jit-fail | fallback | fallback | loghub-openssh | CC-BY-4.0 | Loghub OpenSSH (logpai/loghub, Zenodo record 8196385) | fallback matrix (PJ-109): Tier 2 JIT forced failure falls back to host awk |
| fallback-locale | fallback | fallback | loghub-hadoop | CC-BY-4.0 | Loghub Hadoop (logpai/loghub, Zenodo record 8196385) | fallback matrix (PJ-109): non-C locale whole-pipeline fallback |
| fallback-partial-flag | fallback | fallback | loghub-hadoop | CC-BY-4.0 | Loghub Hadoop (logpai/loghub, Zenodo record 8196385) | fallback matrix (PJ-109): grep -i unsupported flag partial fallback |
| fallback-partial-jq | fallback | fallback | jsonbench-bluesky | CC-BY-NC-SA-4.0 | ClickHouse JSONBench/ClickBench Bluesky file_0001.json.gz (1M NDJSON events) | fallback matrix (PJ-109): complex jq expression partial fallback |
| fallback-partial-regex | fallback | fallback | loghub-hadoop | CC-BY-4.0 | Loghub Hadoop (logpai/loghub, Zenodo record 8196385) | fallback matrix (PJ-109): grep -E regex flag partial fallback |
| fallback-profile-nul | fallback | fallback | generated-binary-nul | — | — | fallback matrix (PJ-109): NUL-injected profile fallback with grep without -a |
| fallback-whole-compound | fallback | fallback | generated-log | — | — | fallback matrix (PJ-109): compound shell syntax whole fallback |
| search-log-count | search_extraction | headline | loghub-hadoop | CC-BY-4.0 | Loghub Hadoop (logpai/loghub, Zenodo record 8196385) | DevBench CLI "Count ERROR, log" shape adapted; literal MRAppMaster chosen for nonzero hits on every slice |
| search-log-filter | search_extraction | headline | loghub-bgl | CC-BY-4.0 | Loghub BGL (logpai/loghub, Zenodo record 8196385) | uawk-bench filter/select shape adapted; grep -Fv ERROR counts lines without ERROR |
| search-log-topk | search_extraction | headline | loghub-openssh | CC-BY-4.0 | Loghub OpenSSH (logpai/loghub, Zenodo record 8196385) | DevBench / ripgrep benchsuite top-K log search shape adapted; literal Invalid user with cut field 8 (username) |
| search-text-rare | search_extraction | headline | opensubtitles-en | OPUS-OpenSubtitles-2016-terms | OPUS OpenSubtitles 2016 mono en (object.pouta.csc.fi), ripgrep benchsuite approach | ripgrep benchsuite subtitles literal / DevBench rare-token search shape adapted; literal Guadalajara |
| self-test-binary-nul | self_test | self_test | generated-binary-nul | — | — | self-test fixture (PJ-103): NUL bytes profile fallback |
| self-test-empty | self_test | self_test | generated-empty | — | — | self-test fixture (PJ-103): empty input |
| self-test-multiple-files | self_test | self_test | generated-multifile | — | — | self-test fixture (PJ-103): multiple file inputs |
| self-test-no-newline | self_test | self_test | generated-no-newline | — | — | self-test fixture (PJ-103): no trailing newline |
| self-test-non-c-locale | self_test | self_test | generated-log | — | — | self-test fixture (PJ-103): non-C locale whole fallback |
| self-test-nonzero-exit | self_test | self_test | generated-log | — | — | self-test fixture (PJ-103): non-zero exit pipeline |
| self-test-stdin-pipe | self_test | self_test | generated-stdin | — | — | self-test fixture (PJ-103): streamed stdin pipe |
| self-test-symlink-input | self_test | self_test | generated-symlink | — | — | self-test fixture (PJ-103): symlink input |
| wrapper-overhead | fallback | fallback | loghub-hadoop | CC-BY-4.0 | Loghub Hadoop (logpai/loghub, Zenodo record 8196385) | fallback matrix (PJ-109): pj-sh wrapper overhead vs pj -- vs shell |

## Acceptance criteria checklist (AC-1..AC-13)

- [x] **AC-1 Parity:** 532 ok rows with `parity_ok=1`; 0 explicit skipped rows; every timed run is checked byte-for-byte for stdout and equal exit code against live `/bin/sh -c` (equal non-zero exits pass).
- [x] **AC-2 Plan gate:** `pj --explain` asserted pre-timing for 400 pj-arm rows; headline rows have 0 opaque runs and 0 fallback boundaries; whole-fallback output parsed without `Summary:` counters; `forced_jit_fallback` rows: 12 (static Tier 2 explain, no boundary assertion).
- [x] **AC-3 Noise and claim rule:** paired ratios, bootstrap 95% CI (4,000 resamples, fixed seed), `MIN_CLAIM_RUNS = 5`; outcomes: faster=243, inconclusive=1, regression=20, baseline=88, not_applicable=180; bad-data fixtures (CI low <= 1.0, reversed/missing CI, n mismatch, default pricing, excluded headline rows) rejected by shared validator tests.
- [x] **AC-4 Fallback rows:** 116 fallback/wrapper rows live in `results.tsv` (no `fallback.tsv`); skipped rows are explicit with blank metrics and reason; excluded from headline claims and included as measured fallback overhead in replay/calculator.
- [x] **AC-5 Edge self-tests:** 64 self_test rows cover empty input, missing trailing newline, binary/NUL profile fallback, non-zero exit, streamed stdin pipe, multiple files, symlink input, and non-C locale; all pass parity/plans and are never headline claims.
- [x] **AC-6 Pinned external inputs:** `benchmarks/corpora.tsv` pins URLs/revisions/archive and sample SHA-256/license/attribution; fetch and slice hash gates fail closed; export manifest hashes verify; no corpus data or raw trajectory commands are committed.
- [x] **AC-7 Host metadata:** 2 host(s) ordered primary-first with OS/kernel/arch/platform, emulation flag, CPU/logical cores/cgroup, resolved tool paths/versions, pinned PATH, pj/generator SHA-256, git commit/dirty, manifest SHA-256, runs/warmups, per-case load/noisy in results.tsv, and UTC timestamps; emulated/noisy/dirty rows excluded from headline.
- [x] **AC-8 Docker isolation:** primary host records image `sha256:be9dccd9efd42a3cf342c7c0006f47d3d14704c03fa17ea0ec0a6488d16f646d`, base `sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09`, apt snapshot `https://snapshot.ubuntu.com/ubuntu/20261227T000000Z/ date=2026-12-27`, packages lock sha256 `6ea27d7b84002740d34a8b86aca45d56d7d4445407cfff9b171478505d7b867e`, cgroup cpu.max `400000 100000`, memory.max `4294967296`; container runs `--network none` with explicit CPU/memory limits, container-local `docker cp` inputs, no bind mounts, pinned base digests and exact snapshot packages, and no compiler in the runtime image.
- [x] **AC-9 Generated report and shared validator:** this report is deterministic from one shared validated model; rejects duplicate composite keys, mixed schema versions, missing metrics, invalid headline claims, and skipped rows without reasons; allows all-inconclusive datasets (`no headline claim`); `--check` drift guards active for report and export.
- [x] **AC-10 Tooling gate:** `benchmarks/common.rs` is std-only and included by the Cargo example; `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace --all-targets` cover it; complexity < 10; no `.unwrap()`/`.expect()` in production paths; no `#[allow(dead_code)]`; `selftest` calls every shared helper.
- [x] **AC-11 CI:** offline `just bench-suite-smoke` runs on `ubuntu-24.04` and `macos-15`; Docker smoke job runs on `ubuntu-24.04`; full runs are not CI gates; committed report/export `--check` regeneration gates are active.
- [x] **AC-12 TDD + atomic:** 19 tickets, 51 SP, one atomic commit per ticket with failing test first, full gate after each ticket, burndown row updated in the same step.
- [x] **AC-13 Presentation dataset:** presentation export `export-d3066068247a` with manifest hashes, data dictionary (columns == CSV headers), charts.json (all files/columns exist), and reconciliation verified.

## Method, versions, and limits

- Comparator oracle: live `/bin/sh -c '<pipeline>'` under `LC_ALL=C` on the same host and input; every timed run is checked for byte-identical stdout and equal exit code (equal non-zero exits pass).
- Environment: sanitized env, pinned `PATH`, per-run `HOME`/`TMPDIR`/`PWD` and `PIPEJOIN_CACHE_DIR`; stdin `/dev/null` except streamed-stdin self-tests.
- Arms: `shell` baseline, `pj_serial` (`--jobs 1`), `pj_j4` (`--jobs 4`), `pj_default`, and `pj_sh` wrapper where applicable. Default jobs are host-specific and never used for USD pricing; pricing arms: `pj_serial, pj_j4`.
- Rounds: warmups then timed rounds in balanced rotating order; wall via monotonic clock; CPU user+system via `getrusage(RUSAGE_CHILDREN)` deltas; no per-run peak RSS (lifetime-max caveat).
- Claims: paired ratios shell / arm per round, median paired ratio, percentile bootstrap 95% CI (4,000 resamples, fixed seed), MAD, n; CI spanning 1.0 or n < min_claim_runs is inconclusive; cold and warm JIT cache modes are never merged.
- Plan gate: `pj --explain --jobs N` is asserted once per case × slice × JIT cache mode × arm before timing (not inside every round); whole-fallback output is parsed without `Summary:` counters; forced JIT failure asserts the static Tier 2 explain plan and records `forced_jit_fallback`.
- Recorded run configuration: `docker-linux-aarch64` runs=7 warmups=2 min_claim_runs=5 seed=0x504a5355495445; `local-darwin-arm64` runs=7 warmups=2 min_claim_runs=5 seed=0x504a5355495445.
- Limits: warm page-cache only; per-host claims only (hosts, sources, cases, and slices are never pooled); curated eligible catalog only; no smoothing and no significance stars; `pj` output is byte-identical so no token-cost savings are claimed; Docker corpus I/O uses overlayfs and warmups hide first read.

## Guardrails

- Never pool hosts, sources, cases, or slice sizes; `host_id` and `source_id` exist on every exported row.
- `pj_default` jobs are host-specific and never used for USD pricing; only `pj_serial` and `pj_j4` enter pricing inputs.
- Raw runs: default n=7 (smoke n=1); show every sample; no smooth densities; no significance stars.
- Inconclusive = `outcome=inconclusive` (CI spans 1.0 or n < min_claim_runs); show neutrally, never as a win.
- `evidence_class` separates `measured`, `modeled`, and deferred `observed`; modeled rows are never headline claims.
- Cold and warm JIT rows stay separate (`jit_cache_mode`).
- Per-case `noisy`, emulated host, dirty source, and skipped rows are excluded from headline eligibility via `headline_eligible=0` + `exclusion_reason`.
- Claims cover only the curated eligible catalog, not all shell pipelines.
- No raw commands or corpus contents appear in this report; only aggregates and measured numbers.

## Raw inputs

- Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`, run `docker-20261229T194352Z`): [meta.tsv](../../benchmarks/results/docker-20261229T194352Z/meta.tsv), [results.tsv](../../benchmarks/results/docker-20261229T194352Z/results.tsv), [samples.tsv](../../benchmarks/results/docker-20261229T194352Z/samples.tsv)
- Darwin arm64 (local) (`local-darwin-arm64`, run `local-20261229t194130`): [meta.tsv](../../benchmarks/results/local-20261229t194130/meta.tsv), [results.tsv](../../benchmarks/results/local-20261229t194130/results.tsv), [samples.tsv](../../benchmarks/results/local-20261229t194130/samples.tsv)
- Presentation export: [manifest.json](../../benchmarks/exports/export-d3066068247a/manifest.json), [data_dictionary.json](../../benchmarks/exports/export-d3066068247a/data_dictionary.json), [DATA_DICTIONARY.md](../../benchmarks/exports/export-d3066068247a/DATA_DICTIONARY.md), [charts.json](../../benchmarks/exports/export-d3066068247a/charts.json) — chart-ready CSV/JSON without prose parsing.

