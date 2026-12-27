# Pipejoin Agent Benchmark Report

*Deterministic output from `bench_suite report` over 2 validated run dataset(s) using the shared validated model. Raw samples, hashes, and environment metadata are linked under Raw inputs.*

## Bottom line

**Measured (`evidence_class=measured`, per host, never pooled):**
- Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`, run `docker-20261227T092411Z`): 114 faster and 17 regression headline rows (faster=114, inconclusive=1, regression=17, baseline=44).
- Darwin arm64 (local) (`local-darwin-arm64`, run `local-20261227t092528`): 129 faster and 3 regression headline rows (faster=129, inconclusive=0, regression=3, baseline=44).

**Modeled (`evidence_class=modeled`, coding-agent lane):**
- Routing share from the pinned NL2Bash corpus and SWE-bench trajectory snapshot: static-eligible share 0.000000 (0/722 commands); snapshot Wilson 95% interval [0.000000, 0.005293], not a population CI; n_tasks=20 (20 trajectories, 1 model, 1 scaffold; `LC_ALL=C` required).
- Modeled per-1,000-task range (`evidence_class=modeled`): `pj_serial` wall_saved_s low/base/high = -8.3520/-8.3520/-8.3520 s; `pj_serial` container_usd low/base/high = -0.0000/-0.0002/-0.0019 USD; `pj_j4` wall_saved_s low/base/high = -8.1300/-8.1300/-8.1300 s; `pj_j4` container_usd low/base/high = -0.0000/-0.0002/-0.0018 USD.
- One-way sensitivity: see "How much does this save agents?".
- Live LLM A/B: deferred (`observed` evidence lane).

## How much does this save agents?

**Measured — seconds saved per 1,000 eligible pipeline calls** (`evidence_class=measured`, per host/segment/size; never pooled):

| Arm | Segment | Size | Metric | Value | Unit |
| --- | --- | --- | --- | ---: | --- |
| pj_j4 | analysis_aggregation | m | wall_saved_s | 13.987542 | s |
| pj_j4 | analysis_aggregation | m | cpu_saved_s | 18.246000 | s |
| pj_serial | analysis_aggregation | m | wall_saved_s | 8.303959 | s |
| pj_serial | analysis_aggregation | m | cpu_saved_s | 19.616000 | s |
| pj_j4 | analysis_aggregation | s | wall_saved_s | 1.188416 | s |
| pj_j4 | analysis_aggregation | s | cpu_saved_s | 3.382000 | s |
| pj_serial | analysis_aggregation | s | wall_saved_s | 1.215750 | s |
| pj_serial | analysis_aggregation | s | cpu_saved_s | 3.412000 | s |
| pj_j4 | analysis_aggregation | xs | wall_saved_s | 0.684542 | s |
| pj_j4 | analysis_aggregation | xs | cpu_saved_s | 1.543000 | s |
| pj_serial | analysis_aggregation | xs | wall_saved_s | 0.667541 | s |
| pj_serial | analysis_aggregation | xs | cpu_saved_s | 1.543000 | s |
| pj_j4 | search_extraction | m | wall_saved_s | 3.331562 | s |
| pj_j4 | search_extraction | m | cpu_saved_s | 4.784000 | s |
| pj_serial | search_extraction | m | wall_saved_s | -0.321604 | s |
| pj_serial | search_extraction | m | cpu_saved_s | 4.932000 | s |
| pj_j4 | search_extraction | s | wall_saved_s | 0.373292 | s |
| pj_j4 | search_extraction | s | cpu_saved_s | 1.299000 | s |
| pj_serial | search_extraction | s | wall_saved_s | 0.365104 | s |
| pj_serial | search_extraction | s | cpu_saved_s | 1.299500 | s |
| pj_j4 | search_extraction | xs | wall_saved_s | 0.278562 | s |
| pj_j4 | search_extraction | xs | cpu_saved_s | 0.694500 | s |
| pj_serial | search_extraction | xs | wall_saved_s | 0.277854 | s |
| pj_serial | search_extraction | xs | cpu_saved_s | 0.692500 | s |

Headline measured: `pj_serial` median wall saved 0.52 s (CPU 2.48 s) per 1,000 eligible calls; `pj_j4` median wall saved 0.94 s (CPU 2.46 s) per 1,000 eligible calls.

**Measured — snapshot routing share** (`evidence_class=measured`, snapshot interval):

- Static-eligible share of extracted commands: 0.000000 (0/722 commands); snapshot Wilson 95% interval [0.000000, 0.005293], not a population CI; n_tasks=20. Snapshot caveat: 20 trajectories, 1 model, 1 scaffold, 10 SWE-bench Verified instances — not a population estimate. `LC_ALL=C` is required; non-C locale falls back and is not folded into the counts.

**Modeled — per 1,000 coding tasks** (`evidence_class=modeled`, not headline, no observed rows):

| Arm | Scenario | Size | vCPU-hour USD | vCPUs | Critical path | Metric | Value | Unit |
| --- | --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | wall_saved_s | -8.352000 | s |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | cpu_saved_s | -6.083000 | s |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | agent_wall_saved_s | -2.088000 | s |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | container_vcpu_saved_s | -4.176000 | s |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | container_usd | -0.000023 | USD |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | shared_cpu_usd | -0.000034 | USD |
| pj_serial | low | xs | 0.020000 | 2 | 0.250000 | llm_cost_delta_usd | 0.000000 | USD |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | wall_saved_s | -8.130000 | s |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | cpu_saved_s | -6.191000 | s |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | agent_wall_saved_s | -2.032500 | s |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | container_vcpu_saved_s | -4.065000 | s |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | container_usd | -0.000023 | USD |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | shared_cpu_usd | -0.000034 | USD |
| pj_j4 | low | xs | 0.020000 | 2 | 0.250000 | llm_cost_delta_usd | 0.000000 | USD |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | wall_saved_s | -8.352000 | s |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | cpu_saved_s | -6.083000 | s |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | agent_wall_saved_s | -4.176000 | s |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | container_vcpu_saved_s | -16.704000 | s |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | container_usd | -0.000232 | USD |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | shared_cpu_usd | -0.000084 | USD |
| pj_serial | base | s | 0.050000 | 4 | 0.500000 | llm_cost_delta_usd | 0.000000 | USD |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | wall_saved_s | -8.130000 | s |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | cpu_saved_s | -6.191000 | s |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | agent_wall_saved_s | -4.065000 | s |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | container_vcpu_saved_s | -16.260000 | s |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | container_usd | -0.000226 | USD |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | shared_cpu_usd | -0.000086 | USD |
| pj_j4 | base | s | 0.050000 | 4 | 0.500000 | llm_cost_delta_usd | 0.000000 | USD |
| pj_serial | high | m | 0.100000 | 8 | 1 | wall_saved_s | -8.352000 | s |
| pj_serial | high | m | 0.100000 | 8 | 1 | cpu_saved_s | -6.083000 | s |
| pj_serial | high | m | 0.100000 | 8 | 1 | agent_wall_saved_s | -8.352000 | s |
| pj_serial | high | m | 0.100000 | 8 | 1 | container_vcpu_saved_s | -66.816000 | s |
| pj_serial | high | m | 0.100000 | 8 | 1 | container_usd | -0.001856 | USD |
| pj_serial | high | m | 0.100000 | 8 | 1 | shared_cpu_usd | -0.000169 | USD |
| pj_serial | high | m | 0.100000 | 8 | 1 | llm_cost_delta_usd | 0.000000 | USD |
| pj_j4 | high | m | 0.100000 | 8 | 1 | wall_saved_s | -8.130000 | s |
| pj_j4 | high | m | 0.100000 | 8 | 1 | cpu_saved_s | -6.191000 | s |
| pj_j4 | high | m | 0.100000 | 8 | 1 | agent_wall_saved_s | -8.130000 | s |
| pj_j4 | high | m | 0.100000 | 8 | 1 | container_vcpu_saved_s | -65.040000 | s |
| pj_j4 | high | m | 0.100000 | 8 | 1 | container_usd | -0.001807 | USD |
| pj_j4 | high | m | 0.100000 | 8 | 1 | shared_cpu_usd | -0.000172 | USD |
| pj_j4 | high | m | 0.100000 | 8 | 1 | llm_cost_delta_usd | 0.000000 | USD |

Headline modeled range: `pj_serial` wall_saved_s low/base/high = -8.3520/-8.3520/-8.3520 s; `pj_serial` container_usd low/base/high = -0.0000/-0.0002/-0.0019 USD; `pj_j4` wall_saved_s low/base/high = -8.1300/-8.1300/-8.1300 s; `pj_j4` container_usd low/base/high = -0.0000/-0.0002/-0.0018 USD.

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
| pj_serial | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | container_usd | -0.000093 | -0.000232 | -0.000464 | USD |
| pj_serial | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | wall_saved_s | -8.352000 | -8.352000 | -8.352000 | s |
| pj_serial | vcpus | 2 | 4 | 8 | container_usd | -0.000116 | -0.000232 | -0.000464 | USD |
| pj_serial | vcpus | 2 | 4 | 8 | wall_saved_s | -8.352000 | -8.352000 | -8.352000 | s |
| pj_serial | critical_path | 0.250000 | 0.500000 | 1 | container_usd | -0.000116 | -0.000232 | -0.000464 | USD |
| pj_serial | critical_path | 0.250000 | 0.500000 | 1 | wall_saved_s | -8.352000 | -8.352000 | -8.352000 | s |
| pj_serial | size_class | xs | s | m | container_usd | -0.000232 | -0.000232 | -0.000232 | USD |
| pj_serial | size_class | xs | s | m | wall_saved_s | -8.352000 | -8.352000 | -8.352000 | s |
| pj_j4 | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | container_usd | -0.000090 | -0.000226 | -0.000452 | USD |
| pj_j4 | vcpu_hour_usd | 0.020000 | 0.050000 | 0.100000 | wall_saved_s | -8.130000 | -8.130000 | -8.130000 | s |
| pj_j4 | vcpus | 2 | 4 | 8 | container_usd | -0.000113 | -0.000226 | -0.000452 | USD |
| pj_j4 | vcpus | 2 | 4 | 8 | wall_saved_s | -8.130000 | -8.130000 | -8.130000 | s |
| pj_j4 | critical_path | 0.250000 | 0.500000 | 1 | container_usd | -0.000113 | -0.000226 | -0.000452 | USD |
| pj_j4 | critical_path | 0.250000 | 0.500000 | 1 | wall_saved_s | -8.130000 | -8.130000 | -8.130000 | s |
| pj_j4 | size_class | xs | s | m | container_usd | -0.000226 | -0.000226 | -0.000226 | USD |
| pj_j4 | size_class | xs | s | m | wall_saved_s | -8.130000 | -8.130000 | -8.130000 | s |

## Hosts and run metadata

### Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`, run `docker-20261227T092411Z`)

- Role: primary (native Linux Docker); host headline eligible: `1`
- OS: Linux 6.10.14-linuxkit; arch `aarch64`; platform `linux/arm64`; emulated `0`
- CPU: aarch64; logical CPUs 4; cgroup cpu.max `400000 100000`; cpuset `0-15`; memory.max `4294967296`; max load 8.0
- Source: git commit `a3569ecc43dd5c019ac31a2209cd962db0dcc95c`; dirty `0`; manifest sha256 `1adac076f6c4f712a40ae20f0a7cccb35bec72725a4128546d29a7de08c9b9fb`
- Binaries: `pj 0.1.0` sha256 `8d780c3bbe6d8cf1259938028ddb4d2a98e5471fb2419003fcc89e157a78c77d`; generator sha256 `be84849d4669cd9bd327e2260f30bb767dbf07e2ac2442534d23c62eb463d873`
- Environment: pinned PATH `/usr/local/bin:/usr/bin:/bin`; shell `/usr/bin/sh` (`unknown`)
- Resolved tool paths: `sh=/usr/bin/sh;grep=/usr/bin/grep;cut=/usr/bin/cut;awk=/usr/bin/awk;sort=/usr/bin/sort;uniq=/usr/bin/uniq;wc=/usr/bin/wc;head=/usr/bin/head;tail=/usr/bin/tail;tr=/usr/bin/tr;sed=/usr/bin/sed;jq=/usr/local/bin/jq;gawk=/usr/bin/gawk;dash=/usr/bin/dash`
- Resolved tool versions: `sh=unknown;grep=grep (GNU grep) 3.11;cut=cut (GNU coreutils) 9.4;awk=GNU Awk 5.2.1, API 3.2, PMA Avon 8-g1, (GNU MPFR 4.2.1, GNU MP 6.3.0);sort=sort (GNU coreutils) 9.4;uniq=uniq (GNU coreutils) 9.4;wc=wc (GNU coreutils) 9.4;head=head (GNU coreutils) 9.4;tail=tail (GNU coreutils) 9.4;tr=tr (GNU coreutils) 9.4;sed=/usr/bin/sed (GNU sed) 4.9;jq=jq-1.7.1;gawk=GNU Awk 5.2.1, API 3.2, PMA Avon 8-g1, (GNU MPFR 4.2.1, GNU MP 6.3.0);dash=unknown`
- Container: image `sha256:d5208c29d510dc73ec1a0cdc7a5c62ac8897230acc8a695f0764676e56208a8e`; base `sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09`; apt snapshot `https://snapshot.ubuntu.com/ubuntu/20261227T000000Z/ date=2026-12-27`; packages `base-files=13ubuntu10.5;ca-certificates=20261130ubuntu0.24.04.1;coreutils=9.4-3ubuntu6.3;dash=0.5.12-6ubuntu5;gawk=1:5.2.1-2ubuntu0.1;grep=3.11-4build1;gzip=1.12-1ubuntu3.2;libc-bin=2.39-0ubuntu8.14;libc6=2.39-0ubuntu8.14;locales=2.39-0ubuntu8.14;sed=4.9-2ubuntu0.24.04.1;tar=1.35+dfsg-3ubuntu0.5`; packages lock sha256 `6ea27d7b84002740d34a8b86aca45d56d7d4445407cfff9b171478505d7b867e`
- Protocol: runs 7; warmups 2; min_claim_runs 5; bootstrap seed `0x504a5355495445`; slice targets `xs=16384;s=1048576;m=16777216;l=67108864`; raw sample rows 1862
- UTC: started `2026-12-27T09:24:13Z`; finished `2026-12-27T09:25:25Z`

### Darwin arm64 (local) (`local-darwin-arm64`, run `local-20261227t092528`)

- Role: secondary; host headline eligible: `1`
- OS: Darwin 25.6.0; arch `arm64`; platform `arm64`; emulated `0`
- CPU: Apple M4 Max; logical CPUs 16; cgroup cpu.max `—`; cpuset `—`; memory.max `—`; max load 32.0
- Source: git commit `a3569ecc43dd5c019ac31a2209cd962db0dcc95c`; dirty `0`; manifest sha256 `6a7f4c58eb7b8c90827b8aaf42cb1514d06936a32f67400b4aad9cc005a8e901`
- Binaries: `pj 0.1.0` sha256 `7bc1e8fc37c8fd20b1fc36c4bc7a9bac3faed25466de9ab7bbd4d17da541069a`; generator sha256 `2cf054d9c22e09d0e92dacf52e4e126417373e622a49bcd99484e83409be373c`
- Environment: pinned PATH `/usr/local/bin:/usr/bin:/bin`; shell `/bin/sh` (`GNU bash, version 3.2.57(1)-release (arm64-apple-darwin25)`)
- Resolved tool paths: `sh=/bin/sh;grep=/usr/bin/grep;cut=/usr/bin/cut;awk=/usr/bin/awk;sort=/usr/bin/sort;uniq=/usr/bin/uniq;wc=/usr/bin/wc;head=/usr/bin/head;tail=/usr/bin/tail;tr=/usr/bin/tr;sed=/usr/bin/sed;jq=/usr/bin/jq;dash=/bin/dash`
- Resolved tool versions: `sh=GNU bash, version 3.2.57(1)-release (arm64-apple-darwin25);grep=grep (BSD grep, GNU compatible) 2.6.0-FreeBSD;cut=unknown;awk=awk version 20200816;sort=2.3-Apple (199);uniq=unknown;wc=unknown;head=unknown;tail=unknown;tr=unknown;sed=unknown;jq=jq-1.7.1-apple;dash=unknown`
- Container: n/a (local host)
- Protocol: runs 7; warmups 2; min_claim_runs 5; bootstrap seed `0x504a5355495445`; slice targets `xs=16384;s=1048576;m=16777216;l=67108864`; raw sample rows 1862
- UTC: started `2026-12-27T09:25:28Z`; finished `2026-12-27T09:27:17Z`

## Measured results

Each table is per host and segment; hosts, slices, and cache modes are never pooled. Ratios are shell / arm (higher means `pj` is faster); CI is the 95% paired percentile bootstrap interval over per-round medians. `—` means blank or not applicable.

### Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`)

#### Search & Extraction (`search_extraction`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| search-log-count | l | none | shell | — | 7 | 21.07 | 21.07 | 0.15 | 1.00 [1.00, 1.00] | 31.97 | 31.97 | 0.45 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | l | none | pj_serial | 1 | 7 | 21.07 | 23.47 | 0.06 | 0.90 [0.88, 0.92] | 31.97 | 23.38 | 0.04 | 1.37 [1.34, 1.39] | 8.66 [8.04, 9.11] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-log-count | l | none | pj_j4 | 4 | 7 | 21.07 | 12.60 | 0.06 | 1.68 [1.64, 1.70] | 31.97 | 26.50 | 0.70 | 1.20 [1.18, 1.22] | 5.32 [4.91, 5.67] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | l | none | pj_default | 4 | 7 | 21.07 | 12.29 | 0.24 | 1.72 [1.67, 1.74] | 31.97 | 26.90 | 0.48 | 1.18 [1.16, 1.22] | 5.05 [4.42, 5.88] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | shell | — | 7 | 8.29 | 8.29 | 0.13 | 1.00 [1.00, 1.00] | 12.90 | 12.90 | 0.20 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | m | none | pj_serial | 1 | 7 | 8.29 | 6.81 | 0.29 | 1.21 [1.16, 1.26] | 12.90 | 6.74 | 0.29 | 1.94 [1.75, 2.00] | 6.25 [5.46, 6.40] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | pj_j4 | 4 | 7 | 8.29 | 3.98 | 0.10 | 2.07 [2.01, 2.12] | 12.90 | 6.05 | 0.44 | 2.13 [1.91, 2.29] | 6.76 [6.23, 6.84] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | pj_default | 4 | 7 | 8.29 | 3.92 | 0.09 | 2.08 [2.00, 2.12] | 12.90 | 6.35 | 0.42 | 1.97 [1.92, 2.12] | 6.31 [5.39, 6.98] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | shell | — | 7 | 1.02 | 1.02 | 0.02 | 1.00 [1.00, 1.00] | 1.65 | 1.65 | 0.04 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | s | none | pj_serial | 1 | 7 | 1.02 | 0.63 | 0.01 | 1.63 [1.52, 1.68] | 1.65 | 0.59 | 0.01 | 2.79 [2.70, 2.96] | 1.05 [1.00, 1.13] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | pj_j4 | 4 | 7 | 1.02 | 0.62 | 0.01 | 1.65 [1.59, 1.74] | 1.65 | 0.58 | 0.01 | 2.85 [2.83, 3.05] | 1.07 [1.05, 1.15] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | pj_default | 4 | 7 | 1.02 | 0.63 | 0.01 | 1.61 [1.54, 1.63] | 1.65 | 0.59 | 0.00 | 2.76 [2.66, 2.83] | 1.06 [1.03, 1.09] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | shell | — | 7 | 0.55 | 0.55 | 0.00 | 1.00 [1.00, 1.00] | 0.92 | 0.92 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | xs | none | pj_serial | 1 | 7 | 0.55 | 0.27 | 0.01 | 2.03 [1.96, 2.12] | 0.92 | 0.23 | 0.01 | 3.94 [3.90, 4.18] | 0.69 [0.64, 0.70] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | pj_j4 | 4 | 7 | 0.55 | 0.28 | 0.01 | 1.94 [1.88, 1.98] | 0.92 | 0.24 | 0.01 | 3.82 [3.66, 4.04] | 0.68 [0.66, 0.69] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | pj_default | 4 | 7 | 0.55 | 0.29 | 0.01 | 1.89 [1.85, 1.98] | 0.92 | 0.25 | 0.01 | 3.73 [3.62, 3.90] | 0.68 [0.66, 0.69] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | shell | — | 7 | 44.94 | 44.94 | 0.25 | 1.00 [1.00, 1.00] | 74.16 | 74.16 | 0.43 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | l | none | pj_serial | 1 | 7 | 44.94 | 19.68 | 0.42 | 2.29 [2.21, 2.34] | 74.16 | 19.59 | 0.42 | 3.73 [3.66, 3.87] | 54.10 [52.55, 54.99] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | pj_j4 | 4 | 7 | 44.94 | 23.13 | 0.12 | 1.94 [1.93, 1.96] | 74.16 | 30.35 | 0.14 | 2.45 [2.37, 2.48] | 43.84 [41.56, 44.32] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | pj_default | 4 | 7 | 44.94 | 22.75 | 0.24 | 1.97 [1.96, 1.99] | 74.16 | 30.39 | 0.30 | 2.45 [2.42, 2.47] | 43.66 [43.22, 44.05] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | shell | — | 7 | 12.19 | 12.19 | 0.12 | 1.00 [1.00, 1.00] | 19.71 | 19.71 | 0.63 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | m | none | pj_serial | 1 | 7 | 12.19 | 5.27 | 0.15 | 2.32 [2.20, 2.39] | 19.71 | 5.21 | 0.14 | 3.82 [3.63, 3.92] | 14.50 [14.06, 15.09] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | pj_j4 | 4 | 7 | 12.19 | 4.54 | 0.11 | 2.66 [2.59, 2.79] | 19.71 | 10.14 | 0.30 | 1.95 [1.82, 2.02] | 9.87 [8.57, 10.05] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | pj_default | 4 | 7 | 12.19 | 4.53 | 0.05 | 2.67 [2.62, 2.72] | 19.71 | 10.08 | 0.20 | 1.96 [1.90, 2.00] | 9.75 [9.04, 10.15] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | shell | — | 7 | 1.22 | 1.22 | 0.02 | 1.00 [1.00, 1.00] | 2.06 | 2.06 | 0.05 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | s | none | pj_serial | 1 | 7 | 1.22 | 0.56 | 0.01 | 2.22 [2.14, 2.37] | 2.06 | 0.52 | 0.01 | 4.05 [3.92, 4.21] | 1.55 [1.48, 1.67] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | pj_j4 | 4 | 7 | 1.22 | 0.57 | 0.02 | 2.22 [2.10, 2.45] | 2.06 | 0.53 | 0.02 | 4.14 [3.80, 4.32] | 1.56 [1.48, 1.70] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | pj_default | 4 | 7 | 1.22 | 0.57 | 0.02 | 2.17 [2.08, 2.40] | 2.06 | 0.52 | 0.01 | 3.99 [3.83, 4.17] | 1.52 [1.48, 1.68] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | shell | — | 7 | 0.56 | 0.56 | 0.01 | 1.00 [1.00, 1.00] | 0.94 | 0.94 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | xs | none | pj_serial | 1 | 7 | 0.56 | 0.28 | 0.01 | 1.98 [1.92, 2.05] | 0.94 | 0.24 | 0.01 | 3.84 [3.76, 4.03] | 0.69 [0.67, 0.71] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | pj_j4 | 4 | 7 | 0.56 | 0.27 | 0.02 | 2.11 [2.01, 2.22] | 0.94 | 0.23 | 0.01 | 4.24 [3.97, 4.37] | 0.70 [0.65, 0.73] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | pj_default | 4 | 7 | 0.56 | 0.28 | 0.00 | 2.00 [1.87, 2.16] | 0.94 | 0.23 | 0.01 | 3.84 [3.67, 4.25] | 0.69 [0.67, 0.72] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | shell | — | 7 | 28.91 | 28.91 | 0.48 | 1.00 [1.00, 1.00] | 44.21 | 44.21 | 1.17 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | l | none | pj_serial | 1 | 7 | 28.91 | 38.45 | 0.17 | 0.75 [0.74, 0.77] | 44.21 | 38.35 | 0.17 | 1.15 [1.12, 1.18] | 5.86 [4.40, 6.88] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-log-topk | l | none | pj_j4 | 4 | 7 | 28.91 | 19.68 | 0.09 | 1.48 [1.43, 1.49] | 44.21 | 45.62 | 0.55 | 0.98 [0.94, 1.01] | -0.96 [-2.79, 0.42] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | pj_default | 4 | 7 | 28.91 | 19.51 | 0.15 | 1.47 [1.46, 1.52] | 44.21 | 45.50 | 0.41 | 0.97 [0.94, 1.00] | -1.29 [-2.74, -0.10] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | shell | — | 7 | 7.79 | 7.79 | 0.17 | 1.00 [1.00, 1.00] | 13.55 | 13.55 | 0.47 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | m | none | pj_serial | 1 | 7 | 7.79 | 9.91 | 0.07 | 0.79 [0.79, 0.80] | 13.55 | 9.84 | 0.07 | 1.38 [1.33, 1.40] | 3.71 [3.22, 3.92] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-log-topk | m | none | pj_j4 | 4 | 7 | 7.79 | 5.44 | 0.07 | 1.47 [1.38, 1.47] | 13.55 | 10.83 | 0.31 | 1.21 [1.16, 1.28] | 2.33 [1.85, 2.98] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | pj_default | 4 | 7 | 7.79 | 5.40 | 0.03 | 1.44 [1.43, 1.51] | 13.55 | 9.96 | 0.66 | 1.37 [1.22, 1.43] | 3.59 [2.46, 4.34] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | shell | — | 7 | 1.24 | 1.24 | 0.06 | 1.00 [1.00, 1.00] | 3.53 | 3.53 | 0.25 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | s | none | pj_serial | 1 | 7 | 1.24 | 0.91 | 0.01 | 1.37 [1.35, 1.42] | 3.53 | 0.87 | 0.01 | 4.11 [3.86, 4.22] | 2.68 [2.47, 2.91] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | pj_j4 | 4 | 7 | 1.24 | 0.90 | 0.01 | 1.37 [1.36, 1.48] | 3.53 | 0.86 | 0.01 | 4.12 [3.91, 4.39] | 2.68 [2.48, 2.97] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | pj_default | 4 | 7 | 1.24 | 0.91 | 0.00 | 1.37 [1.35, 1.52] | 3.53 | 0.87 | 0.00 | 4.05 [3.90, 4.47] | 2.66 [2.50, 2.98] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | shell | — | 7 | 0.93 | 0.93 | 0.01 | 1.00 [1.00, 1.00] | 2.67 | 2.67 | 0.11 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | xs | none | pj_serial | 1 | 7 | 0.93 | 0.28 | 0.01 | 3.26 [3.12, 3.32] | 2.67 | 0.24 | 0.00 | 11.05 [10.77, 11.34] | 2.43 [2.33, 2.66] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | pj_j4 | 4 | 7 | 0.93 | 0.29 | 0.01 | 3.14 [3.11, 3.49] | 2.67 | 0.25 | 0.00 | 10.79 [10.43, 13.07] | 2.43 [2.33, 2.69] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | pj_default | 4 | 7 | 0.93 | 0.29 | 0.01 | 3.22 [2.93, 3.32] | 2.67 | 0.25 | 0.01 | 10.92 [9.87, 11.66] | 2.43 [2.24, 2.66] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | l | none | shell | — | 7 | 31.84 | 31.84 | 0.82 | 1.00 [1.00, 1.00] | 43.91 | 43.91 | 0.88 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | l | none | pj_serial | 1 | 7 | 31.84 | 65.84 | 0.35 | 0.48 [0.47, 0.50] | 43.91 | 65.75 | 0.58 | 0.66 [0.65, 0.68] | -22.09 [-23.38, -21.07] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | l | none | pj_j4 | 4 | 7 | 31.84 | 43.13 | 0.40 | 0.74 [0.72, 0.76] | 43.91 | 92.37 | 0.72 | 0.48 [0.46, 0.49] | -48.63 [-49.83, -46.92] | Tier 1; enabled; opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | l | none | pj_default | 4 | 7 | 31.84 | 43.38 | 0.20 | 0.73 [0.72, 0.76] | 43.91 | 91.95 | 0.61 | 0.48 [0.46, 0.48] | -47.94 [-49.92, -47.60] | Tier 1; enabled; opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | m | none | shell | — | 7 | 8.38 | 8.38 | 0.12 | 1.00 [1.00, 1.00] | 11.72 | 11.72 | 0.13 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | m | none | pj_serial | 1 | 7 | 8.38 | 16.14 | 0.19 | 0.52 [0.51, 0.53] | 11.72 | 16.09 | 0.19 | 0.72 [0.72, 0.74] | -4.49 [-4.61, -4.13] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | m | none | pj_j4 | 4 | 7 | 8.38 | 10.85 | 0.12 | 0.77 [0.75, 0.80] | 11.72 | 21.53 | 0.28 | 0.55 [0.51, 0.57] | -9.78 [-11.35, -9.26] | Tier 1; enabled; opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | m | none | pj_default | 4 | 7 | 8.38 | 10.88 | 0.03 | 0.77 [0.76, 0.80] | 11.72 | 21.83 | 0.46 | 0.54 [0.51, 0.56] | -9.90 [-11.00, -9.21] | Tier 1; enabled; opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | s | none | shell | — | 7 | 1.00 | 1.00 | 0.02 | 1.00 [1.00, 1.00] | 1.58 | 1.58 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | s | none | pj_serial | 1 | 7 | 1.00 | 1.22 | 0.02 | 0.79 [0.78, 0.84] | 1.58 | 1.18 | 0.01 | 1.30 [1.23, 1.33] | 0.37 [0.27, 0.39] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | s | none | pj_j4 | 4 | 7 | 1.00 | 1.25 | 0.01 | 0.80 [0.78, 0.82] | 1.58 | 1.20 | 0.01 | 1.32 [1.23, 1.34] | 0.38 [0.27, 0.40] | Tier 1; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | s | none | pj_default | 4 | 7 | 1.00 | 1.22 | 0.01 | 0.81 [0.78, 0.83] | 1.58 | 1.18 | 0.01 | 1.32 [1.27, 1.35] | 0.38 [0.31, 0.41] | Tier 1; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| search-text-rare | xs | none | shell | — | 7 | 0.55 | 0.55 | 0.02 | 1.00 [1.00, 1.00] | 0.89 | 0.89 | 0.01 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | xs | none | pj_serial | 1 | 7 | 0.55 | 0.28 | 0.01 | 1.91 [1.78, 1.95] | 0.89 | 0.24 | 0.01 | 3.74 [3.50, 3.87] | 0.66 [0.64, 0.67] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | pj_j4 | 4 | 7 | 0.55 | 0.29 | 0.02 | 1.86 [1.78, 1.94] | 0.89 | 0.25 | 0.01 | 3.65 [3.58, 3.79] | 0.65 [0.64, 0.68] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | pj_default | 4 | 7 | 0.55 | 0.30 | 0.01 | 1.77 [1.68, 1.91] | 0.89 | 0.26 | 0.01 | 3.53 [3.32, 3.65] | 0.64 [0.62, 0.69] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |

#### Analysis & Aggregation (`analysis_aggregation`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| analysis-distinct | l | none | shell | — | 7 | 28.46 | 28.46 | 0.21 | 1.00 [1.00, 1.00] | 42.64 | 42.64 | 0.39 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | l | none | pj_serial | 1 | 7 | 28.46 | 38.41 | 0.77 | 0.74 [0.72, 0.76] | 42.64 | 38.33 | 0.80 | 1.13 [1.09, 1.14] | 4.73 [3.47, 5.11] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| analysis-distinct | l | none | pj_j4 | 4 | 7 | 28.46 | 19.33 | 0.06 | 1.46 [1.45, 1.51] | 42.64 | 44.72 | 0.47 | 0.96 [0.93, 1.01] | -1.98 [-3.03, 0.55] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | l | none | pj_default | 4 | 7 | 28.46 | 19.19 | 0.13 | 1.49 [1.45, 1.50] | 42.64 | 45.13 | 0.43 | 0.96 [0.92, 0.97] | -1.72 [-3.80, -1.33] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | shell | — | 7 | 7.59 | 7.59 | 0.28 | 1.00 [1.00, 1.00] | 12.42 | 12.42 | 0.50 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | m | none | pj_serial | 1 | 7 | 7.59 | 9.62 | 0.11 | 0.78 [0.75, 0.81] | 12.42 | 9.56 | 0.11 | 1.30 [1.24, 1.31] | 2.92 [2.30, 3.02] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| analysis-distinct | m | none | pj_j4 | 4 | 7 | 7.59 | 5.33 | 0.15 | 1.42 [1.36, 1.45] | 12.42 | 11.34 | 0.13 | 1.10 [1.05, 1.25] | 1.10 [0.56, 2.67] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | pj_default | 4 | 7 | 7.59 | 5.28 | 0.04 | 1.44 [1.38, 1.47] | 12.42 | 10.43 | 0.59 | 1.19 [1.14, 1.23] | 1.99 [1.42, 2.31] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | shell | — | 7 | 1.16 | 1.16 | 0.04 | 1.00 [1.00, 1.00] | 2.67 | 2.67 | 0.12 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | s | none | pj_serial | 1 | 7 | 1.16 | 0.91 | 0.03 | 1.31 [1.20, 1.38] | 2.67 | 0.85 | 0.04 | 3.02 [2.79, 3.44] | 1.81 [1.60, 1.98] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | pj_j4 | 4 | 7 | 1.16 | 0.89 | 0.01 | 1.33 [1.22, 1.39] | 2.67 | 0.85 | 0.01 | 3.22 [2.85, 3.29] | 1.82 [1.55, 1.95] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | pj_default | 4 | 7 | 1.16 | 0.89 | 0.02 | 1.29 [1.23, 1.35] | 2.67 | 0.85 | 0.02 | 3.17 [2.86, 3.29] | 1.84 [1.62, 1.91] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | shell | — | 7 | 0.72 | 0.72 | 0.04 | 1.00 [1.00, 1.00] | 1.61 | 1.61 | 0.05 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | xs | none | pj_serial | 1 | 7 | 0.72 | 0.28 | 0.01 | 2.56 [2.50, 2.91] | 1.61 | 0.24 | 0.00 | 6.89 [6.72, 8.31] | 1.37 [1.34, 1.64] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | pj_j4 | 4 | 7 | 0.72 | 0.29 | 0.02 | 2.49 [2.37, 2.77] | 1.61 | 0.23 | 0.01 | 6.80 [6.51, 8.35] | 1.35 [1.34, 1.64] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | pj_default | 4 | 7 | 0.72 | 0.29 | 0.01 | 2.36 [2.32, 2.71] | 1.61 | 0.25 | 0.01 | 6.44 [6.14, 8.20] | 1.37 [1.32, 1.64] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | shell | — | 7 | 563.03 | 563.03 | 1.99 | 1.00 [1.00, 1.00] | 644.43 | 644.43 | 2.03 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | l | none | pj_serial | 1 | 7 | 563.03 | 377.48 | 0.69 | 1.49 [1.48, 1.51] | 644.43 | 377.19 | 0.55 | 1.71 [1.70, 1.73] | 267.06 [265.76, 274.44] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | pj_j4 | 4 | 7 | 563.03 | 381.83 | 1.34 | 1.48 [1.47, 1.49] | 644.43 | 381.70 | 1.34 | 1.69 [1.68, 1.70] | 262.05 [260.91, 268.20] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | pj_default | 4 | 7 | 563.03 | 380.09 | 2.19 | 1.47 [1.45, 1.50] | 644.43 | 379.91 | 2.15 | 1.69 [1.67, 1.71] | 263.43 [257.35, 270.65] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | shell | — | 7 | 141.45 | 141.45 | 0.27 | 1.00 [1.00, 1.00] | 161.01 | 161.01 | 0.46 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | m | none | pj_serial | 1 | 7 | 141.45 | 93.30 | 1.06 | 1.51 [1.50, 1.53] | 161.01 | 93.20 | 1.06 | 1.73 [1.71, 1.75] | 68.07 [67.38, 68.87] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | pj_j4 | 4 | 7 | 141.45 | 94.08 | 0.54 | 1.50 [1.50, 1.51] | 161.01 | 93.99 | 0.57 | 1.71 [1.71, 1.73] | 67.28 [66.45, 68.18] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | pj_default | 4 | 7 | 141.45 | 93.80 | 0.21 | 1.51 [1.51, 1.52] | 161.01 | 93.70 | 0.21 | 1.72 [1.71, 1.73] | 67.42 [66.97, 68.37] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | shell | — | 7 | 9.57 | 9.57 | 0.12 | 1.00 [1.00, 1.00] | 11.49 | 11.49 | 0.20 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | s | none | pj_serial | 1 | 7 | 9.57 | 5.64 | 0.02 | 1.69 [1.65, 1.74] | 11.49 | 5.59 | 0.02 | 2.05 [1.98, 2.10] | 5.90 [5.62, 6.14] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | pj_j4 | 4 | 7 | 9.57 | 5.59 | 0.03 | 1.69 [1.68, 1.76] | 11.49 | 5.55 | 0.03 | 2.05 [2.02, 2.12] | 5.89 [5.72, 6.20] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | pj_default | 4 | 7 | 9.57 | 5.59 | 0.02 | 1.72 [1.67, 1.75] | 11.49 | 5.54 | 0.02 | 2.08 [2.00, 2.12] | 5.98 [5.67, 6.19] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | shell | — | 7 | 1.10 | 1.10 | 0.04 | 1.00 [1.00, 1.00] | 1.86 | 1.86 | 0.07 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | xs | none | pj_serial | 1 | 7 | 1.10 | 0.37 | 0.01 | 3.05 [2.98, 3.42] | 1.86 | 0.32 | 0.01 | 5.79 [5.76, 7.04] | 1.55 [1.48, 1.99] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | pj_j4 | 4 | 7 | 1.10 | 0.36 | 0.01 | 3.14 [2.97, 3.42] | 1.86 | 0.32 | 0.01 | 6.08 [5.60, 7.50] | 1.56 [1.47, 2.02] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | pj_default | 4 | 7 | 1.10 | 0.37 | 0.01 | 3.07 [2.83, 3.35] | 1.86 | 0.33 | 0.01 | 5.91 [5.39, 7.42] | 1.54 [1.46, 2.00] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | shell | — | 7 | 567.70 | 567.70 | 2.49 | 1.00 [1.00, 1.00] | 653.89 | 653.89 | 1.70 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | l | none | pj_serial | 1 | 7 | 567.70 | 370.88 | 0.16 | 1.53 [1.52, 1.53] | 653.89 | 370.72 | 0.17 | 1.76 [1.76, 1.77] | 283.01 [280.48, 285.00] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | pj_j4 | 4 | 7 | 567.70 | 371.72 | 0.44 | 1.52 [1.52, 1.54] | 653.89 | 371.56 | 0.41 | 1.75 [1.75, 1.77] | 279.91 [279.74, 284.44] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | pj_default | 4 | 7 | 567.70 | 374.80 | 1.17 | 1.51 [1.51, 1.52] | 653.89 | 374.68 | 1.06 | 1.75 [1.74, 1.75] | 279.21 [276.36, 281.22] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | shell | — | 7 | 144.27 | 144.27 | 1.19 | 1.00 [1.00, 1.00] | 164.81 | 164.81 | 1.28 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | m | none | pj_serial | 1 | 7 | 144.27 | 92.71 | 0.19 | 1.54 [1.53, 1.57] | 164.81 | 92.61 | 0.18 | 1.77 [1.73, 1.79] | 71.61 [68.17, 73.66] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | pj_j4 | 4 | 7 | 144.27 | 93.75 | 1.37 | 1.55 [1.50, 1.56] | 164.81 | 93.65 | 1.36 | 1.77 [1.72, 1.78] | 71.83 [69.03, 72.78] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | pj_default | 4 | 7 | 144.27 | 93.72 | 0.11 | 1.52 [1.50, 1.56] | 164.81 | 93.62 | 0.11 | 1.74 [1.71, 1.78] | 69.59 [67.15, 72.92] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | shell | — | 7 | 9.77 | 9.77 | 0.12 | 1.00 [1.00, 1.00] | 12.61 | 12.61 | 0.31 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | s | none | pj_serial | 1 | 7 | 9.77 | 5.97 | 0.06 | 1.66 [1.61, 1.67] | 12.61 | 5.92 | 0.06 | 2.15 [2.08, 2.22] | 6.73 [6.46, 7.09] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | pj_j4 | 4 | 7 | 9.77 | 5.96 | 0.06 | 1.64 [1.62, 1.66] | 12.61 | 5.91 | 0.06 | 2.14 [2.10, 2.23] | 6.66 [6.51, 7.17] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | pj_default | 4 | 7 | 9.77 | 5.90 | 0.03 | 1.66 [1.62, 1.70] | 12.61 | 5.85 | 0.03 | 2.15 [2.09, 2.21] | 6.65 [6.49, 7.07] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | shell | — | 7 | 1.17 | 1.17 | 0.04 | 1.00 [1.00, 1.00] | 2.64 | 2.64 | 0.11 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | xs | none | pj_serial | 1 | 7 | 1.17 | 0.38 | 0.01 | 3.14 [2.88, 3.26] | 2.64 | 0.34 | 0.01 | 8.01 [7.73, 8.28] | 2.31 [2.28, 2.45] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | pj_j4 | 4 | 7 | 1.17 | 0.37 | 0.00 | 3.12 [2.51, 3.41] | 2.64 | 0.33 | 0.00 | 7.99 [6.17, 8.43] | 2.30 [2.16, 2.46] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | pj_default | 4 | 7 | 1.17 | 0.40 | 0.01 | 3.03 [2.87, 3.18] | 2.64 | 0.36 | 0.01 | 7.78 [7.12, 8.18] | 2.31 [2.27, 2.45] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | shell | — | 7 | 17.27 | 17.27 | 0.03 | 1.00 [1.00, 1.00] | 20.81 | 20.81 | 0.08 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | l | none | pj_serial | 1 | 7 | 17.27 | 9.34 | 0.39 | 1.90 [1.84, 1.94] | 20.81 | 9.26 | 0.39 | 2.32 [2.24, 2.39] | 11.63 [11.52, 12.22] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | pj_j4 | 4 | 7 | 17.27 | 8.88 | 0.09 | 1.91 [1.86, 1.96] | 20.81 | 8.82 | 0.26 | 2.32 [2.25, 2.46] | 11.69 [11.58, 12.46] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | pj_default | 4 | 7 | 17.27 | 8.67 | 0.12 | 1.97 [1.89, 2.02] | 20.81 | 8.60 | 0.11 | 2.42 [2.36, 2.48] | 12.20 [11.94, 12.53] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | shell | — | 7 | 6.58 | 6.58 | 0.16 | 1.00 [1.00, 1.00] | 7.95 | 7.95 | 0.18 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | m | none | pj_serial | 1 | 7 | 6.58 | 3.08 | 0.03 | 2.12 [2.08, 2.15] | 7.95 | 3.02 | 0.02 | 2.61 [2.58, 2.71] | 4.92 [4.77, 5.14] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | pj_j4 | 4 | 7 | 6.58 | 3.01 | 0.06 | 2.16 [2.08, 2.27] | 7.95 | 2.94 | 0.06 | 2.65 [2.60, 2.80] | 4.98 [4.84, 5.33] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | pj_default | 4 | 7 | 6.58 | 3.06 | 0.05 | 2.15 [2.08, 2.26] | 7.95 | 2.99 | 0.04 | 2.68 [2.56, 2.85] | 4.95 [4.75, 5.32] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | shell | — | 7 | 0.88 | 0.88 | 0.02 | 1.00 [1.00, 1.00] | 1.13 | 1.13 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | s | none | pj_serial | 1 | 7 | 0.88 | 0.45 | 0.01 | 2.05 [1.92, 2.08] | 1.13 | 0.40 | 0.02 | 2.89 [2.75, 2.98] | 0.73 [0.71, 0.75] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | pj_j4 | 4 | 7 | 0.88 | 0.44 | 0.02 | 2.00 [1.79, 2.11] | 1.13 | 0.39 | 0.02 | 2.91 [2.62, 2.94] | 0.73 [0.67, 0.76] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | pj_default | 4 | 7 | 0.88 | 0.48 | 0.03 | 1.86 [1.79, 1.96] | 1.13 | 0.43 | 0.03 | 2.70 [2.50, 2.76] | 0.70 [0.66, 0.74] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | shell | — | 7 | 0.47 | 0.47 | 0.01 | 1.00 [1.00, 1.00] | 0.62 | 0.62 | 0.01 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | xs | none | pj_serial | 1 | 7 | 0.47 | 0.26 | 0.01 | 1.80 [1.76, 1.83] | 0.62 | 0.22 | 0.00 | 2.84 [2.77, 2.91] | 0.40 [0.39, 0.42] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | pj_j4 | 4 | 7 | 0.47 | 0.26 | 0.00 | 1.82 [1.71, 1.85] | 0.62 | 0.22 | 0.00 | 2.83 [2.76, 2.98] | 0.40 [0.39, 0.43] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | pj_default | 4 | 7 | 0.47 | 0.27 | 0.01 | 1.68 [1.61, 1.70] | 0.62 | 0.23 | 0.01 | 2.68 [2.65, 2.81] | 0.39 [0.38, 0.40] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | shell | — | 7 | 79.88 | 79.88 | 0.75 | 1.00 [1.00, 1.00] | 104.44 | 104.44 | 0.55 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | l | warm | pj_serial | 1 | 7 | 79.88 | 25.19 | 0.18 | 3.19 [3.13, 3.24] | 104.44 | 25.08 | 0.19 | 4.18 [4.13, 4.29] | 80.05 [79.14, 80.29] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | pj_j4 | 4 | 7 | 79.88 | 25.01 | 0.16 | 3.18 [3.17, 3.30] | 104.44 | 24.91 | 0.15 | 4.19 [4.18, 4.34] | 79.93 [79.53, 80.30] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | pj_default | 4 | 7 | 79.88 | 24.88 | 0.17 | 3.23 [3.16, 3.25] | 104.44 | 24.77 | 0.18 | 4.25 [4.18, 4.26] | 79.95 [79.41, 80.60] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | shell | — | 7 | 79.02 | 79.02 | 1.45 | 1.00 [1.00, 1.00] | 105.13 | 105.13 | 2.83 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | l | cold | pj_serial | 1 | 7 | 79.02 | 26.65 | 0.64 | 3.06 [2.91, 3.24] | 105.13 | 25.12 | 0.24 | 4.18 [4.14, 4.53] | 80.01 [78.72, 89.45] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | pj_j4 | 4 | 7 | 79.02 | 25.86 | 0.19 | 3.08 [3.06, 3.28] | 105.13 | 25.01 | 0.25 | 4.22 [4.18, 4.54] | 80.12 [79.22, 89.54] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | pj_default | 4 | 7 | 79.02 | 25.83 | 0.22 | 3.07 [3.03, 3.37] | 105.13 | 24.98 | 0.19 | 4.19 [4.16, 4.55] | 79.93 [78.83, 89.60] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | shell | — | 7 | 23.85 | 23.85 | 0.99 | 1.00 [1.00, 1.00] | 31.97 | 31.97 | 1.04 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | m | warm | pj_serial | 1 | 7 | 23.85 | 6.77 | 0.12 | 3.46 [3.41, 3.55] | 31.97 | 6.68 | 0.12 | 4.60 [4.56, 4.79] | 24.79 [23.33, 25.81] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | pj_j4 | 4 | 7 | 23.85 | 6.51 | 0.03 | 3.47 [3.46, 3.76] | 31.97 | 6.45 | 0.05 | 4.69 [4.62, 5.06] | 25.16 [23.32, 26.17] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | pj_default | 4 | 7 | 23.85 | 6.77 | 0.24 | 3.48 [3.45, 3.62] | 31.97 | 6.69 | 0.23 | 4.63 [4.62, 4.88] | 25.22 [23.36, 25.93] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | shell | — | 7 | 21.77 | 21.77 | 0.64 | 1.00 [1.00, 1.00] | 28.56 | 28.56 | 1.22 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | m | cold | pj_serial | 1 | 7 | 21.77 | 7.42 | 0.08 | 2.92 [2.81, 3.07] | 28.56 | 6.67 | 0.04 | 4.33 [4.17, 4.46] | 21.99 [20.79, 23.31] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | pj_j4 | 4 | 7 | 21.77 | 7.22 | 0.09 | 3.03 [2.94, 3.32] | 28.56 | 6.55 | 0.11 | 4.31 [4.16, 4.78] | 22.01 [20.68, 23.78] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | pj_default | 4 | 7 | 21.77 | 7.07 | 0.18 | 2.99 [2.95, 3.24] | 28.56 | 6.48 | 0.11 | 4.29 [4.14, 4.71] | 21.84 [20.97, 23.55] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | shell | — | 7 | 2.31 | 2.31 | 0.14 | 1.00 [1.00, 1.00] | 2.97 | 2.97 | 0.13 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | s | warm | pj_serial | 1 | 7 | 2.31 | 0.71 | 0.03 | 3.20 [2.90, 3.42] | 2.97 | 0.67 | 0.03 | 4.36 [3.92, 4.68] | 2.32 [1.94, 2.39] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | pj_j4 | 4 | 7 | 2.31 | 0.71 | 0.02 | 3.23 [2.86, 3.33] | 2.97 | 0.67 | 0.01 | 4.40 [3.90, 4.55] | 2.30 [1.93, 2.42] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | pj_default | 4 | 7 | 2.31 | 0.71 | 0.02 | 2.91 [2.87, 3.37] | 2.97 | 0.67 | 0.01 | 3.97 [3.91, 4.59] | 2.11 [1.94, 2.42] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | shell | — | 7 | 2.07 | 2.07 | 0.07 | 1.00 [1.00, 1.00] | 2.64 | 2.64 | 0.10 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | s | cold | pj_serial | 1 | 7 | 2.07 | 1.47 | 0.17 | 1.45 [1.29, 1.67] | 2.64 | 0.85 | 0.03 | 3.10 [2.94, 3.18] | 1.79 [1.74, 1.86] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | pj_j4 | 4 | 7 | 2.07 | 1.45 | 0.07 | 1.55 [1.37, 1.58] | 2.64 | 0.86 | 0.03 | 3.16 [2.87, 3.26] | 1.82 [1.68, 1.95] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | pj_default | 4 | 7 | 2.07 | 1.43 | 0.12 | 1.37 [0.66, 1.66] | 2.64 | 0.88 | 0.03 | 2.94 [2.88, 3.42] | 1.71 [1.66, 1.99] | Tier 2; serial (small input); opaque=0; boundaries=0 | inconclusive | — | — |
| analysis-sum | xs | warm | shell | — | 7 | 0.73 | 0.73 | 0.01 | 1.00 [1.00, 1.00] | 0.86 | 0.86 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | xs | warm | pj_serial | 1 | 7 | 0.73 | 0.31 | 0.01 | 2.21 [2.20, 2.43] | 0.86 | 0.28 | 0.00 | 3.06 [3.03, 3.42] | 0.58 [0.55, 0.66] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | pj_j4 | 4 | 7 | 0.73 | 0.32 | 0.01 | 2.16 [1.94, 2.34] | 0.86 | 0.28 | 0.01 | 2.98 [2.69, 3.11] | 0.57 [0.54, 0.62] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | pj_default | 4 | 7 | 0.73 | 0.33 | 0.00 | 2.14 [2.10, 2.24] | 0.86 | 0.29 | 0.01 | 3.01 [2.90, 3.10] | 0.58 [0.55, 0.62] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | cold | shell | — | 7 | 0.74 | 0.74 | 0.01 | 1.00 [1.00, 1.00] | 0.91 | 0.91 | 0.02 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | xs | cold | pj_serial | 1 | 7 | 0.74 | 1.08 | 0.14 | 0.68 [0.61, 0.74] | 0.91 | 0.47 | 0.02 | 2.01 [1.91, 2.04] | 0.45 [0.43, 0.49] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| analysis-sum | xs | cold | pj_j4 | 4 | 7 | 0.74 | 1.03 | 0.05 | 0.71 [0.31, 0.78] | 0.91 | 0.44 | 0.01 | 2.06 [1.94, 2.16] | 0.47 [0.43, 0.52] | Tier 2; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| analysis-sum | xs | cold | pj_default | 4 | 7 | 0.74 | 1.05 | 0.08 | 0.75 [0.61, 0.77] | 0.91 | 0.47 | 0.01 | 2.01 [1.78, 2.07] | 0.45 [0.39, 0.50] | Tier 2; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| analysis-wordcount | l | none | shell | — | 7 | 92.10 | 92.10 | 0.19 | 1.00 [1.00, 1.00] | 134.39 | 134.39 | 0.55 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | l | none | pj_serial | 1 | 7 | 92.10 | 56.33 | 1.23 | 1.62 [1.60, 1.73] | 134.39 | 56.23 | 1.24 | 2.38 [2.35, 2.53] | 77.73 [77.12, 81.37] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | l | none | pj_j4 | 4 | 7 | 92.10 | 38.24 | 0.47 | 2.40 [2.38, 2.47] | 134.39 | 62.34 | 0.92 | 2.16 [2.11, 2.20] | 72.25 [70.77, 73.14] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | l | none | pj_default | 4 | 7 | 92.10 | 38.77 | 0.61 | 2.36 [2.33, 2.42] | 134.39 | 64.87 | 1.06 | 2.07 [2.05, 2.16] | 69.52 [68.86, 72.35] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | shell | — | 7 | 25.30 | 25.30 | 0.70 | 1.00 [1.00, 1.00] | 36.53 | 36.53 | 0.93 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | m | none | pj_serial | 1 | 7 | 25.30 | 17.00 | 0.64 | 1.49 [1.48, 1.55] | 36.53 | 16.91 | 0.64 | 2.16 [2.13, 2.23] | 19.92 [19.12, 20.79] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | pj_j4 | 4 | 7 | 25.30 | 11.31 | 0.07 | 2.24 [2.17, 2.35] | 36.53 | 18.28 | 0.73 | 1.99 [1.87, 2.10] | 18.61 [16.58, 19.65] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | pj_default | 4 | 7 | 25.30 | 11.37 | 0.02 | 2.23 [2.20, 2.34] | 36.53 | 18.95 | 0.65 | 1.93 [1.80, 2.07] | 17.58 [16.06, 19.75] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | shell | — | 7 | 2.42 | 2.42 | 0.09 | 1.00 [1.00, 1.00] | 4.57 | 4.57 | 0.10 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | s | none | pj_serial | 1 | 7 | 2.42 | 1.20 | 0.02 | 2.04 [2.01, 2.12] | 4.57 | 1.16 | 0.02 | 3.95 [3.75, 4.15] | 3.41 [3.28, 3.66] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | pj_j4 | 4 | 7 | 2.42 | 1.23 | 0.06 | 2.04 [1.87, 2.14] | 4.57 | 1.19 | 0.06 | 4.03 [3.41, 4.19] | 3.44 [3.05, 3.69] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | pj_default | 4 | 7 | 2.42 | 1.23 | 0.03 | 1.95 [1.85, 2.08] | 4.57 | 1.19 | 0.02 | 3.84 [3.61, 4.04] | 3.36 [3.24, 3.63] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | shell | — | 7 | 0.97 | 0.97 | 0.04 | 1.00 [1.00, 1.00] | 2.58 | 2.58 | 0.20 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | xs | none | pj_serial | 1 | 7 | 0.97 | 0.30 | 0.01 | 3.18 [3.02, 3.49] | 2.58 | 0.26 | 0.01 | 10.03 [9.26, 11.41] | 2.31 [2.14, 2.87] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | pj_j4 | 4 | 7 | 0.97 | 0.28 | 0.00 | 3.29 [3.20, 3.53] | 2.58 | 0.24 | 0.01 | 9.99 [9.65, 12.85] | 2.33 [2.14, 2.90] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | pj_default | 4 | 7 | 0.97 | 0.30 | 0.02 | 3.25 [2.92, 3.54] | 2.58 | 0.25 | 0.02 | 10.16 [8.98, 11.49] | 2.33 [2.14, 2.88] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |

### Darwin arm64 (local) (`local-darwin-arm64`)

#### Search & Extraction (`search_extraction`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| search-log-count | l | none | shell | — | 7 | 114.07 | 114.07 | 2.07 | 1.00 [1.00, 1.00] | 123.51 | 123.51 | 2.06 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | l | none | pj_serial | 1 | 7 | 114.07 | 26.18 | 0.26 | 4.36 [4.31, 5.14] | 123.51 | 25.32 | 0.26 | 4.92 [4.86, 5.71] | 98.55 [96.46, 119.31] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | l | none | pj_j4 | 4 | 7 | 114.07 | 16.06 | 0.35 | 7.21 [6.98, 8.36] | 123.51 | 30.95 | 0.09 | 4.00 [3.93, 4.66] | 92.56 [90.55, 113.62] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | l | none | pj_default | 16 | 7 | 114.07 | 12.56 | 0.19 | 8.94 [8.82, 10.96] | 123.51 | 35.17 | 0.09 | 3.55 [3.47, 4.24] | 88.69 [86.72, 110.59] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | shell | — | 7 | 42.51 | 42.51 | 0.78 | 1.00 [1.00, 1.00] | 46.21 | 46.21 | 1.13 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | m | none | pj_serial | 1 | 7 | 42.51 | 8.74 | 0.29 | 4.88 [4.74, 5.11] | 46.21 | 7.90 | 0.14 | 5.83 [5.68, 6.03] | 37.99 [37.18, 39.52] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | pj_j4 | 4 | 7 | 42.51 | 5.95 | 0.22 | 7.14 [6.97, 7.70] | 46.21 | 9.67 | 0.20 | 4.72 [4.70, 5.01] | 36.37 [35.07, 37.93] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | m | none | pj_default | 16 | 7 | 42.51 | 5.25 | 0.08 | 8.14 [7.92, 8.31] | 46.21 | 11.67 | 0.08 | 3.94 [3.90, 4.15] | 34.49 [33.51, 35.71] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | shell | — | 7 | 6.60 | 6.60 | 0.06 | 1.00 [1.00, 1.00] | 7.27 | 7.27 | 0.17 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | s | none | pj_serial | 1 | 7 | 6.60 | 2.13 | 0.02 | 3.12 [3.07, 3.37] | 7.27 | 1.56 | 0.02 | 4.64 [4.60, 5.12] | 5.70 [5.56, 6.65] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | pj_j4 | 4 | 7 | 6.60 | 2.19 | 0.13 | 3.16 [2.77, 3.57] | 7.27 | 1.58 | 0.06 | 4.68 [4.07, 5.42] | 5.59 [5.48, 6.74] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | s | none | pj_default | 16 | 7 | 6.60 | 2.10 | 0.03 | 3.16 [3.08, 3.63] | 7.27 | 1.55 | 0.03 | 4.68 [4.54, 5.35] | 5.72 [5.54, 6.72] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | shell | — | 7 | 4.85 | 4.85 | 0.03 | 1.00 [1.00, 1.00] | 5.29 | 5.29 | 0.10 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-count | xs | none | pj_serial | 1 | 7 | 4.85 | 1.77 | 0.04 | 2.74 [2.71, 2.81] | 5.29 | 1.20 | 0.03 | 4.40 [4.24, 4.78] | 4.03 [4.01, 4.54] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | pj_j4 | 4 | 7 | 4.85 | 1.82 | 0.09 | 2.69 [2.64, 2.80] | 5.29 | 1.19 | 0.01 | 4.40 [4.11, 4.51] | 4.10 [3.97, 4.44] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-count | xs | none | pj_default | 16 | 7 | 4.85 | 1.78 | 0.04 | 2.83 [2.71, 2.86] | 5.29 | 1.17 | 0.01 | 4.46 [4.17, 4.53] | 4.03 [3.99, 4.47] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | shell | — | 7 | 334.46 | 334.46 | 1.71 | 1.00 [1.00, 1.00] | 417.15 | 417.15 | 1.97 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | l | none | pj_serial | 1 | 7 | 334.46 | 24.10 | 0.24 | 13.88 [13.50, 14.88] | 417.15 | 23.14 | 0.18 | 18.07 [17.54, 19.04] | 393.24 [391.51, 420.82] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | pj_j4 | 4 | 7 | 334.46 | 27.16 | 0.22 | 12.41 [12.08, 13.22] | 417.15 | 35.06 | 0.24 | 11.96 [11.71, 12.61] | 382.26 [379.76, 408.92] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | l | none | pj_default | 16 | 7 | 334.46 | 20.19 | 0.09 | 16.71 [16.57, 17.63] | 417.15 | 41.36 | 0.51 | 10.13 [10.03, 10.58] | 376.12 [373.82, 402.18] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | shell | — | 7 | 67.43 | 67.43 | 11.58 | 1.00 [1.00, 1.00] | 87.33 | 87.33 | 11.18 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | m | none | pj_serial | 1 | 7 | 67.43 | 7.55 | 0.17 | 8.92 [7.41, 10.41] | 87.33 | 6.66 | 0.21 | 13.12 [11.65, 14.54] | 80.67 [68.95, 91.17] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | pj_j4 | 4 | 7 | 67.43 | 6.12 | 0.32 | 11.08 [8.67, 13.20] | 87.33 | 9.96 | 0.26 | 8.88 [7.56, 10.06] | 77.51 [65.68, 87.90] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | m | none | pj_default | 16 | 7 | 67.43 | 6.30 | 0.10 | 10.80 [8.80, 12.52] | 87.33 | 14.09 | 0.18 | 5.70 [5.44, 6.51] | 72.01 [61.48, 82.14] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | shell | — | 7 | 8.17 | 8.17 | 0.09 | 1.00 [1.00, 1.00] | 9.46 | 9.46 | 0.06 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | s | none | pj_serial | 1 | 7 | 8.17 | 2.07 | 0.05 | 3.91 [3.75, 3.98] | 9.46 | 1.43 | 0.01 | 6.61 [6.50, 6.71] | 8.07 [7.99, 8.15] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | pj_j4 | 4 | 7 | 8.17 | 2.06 | 0.04 | 3.94 [3.76, 3.99] | 9.46 | 1.47 | 0.05 | 6.63 [6.44, 6.72] | 8.07 [7.96, 8.16] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | s | none | pj_default | 16 | 7 | 8.17 | 2.01 | 0.02 | 4.00 [3.96, 4.08] | 9.46 | 1.41 | 0.01 | 6.74 [6.67, 6.83] | 8.04 [8.01, 8.22] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | shell | — | 7 | 4.92 | 4.92 | 0.12 | 1.00 [1.00, 1.00] | 5.29 | 5.29 | 0.09 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-filter | xs | none | pj_serial | 1 | 7 | 4.92 | 1.79 | 0.10 | 2.83 [2.58, 2.87] | 5.29 | 1.19 | 0.04 | 4.59 [4.28, 4.61] | 4.13 [3.99, 4.20] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | pj_j4 | 4 | 7 | 4.92 | 1.72 | 0.04 | 2.90 [2.74, 2.96] | 5.29 | 1.14 | 0.01 | 4.60 [4.59, 4.68] | 4.16 [4.07, 4.20] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-filter | xs | none | pj_default | 16 | 7 | 4.92 | 1.70 | 0.06 | 2.88 [2.79, 2.92] | 5.29 | 1.14 | 0.01 | 4.65 [4.59, 4.71] | 4.16 [4.08, 4.24] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | shell | — | 7 | 58.74 | 58.74 | 1.59 | 1.00 [1.00, 1.00] | 84.44 | 84.44 | 2.01 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | l | none | pj_serial | 1 | 7 | 58.74 | 43.47 | 0.31 | 1.33 [1.29, 1.39] | 84.44 | 42.51 | 0.30 | 1.98 [1.91, 2.04] | 41.52 [38.85, 44.12] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | pj_j4 | 4 | 7 | 58.74 | 24.02 | 0.04 | 2.45 [2.32, 2.48] | 84.44 | 49.55 | 0.11 | 1.68 [1.65, 1.75] | 34.37 [31.71, 36.98] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | l | none | pj_default | 16 | 7 | 58.74 | 18.60 | 0.28 | 3.14 [3.01, 3.25] | 84.44 | 56.00 | 0.19 | 1.51 [1.44, 1.57] | 28.52 [24.75, 30.80] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | shell | — | 7 | 16.67 | 16.67 | 0.34 | 1.00 [1.00, 1.00] | 26.28 | 26.28 | 0.35 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | m | none | pj_serial | 1 | 7 | 16.67 | 11.97 | 0.26 | 1.40 [1.36, 1.41] | 26.28 | 11.05 | 0.14 | 2.39 [2.33, 2.44] | 15.30 [14.90, 15.93] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | pj_j4 | 4 | 7 | 16.67 | 7.49 | 0.11 | 2.17 [2.17, 2.25] | 26.28 | 13.31 | 0.21 | 1.98 [1.96, 2.05] | 13.04 [12.73, 14.11] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | m | none | pj_default | 16 | 7 | 16.67 | 6.36 | 0.16 | 2.62 [2.51, 2.73] | 26.28 | 16.23 | 0.14 | 1.62 [1.59, 1.69] | 10.05 [9.73, 11.05] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | shell | — | 7 | 6.26 | 6.26 | 0.11 | 1.00 [1.00, 1.00] | 12.53 | 12.53 | 0.46 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | s | none | pj_serial | 1 | 7 | 6.26 | 2.42 | 0.05 | 2.55 [2.53, 2.66] | 12.53 | 1.83 | 0.02 | 6.69 [6.51, 6.85] | 10.63 [10.27, 11.16] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | pj_j4 | 4 | 7 | 6.26 | 2.46 | 0.09 | 2.57 [2.54, 2.68] | 12.53 | 1.80 | 0.04 | 6.84 [6.81, 7.00] | 10.69 [10.31, 11.34] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | s | none | pj_default | 16 | 7 | 6.26 | 2.40 | 0.09 | 2.64 [2.59, 2.66] | 12.53 | 1.84 | 0.03 | 6.91 [6.48, 7.04] | 10.60 [10.29, 11.35] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | shell | — | 7 | 6.30 | 6.30 | 0.06 | 1.00 [1.00, 1.00] | 10.85 | 10.85 | 0.34 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-log-topk | xs | none | pj_serial | 1 | 7 | 6.30 | 1.76 | 0.09 | 3.50 [3.36, 3.66] | 10.85 | 1.20 | 0.07 | 9.05 [8.86, 9.51] | 9.70 [9.55, 10.21] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | pj_j4 | 4 | 7 | 6.30 | 1.74 | 0.02 | 3.58 [3.56, 3.67] | 10.85 | 1.17 | 0.01 | 9.54 [8.89, 10.08] | 9.67 [9.55, 10.58] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-log-topk | xs | none | pj_default | 16 | 7 | 6.30 | 1.70 | 0.05 | 3.71 [3.58, 3.79] | 10.85 | 1.15 | 0.02 | 9.61 [9.39, 10.32] | 9.70 [9.56, 10.60] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | l | none | shell | — | 7 | 180.81 | 180.81 | 1.48 | 1.00 [1.00, 1.00] | 194.08 | 194.08 | 2.50 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | l | none | pj_serial | 1 | 7 | 180.81 | 67.92 | 0.21 | 2.65 [2.64, 2.70] | 194.08 | 66.99 | 0.25 | 2.91 [2.87, 2.96] | 127.40 [125.19, 130.20] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | l | none | pj_j4 | 4 | 7 | 180.81 | 46.53 | 0.25 | 3.86 [3.78, 3.91] | 194.08 | 94.54 | 0.10 | 2.06 [2.03, 2.08] | 99.62 [97.67, 102.18] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | l | none | pj_default | 16 | 7 | 180.81 | 37.09 | 0.39 | 4.84 [4.69, 4.92] | 194.08 | 104.39 | 0.67 | 1.88 [1.86, 1.88] | 89.52 [88.68, 92.26] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | m | none | shell | — | 7 | 47.70 | 47.70 | 0.97 | 1.00 [1.00, 1.00] | 51.22 | 51.22 | 0.71 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | m | none | pj_serial | 1 | 7 | 47.70 | 17.84 | 0.10 | 2.69 [2.64, 2.89] | 51.22 | 17.04 | 0.06 | 3.03 [2.97, 3.26] | 34.32 [33.51, 38.57] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | m | none | pj_j4 | 4 | 7 | 47.70 | 12.80 | 0.25 | 3.76 [3.61, 4.09] | 51.22 | 24.23 | 0.31 | 2.13 [2.08, 2.31] | 27.12 [26.28, 31.75] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | m | none | pj_default | 16 | 7 | 47.70 | 10.87 | 0.02 | 4.45 [4.39, 4.80] | 51.22 | 29.12 | 0.07 | 1.81 [1.74, 1.91] | 22.65 [21.85, 26.52] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | s | none | shell | — | 7 | 8.01 | 8.01 | 0.15 | 1.00 [1.00, 1.00] | 8.63 | 8.63 | 0.12 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | s | none | pj_serial | 1 | 7 | 8.01 | 2.71 | 0.06 | 2.95 [2.73, 3.00] | 8.63 | 2.15 | 0.07 | 4.04 [3.72, 4.07] | 6.45 [6.32, 6.57] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | s | none | pj_j4 | 4 | 7 | 8.01 | 2.72 | 0.06 | 2.91 [2.83, 2.98] | 8.63 | 2.15 | 0.04 | 3.97 [3.86, 4.07] | 6.49 [6.30, 6.54] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | s | none | pj_default | 16 | 7 | 8.01 | 2.71 | 0.06 | 2.96 [2.81, 3.05] | 8.63 | 2.14 | 0.02 | 4.04 [3.84, 4.15] | 6.50 [6.17, 6.60] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | shell | — | 7 | 4.86 | 4.86 | 0.12 | 1.00 [1.00, 1.00] | 5.34 | 5.34 | 0.08 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| search-text-rare | xs | none | pj_serial | 1 | 7 | 4.86 | 1.81 | 0.04 | 2.71 [2.69, 2.78] | 5.34 | 1.25 | 0.03 | 4.36 [4.33, 4.44] | 4.11 [4.07, 4.32] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | pj_j4 | 4 | 7 | 4.86 | 1.85 | 0.06 | 2.77 [2.62, 2.77] | 5.34 | 1.25 | 0.04 | 4.38 [4.24, 4.56] | 4.13 [4.08, 4.35] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| search-text-rare | xs | none | pj_default | 16 | 7 | 4.86 | 1.78 | 0.06 | 2.72 [2.68, 2.86] | 5.34 | 1.24 | 0.05 | 4.42 [4.26, 4.58] | 4.13 [4.08, 4.28] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |

#### Analysis & Aggregation (`analysis_aggregation`)

| Case | Slice | Cache | Arm | Jobs | n | Shell wall ms | Wall ms | Wall MAD | Wall ratio [95% CI] | Shell CPU ms | CPU ms | CPU MAD | CPU ratio [95% CI] | CPU delta ms [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | --- | --- | --- | --- | --- | --- |
| analysis-distinct | l | none | shell | — | 7 | 55.47 | 55.47 | 2.33 | 1.00 [1.00, 1.00] | 79.05 | 79.05 | 0.97 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | l | none | pj_serial | 1 | 7 | 55.47 | 43.27 | 0.05 | 1.29 [1.22, 1.33] | 79.05 | 42.33 | 0.12 | 1.87 [1.76, 1.88] | 36.89 [31.29, 37.38] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | l | none | pj_j4 | 4 | 7 | 55.47 | 23.84 | 0.15 | 2.34 [2.11, 2.41] | 79.05 | 49.62 | 0.35 | 1.58 [1.50, 1.62] | 29.08 [24.98, 30.67] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | l | none | pj_default | 16 | 7 | 55.47 | 18.38 | 0.32 | 3.08 [2.86, 3.20] | 79.05 | 55.02 | 0.75 | 1.42 [1.39, 1.44] | 23.41 [20.17, 24.12] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | shell | — | 7 | 16.21 | 16.21 | 0.38 | 1.00 [1.00, 1.00] | 23.29 | 23.29 | 0.56 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | m | none | pj_serial | 1 | 7 | 16.21 | 11.82 | 0.11 | 1.39 [1.32, 1.42] | 23.29 | 10.98 | 0.09 | 2.12 [2.02, 2.22] | 12.29 [11.55, 13.08] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | pj_j4 | 4 | 7 | 16.21 | 7.65 | 0.22 | 2.21 [2.06, 2.33] | 23.29 | 13.56 | 0.20 | 1.76 [1.66, 1.82] | 10.05 [8.90, 10.72] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | m | none | pj_default | 16 | 7 | 16.21 | 6.43 | 0.20 | 2.54 [2.44, 2.69] | 23.29 | 16.29 | 0.10 | 1.43 [1.38, 1.48] | 7.02 [6.18, 7.66] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | shell | — | 7 | 6.25 | 6.25 | 0.15 | 1.00 [1.00, 1.00] | 9.62 | 9.62 | 0.18 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | s | none | pj_serial | 1 | 7 | 6.25 | 2.43 | 0.06 | 2.53 [2.43, 2.58] | 9.62 | 1.81 | 0.04 | 5.30 [5.18, 5.38] | 7.80 [7.58, 8.06] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | pj_j4 | 4 | 7 | 6.25 | 2.40 | 0.04 | 2.55 [2.50, 2.69] | 9.62 | 1.81 | 0.03 | 5.34 [5.32, 5.55] | 7.81 [7.53, 8.10] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | s | none | pj_default | 16 | 7 | 6.25 | 2.37 | 0.05 | 2.59 [2.57, 2.69] | 9.62 | 1.80 | 0.01 | 5.35 [5.22, 5.67] | 7.82 [7.56, 8.08] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | shell | — | 7 | 5.68 | 5.68 | 0.11 | 1.00 [1.00, 1.00] | 8.05 | 8.05 | 0.19 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-distinct | xs | none | pj_serial | 1 | 7 | 5.68 | 1.83 | 0.03 | 3.19 [3.05, 3.27] | 8.05 | 1.21 | 0.03 | 6.62 [6.43, 6.75] | 6.84 [6.68, 7.12] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | pj_j4 | 4 | 7 | 5.68 | 1.76 | 0.05 | 3.23 [3.22, 3.29] | 8.05 | 1.17 | 0.02 | 6.99 [6.56, 7.21] | 6.88 [6.70, 7.13] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-distinct | xs | none | pj_default | 16 | 7 | 5.68 | 1.77 | 0.02 | 3.27 [3.22, 3.35] | 8.05 | 1.16 | 0.02 | 6.92 [6.72, 7.09] | 6.92 [6.69, 7.11] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | shell | — | 7 | 502.27 | 502.27 | 1.59 | 1.00 [1.00, 1.00] | 524.47 | 524.47 | 1.15 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | l | none | pj_serial | 1 | 7 | 502.27 | 364.87 | 2.03 | 1.36 [1.35, 1.38] | 524.47 | 363.54 | 2.11 | 1.43 [1.42, 1.45] | 157.51 [152.16, 163.62] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | pj_j4 | 4 | 7 | 502.27 | 367.69 | 0.73 | 1.36 [1.34, 1.37] | 524.47 | 366.43 | 0.58 | 1.43 [1.41, 1.44] | 156.68 [149.58, 159.45] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | l | none | pj_default | 16 | 7 | 502.27 | 370.59 | 0.48 | 1.35 [1.33, 1.36] | 524.47 | 369.26 | 0.51 | 1.42 [1.40, 1.43] | 154.70 [146.75, 156.79] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | shell | — | 7 | 129.85 | 129.85 | 0.54 | 1.00 [1.00, 1.00] | 137.23 | 137.23 | 0.54 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | m | none | pj_serial | 1 | 7 | 129.85 | 95.17 | 0.16 | 1.38 [1.36, 1.39] | 137.23 | 94.14 | 0.16 | 1.48 [1.45, 1.48] | 44.33 [42.71, 45.43] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | pj_j4 | 4 | 7 | 129.85 | 95.26 | 0.39 | 1.36 [1.35, 1.39] | 137.23 | 94.20 | 0.39 | 1.46 [1.45, 1.49] | 43.03 [42.16, 45.47] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | m | none | pj_default | 16 | 7 | 129.85 | 96.21 | 1.06 | 1.36 [1.35, 1.37] | 137.23 | 95.18 | 1.01 | 1.45 [1.44, 1.46] | 43.23 [42.05, 43.45] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | shell | — | 7 | 13.62 | 13.62 | 0.05 | 1.00 [1.00, 1.00] | 15.65 | 15.65 | 0.15 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | s | none | pj_serial | 1 | 7 | 13.62 | 7.89 | 0.06 | 1.72 [1.71, 1.74] | 15.65 | 7.16 | 0.06 | 2.19 [2.13, 2.24] | 8.50 [8.28, 8.77] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | pj_j4 | 4 | 7 | 13.62 | 7.76 | 0.07 | 1.76 [1.70, 1.79] | 15.65 | 7.04 | 0.06 | 2.23 [2.20, 2.25] | 8.64 [8.38, 8.79] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | s | none | pj_default | 16 | 7 | 13.62 | 7.82 | 0.11 | 1.75 [1.69, 1.77] | 15.65 | 7.14 | 0.11 | 2.20 [2.15, 2.24] | 8.57 [8.32, 8.67] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | shell | — | 7 | 5.43 | 5.43 | 0.15 | 1.00 [1.00, 1.00] | 7.20 | 7.20 | 0.16 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-distinct | xs | none | pj_serial | 1 | 7 | 5.43 | 1.86 | 0.01 | 2.93 [2.88, 3.02] | 7.20 | 1.31 | 0.02 | 5.56 [5.38, 5.65] | 5.88 [5.73, 6.07] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | pj_j4 | 4 | 7 | 5.43 | 1.86 | 0.02 | 2.89 [2.83, 3.03] | 7.20 | 1.32 | 0.04 | 5.50 [5.26, 5.57] | 5.83 [5.76, 6.05] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-distinct | xs | none | pj_default | 16 | 7 | 5.43 | 1.87 | 0.05 | 2.89 [2.79, 3.12] | 7.20 | 1.33 | 0.06 | 5.38 [5.16, 5.95] | 5.77 [5.68, 6.14] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | shell | — | 7 | 509.23 | 509.23 | 1.38 | 1.00 [1.00, 1.00] | 536.39 | 536.39 | 1.47 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | l | none | pj_serial | 1 | 7 | 509.23 | 363.47 | 2.17 | 1.39 [1.38, 1.41] | 536.39 | 362.18 | 2.15 | 1.47 [1.46, 1.49] | 170.42 [165.95, 176.07] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | pj_j4 | 4 | 7 | 509.23 | 364.52 | 1.84 | 1.39 [1.37, 1.41] | 536.39 | 363.21 | 1.69 | 1.47 [1.45, 1.49] | 172.57 [165.21, 176.34] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | l | none | pj_default | 16 | 7 | 509.23 | 362.01 | 2.46 | 1.40 [1.38, 1.41] | 536.39 | 360.65 | 2.36 | 1.48 [1.47, 1.49] | 173.65 [167.25, 175.83] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | shell | — | 7 | 131.98 | 131.98 | 1.21 | 1.00 [1.00, 1.00] | 141.69 | 141.69 | 1.26 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | m | none | pj_serial | 1 | 7 | 131.98 | 93.34 | 0.35 | 1.41 [1.38, 1.42] | 141.69 | 92.46 | 0.51 | 1.54 [1.50, 1.55] | 49.65 [47.11, 50.69] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | pj_j4 | 4 | 7 | 131.98 | 94.61 | 0.83 | 1.39 [1.38, 1.40] | 141.69 | 93.51 | 0.84 | 1.51 [1.51, 1.53] | 48.47 [47.63, 49.65] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | m | none | pj_default | 16 | 7 | 131.98 | 93.98 | 0.35 | 1.39 [1.37, 1.41] | 141.69 | 92.95 | 0.43 | 1.52 [1.49, 1.54] | 48.73 [46.36, 50.36] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | shell | — | 7 | 14.04 | 14.04 | 0.21 | 1.00 [1.00, 1.00] | 18.75 | 18.75 | 0.17 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | s | none | pj_serial | 1 | 7 | 14.04 | 7.87 | 0.06 | 1.78 [1.75, 1.81] | 18.75 | 7.16 | 0.08 | 2.62 [2.58, 2.64] | 11.60 [11.24, 11.76] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | pj_j4 | 4 | 7 | 14.04 | 7.78 | 0.12 | 1.78 [1.76, 1.86] | 18.75 | 7.05 | 0.09 | 2.65 [2.59, 2.69] | 11.62 [11.27, 11.85] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | s | none | pj_default | 16 | 7 | 14.04 | 7.74 | 0.09 | 1.76 [1.76, 1.85] | 18.75 | 7.06 | 0.07 | 2.65 [2.59, 2.69] | 11.77 [11.15, 11.92] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | shell | — | 7 | 6.14 | 6.14 | 0.14 | 1.00 [1.00, 1.00] | 10.34 | 10.34 | 0.06 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-jsonl-topk | xs | none | pj_serial | 1 | 7 | 6.14 | 1.96 | 0.05 | 3.20 [2.92, 3.21] | 10.34 | 1.37 | 0.04 | 7.47 [7.22, 7.64] | 8.89 [8.82, 8.98] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | pj_j4 | 4 | 7 | 6.14 | 1.95 | 0.08 | 3.15 [2.99, 3.40] | 10.34 | 1.32 | 0.04 | 7.69 [7.32, 7.90] | 8.98 [8.82, 9.04] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-jsonl-topk | xs | none | pj_default | 16 | 7 | 6.14 | 1.94 | 0.06 | 3.14 [3.08, 3.35] | 10.34 | 1.33 | 0.03 | 7.65 [7.61, 7.92] | 8.98 [8.80, 9.09] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | shell | — | 7 | 42.87 | 42.87 | 0.40 | 1.00 [1.00, 1.00] | 48.40 | 48.40 | 0.36 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | l | none | pj_serial | 1 | 7 | 42.87 | 12.59 | 0.10 | 3.49 [3.36, 3.51] | 48.40 | 11.49 | 0.14 | 4.21 [4.17, 4.30] | 37.03 [36.53, 37.28] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | pj_j4 | 4 | 7 | 42.87 | 12.46 | 0.20 | 3.48 [3.30, 3.53] | 48.40 | 11.48 | 0.16 | 4.26 [4.04, 4.28] | 37.08 [35.99, 37.24] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | l | none | pj_default | 16 | 7 | 42.87 | 12.22 | 0.15 | 3.46 [3.39, 3.55] | 48.40 | 11.21 | 0.13 | 4.26 [4.13, 4.36] | 36.68 [36.54, 37.44] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | shell | — | 7 | 17.24 | 17.24 | 0.11 | 1.00 [1.00, 1.00] | 18.15 | 18.15 | 0.22 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | m | none | pj_serial | 1 | 7 | 17.24 | 5.25 | 0.09 | 3.30 [3.29, 3.36] | 18.15 | 4.42 | 0.14 | 4.22 [4.02, 4.30] | 13.84 [13.63, 13.96] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | pj_j4 | 4 | 7 | 17.24 | 4.95 | 0.05 | 3.49 [3.43, 3.50] | 18.15 | 4.21 | 0.05 | 4.32 [4.20, 4.34] | 13.91 [13.79, 14.23] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | m | none | pj_default | 16 | 7 | 17.24 | 5.04 | 0.14 | 3.40 [3.22, 3.59] | 18.15 | 4.21 | 0.09 | 4.20 [3.91, 4.46] | 13.76 [13.48, 14.36] | Tier 1; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | shell | — | 7 | 5.35 | 5.35 | 0.15 | 1.00 [1.00, 1.00] | 4.85 | 4.85 | 0.14 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | s | none | pj_serial | 1 | 7 | 5.35 | 1.89 | 0.07 | 2.82 [2.69, 2.91] | 4.85 | 1.33 | 0.05 | 3.65 [3.63, 3.70] | 3.50 [3.46, 3.72] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | pj_j4 | 4 | 7 | 5.35 | 1.85 | 0.03 | 2.89 [2.72, 2.97] | 4.85 | 1.33 | 0.01 | 3.66 [3.62, 3.87] | 3.52 [3.37, 3.80] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | s | none | pj_default | 16 | 7 | 5.35 | 1.82 | 0.01 | 2.93 [2.86, 2.98] | 4.85 | 1.31 | 0.02 | 3.69 [3.64, 3.85] | 3.52 [3.45, 3.80] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | shell | — | 7 | 4.52 | 4.52 | 0.22 | 1.00 [1.00, 1.00] | 4.00 | 4.00 | 0.22 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-line-count | xs | none | pj_serial | 1 | 7 | 4.52 | 1.72 | 0.03 | 2.60 [2.45, 2.65] | 4.00 | 1.17 | 0.03 | 3.30 [3.23, 3.40] | 2.82 [2.61, 2.93] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | pj_j4 | 4 | 7 | 4.52 | 1.68 | 0.03 | 2.68 [2.57, 2.68] | 4.00 | 1.13 | 0.02 | 3.43 [3.19, 3.59] | 2.83 [2.65, 2.93] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-line-count | xs | none | pj_default | 16 | 7 | 4.52 | 1.65 | 0.03 | 2.67 [2.59, 2.79] | 4.00 | 1.14 | 0.01 | 3.48 [3.38, 3.60] | 2.85 [2.64, 2.98] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | shell | — | 7 | 969.17 | 969.17 | 6.55 | 1.00 [1.00, 1.00] | 978.89 | 978.89 | 5.94 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | l | warm | pj_serial | 1 | 7 | 969.17 | 26.84 | 0.12 | 36.21 [35.81, 36.58] | 978.89 | 25.79 | 0.18 | 38.04 [37.66, 38.34] | 952.88 [947.16, 962.02] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | pj_j4 | 4 | 7 | 969.17 | 27.00 | 0.15 | 36.03 [35.67, 36.83] | 978.89 | 25.98 | 0.29 | 37.80 [37.22, 38.77] | 952.96 [947.85, 962.19] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | warm | pj_default | 16 | 7 | 969.17 | 26.75 | 0.10 | 36.40 [35.71, 36.61] | 978.89 | 25.76 | 0.05 | 38.17 [37.28, 38.34] | 953.28 [946.57, 961.87] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | shell | — | 7 | 968.04 | 968.04 | 1.57 | 1.00 [1.00, 1.00] | 978.19 | 978.19 | 1.47 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | l | cold | pj_serial | 1 | 7 | 968.04 | 32.23 | 0.32 | 30.02 [29.74, 30.70] | 978.19 | 26.34 | 0.19 | 37.35 [36.55, 37.68] | 951.42 [950.25, 960.12] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | pj_j4 | 4 | 7 | 968.04 | 31.88 | 0.47 | 30.37 [29.66, 30.56] | 978.19 | 26.32 | 0.17 | 37.46 [36.76, 37.64] | 951.79 [949.93, 959.96] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | l | cold | pj_default | 16 | 7 | 968.04 | 31.43 | 0.19 | 30.57 [30.42, 31.13] | 978.19 | 25.98 | 0.11 | 37.42 [37.24, 37.76] | 952.04 [950.90, 960.41] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | shell | — | 7 | 242.29 | 242.29 | 1.73 | 1.00 [1.00, 1.00] | 244.06 | 244.06 | 1.83 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | m | warm | pj_serial | 1 | 7 | 242.29 | 8.52 | 0.03 | 28.58 [28.23, 30.05] | 244.06 | 7.50 | 0.01 | 32.69 [32.43, 33.91] | 236.55 [234.61, 239.22] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | pj_j4 | 4 | 7 | 242.29 | 8.30 | 0.28 | 29.10 [28.16, 31.15] | 244.06 | 7.25 | 0.38 | 33.52 [31.43, 35.24] | 237.01 [235.36, 239.47] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | warm | pj_default | 16 | 7 | 242.29 | 8.00 | 0.17 | 30.40 [29.01, 30.99] | 244.06 | 7.11 | 0.19 | 34.60 [33.04, 35.25] | 237.14 [234.88, 239.00] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | shell | — | 7 | 247.79 | 247.79 | 4.14 | 1.00 [1.00, 1.00] | 249.55 | 249.55 | 4.20 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | m | cold | pj_serial | 1 | 7 | 247.79 | 13.13 | 0.29 | 18.92 [18.42, 19.53] | 249.55 | 7.68 | 0.07 | 32.51 [31.77, 33.95] | 241.87 [237.63, 248.22] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | pj_j4 | 4 | 7 | 247.79 | 12.89 | 0.07 | 18.84 [17.73, 19.78] | 249.55 | 7.81 | 0.15 | 32.14 [30.84, 33.69] | 242.14 [237.41, 248.14] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | m | cold | pj_default | 16 | 7 | 247.79 | 12.72 | 0.54 | 19.74 [18.36, 20.16] | 249.55 | 7.47 | 0.11 | 33.33 [32.92, 34.17] | 242.25 [237.94, 247.91] | Tier 2; serial (no chunk-safe leading stage or sort stage); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | shell | — | 7 | 19.76 | 19.76 | 0.11 | 1.00 [1.00, 1.00] | 19.04 | 19.04 | 0.07 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | s | warm | pj_serial | 1 | 7 | 19.76 | 2.63 | 0.11 | 7.37 [7.04, 7.82] | 19.04 | 1.76 | 0.04 | 10.83 [9.93, 11.00] | 17.18 [17.00, 17.39] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | pj_j4 | 4 | 7 | 19.76 | 2.48 | 0.12 | 7.77 [7.66, 8.39] | 19.04 | 1.67 | 0.03 | 11.15 [10.73, 11.52] | 17.32 [17.25, 17.37] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | warm | pj_default | 16 | 7 | 19.76 | 2.43 | 0.11 | 7.95 [7.64, 8.30] | 19.04 | 1.70 | 0.06 | 11.22 [10.47, 11.39] | 17.34 [17.18, 17.41] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | shell | — | 7 | 20.11 | 20.11 | 0.69 | 1.00 [1.00, 1.00] | 19.61 | 19.61 | 0.47 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | s | cold | pj_serial | 1 | 7 | 20.11 | 7.64 | 0.26 | 2.54 [2.43, 2.73] | 19.61 | 2.26 | 0.05 | 8.80 [8.17, 8.88] | 17.20 [16.52, 17.80] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | pj_j4 | 4 | 7 | 20.11 | 7.68 | 0.33 | 2.61 [2.40, 2.86] | 19.61 | 2.19 | 0.06 | 8.64 [8.34, 9.30] | 17.21 [16.63, 17.74] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | s | cold | pj_default | 16 | 7 | 20.11 | 7.53 | 0.06 | 2.67 [2.56, 3.01] | 19.61 | 2.21 | 0.06 | 8.95 [8.69, 9.11] | 17.45 [16.62, 17.77] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | shell | — | 7 | 4.85 | 4.85 | 0.10 | 1.00 [1.00, 1.00] | 4.33 | 4.33 | 0.06 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | xs | warm | pj_serial | 1 | 7 | 4.85 | 1.93 | 0.05 | 2.58 [2.41, 2.59] | 4.33 | 1.31 | 0.04 | 3.29 [3.14, 3.41] | 2.99 [2.88, 3.08] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | pj_j4 | 4 | 7 | 4.85 | 1.84 | 0.01 | 2.57 [2.49, 2.66] | 4.33 | 1.27 | 0.02 | 3.39 [3.25, 3.48] | 3.02 [2.85, 3.13] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | warm | pj_default | 16 | 7 | 4.85 | 1.85 | 0.04 | 2.61 [2.44, 2.69] | 4.33 | 1.26 | 0.04 | 3.43 [3.22, 3.53] | 3.07 [2.92, 3.13] | Tier 2; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-sum | xs | cold | shell | — | 7 | 5.41 | 5.41 | 0.06 | 1.00 [1.00, 1.00] | 4.85 | 4.85 | 0.11 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-sum | xs | cold | pj_serial | 1 | 7 | 5.41 | 7.01 | 0.14 | 0.79 [0.74, 0.80] | 4.85 | 1.83 | 0.03 | 2.64 [2.56, 2.67] | 3.01 [2.81, 3.08] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | regression | — | — |
| analysis-sum | xs | cold | pj_j4 | 4 | 7 | 5.41 | 7.37 | 0.19 | 0.75 [0.73, 0.81] | 4.85 | 1.82 | 0.09 | 2.67 [2.53, 2.73] | 2.98 [2.88, 3.15] | Tier 2; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| analysis-sum | xs | cold | pj_default | 16 | 7 | 5.41 | 7.55 | 0.10 | 0.73 [0.71, 0.77] | 4.85 | 1.90 | 0.06 | 2.61 [2.42, 2.67] | 3.00 [2.73, 3.10] | Tier 2; serial (small input); opaque=0; boundaries=0 | regression | — | — |
| analysis-wordcount | l | none | shell | — | 7 | 821.25 | 821.25 | 36.67 | 1.00 [1.00, 1.00] | 859.20 | 859.20 | 37.76 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | l | none | pj_serial | 1 | 7 | 821.25 | 54.43 | 0.19 | 14.91 [13.93, 16.76] | 859.20 | 53.29 | 0.16 | 15.94 [14.99, 17.92] | 805.31 [716.98, 846.89] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | l | none | pj_j4 | 4 | 7 | 821.25 | 37.29 | 0.33 | 21.98 [20.47, 23.56] | 859.20 | 60.37 | 1.57 | 13.65 [13.13, 15.00] | 796.25 [711.54, 835.49] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | l | none | pj_default | 16 | 7 | 821.25 | 35.12 | 0.39 | 22.94 [20.80, 24.70] | 859.20 | 71.46 | 1.42 | 11.72 [10.78, 12.74] | 785.86 [698.74, 826.57] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | shell | — | 7 | 267.40 | 267.40 | 13.81 | 1.00 [1.00, 1.00] | 281.44 | 281.44 | 13.70 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | m | none | pj_serial | 1 | 7 | 267.40 | 17.44 | 0.62 | 15.04 [14.45, 15.44] | 281.44 | 16.51 | 0.49 | 16.62 [16.07, 17.13] | 265.01 [246.35, 271.35] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | pj_j4 | 4 | 7 | 267.40 | 12.24 | 0.13 | 20.89 [20.39, 21.92] | 281.44 | 20.43 | 0.12 | 13.04 [12.90, 13.94] | 261.01 [243.63, 268.05] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | m | none | pj_default | 16 | 7 | 267.40 | 11.79 | 0.17 | 22.67 [21.19, 23.29] | 281.44 | 26.69 | 0.48 | 10.53 [9.78, 11.41] | 255.23 [237.09, 261.44] | Tier 1; enabled; opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | shell | — | 7 | 20.00 | 20.00 | 0.14 | 1.00 [1.00, 1.00] | 25.33 | 25.33 | 0.45 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | s | none | pj_serial | 1 | 7 | 20.00 | 2.99 | 0.15 | 6.69 [6.54, 7.61] | 25.33 | 2.29 | 0.12 | 11.07 [10.70, 12.21] | 23.04 [22.55, 23.42] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | pj_j4 | 4 | 7 | 20.00 | 2.71 | 0.10 | 7.44 [6.66, 7.73] | 25.33 | 2.12 | 0.08 | 12.12 [11.00, 12.21] | 23.02 [22.74, 23.48] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | s | none | pj_default | 16 | 7 | 20.00 | 2.71 | 0.11 | 7.60 [6.96, 7.90] | 25.33 | 2.12 | 0.09 | 12.15 [11.58, 12.31] | 23.20 [22.77, 23.37] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | shell | — | 7 | 5.89 | 5.89 | 0.14 | 1.00 [1.00, 1.00] | 9.67 | 9.67 | 0.18 | 1.00 [1.00, 1.00] | 0.00 [0.00, 0.00] | n/a | baseline | — | — |
| analysis-wordcount | xs | none | pj_serial | 1 | 7 | 5.89 | 1.81 | 0.10 | 3.40 [3.03, 3.48] | 9.67 | 1.24 | 0.09 | 7.79 [7.64, 8.44] | 8.52 [8.19, 9.00] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | pj_j4 | 4 | 7 | 5.89 | 1.75 | 0.05 | 3.46 [3.29, 3.52] | 9.67 | 1.21 | 0.04 | 8.29 [7.65, 8.35] | 8.54 [8.23, 9.03] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |
| analysis-wordcount | xs | none | pj_default | 16 | 7 | 5.89 | 1.74 | 0.07 | 3.23 [3.20, 3.71] | 9.67 | 1.19 | 0.04 | 8.16 [7.46, 8.44] | 8.47 [8.32, 9.10] | Tier 1; serial (small input); opaque=0; boundaries=0 | faster | — | — |

## Fallback and wrapper rows (`case_class=fallback`)

Fallback, wrapper, locale, profile, and JIT-failure rows live in `results.tsv` and are never headline claims; skipped rows are explicit with blank metrics and a reason.

### Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`)

| Case | Slice | Cache | Arm | Status | Skip reason | Shell wall ms | Wall ms | Wall ratio [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- | --- | --- |
| fallback-jit-fail | s | warm | shell | ok | — | 2.07 | 2.07 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-jit-fail | s | warm | pj_serial | ok | — | 2.07 | 5.81 | 0.36 [0.35, 0.40] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | s | warm | pj_j4 | ok | — | 2.07 | 5.72 | 0.37 [0.36, 0.40] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | s | warm | pj_default | ok | — | 2.07 | 5.71 | 0.37 [0.34, 0.39] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | shell | ok | — | 0.70 | 0.70 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-jit-fail | xs | warm | pj_serial | ok | — | 0.70 | 0.89 | 0.79 [0.75, 0.81] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | pj_j4 | ok | — | 0.70 | 0.89 | 0.77 [0.73, 0.82] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | pj_default | ok | — | 0.70 | 0.87 | 0.78 [0.74, 0.86] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-locale | s | none | shell | ok | — | 1.04 | 1.04 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_serial | ok | — | 1.04 | 1.30 | 0.79 [0.78, 0.83] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_j4 | ok | — | 1.04 | 1.32 | 0.79 [0.74, 0.83] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_default | ok | — | 1.04 | 1.33 | 0.79 [0.77, 0.80] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | shell | ok | — | 0.57 | 0.57 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_serial | ok | — | 0.57 | 0.82 | 0.69 [0.61, 0.73] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_j4 | ok | — | 0.57 | 0.84 | 0.67 [0.64, 0.72] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_default | ok | — | 0.57 | 0.84 | 0.68 [0.66, 0.71] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-partial-flag | s | none | shell | ok | — | 1.08 | 1.08 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_serial | ok | — | 1.08 | 4.21 | 0.25 [0.25, 0.28] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_j4 | ok | — | 1.08 | 4.06 | 0.25 [0.24, 0.28] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_default | ok | — | 1.08 | 4.33 | 0.25 [0.23, 0.28] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | shell | ok | — | 0.55 | 0.55 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_serial | ok | — | 0.55 | 0.77 | 0.72 [0.71, 0.74] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_j4 | ok | — | 0.55 | 0.77 | 0.73 [0.71, 0.76] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_default | ok | — | 0.55 | 0.79 | 0.70 [0.63, 0.71] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | shell | ok | — | 9.80 | 9.80 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_serial | ok | — | 9.80 | 10.19 | 0.96 [0.95, 0.97] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_j4 | ok | — | 9.80 | 10.23 | 0.95 [0.92, 0.98] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_default | ok | — | 9.80 | 10.29 | 0.95 [0.92, 0.98] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | shell | ok | — | 0.99 | 0.99 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_serial | ok | — | 0.99 | 1.24 | 0.81 [0.78, 0.84] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_j4 | ok | — | 0.99 | 1.20 | 0.82 [0.77, 0.87] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_default | ok | — | 0.99 | 1.25 | 0.82 [0.74, 0.87] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | shell | ok | — | 1.36 | 1.36 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_serial | ok | — | 1.36 | 4.41 | 0.31 [0.30, 0.31] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_j4 | ok | — | 1.36 | 4.45 | 0.30 [0.30, 0.31] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_default | ok | — | 1.36 | 4.43 | 0.31 [0.30, 0.31] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | shell | ok | — | 0.57 | 0.57 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_serial | ok | — | 0.57 | 0.78 | 0.73 [0.70, 0.73] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_j4 | ok | — | 0.57 | 0.75 | 0.75 [0.70, 0.79] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_default | ok | — | 0.57 | 0.78 | 0.72 [0.69, 0.74] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | shell | ok | — | 0.53 | 0.53 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_serial | ok | — | 0.53 | 0.74 | 0.76 [0.67, 0.79] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_j4 | ok | — | 0.53 | 0.72 | 0.75 [0.70, 0.79] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_default | ok | — | 0.53 | 0.74 | 0.73 [0.70, 0.78] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | shell | ok | — | 0.37 | 0.37 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_serial | ok | — | 0.37 | 0.62 | 0.60 [0.56, 0.64] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_j4 | ok | — | 0.37 | 0.60 | 0.64 [0.60, 0.66] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_default | ok | — | 0.37 | 0.61 | 0.62 [0.60, 0.64] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| wrapper-overhead | s | none | shell | ok | — | 1.07 | 1.07 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_serial | ok | — | 1.07 | 0.65 | 1.69 [1.64, 1.71] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_j4 | ok | — | 1.07 | 0.63 | 1.68 [1.56, 1.76] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_default | ok | — | 1.07 | 0.65 | 1.62 [1.61, 1.71] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_sh | ok | — | 1.07 | 0.64 | 1.65 [1.59, 1.70] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | shell | ok | — | 0.56 | 0.56 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_serial | ok | — | 0.56 | 0.27 | 2.08 [2.01, 2.12] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_j4 | ok | — | 0.56 | 0.28 | 2.01 [1.98, 2.07] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_default | ok | — | 0.56 | 0.29 | 2.00 [1.80, 2.06] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_sh | ok | — | 0.56 | 0.28 | 2.01 [1.94, 2.11] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |

### Darwin arm64 (local) (`local-darwin-arm64`)

| Case | Slice | Cache | Arm | Status | Skip reason | Shell wall ms | Wall ms | Wall ratio [95% CI] | Plan | Outcome | Exclusion | Flags |
| --- | --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- | --- | --- |
| fallback-jit-fail | s | warm | shell | ok | — | 19.45 | 19.45 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-jit-fail | s | warm | pj_serial | ok | — | 19.45 | 21.07 | 0.95 [0.91, 0.96] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | s | warm | pj_j4 | ok | — | 19.45 | 20.94 | 0.93 [0.93, 0.95] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | s | warm | pj_default | ok | — | 19.45 | 20.97 | 0.94 [0.91, 0.95] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | shell | ok | — | 4.55 | 4.55 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-jit-fail | xs | warm | pj_serial | ok | — | 4.55 | 5.39 | 0.85 [0.82, 0.86] | Tier 2; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | pj_j4 | ok | — | 4.55 | 5.37 | 0.84 [0.82, 0.87] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-jit-fail | xs | warm | pj_default | ok | — | 4.55 | 5.38 | 0.84 [0.81, 0.88] | Tier 2; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | forced_jit_fallback |
| fallback-locale | s | none | shell | ok | — | 8.06 | 8.06 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_serial | ok | — | 8.06 | 9.78 | 0.83 [0.78, 0.84] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_j4 | ok | — | 8.06 | 10.15 | 0.82 [0.75, 0.86] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | s | none | pj_default | ok | — | 8.06 | 9.58 | 0.84 [0.81, 0.90] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | shell | ok | — | 5.34 | 5.34 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_serial | ok | — | 5.34 | 6.94 | 0.78 [0.73, 0.78] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_j4 | ok | — | 5.34 | 6.96 | 0.76 [0.75, 0.78] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-locale | xs | none | pj_default | ok | — | 5.34 | 6.89 | 0.77 [0.77, 0.78] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-partial-flag | s | none | shell | ok | — | 19.15 | 19.15 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_serial | ok | — | 19.15 | 20.00 | 0.94 [0.72, 0.99] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_j4 | ok | — | 19.15 | 20.17 | 0.97 [0.70, 0.98] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | s | none | pj_default | ok | — | 19.15 | 20.02 | 0.96 [0.95, 1.01] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | shell | ok | — | 4.89 | 4.89 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_serial | ok | — | 4.89 | 5.86 | 0.86 [0.84, 0.89] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_j4 | ok | — | 4.89 | 5.56 | 0.88 [0.84, 0.93] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-flag | xs | none | pj_default | ok | — | 4.89 | 5.56 | 0.88 [0.86, 0.91] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | shell | ok | — | 13.22 | 13.22 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_serial | ok | — | 13.22 | 14.25 | 0.94 [0.91, 0.94] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_j4 | ok | — | 13.22 | 14.10 | 0.94 [0.91, 0.97] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | s | none | pj_default | ok | — | 13.22 | 14.34 | 0.93 [0.92, 0.95] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | shell | ok | — | 5.33 | 5.33 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_serial | ok | — | 5.33 | 6.13 | 0.88 [0.85, 0.90] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_j4 | ok | — | 5.33 | 6.04 | 0.90 [0.83, 0.92] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-jq | xs | none | pj_default | ok | — | 5.33 | 6.07 | 0.87 [0.86, 0.92] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | shell | ok | — | 7.53 | 7.53 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_serial | ok | — | 7.53 | 8.82 | 0.85 [0.83, 0.99] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_j4 | ok | — | 7.53 | 8.71 | 0.87 [0.86, 0.97] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | s | none | pj_default | ok | — | 7.53 | 8.87 | 0.87 [0.82, 0.90] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | shell | ok | — | 4.89 | 4.89 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_serial | ok | — | 4.89 | 5.52 | 0.88 [0.86, 0.90] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_j4 | ok | — | 4.89 | 5.57 | 0.87 [0.86, 0.93] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-partial-regex | xs | none | pj_default | ok | — | 4.89 | 5.53 | 0.89 [0.87, 0.91] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | shell | ok | — | 4.93 | 4.93 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_serial | ok | — | 4.93 | 5.44 | 0.91 [0.86, 0.92] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_j4 | ok | — | 4.93 | 5.47 | 0.90 [0.87, 0.93] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-profile-nul | xs | none | pj_default | ok | — | 4.93 | 5.69 | 0.89 [0.83, 0.90] | Tier 1; serial (fallback present); opaque=1; boundaries=2 | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | shell | ok | — | 4.07 | 4.07 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_serial | ok | — | 4.07 | 5.63 | 0.73 [0.72, 0.74] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_j4 | ok | — | 4.07 | 5.63 | 0.71 [0.70, 0.75] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| fallback-whole-compound | xs | none | pj_default | ok | — | 4.07 | 5.68 | 0.70 [0.66, 0.73] | none; serial (fallback present); opaque=n/a; boundaries=n/a | not_applicable | fallback | — |
| wrapper-overhead | s | none | shell | ok | — | 6.90 | 6.90 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_serial | ok | — | 6.90 | 2.14 | 3.07 [2.98, 3.53] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_j4 | ok | — | 6.90 | 2.15 | 3.05 [2.88, 3.59] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_default | ok | — | 6.90 | 2.20 | 3.06 [2.82, 3.63] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | s | none | pj_sh | ok | — | 6.90 | 2.14 | 3.08 [2.82, 3.60] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | shell | ok | — | 4.76 | 4.76 | 1.00 [1.00, 1.00] | n/a | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_serial | ok | — | 4.76 | 1.71 | 2.74 [2.69, 2.84] | Tier 1; serial (jobs=1); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_j4 | ok | — | 4.76 | 1.70 | 2.78 [2.47, 2.81] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_default | ok | — | 4.76 | 1.72 | 2.68 [2.67, 2.83] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |
| wrapper-overhead | xs | none | pj_sh | ok | — | 4.76 | 1.73 | 2.69 [2.67, 2.77] | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | fallback | — |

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
| self-test-symlink-input | xs | none | pj_default | ok | — | 1 | 4 | 0 | Tier 1; serial (small input); opaque=0; boundaries=0 | not_applicable | self_test | — |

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
- Inconclusive headline rows: analysis-sum / s / cold / pj_default.
- Rows excluded from headline claims: fallback=58, self_test=32; explicit skipped rows: 0.

### Darwin arm64 (local) (`local-darwin-arm64`)

- Regression headline rows: analysis-sum / xs / cold / pj_serial, analysis-sum / xs / cold / pj_j4, analysis-sum / xs / cold / pj_default.
- Inconclusive headline rows: none.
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
- [x] **AC-8 Docker isolation:** primary host records image `sha256:d5208c29d510dc73ec1a0cdc7a5c62ac8897230acc8a695f0764676e56208a8e`, base `sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09`, apt snapshot `https://snapshot.ubuntu.com/ubuntu/20261227T000000Z/ date=2026-12-27`, packages lock sha256 `6ea27d7b84002740d34a8b86aca45d56d7d4445407cfff9b171478505d7b867e`, cgroup cpu.max `400000 100000`, memory.max `4294967296`; container runs `--network none` with explicit CPU/memory limits, container-local `docker cp` inputs, no bind mounts, pinned base digests and exact snapshot packages, and no compiler in the runtime image.
- [x] **AC-9 Generated report and shared validator:** this report is deterministic from one shared validated model; rejects duplicate composite keys, mixed schema versions, missing metrics, invalid headline claims, and skipped rows without reasons; allows all-inconclusive datasets (`no headline claim`); `--check` drift guards active for report and export.
- [x] **AC-10 Tooling gate:** `benchmarks/common.rs` is std-only and included by the Cargo example; `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace --all-targets` cover it; complexity < 10; no `.unwrap()`/`.expect()` in production paths; no `#[allow(dead_code)]`; `selftest` calls every shared helper.
- [x] **AC-11 CI:** offline `just bench-suite-smoke` runs on `ubuntu-24.04` and `macos-15`; Docker smoke job runs on `ubuntu-24.04`; full runs are not CI gates; committed report/export `--check` regeneration gates are active.
- [x] **AC-12 TDD + atomic:** 19 tickets, 51 SP, one atomic commit per ticket with failing test first, full gate after each ticket, burndown row updated in the same step.
- [x] **AC-13 Presentation dataset:** presentation export `export-218940442df1` with manifest hashes, data dictionary (columns == CSV headers), charts.json (all files/columns exist), and reconciliation verified.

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

- Linux aarch64 (docker, linux/arm64) (`docker-linux-aarch64`, run `docker-20261227T092411Z`): [meta.tsv](../../benchmarks/results/docker-20261227T092411Z/meta.tsv), [results.tsv](../../benchmarks/results/docker-20261227T092411Z/results.tsv), [samples.tsv](../../benchmarks/results/docker-20261227T092411Z/samples.tsv)
- Darwin arm64 (local) (`local-darwin-arm64`, run `local-20261227t092528`): [meta.tsv](../../benchmarks/results/local-20261227t092528/meta.tsv), [results.tsv](../../benchmarks/results/local-20261227t092528/results.tsv), [samples.tsv](../../benchmarks/results/local-20261227t092528/samples.tsv)
- Presentation export: [manifest.json](../../benchmarks/exports/export-218940442df1/manifest.json), [data_dictionary.json](../../benchmarks/exports/export-218940442df1/data_dictionary.json), [DATA_DICTIONARY.md](../../benchmarks/exports/export-218940442df1/DATA_DICTIONARY.md), [charts.json](../../benchmarks/exports/export-218940442df1/charts.json) — chart-ready CSV/JSON without prose parsing.

